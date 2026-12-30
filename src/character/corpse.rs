//! What becomes of a defeated character: it is thrown back, falls, and stays where it lies.
//!
//! The body is the character itself, showing the last frame of its own death in the place it fell.
//! Nothing takes its place; it only loses, step by step, what makes it a fighter.

use avian2d::prelude::{CollisionLayers, RigidBody};
use bevy::prelude::*;

use super::animation::AnimationSheet;
use crate::prelude::*;

/// The collider that keeps a character out of walls and other characters.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(in crate::character) struct BodyCollider;

/// How a character's death is drawn.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fall {
    /// Seconds from the last blow until the body hits the ground.
    pub lands: f32,
    /// Where the trunk lies then, from the character's center, falling to the left.
    pub trunk: Vec2,
    /// How far it drops out of the air on the way.
    pub drop: f32,
}

/// A body going down, and from [`Corpse::has_landed`] on lying still for as long as the map does.
#[derive(Component, Clone, Debug)]
pub struct Corpse {
    fall: Fall,
    age: f32,
    previous: f32,
}

/// The hop of a body as it hits the ground: seconds since, and height.
const HOP: [(f32, f32); 2] = [(0.05, 2.0), (0.1, 1.0)];
/// The same for one that falls out of the air: it bounces.
const BOUNCE: [(f32, f32); 6] = [
    (0.04, 3.0),
    (0.09, 5.0),
    (0.14, 4.0),
    (0.18, 1.0),
    (0.22, 0.0),
    (0.27, 1.0),
];
/// Under everyone standing, over their shadows.
const LYING_DEPTH: f32 = 1.2;

impl Corpse {
    fn new(fall: Fall) -> Self {
        Self {
            fall,
            age: 0.0,
            previous: 0.0,
        }
    }

    /// Seconds since the last blow.
    pub fn age(&self) -> f32 {
        self.age
    }

    /// Whether the fall reaches `seconds` in this frame.
    pub fn passes(&self, seconds: f32) -> bool {
        self.previous < seconds && seconds <= self.age
    }

    /// Whether the body hits the ground in this frame.
    pub fn lands(&self) -> bool {
        self.passes(self.fall.lands)
    }

    pub fn has_landed(&self) -> bool {
        self.age >= self.fall.lands
    }

    /// Where its trunk comes to lie, from the character's center.
    pub fn trunk(&self) -> Vec2 {
        self.fall.trunk
    }

    /// Where the picture is drawn, from the character's center, in whole pixels.
    pub(super) fn sprite_offset(&self) -> Vec2 {
        let fallen = (self.age / self.fall.lands).min(1.0);
        let since = self.age - self.fall.lands;
        let hops: &[(f32, f32)] = if self.fall.drop > 0.0 { &BOUNCE } else { &HOP };
        let hop = hops
            .iter()
            .find(|(until, _)| (0.0..*until).contains(&since))
            .map_or(0.0, |(_, height)| *height);
        Vec2::new(0.0, (hop - self.fall.drop * fallen * fallen).round())
    }
}

/// Starts the fall. The death is drawn once, falling to the left, and mirrored for a character
/// that looks left, or was hit to the right while it looked up or down.
pub(super) fn on_defeated_fall(
    defeated: On<Defeated>,
    mut commands: Commands,
    mut characters: Query<(
        &AnimationSheet,
        &FacingDirection,
        &mut Sprite,
        &mut Kinematics,
        Option<&KnockedBack>,
    )>,
) {
    let Ok((sheet, facing, mut sprite, mut kinematics, knocked_back)) =
        characters.get_mut(defeated.entity)
    else {
        return;
    };
    let flies_right = knocked_back.is_some_and(|shove| shove.velocity().x > 0.0);
    sprite.flip_x = match facing {
        FacingDirection::Left => true,
        FacingDirection::Right => false,
        FacingDirection::Up | FacingDirection::Down => flies_right,
    };
    let mut fall = sheet.fall();
    if sprite.flip_x {
        fall.trunk.x = -fall.trunk.x;
    }
    kinematics.stop_moving();
    commands.entity(defeated.entity).insert(Corpse::new(fall));
}

/// Plays out each fall, and lays the body down when it lands. Of its parts it keeps the collider
/// until then, and its shadow for good.
pub(super) fn fall_and_lie(
    time: Res<Time>,
    mut commands: Commands,
    mut corpses: Query<(Entity, &mut Corpse, &mut YSort, &Children)>,
    colliders: Query<(), With<BodyCollider>>,
    shadows: Query<(), With<GroundShadow>>,
) {
    for (entity, mut corpse, mut sort, children) in &mut corpses {
        let is_new = corpse.is_added();
        corpse.previous = corpse.age;
        corpse.age += time.delta_secs();
        let lands = corpse.lands();
        if lands {
            sort.sink(LYING_DEPTH);
            // A dynamic body without a collider has no inertia, so it goes first.
            commands
                .entity(entity)
                .try_remove::<(RigidBody, KnockedBack)>();
        }
        if !is_new && !lands {
            continue;
        }
        for child in children.iter().filter(|child| !shadows.contains(*child)) {
            if colliders.contains(child) && !lands {
                // Walls still stop the falling body, but nobody trips over it.
                commands.entity(child).try_insert(CollisionLayers::new(
                    [GameCollisionLayer::Grounded, GameCollisionLayer::InAir],
                    [
                        GameCollisionLayer::HighObstacle,
                        GameCollisionLayer::LowObstacle,
                    ],
                ));
            } else {
                commands.entity(child).try_despawn();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_lands_once_and_then_lies_still() {
        let mut corpse = Corpse::new(Fall {
            lands: 0.5,
            trunk: Vec2::ZERO,
            drop: 6.0,
        });
        let (mut landings, mut offsets) = (0, Vec::new());
        for _ in 0..120 {
            corpse.previous = corpse.age;
            corpse.age += 1.0 / 60.0;
            landings += u32::from(corpse.lands());
            offsets.push(corpse.sprite_offset());
        }
        assert_eq!(landings, 1, "it hits the ground once");
        assert!(
            offsets[40..]
                .iter()
                .all(|offset| *offset == Vec2::new(0.0, -6.0)),
            "nothing moves it after the hop"
        );
    }
}
