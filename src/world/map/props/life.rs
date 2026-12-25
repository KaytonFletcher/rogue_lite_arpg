use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::PropMotion;
use crate::prelude::*;
use crate::world::map::tiles::TileGrid;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            (
                animate_frames,
                drift_motes,
                drop_ash,
                flicker_glows,
                move_living,
            )
                .in_set(VfxSystems::Animate),
            thin_out_occluders.in_set(VfxSystems::Tint),
        ),
    );
}

/// Loops a prop through its sheet regions: flames, and villagers breathing.
#[derive(Component)]
pub(super) struct Frames {
    pub(super) regions: Vec<Rect>,
    pub(super) per_second: f32,
    /// Offset into the loop, in frames.
    pub(super) phase: f32,
}

fn animate_frames(time: Res<Time>, mut props: Query<(&Frames, &mut Sprite)>) {
    for (frames, mut sprite) in &mut props {
        let frame = (time.elapsed_secs() * frames.per_second + frames.phase) as usize;
        let region = Some(frames.regions[frame % frames.regions.len()]);
        if sprite.rect != region {
            sprite.rect = region;
        }
    }
}

/// The warm pool of light around a fire. A sprite rather than a light, because it has to show by
/// day, when the lightmap is already white.
#[derive(Component)]
pub(super) struct Glow {
    pub(super) phase: f32,
}

/// Opacity of a glow at its center.
const GLOW_STRENGTH: f32 = 0.20;

