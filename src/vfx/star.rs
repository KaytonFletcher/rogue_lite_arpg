//! The glint where a blade bites: three frames of a few small pale sparks, longest along the blow.

use bevy::prelude::*;

use super::blows::{BITE_DEPTH, CHEST};
use crate::prelude::*;

/// Real seconds of each frame: a [`HitStop`] must not hold the light.
const FRAME_SECONDS: f32 = 0.034;
const FRAMES: usize = 3;
/// Rows of the sheet from a plain star to the same one for a heavy blow.
const TURNS: usize = 4;
/// Over fighters and haze, under the damage numbers.
const STAR_Z: f32 = 8.5;

#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct Star {
    age: f32,
}

pub(super) fn on_blow_landed(
    hit: On<DamageDealt>,
    mut commands: Commands,
    targets: Query<(&Transform, &Health)>,
    sprites: Res<SpriteAssets>,
    sprite_layouts: Res<SpriteSheetLayouts>,
) {
    let (Some(impact), Some(direction), Ok((transform, health))) =
        (hit.impact, hit.direction, targets.get(hit.entity))
    else {
        return;
    };
    // Eighths of a turn. The sheet has the four of the upper half.
    let turn = (direction.to_angle() * 4.0 / std::f32::consts::PI).round() as i32;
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
    let chest = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET + CHEST);
    commands.spawn((
        Name::new("Star"),
        Star::default(),
        sprite,
        Transform::from_translation((chest - direction * BITE_DEPTH).round().extend(STAR_Z)),
        DespawnOnExit(AppState::Playing),
    ));
}

pub(super) fn burn_out(
    time: Res<Time<Real>>,
    mut commands: Commands,
    mut stars: Query<(Entity, &mut Star, &mut Sprite)>,
) {
    for (entity, mut star, mut sprite) in &mut stars {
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
