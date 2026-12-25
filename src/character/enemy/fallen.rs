//! What a defeated enemy leaves on the ground: a warrior becomes the mock world's fallen soldier.

use bevy::prelude::*;

use crate::prelude::*;
use crate::tuning::{DEATH_LANDS_SECONDS, DEATH_SECONDS, FALLEN_BODY_SECONDS};

/// The body's center relative to the enemy's, where the last death frame lies.
const BODY_OFFSET: Vec2 = Vec2::new(-5.0, -29.0);
/// Under everyone standing, over their shadows.
const BODY_DEPTH: f32 = -1.2;

/// A soldier's body, hidden until the death it lies in for has played out.
#[derive(Component, Clone, Debug)]
pub(super) struct FallenBody {
    /// The enemy lands on its back here.
    lands: Timer,
    /// The body takes the place of the last death frame.
    shows: Timer,
}

/// Lays a soldier's body where an enemy standing at `position` is about to fall.
pub(super) fn fallen_soldier(sprites: &SpriteAssets, position: Vec2) -> impl Bundle {
    let depth = ZLayer::OnGround.z() + BODY_DEPTH;
    (
        Name::new("Fallen soldier"),
        FallenBody {
            lands: Timer::from_seconds(DEATH_LANDS_SECONDS, TimerMode::Once),
            shows: Timer::from_seconds(DEATH_SECONDS, TimerMode::Once),
        },
        Sprite::from_image(sprites.fallen_warrior.clone()),
        // The picture is 49x45, so its center sits half a pixel off the grid.
        Transform::from_translation(
            ((position + BODY_OFFSET).round() + Vec2::splat(0.5)).extend(depth),
        ),
        Visibility::Hidden,
        Lifespan::new(FALLEN_BODY_SECONDS),
        DespawnOnExit(AppState::Playing),
    )
}

/// Kicks up dust as each body lands, then shows it in place of the enemy that fell.
pub(super) fn show_fallen_bodies(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    ground: Ground,
    mut bodies: Query<(&mut FallenBody, &Transform, &mut Visibility)>,
) {
    for (mut body, transform, mut visibility) in &mut bodies {
        if body.lands.tick(time.delta()).just_finished() {
            let place = transform.translation.xy();
            let colors = dust_colors(ground.at(place));
            particles.throw_colored(&LANDING, colors, place, 0.0, Vec2::ZERO);
        }
        if body.shows.tick(time.delta()).just_finished() {
            visibility.set_if_neq(Visibility::Inherited);
        }
    }
}
