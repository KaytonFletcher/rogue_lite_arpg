//! Keeps walking characters off each other and out of the scenery.

use avian2d::prelude::*;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::{RunningMotionOf, Steering};
use crate::prelude::*;
use crate::tuning::{CROWD_SPACING, OBSTACLE_LOOKAHEAD};

/// Radius of the feet probed along the way ahead: a little less than the body collider, or a
/// walker touching an obstacle would find every way blocked, even straight back.
const PROBE_RADIUS: f32 = 9.0;
/// Seconds between looks at the way ahead.
const PROBE_SECONDS: f32 = 0.1;
/// How hard neighbours push compared with the walker's own direction.
const CROWD_PUSH: f32 = 1.3;
/// Turns tried off the direct way, in degrees, on the remembered side first.
const DETOUR_DEGREES: [f32; 5] = [25.0, 50.0, 75.0, 100.0, 130.0];

/// Walks around obstacles and keeps [`CROWD_SPACING`] from others who do.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct CrowdSense {
    detour: Detour,
    next_probe_at: f32,
}

/// How far to turn off the way a walker wants to go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Detour {
    /// Radians, counter-clockwise.
    angle: f32,
    /// 1 or -1: the side taken last, tried first so a walker doesn't dither in front of a tree.
    side: f32,
}

impl Default for Detour {
    fn default() -> Self {
        Self {
            angle: 0.0,
            side: 1.0,
        }
    }
}

/// The smallest turn off the way `desired` that is clear, trying `side` first. With no clear way
/// the walker keeps going, as pushing into the obstacle at least slides along it.
fn find_detour(desired: Vec2, side: f32, is_clear: impl Fn(Vec2) -> bool) -> Detour {
    if is_clear(desired) {
        return Detour { angle: 0.0, side };
    }
    DETOUR_DEGREES
        .into_iter()
        .flat_map(|degrees| [degrees * side, -degrees * side])
        .map(f32::to_radians)
        .find(|&angle| is_clear(desired.rotate(Vec2::from_angle(angle))))
        .map_or(Detour { angle: 0.0, side }, |angle| Detour {
            angle,
            side: angle.signum(),
        })
}

/// The push on a walker from neighbours at these offsets (from the neighbour to the walker): none
/// at [`CROWD_SPACING`], full on top of each other.
fn crowd_push(offsets: impl Iterator<Item = Vec2>) -> Vec2 {
    offsets
        .filter_map(|offset| {
            let distance = offset.length();
            let away = offset.try_normalize()?;
            (distance < CROWD_SPACING).then(|| away * (1.0 - distance / CROWD_SPACING))
        })
        .sum()
}

type Cell = (i32, i32);

fn cell_of(position: Vec2) -> Cell {
    let cell = (position / CROWD_SPACING).floor();
    (cell.x as i32, cell.y as i32)
}

/// Bends each running motion's direction away from neighbours and around obstacles. Motions that
/// stand still are left alone.
pub(super) fn steer_through_crowd(
    time: Res<Time<Virtual>>,
    spatial_query: SpatialQuery,
    mut walkers: Query<(Entity, &Transform, &mut CrowdSense)>,
    mut running_motions: Query<(&RunningMotionOf, &mut Steering)>,
    mut cells: Local<HashMap<Cell, Vec<(Entity, Vec2)>>>,
) {
    // A cell nobody stood in last frame is dropped, so the grid doesn't grow with the ground
    // covered.
    cells.retain(|_, walkers_in_cell| {
        let was_used = !walkers_in_cell.is_empty();
        walkers_in_cell.clear();
        was_used
    });
    for (entity, transform, _) in &walkers {
        let position = transform.translation.xy();
        cells
            .entry(cell_of(position))
            .or_default()
            .push((entity, position));
    }

    let now = time.elapsed_secs();
    let obstacles = SpatialQueryFilter::from_mask([
        GameCollisionLayer::LowObstacle,
        GameCollisionLayer::HighObstacle,
    ]);
    let feet_shape = Collider::circle(PROBE_RADIUS);
    for (running_motion_of, mut steering) in &mut running_motions {
        let Some(wanted) = steering.direction.and_then(Vec2::try_normalize) else {
            continue;
        };
        let Ok((walker, transform, mut sense)) = walkers.get_mut(running_motion_of.character)
        else {
            continue;
        };
        let position = transform.translation.xy();
        let (column, row) = cell_of(position);
        let neighbours = (-1..=1)
            .flat_map(|x| (-1..=1).map(move |y| (column + x, row + y)))
            .filter_map(|cell| cells.get(&cell))
            .flatten()
            .filter(|(other, _)| *other != walker)
            .map(|(_, other_position)| position - *other_position);
        let desired = (wanted + crowd_push(neighbours) * CROWD_PUSH).normalize_or(wanted);

        if now >= sense.next_probe_at {
            sense.next_probe_at = now + PROBE_SECONDS;
            let feet = position + Vec2::Y * CHARACTER_FEET_POS_OFFSET;
            let detour = find_detour(desired, sense.detour.side, |direction| {
                let Ok(direction) = Dir2::new(direction) else {
                    return true;
                };
                let config = ShapeCastConfig::from_max_distance(OBSTACLE_LOOKAHEAD);
                spatial_query
                    .cast_shape(&feet_shape, feet, 0.0, direction, &config, &obstacles)
                    .is_none()
            });
            sense.detour = detour;
        }
        steering.direction = Some(desired.rotate(Vec2::from_angle(sense.detour.angle)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall straight ahead that blocks every way within `half_width` degrees of it.
    fn wall_ahead(half_width: f32) -> impl Fn(Vec2) -> bool {
        move |direction| direction.angle_to(Vec2::X).to_degrees().abs() > half_width
    }

    #[test]
    fn a_clear_way_is_walked_straight() {
        let detour = find_detour(Vec2::X, 1.0, |_| true);
        assert_eq!(detour.angle, 0.0, "nothing in the way");
    }

    #[test]
    fn an_obstacle_is_passed_by_the_smallest_turn_on_the_remembered_side() {
        for side in [1.0, -1.0] {
            let detour = find_detour(Vec2::X, side, wall_ahead(40.0));
            let degrees = detour.angle.to_degrees();
            assert!((degrees - 50.0 * side).abs() < 0.01, "turned {degrees}");
            assert_eq!(detour.side, side, "keeps to its side");
        }
    }

    #[test]
    fn a_closed_side_is_swapped_for_the_other() {
        let only_left = |direction: Vec2| direction.y > 0.3;
        let detour = find_detour(Vec2::X, -1.0, only_left);
        assert!(detour.angle > 0.0, "the way is on the left");
        assert_eq!(detour.side, 1.0, "and is remembered");
    }

    #[test]
    fn neighbours_push_apart_only_within_the_spacing() {
        let far = crowd_push([Vec2::X * (CROWD_SPACING + 1.0)].into_iter());
        assert_eq!(far, Vec2::ZERO, "outside the spacing");
        let near = crowd_push([Vec2::X * 5.0].into_iter());
        let less_near = crowd_push([Vec2::X * 30.0].into_iter());
        assert!(
            near.x > less_near.x && less_near.x > 0.0,
            "closer pushes more"
        );
        let between = crowd_push([Vec2::X * 10.0, Vec2::NEG_X * 10.0].into_iter());
        assert!(between.length() < 0.001, "equal pushes cancel");
    }
}
