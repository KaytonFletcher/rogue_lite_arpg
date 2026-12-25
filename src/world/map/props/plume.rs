//! Smoke and embers over fires and roofs, and what still burns in the ashland: licks of flame and
//! glowing spots on charred wood. The wind bends all of it.

use bevy::prelude::*;

use crate::prelude::*;
use crate::world::map::drift::{Drift, happens};
use crate::world::map::wind::{BREEZE, gust, heading, wind};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, draw_plumes.in_set(VfxSystems::Animate));
}

/// Something that smokes, and perhaps burns.
#[derive(Component)]
pub(super) struct Plume {
    kind: PlumeKind,
    /// Where on the ground its fire stands, and how high over it the smoke starts.
    foot: Vec2,
    height: f32,
    /// How far to each side it burns.
    spread: f32,
    z: f32,
    puffs: Vec<Puff>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlumeKind {
    /// Embers and thin smoke over an open fire.
    Fire,
    /// Smoke from the hearth inside a house.
    Hearth,
    /// A tall dark column over what the war burnt.
    Smolder,
    /// Charred wood that the fire hasn't quite left.
    Kindling,
}

/// A puff of smoke. One that has thinned out starts again from the fire.
#[derive(Clone, Copy, Debug)]
struct Puff {
    from_source: Vec2,
    /// Share of its life, 0 to 1.
    age: f32,
}

/// How a kind smokes and burns.
struct Smoke {
    puffs: u8,
    /// Seconds a puff lasts, and how far it climbs, in pixels.
    seconds: f32,
    climb: f32,
    /// What a puff looks like as it swells and thins out, in equal parts.
    shapes: &'static [Shape],
    color: Color,
    /// Opacity where it starts.
    strength: f32,
    embers_per_second: f32,
}

static FIRE: Smoke = Smoke {
    puffs: 9,
    seconds: 3.8,
    climb: 64.0,
    shapes: &[
        Shape::Puff3,
        Shape::Puff3,
        Shape::Puff2,
        Shape::Puff2,
        Shape::Puff3,
    ],
    color: Color::srgb(0.55, 0.55, 0.55),
    strength: 0.24,
    embers_per_second: 9.0,
};
static HEARTH: Smoke = Smoke {
    puffs: 18,
    seconds: 6.5,
    climb: 84.0,
    shapes: &[
        Shape::Puff3,
        Shape::Puff2,
        Shape::Puff1,
        Shape::Puff1,
        Shape::Puff2,
    ],
    color: Color::srgb(0.66, 0.68, 0.67),
    strength: 0.3,
    embers_per_second: 0.0,
};
static SMOLDER: Smoke = Smoke {
    puffs: 30,
    seconds: 8.0,
    climb: 128.0,
    shapes: &[
        Shape::Puff2,
        Shape::Puff1,
        Shape::Puff1,
        Shape::Puff1,
        Shape::Puff2,
    ],
    color: Color::srgb(0.07, 0.07, 0.08),
    strength: 0.8,
    embers_per_second: 9.0,
};
static KINDLING: Smoke = Smoke {
    puffs: 9,
    seconds: 3.6,
    climb: 52.0,
    shapes: &[Shape::Puff3, Shape::Puff2, Shape::Puff1, Shape::Puff2],
    color: Color::srgb(0.08, 0.08, 0.09),
    strength: 0.72,
    embers_per_second: 5.0,
};

impl PlumeKind {
    fn smoke(self) -> &'static Smoke {
        match self {
            Self::Fire => &FIRE,
            Self::Hearth => &HEARTH,
            Self::Smolder => &SMOLDER,
            Self::Kindling => &KINDLING,
        }
    }
}

/// Highest any smoke climbs above its fire, and farthest the wind takes it.
const TALLEST: f32 = 130.0;
const FARTHEST: f32 = 190.0;
/// Share of the wind that takes hold of smoke.
const SMOKE_CARRY: f32 = 0.5;

impl Plume {
    pub(super) fn new(kind: PlumeKind, foot: Vec2, height: f32, spread: f32, z: f32) -> Self {
        let smoke = kind.smoke();
        // Its column stands already when the player first sees it.
        let puffs = (0..smoke.puffs)
            .map(|index| {
                let age = f32::from(index) / f32::from(smoke.puffs);
                let blown = age * smoke.seconds * BREEZE * SMOKE_CARRY;
                Puff {
                    from_source: Vec2::new(blown, age * smoke.climb),
                    age,
                }
            })
            .collect();
        Self {
            kind,
            foot: foot.round(),
            height,
            spread,
            z,
            puffs,
        }
    }

    fn source(&self) -> Vec2 {
        self.foot + Vec2::Y * self.height
    }

