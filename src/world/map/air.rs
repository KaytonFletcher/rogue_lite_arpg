//! Ash falling over burnt ground, in depths: fine flakes low over the land, bigger ones nearer to
//! the eye that pass by faster, and scraps of soot and live embers streaming between them. The
//! deeper into the ashland, the thicker it falls.

use bevy::prelude::*;

use super::sky::BurntLand;
use super::wind::wind;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, drop_ash.in_set(VfxSystems::Animate));
}

/// Ash falls in front of everything but projectiles, numbers and the interface.
const ASH_Z: f32 = 9.0;

/// Flakes at one distance from the eye.
struct Depth {
    /// Square pixels of view to a flake where the ash falls thickest.
    pixels_per_flake: f32,
    /// Fall speed in pixels a second, and share of the wind it is carried at.
    fall: f32,
    carry: f32,
    /// How much faster than the ground it passes when the camera moves.
    nearness: f32,
    /// Its sizes as it turns over.
    sizes: &'static [Vec2],
    /// Flakes take turns with these.
    colors: &'static [Color],
    /// Embers flicker through the colors instead.
    glows: bool,
}

const WHITE: Color = Color::srgb_u32(0xDF_E5EB);
const PALE: Color = Color::srgb_u32(0xCD_C2B8);
const GRAY: Color = Color::srgb_u32(0xAE_B5BD);
const DIM: Color = Color::srgb_u32(0x8F_857D);

static DEPTHS: [Depth; 5] = [
    Depth {
        pixels_per_flake: 3_600.0,
        fall: 9.0,
        carry: 0.45,
        nearness: 0.0,
        sizes: &[Vec2::ONE],
        colors: &[PALE, GRAY, DIM],
        glows: false,
    },
    Depth {
        pixels_per_flake: 4_600.0,
        fall: 17.0,
        carry: 0.8,
        nearness: 0.15,
        sizes: &[
            Vec2::new(2.0, 1.0),
            Vec2::splat(2.0),
            Vec2::new(1.0, 2.0),
            Vec2::ONE,
        ],
        colors: &[PALE, DIM, GRAY, WHITE],
        glows: false,
    },
    Depth {
        pixels_per_flake: 15_000.0,
        fall: 34.0,
        carry: 1.5,
        nearness: 0.5,
        sizes: &[
            Vec2::new(4.0, 2.0),
            Vec2::splat(3.0),
            Vec2::new(2.0, 3.0),
            Vec2::new(3.0, 2.0),
        ],
        colors: &[PALE, GRAY, DIM, GRAY],
        glows: false,
    },
    // Soot.
    Depth {
        pixels_per_flake: 15_000.0,
        fall: 22.0,
        carry: 1.2,
        nearness: 0.3,
        sizes: &[
            Vec2::new(4.0, 1.0),
            Vec2::new(3.0, 2.0),
            Vec2::new(1.0, 3.0),
            Vec2::splat(2.0),
        ],
        colors: &[Color::srgb_u32(0x20_1A21), Color::srgb_u32(0x3B_3237)],
        glows: false,
    },
    // Embers from fires out of sight.
    Depth {
        pixels_per_flake: 9_000.0,
        fall: -9.0,
        carry: 1.7,
        nearness: 0.2,
        sizes: &[
            Vec2::splat(2.0),
            Vec2::new(2.0, 1.0),
            Vec2::ONE,
            Vec2::new(2.0, 1.0),
        ],
        colors: &[
            Color::srgb_u32(0xF8_B872),
            Color::srgb_u32(0xE3_7845),
            Color::srgb_u32(0xE3_7845),
            Color::srgb_u32(0xB9_4324),
            Color::srgb_u32(0x86_1309),
        ],
        glows: true,
    },
];

/// Every flake's place, one list to a depth. A flake that leaves the view on one side stands for
/// the next that enters on the other.
#[derive(Default)]
struct Flakes {
    places: [Vec<Vec2>; DEPTHS.len()],
    camera: Vec2,
}

fn drop_ash(
    time: Res<Time>,
    burnt: Single<&BurntLand>,
    coordinates: Res<TileToWorld>,
    mut specks: ResMut<Specks>,
    mut flakes: Local<Flakes>,
) {
    let (seconds, step) = (time.elapsed_secs(), time.delta_secs());
    let seen = specks.seen();
    let size = seen.size();
    if size.min_element() <= 0.0 {
        return;
    }
    let camera = seen.center();
    let camera_moved = camera - std::mem::replace(&mut flakes.camera, camera);
    for (depth, places) in DEPTHS.iter().zip(&mut flakes.places) {
        let count = (size.x * size.y / depth.pixels_per_flake) as usize;
        let known = places.len().min(count);
        // Steps of the golden ratio and its square spread any number of flakes evenly.
        places.truncate(count);
        places.extend((known..count).map(|index| {
            seen.min + size * (Vec2::new(0.618_034, 0.754_878) * index as f32).fract()
        }));
        for (index, place) in places.iter_mut().enumerate() {
            let turn = index as f32 * 1.7;
            let sway = (seconds * 1.3 + turn).sin() * 5.0;
            let velocity = wind(*place, seconds) * depth.carry + Vec2::new(sway, -depth.fall);
            *place += velocity * step - camera_moved * depth.nearness;
            *place = seen.min + (*place - seen.min).rem_euclid(size);
            // Each flake shows from its own share of burnt land on.
            if burnt.at(*place, &coordinates) * count as f32 > index as f32 {
                let turned = (seconds * 5.0 + turn * 3.0) as usize % depth.sizes.len();
                let flicker = if depth.glows {
                    (seconds * 7.0 + turn * 2.3) as usize
                } else {
                    0
                };
                let color = depth.colors[(index + flicker) % depth.colors.len()];
                specks.draw(*place, depth.sizes[turned], ASH_Z, color);
            }
        }
    }
}
