//! A blow the player takes: the edge of the view goes red for a moment, in whole pixels of a few
//! flat colors that draw back outward step by step.

use bevy::prelude::*;

use crate::prelude::*;
use crate::tuning::{BIG_HURT, HURT_EDGE_SECONDS, NEAR_DEATH};

/// How far in the red reaches at each step, in art pixels, from the first moment of a big blow to
/// the last. An ordinary one starts at [`ORDINARY`].
const REACH: [f32; 5] = [48.0, 36.0, 25.0, 16.0, 8.0];
const ORDINARY: usize = 2;
const NEAR: [u8; 4] = [0x32, 0x00, 0x06, 0xFF];
const FAR: [u8; 4] = [0x6C, 0x00, 0x0D, 0xFF];
/// Which pixels of every 4x4 go first as the red thins out, from 0 to 15.
const DITHER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// The picture over the whole view, under the rest of the UI.
#[derive(Component, Default)]
pub(super) struct RedEdge {
    left: f32,
    /// The step it starts at.
    first: usize,
    /// The art pixels of the view its pictures were made for.
    size: UVec2,
    steps: Vec<Handle<Image>>,
}

pub(super) fn spawn_edge(mut commands: Commands) {
    commands.spawn((
        Name::new("Red edge"),
        RedEdge::default(),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::default(),
        GlobalZIndex(-1),
        Visibility::Hidden,
    ));
}

pub(super) fn on_player_hurt(
    hit: On<DamageDealt>,
    players: Query<&Health, With<Player>>,
    mut edge: Single<&mut RedEdge>,
) {
    if let (Some(_), Ok(health)) = (hit.direction, players.get(hit.entity)) {
        let is_big =
            hit.damage >= health.max_hp * BIG_HURT || health.hp < health.max_hp * NEAR_DEATH;
        edge.left = HURT_EDGE_SECONDS;
        edge.first = if is_big { 0 } else { ORDINARY };
    }
}

/// How dense the red is at a pixel: 1 at the very edge, 0 from `reach` inward.
fn density(pixel: UVec2, size: UVec2, reach: f32) -> f32 {
    let inward = pixel.min(size - 1 - pixel).as_vec2();
    // Corners fill in rounder than the sides.
    let near = (Vec2::splat(reach) - inward).max(Vec2::ZERO) / reach;
    near.length().min(1.0)
}

fn draw(size: UVec2, reach: f32) -> Image {
    let pixels = (0..size.y)
        .flat_map(|y| (0..size.x).map(move |x| UVec2::new(x, y)))
        .flat_map(|pixel| {
            let density = density(pixel, size, reach);
            let threshold = f32::from(DITHER[pixel.y as usize % 4][pixel.x as usize % 4]);
            let is_covered = density * density * 16.0 > threshold + 0.5;
            match is_covered {
                true if density > 0.85 => NEAR,
                true => FAR,
                false => [0; 4],
            }
        })
        .collect();
    pixel_image(size, pixels)
}

pub(super) fn show_edge(
    time: Res<Time<Real>>,
    projection: Single<&Projection, With<Camera2d>>,
    edge: Single<(&mut RedEdge, &mut ImageNode, &mut Visibility)>,
    mut images: ResMut<Assets<Image>>,
) {
    let (mut edge, mut shown, mut visibility) = edge.into_inner();
    if let Projection::Orthographic(projection) = *projection {
        let size = projection.area.size().round().as_uvec2();
        if size != edge.size && size.cmpgt(UVec2::ZERO).all() {
            edge.size = size;
            edge.steps = REACH.map(|reach| images.add(draw(size, reach))).to_vec();
        }
    }
    if edge.left <= 0.0 {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    let gone = 1.0 - edge.left / HURT_EDGE_SECONDS;
    let step = edge.first + (gone * (REACH.len() - edge.first) as f32) as usize;
    if let Some(picture) = edge.steps.get(step)
        && shown.image != *picture
    {
        shown.image = picture.clone();
    }
    visibility.set_if_neq(Visibility::Inherited);
    edge.left -= time.delta_secs();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_at_the_edge_and_clear_in_the_middle() {
        let size = UVec2::new(640, 360);
        for reach in REACH {
            assert!(density(UVec2::ZERO, size, reach) > 0.99, "the corner");
            assert!(density(size / 2, size, reach) <= 0.0, "the middle");
        }
    }
}