    fn drift_smoke(&mut self, seconds: f32, step: f32) {
        let smoke = self.kind.smoke();
        let source = self.source();
        let climb = Vec2::Y * smoke.climb / smoke.seconds;
        for (index, puff) in self.puffs.iter_mut().enumerate() {
            puff.age += step / smoke.seconds;
            if puff.age >= 1.0 {
                puff.age -= 1.0;
                puff.from_source = Vec2::ZERO;
            }
            let sway = (puff.age * 8.0 + index as f32).cos() * 5.0;
            let blows = wind(source + puff.from_source, seconds) * SMOKE_CARRY;
            puff.from_source += (blows + climb + Vec2::X * sway) * step;
        }
    }

    fn draw_smoke(&self, specks: &mut Specks) {
        let smoke = self.kind.smoke();
        for (index, puff) in self.puffs.iter().enumerate() {
            let part = (puff.age * smoke.shapes.len() as f32) as usize;
            // The puffs leave from all along the fire, and stray further apart as they climb.
            let own = index as f32;
            let strays = Vec2::new((own * 12.9).sin(), (own * 7.3).cos()) * (1.5 + puff.age * 6.0);
            let beside = Vec2::X * ((index % 3) as f32 - 1.0) * self.spread * 0.6 + strays;
            specks.draw_shape(
                smoke.shapes[part.min(smoke.shapes.len() - 1)],
                Vec2::ZERO,
                self.source() + puff.from_source + beside,
                self.z,
                smoke
                    .color
                    .with_alpha(smoke.strength * (1.0 - puff.age * puff.age)),
            );
        }
    }

    /// Licks of flame that come and go, and spots that glow on when there are none.
    fn draw_fire(&self, seconds: f32, specks: &mut Specks) {
        const FLAMES: [Shape; 4] = [Shape::Flame1, Shape::Flame2, Shape::Flame1, Shape::Flame3];
        const DARK: Color = Color::srgb_u32(0x86_1309);
        const RED: Color = Color::srgb_u32(0xB9_4324);
        const ORANGE: Color = Color::srgb_u32(0xE3_7845);
        const YELLOW: Color = Color::srgb_u32(0xF8_B872);
        let source = self.source();
        let fanned = gust(source, seconds);
        for spot in [-1.0, 0.0, 1.0] {
            // Each spot burns in its own time.
            let own = source.x * 0.37 + source.y * 0.11 + spot * 2.3;
            let place = source + Vec2::new(spot * self.spread, (own * 7.0).sin() * 2.0);
            // A gust fans the flames up.
            let burns = (seconds * 0.7 + own).sin() + (seconds * 0.31 + own * 1.7).sin() * 0.6;
            if burns + fanned > 0.3 {
                let frame = (seconds * 9.0 + own * 5.0) as usize;
                // The flame in the middle is the tallest.
                let outer = if spot == 0.0 {
                    FLAMES[frame % FLAMES.len()]
                } else {
                    FLAMES[1 + frame % 2 * 2]
                };
                let lean = Vec2::new((heading(seconds).x * fanned * 2.0).round(), 2.0);
                specks.draw_shape(outer, Vec2::ZERO, place + lean, self.z, ORANGE);
                let core = place + Vec2::Y;
                specks.draw_shape(Shape::Flame3, Vec2::ZERO, core, self.z + 0.001, YELLOW);
            }
            let glows = (seconds * 2.3 + own * 3.0).sin() + fanned;
            let color = match glows {
                ..-0.4 => DARK,
                -0.4..0.4 => RED,
                _ => ORANGE,
            };
            specks.draw(place - Vec2::Y * 2.0, Vec2::new(3.0, 1.0), self.z, color);
        }
    }
}

fn draw_plumes(
    time: Res<Time>,
    mut plumes: Query<&mut Plume>,
    mut drift: ResMut<Drift>,
    mut specks: ResMut<Specks>,
) {
    let (seconds, step) = (time.elapsed_secs(), time.delta_secs());
    let mut random = rand::rng();
    for mut plume in &mut plumes {
        let column = Rect::from_corners(
            plume.foot - Vec2::new(20.0, 0.0),
            plume.foot + Vec2::new(FARTHEST, TALLEST),
        );
        if specks.seen().intersect(column).is_empty() {
            continue;
        }
        plume.drift_smoke(seconds, step);
        plume.draw_smoke(&mut specks);
        if plume.kind == PlumeKind::Kindling {
            plume.draw_fire(seconds, &mut specks);
        }
        let fanned = 1.0 + 2.5 * gust(plume.foot, seconds);
        if happens(
            plume.kind.smoke().embers_per_second * fanned,
            step,
            &mut random,
        ) {
            let beside = rand::RngExt::random_range(&mut random, -0.8..0.8) * plume.spread;
            drift.send_ember(plume.foot + Vec2::X * beside, plume.height);
        }
    }
}
