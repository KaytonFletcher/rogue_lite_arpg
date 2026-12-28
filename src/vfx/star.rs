//! The mark where a blade bites: a small white slash across the blow, two for a heavy one, and a
//! few pale sparks. It stays on whoever was hit.

use bevy::prelude::*;

use super::blows::{BITE_DEPTH, CHEST};
use crate::prelude::*;

/// Real seconds of each frame: a [`HitStop`] must not hold the light.
const FRAME_SECONDS: f32 = 0.04;
const FRAMES: usize = 4;
/// Rows of the sheet from a plain star to the same one for a heavy blow.
const TURNS: usize = 4;
/// Over fighters and haze, under the damage numbers.
const STAR_Z: f32 = 8.5;

/// How far up or down the body it may be off the middle of the chest.
const STRAY: f32 = 5.0;

#[derive(Component, Clone, Copy, Debug)]
pub(super) struct Star {
    age: f32,
    victim: Entity,
    /// Its place on them.
    offset: Vec2,
}

pub(super) fn on_blow_landed(
    hit: On<DamageDealt>,
    mut commands: Commands,
    targets: Query<(&Transform, &Health)>,
    swings: Query<&Swing>,
    sprites: Res<SpriteAssets>,
    sprite_layouts: Res<SpriteSheetLayouts>,
) {
    let (Some(impact), Some(direction), Ok((transform, health))) =
        (hit.impact, hit.direction, targets.get(hit.entity))
    else {
        return;
    };
    let swing = hit.attacker.and_then(|attacker| swings.get(attacker).ok());
    if swing.is_some_and(|swing| swing.look == SwordLook::Drifter) {
        return;
    }
    // A chop leaves its mark along the blow and not across it.
    let bearing = if swing.is_some_and(Swing::is_chop) {
        direction.perp()
    } else {
        direction
    };
    // Eighths of a turn. The sheet has the four of the upper half.
    let turn = (bearing.to_angle() * 4.0 / std::f32::consts::PI).round() as i32;
    let row = (turn & 3) as usize;
    let is_upside_down = turn & 4 != 0;
    let is_big = impact.is_heavy || health.is_dead();
    let mut sprite = Sprite::from_atlas_image(
        sprites.impact.clone(),
        TextureAtlas {
            layout: sprite_layouts.impact.clone(),
            index: (row + if is_big { TURNS } else { 0 }) * FRAMES,
        },
    );
    sprite.flip_x = is_upside_down;
    sprite.flip_y = is_upside_down;
    let chest = Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET + CHEST);
    let stray = Vec2::new(0.0, rand::random_range(-STRAY..STRAY));
    let offset = chest + stray - direction * BITE_DEPTH;
    commands.spawn((
        Name::new("Star"),
        Star {
            age: 0.0,
            victim: hit.entity,
            offset,
        },
        sprite,
        Transform::from_translation((transform.translation.xy() + offset).round().extend(STAR_Z)),
        DespawnOnExit(AppState::Playing),
    ));
}

pub(super) fn burn_out(
    time: Res<Time<Real>>,
    mut commands: Commands,
    victims: Query<&Transform, Without<Star>>,
    mut stars: Query<(Entity, &mut Star, &mut Sprite, &mut Transform)>,
) {
    for (entity, mut star, mut sprite, mut transform) in &mut stars {
        if let Ok(victim) = victims.get(star.victim) {
            transform.translation = (victim.translation.xy() + star.offset)
                .round()
                .extend(STAR_Z);
        }
        let before = (star.age / FRAME_SECONDS) as usize;
        star.age += time.delta_secs();
        let frame = (star.age / FRAME_SECONDS) as usize;
        if frame >= FRAMES {
            commands.entity(entity).despawn();
        } else if frame > before
            && let Some(atlas) = &mut sprite.texture_atlas
        {
            atlas.index += frame - before;
        }
    }
}
