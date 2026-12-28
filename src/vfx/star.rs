//! The mark where a blade bites: a small white slash across the blow, two for a heavy one, and a
//! few pale sparks. It stays on whoever was hit.

use bevy::prelude::*;

use super::blows::{BITE_DEPTH, CHEST};
use crate::prelude::*;

/// Real seconds of each frame: a [`HitStop`] must not hold the light.
const FRAME_SECONDS: f32 = 0.04;
const FRAMES: usize = 4;
/// The other [`SwordLook`]s' marks have more, and stay as long as the freeze.
const LOOK_FRAMES: usize = 6;
const LOOK_FRAME_SECONDS: f32 = 0.045;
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
    frames: usize,
    frame_seconds: f32,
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
    // Eighths of a turn. The sheet has the four of the upper half.
    let turn = (direction.to_angle() * 4.0 / std::f32::consts::PI).round() as i32;
    let row = (turn & 3) as usize;
    let is_upside_down = turn & 4 != 0;
    let is_big = impact.is_heavy || health.is_dead();
    let swing = hit.attacker.and_then(|attacker| swings.get(attacker).ok());
    let own_mark = match swing.map(|swing| swing.look).unwrap_or_default() {
        SwordLook::Crescent => None,
        // No mark at all.
        SwordLook::Drifter => return,
        SwordLook::Penitent => Some(&sprites.penitent_impact),
        SwordLook::Ribbon => Some(&sprites.ribbon_impact),
        SwordLook::Headsman => Some(&sprites.headsman_impact),
    };
    // Those have rows of their own for a sword that crosses the other way.
    let is_across = swing.is_some_and(|swing| !swing.goes_counterclockwise());
    let across = if is_across { TURNS } else { 0 };
    let (image, layout, index, frames, frame_seconds) = own_mark.map_or_else(
        || {
            let row = row + if is_big { TURNS } else { 0 };
            let layout = &sprite_layouts.impact;
            (&sprites.impact, layout, row * FRAMES, FRAMES, FRAME_SECONDS)
        },
        |image| {
            let row = row + across + if is_big { 2 * TURNS } else { 0 };
            let layout = &sprite_layouts.look_impact;
            let index = row * LOOK_FRAMES;
            (image, layout, index, LOOK_FRAMES, LOOK_FRAME_SECONDS)
        },
    );
    let mut sprite = Sprite::from_atlas_image(
        image.clone(),
        TextureAtlas {
            layout: layout.clone(),
            index,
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
            frames,
            frame_seconds,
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
        let before = (star.age / star.frame_seconds) as usize;
        star.age += time.delta_secs();
        let frame = (star.age / star.frame_seconds) as usize;
        if frame >= star.frames {
            commands.entity(entity).despawn();
        } else if frame > before
            && let Some(atlas) = &mut sprite.texture_atlas
        {
            atlas.index += frame - before;
        }
    }
}
