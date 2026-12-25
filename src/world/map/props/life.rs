use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::PropMotion;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            (animate_frames, flicker_glows, move_living, sway_plants).in_set(VfxSystems::Animate),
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

// These systems leave a prop alone while it is out of sight, so a big map costs what it shows.

fn animate_frames(time: Res<Time>, mut props: Query<(&Frames, &mut Sprite, &ViewVisibility)>) {
    for (frames, mut sprite, in_view) in &mut props {
        if !in_view.get() {
            continue;
        }
        let frame = (time.elapsed_secs() * frames.per_second + frames.phase) as usize;
        let region = Some(frames.regions[frame % frames.regions.len()]);
        if sprite.rect != region {
            sprite.rect = region;
        }
    }
}

/// A plant that leans by a pixel when a gust passes.
#[derive(Component)]
pub(super) struct Sway {
    pub(super) upright: Rect,
    pub(super) leaning: Rect,
    pub(super) foot: Vec2,
}

/// Seconds from one gust to the next, and how fast it crosses the land, in world units a second.
const GUST_EVERY: f32 = 5.5;
const GUST_SPEED: f32 = 170.0;

fn sway_plants(time: Res<Time>, mut plants: Query<(&Sway, &mut Sprite, &ViewVisibility)>) {
    let seconds = time.elapsed_secs();
    for (plant, mut sprite, in_view) in &mut plants {
        if !in_view.get() {
            continue;
        }
        // Gusts blow to the right. Neighbours answer a moment apart, and spring back twice.
        let lag =
            (plant.foot.x + plant.foot.y * 0.4) / GUST_SPEED + (plant.foot.x * 0.71).sin() * 0.2;
        let since = (seconds - lag).rem_euclid(GUST_EVERY);
        let leans = since < 0.55 || (0.85..1.2).contains(&since) || (1.6..1.75).contains(&since);
        let region = Some(if leans { plant.leaning } else { plant.upright });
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
const GLOW_STRENGTH: f32 = 0.11;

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

fn flicker_glows(time: Res<Time>, mut glows: Query<(&Glow, &mut Sprite, &ViewVisibility)>) {
    let seconds = time.elapsed_secs();
    for (glow, mut sprite, in_view) in &mut glows {
        if !in_view.get() {
            continue;
        }
        let waver = 0.10 * (seconds * 9.0 + glow.phase).sin() + 0.06 * (seconds * 23.0).sin();
        sprite.color.set_alpha(GLOW_STRENGTH * (1.0 + waver));
    }
}

/// A villager walking up and down, a bat on its rounds, or a boat at its mooring.
#[derive(Component)]
pub(super) struct Moving {
    pub(super) motion: PropMotion,
    /// Where its sprite rests, as a translation.
    pub(super) rest: Vec3,
    pub(super) phase: f32,
    pub(super) flipped: bool,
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
            PropMotion::Bob => {
                let sunk = (seconds * 0.8 + mover.phase * 0.37).sin() > 0.35;
                (Vec2::new(0.0, -f32::from(u8::from(sunk))), mover.flipped)
            }
        };
        let place = mover.rest + offset.round().extend(0.0);
        if transform.translation != place {
            transform.translation = place;
        }
        if sprite.flip_x != facing_left {
            sprite.flip_x = facing_left;
        }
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
