//! What moves on the river: glints that open and slide downstream, long slow lines of current,
//! ripples lapping at the banks, and now and then the rings a fish leaves.

use bevy::prelude::*;
use rand::RngExt;

use super::spawn::TILE_SIZE;
use super::tile_appearance::tile_variant;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (move_water, ring_fish).in_set(VfxSystems::Animate));
}

/// Just over the painted ground.
const WATER_Z: f32 = 0.1;
/// One water cell in this many gets a glint, and one glint in [`CURRENT_EVERY`] is a long line.
const GLINT_EVERY: u16 = 3;
const CURRENT_EVERY: u16 = 4;
const GLINT_SALT: u32 = 93;

/// The light on a map's river.
#[derive(Component)]
pub(super) struct RiverLight {
    spots: Vec<Spot>,
}

struct Spot {
    /// West end at the start of its cycle, in world units.
    at: Vec2,
    kind: SpotKind,
    /// Width while open, in pixels.
    width: f32,
    /// Cycle offset, so they don't blink together.
    phase: f32,
    color: Color,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SpotKind {
    Glint,
    Current,
    Lap,
}

impl RiverLight {
    /// Lights the river of a map `size` cells large. `depth` counts a cell's steps from land,
    /// `is_wet` reads the painted ground by pixels from the south-west, and `color` is the
    /// light's colour at a cell.
    pub(super) fn new(
        size: UVec2,
        seed: u64,
        depth: impl Fn(IVec2) -> u8,
        is_wet: impl Fn(IVec2) -> bool,
        color: impl Fn(IVec2) -> Color,
    ) -> Self {
        let tile = TILE_SIZE as i32;
        let south_west = size.as_vec2() * TILE_SIZE as f32 * -0.5;
        let roll = |salt: u32, cell: IVec2, count: u16| {
            f32::from(tile_variant(seed, GLINT_SALT + salt, cell, count))
        };
        let mut spots = Vec::new();
        let cells =
            (0..size.y as i32).flat_map(|y| (0..size.x as i32).map(move |x| IVec2::new(x, y)));
        for cell in cells {
            if depth(cell) >= 2 && tile_variant(seed, GLINT_SALT, cell, GLINT_EVERY) == 0 {
                let is_current = tile_variant(seed, GLINT_SALT + 5, cell, CURRENT_EVERY) == 0;
                let inside = Vec2::new(roll(1, cell, 32), roll(2, cell, 32));
                spots.push(Spot {
                    at: south_west + (cell * tile).as_vec2() + inside,
                    kind: if is_current {
                        SpotKind::Current
                    } else {
                        SpotKind::Glint
                    },
                    width: if is_current { 11.0 } else { 4.0 } + roll(4, cell, 3),
                    phase: roll(3, cell, 1000) / 1000.0,
                    color: color(cell),
                });
            }
            if depth(cell) != 1 {
                continue;
            }
            // Three laps to a cell, wherever a column of pixels goes from land to water.
            for (part, inland) in [(0, 1), (1, 1), (2, 1), (0, -1), (1, -1), (2, -1)] {
                if depth(cell + IVec2::Y * inland) != 0 {
                    continue;
                }
                let x = cell.x * tile + part * 11 + roll(6 + part as u32, cell, 6) as i32;
                let middle = cell.y * tile + tile / 2;
                let shore = (0..tile)
                    .map(|step| middle + step * inland)
                    .find(|&y| !is_wet(IVec2::new(x, y)));
                if let Some(shore) = shore {
                    spots.push(Spot {
                        at: south_west + IVec2::new(x, shore - 2 * inland).as_vec2(),
                        kind: SpotKind::Lap,
                        width: 3.0 + roll(9 + part as u32, cell, 4),
                        phase: roll(12 + part as u32, cell, 1000) / 1000.0,
                        color: color(cell),
                    });
                }
            }
        }
        Self { spots }
    }
}

fn move_water(time: Res<Time>, river: Single<&RiverLight>, mut specks: ResMut<Specks>) {
    let seconds = time.elapsed_secs();
    for spot in &river.spots {
        match spot.kind {
            SpotKind::Glint => {
                // Open for a third of its cycle.
                let shown = (seconds * 0.15 + spot.phase).fract() * 3.0;
                if shown > 1.0 {
                    continue;
                }
                let open = (0.25..0.75).contains(&shown);
                let width = if open { spot.width } else { 2.0 };
                let west = spot.at + Vec2::X * (shown * 9.0).round();
                let color = spot.color.with_alpha(0.75);
                specks.draw(west, Vec2::new(width, 1.0), WATER_Z, color);
                if open {
                    let under = west + Vec2::new(2.0, -1.0);
                    specks.draw(under, Vec2::new(2.0, 1.0), WATER_Z, color);
                }
            }
            SpotKind::Current => {
                let along = (seconds * 0.07 + spot.phase).fract();
                // Grows from its tail, slides, and is swallowed from the tail.
                let head = (along * 2.0).min(1.0) * spot.width;
                let tail = (along * 2.0 - 1.0).max(0.0) * spot.width;
                let west = spot.at + Vec2::X * (tail + along * 18.0).round();
                let size = Vec2::new((head - tail).round().max(1.0), 1.0);
                specks.draw(west, size, WATER_Z, spot.color.with_alpha(0.45));
            }
            SpotKind::Lap => {
                let shown = (seconds * 0.36 + spot.phase).fract();
                if shown > 0.5 {
                    continue;
                }
                let out = !(0.16..=0.36).contains(&shown);
                let narrow = !(0.12..=0.40).contains(&shown);
                let west = spot.at - Vec2::Y * f32::from(u8::from(out));
                let width = if narrow { spot.width - 2.0 } else { spot.width };
                let color = spot.color.with_alpha(0.75);
                specks.draw(west, Vec2::new(width, 1.0), WATER_Z, color);
            }
        }
    }
}

/// Rings on the water where a fish came up.
struct Rings {
    at: Vec2,
    color: Color,
    age: f32,
}

/// Seconds the rings take to spread, and between two fish.
const RINGS_LAST: f32 = 1.5;
const NEXT_FISH: std::ops::Range<f32> = 3.0..9.0;

fn ring_fish(
    time: Res<Time>,
    river: Single<Ref<RiverLight>>,
    mut specks: ResMut<Specks>,
    mut wait: Local<f32>,
    mut rings: Local<Option<Rings>>,
) {
    if river.is_added() {
        *rings = None; // It was on the last map's river.
    }
    if let Some(fish) = rings.as_mut() {
        fish.age += time.delta_secs() / RINGS_LAST;
        for delay in [0.0, 0.35] {
            let spread = fish.age - delay;
            if !(0.0..0.65).contains(&spread) {
                continue;
            }
            let reach = Vec2::new(3.0 + spread * 15.0, 1.0 + spread * 6.0).round();
            let color = fish.color.with_alpha(0.9 * (1.0 - spread / 0.65));
            let arc = Vec2::new(reach.x, 1.0);
            let side = Vec2::new(1.0, (reach.y - 1.0).max(1.0));
            for (corner, size) in [
                (Vec2::new(-(reach.x / 2.0).floor(), reach.y), arc),
                (Vec2::new(-(reach.x / 2.0).floor(), -reach.y), arc),
                (Vec2::new(-reach.x, -(side.y / 2.0).floor()), side),
                (Vec2::new(reach.x, -(side.y / 2.0).floor()), side),
            ] {
                specks.draw(fish.at + corner, size, WATER_Z, color);
            }
        }
        if fish.age >= 1.0 {
            *rings = None;
        }
        return;
    }
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    let mut random = rand::rng();
    *wait = random.random_range(NEXT_FISH);
    let near: Vec<_> = river
        .spots
        .iter()
        .filter(|spot| spot.kind != SpotKind::Lap && specks.seen().contains(spot.at))
        .collect();
    if !near.is_empty() {
        let spot = near[random.random_range(0..near.len())];
        *rings = Some(Rings {
            at: spot.at,
            color: spot.color,
            age: 0.0,
        });
    }
}