/// A soft round falloff, shared by every glow of a map.
pub(super) fn glow_image() -> Image {
    const SIDE: u32 = 128;
    let middle = (SIDE as f32 - 1.0) / 2.0;
    let mut pixels = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let out = Vec2::new(x as f32 - middle, y as f32 - middle).length() / middle;
            // The mock world's gradient stops.
            let strength = if out < 0.35 {
                1.0.lerp(0.55, out / 0.35)
            } else if out < 0.7 {
                0.55.lerp(0.16, (out - 0.35) / 0.35)
            } else {
                0.16.lerp(0.0, ((out - 0.7) / 0.3).min(1.0))
            };
            pixels.extend([255, 255, 255, (strength * 255.0) as u8]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

pub(super) fn glow_sprite(image: Handle<Image>, radius: f32) -> Sprite {
    Sprite {
        image,
        custom_size: Some(Vec2::splat(radius * 2.0)),
        color: Color::srgba_u8(255, 170, 80, 0),
        ..default()
    }
}

fn flicker_glows(time: Res<Time>, mut glows: Query<(&Glow, &mut Sprite)>) {
    let seconds = time.elapsed_secs();
    for (glow, mut sprite) in &mut glows {
        let waver = 0.10 * (seconds * 9.0 + glow.phase).sin() + 0.06 * (seconds * 23.0).sin();
        sprite.color.set_alpha(GLOW_STRENGTH * (1.0 + waver));
    }
}

/// A villager walking up and down, or a bat on its rounds.
#[derive(Component)]
pub(super) struct Moving {
    pub(super) motion: PropMotion,
    /// Where its sprite rests, as a translation.
    pub(super) rest: Vec3,
    pub(super) phase: f32,
}

fn move_living(time: Res<Time>, mut movers: Query<(&Moving, &mut Transform, &mut Sprite)>) {
    let seconds = time.elapsed_secs();
    for (mover, mut transform, mut sprite) in &mut movers {
        let (offset, facing_left) = match mover.motion {
            PropMotion::Stroll { reach, speed, hops } => {
                let round = (seconds * speed + mover.phase * 0.7).rem_euclid(2.0);
                let across = if round < 1.0 { round } else { 2.0 - round };
                let hop = (seconds * hops) as i32 % 2;
                (
                    Vec2::new(reach * (2.0 * across - 1.0), hop as f32),
                    round >= 1.0,
                )
            }
            PropMotion::Flutter { height } => {
                let round = seconds * 0.55 + mover.phase;
                let bob = 3.0 * (seconds * 5.0 + mover.phase).sin();
                (
                    Vec2::new(
                        round.sin() * 58.0,
                        height + bob - (round * 2.1).sin() * 12.0,
                    ),
                    round.cos() < 0.0,
                )
            }
        };
        transform.translation = mover.rest + offset.round().extend(0.0);
        if sprite.flip_x != facing_left {
            sprite.flip_x = facing_left;
        }
    }
}

/// A column of square motes above a fire or a roof.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PlumeKind {
    /// Embers and thin smoke over an open fire.
    Fire,
    /// Smoke from the hearth inside a house.
    Hearth,
}

/// One square pixel mote. Its place and color follow from the time alone, so it needs no state.
#[derive(Component)]
struct Mote {
    kind: PlumeKind,
    index: f32,
    origin: Vec2,
}

/// Height a mote is drawn at above its prop.
const MOTE_Z: f32 = 0.002;
const FIRE_MOTES: u8 = 7;
const HEARTH_MOTES: u8 = 6;

/// Spawns a plume rising from `origin`, given relative to `prop`.
pub(super) fn plume(commands: &mut Commands, prop: Entity, kind: PlumeKind, origin: Vec2) {
    let count = match kind {
        PlumeKind::Fire => FIRE_MOTES,
        PlumeKind::Hearth => HEARTH_MOTES,
    };
    for index in 0..count {
        commands.spawn((
            Mote {
                kind,
                index: f32::from(index),
                origin,
            },
            Sprite::from_color(Color::NONE, Vec2::ONE),
            Transform::from_translation(origin.extend(MOTE_Z)),
            ChildOf(prop),
        ));
    }
}

fn drift_motes(time: Res<Time>, mut motes: Query<(&Mote, &mut Transform, &mut Sprite)>) {
    let seconds = time.elapsed_secs();
    for (mote, mut transform, mut sprite) in &mut motes {
        let index = mote.index;
        let smoke = |alpha: f32| Color::srgba_u8(200, 204, 200, (alpha * 255.0) as u8);
        let (offset, size, color) = match mote.kind {
            PlumeKind::Hearth => {
                let age = (seconds * 0.1 + index / f32::from(HEARTH_MOTES)).fract();
                let sway = (age * 8.0 + index).sin() * 3.0;
                let size = if age < 0.3 {
                    2.0
                } else if age < 0.7 {
                    3.0
                } else {
                    4.0
                };
                (
                    Vec2::new(age * 22.0 + sway, age * 46.0),
                    size,
                    smoke(0.34 * (1.0 - age)),
                )
            }
            PlumeKind::Fire => {
                let age = (seconds * 0.22 + index / f32::from(FIRE_MOTES)).fract();
                let sway = (age * 7.0 + index * 2.0).sin() * 5.0 * age;
                let offset = Vec2::new(sway + age * 9.0, age * 62.0);
                if mote.index as u8 % 2 == 1 {
                    let size = if age < 0.4 { 2.0 } else { 3.0 };
                    (offset, size, smoke(0.30 * (1.0 - age)))
                } else {
                    let color = if age < 0.3 {
                        Color::srgb_u8(255, 210, 122)
                    } else if age < 0.6 {
                        Color::srgb_u8(255, 138, 60)
                    } else {
                        Color::NONE
                    };
                    (offset, 1.0, color)
                }
            }
        };
        // Whole pixels, like the rest of the art; odd sizes sit half a pixel off.
        let corner = mote.origin + offset.floor();
        transform.translation = (corner + size / 2.0).extend(MOTE_Z);
        sprite.custom_size = Some(Vec2::splat(size));
        sprite.color = color;
    }
}

/// A prop tall enough to hide a character standing behind it.
#[derive(Component)]
pub(super) struct Occluder {
    /// Where it touches the ground, in world units.
    pub(super) foot: Vec2,
    /// The sprite's rectangle in world units.
    pub(super) cover: Rect,
}

/// How see-through a prop gets while it hides the player.
const THINNED_ALPHA: f32 = 0.45;
/// Alpha change per second, so a tree fades in about a tenth of a second.
const FADE_SPEED: f32 = 6.0;
/// The player's body, as half-extents around the sprite center.
const BODY: Vec2 = Vec2::new(9.0, 20.0);

/// Fades tall props that stand in front of the player and cover him.
fn thin_out_occluders(
    time: Res<Time>,
    player: Single<&Transform, With<Player>>,
    mut props: Query<(&Occluder, &mut Sprite)>,
) {
    let center = player.translation.truncate();
    let feet = center.y + CHARACTER_FEET_POS_OFFSET;
    let body = Rect::from_center_half_size(center, BODY);
    let step = FADE_SPEED * time.delta_secs();
    for (occluder, mut sprite) in &mut props {
        // Crowns and roofs are narrower than their sprites.
        let inset = occluder.cover.width() * 0.12;
        let cover = Rect::from_corners(
            occluder.cover.min + Vec2::new(inset, 0.0),
            occluder.cover.max - Vec2::new(inset, 6.0),
        );
        let hides_player = feet > occluder.foot.y && !cover.intersect(body).is_empty();
        let target = if hides_player { THINNED_ALPHA } else { 1.0 };
        let alpha = sprite.color.alpha();
        if (alpha - target).abs() > f32::EPSILON {
            let next = alpha + (target - alpha).clamp(-step, step);
            sprite.color.set_alpha(next);
        }
    }
}

/// Ash falls in front of everything but the UI.
const ASH_Z: f32 = 9.0;
/// One flake for this many square pixels of ash ground, as thin as in the mock world.
const PIXELS_PER_FLAKE: f32 = 18_500.0;

/// One flake of drifting ash. Like a [`Mote`], it needs no state.
#[derive(Component)]
struct AshFlake {
    index: f32,
    area: Rect,
}

/// Lets ash fall over the columns of the map that are mostly ash.
pub(super) fn fall_ash(commands: &mut Commands, map: Entity, ash: &TileGrid<u8>, origin: Vec2) {
    let size = ash.size().as_ivec2();
    let covered = |x: i32| {
        let total: i32 = (0..size.y)
            .filter_map(|y| ash.get(IVec2::new(x, y)))
            .map(i32::from)
            .sum();
        total > 140 * size.y
    };
    let Some(first) = (0..size.x).find(|&x| covered(x)) else {
        return;
    };
    let last = (first..size.x).rfind(|&x| covered(x)).unwrap_or(first);
    let tile = TILE_SIZE as f32;
    let area = Rect::from_corners(
        origin + Vec2::new(first as f32 * tile, 0.0),
        origin + Vec2::new((last + 1) as f32 * tile, size.y as f32 * tile),
    );
    let flakes = (area.width() * area.height() / PIXELS_PER_FLAKE) as u16;
    for index in 0..flakes {
        commands.spawn((
            Name::new("Ash Flake"),
            AshFlake {
                index: f32::from(index),
                area,
            },
            Sprite::from_color(Color::srgba_u8(205, 205, 205, 190), Vec2::ONE),
            Transform::from_translation(area.min.extend(ASH_Z)),
            ChildOf(map),
        ));
    }
}

fn drop_ash(time: Res<Time>, mut flakes: Query<(&AshFlake, &mut Transform)>) {
    let seconds = time.elapsed_secs();
    for (flake, mut transform) in &mut flakes {
        let AshFlake { index, area } = *flake;
        let drift = 9.0 * (1.0 + (index % 3.0) * 0.4);
        let fall = 13.0 + (index % 4.0) * 4.0;
        let x = (index * 173.7 + seconds * drift).rem_euclid(area.width());
        let y = (index * 97.3 + seconds * fall).rem_euclid(area.height());
        let sway = (seconds + index).sin() * 4.0;
        let corner = Vec2::new(area.min.x + x + sway, area.max.y - y).floor();
        transform.translation = (corner + 0.5).extend(ASH_Z);
    }
}
