//! Where a blade lands: sparks off along the blow, and on flesh a few dark drops and threads of
//! cloth that fall and lie for a moment.

use bevy::prelude::*;

use super::dust::dust_colors;
use super::particles::{Burst, Particles, about};
use super::specks::Shape;
use crate::interval::Interval;
use crate::prelude::*;

/// Height of a fighter's chest over its feet, and of its feet over its center.
const CHEST: f32 = 18.0;
/// Distance from the target's middle, against the blow, at which the blade bites.
const BITE_DEPTH: f32 = 7.0;
/// How far below its feet a blow is sorted, enough to show in front of anyone in the same scuffle.
const IN_FRONT: f32 = 14.0;
/// Fraction of a blow's push over which it also scrapes up dust at the feet.
const SCUFFING_KNOCKBACK: f32 = 14.0;

static SPARKS: Burst = Burst {
    count: 8,
    shapes: &[Shape::Streak, Shape::Streak, Shape::Streak, Shape::Dot],
    colors: &[
        Color::srgb_u32(0xFF_F4CD),
        Color::srgb_u32(0xF8_B872),
        Color::srgb_u32(0xBF_924F),
        Color::srgb_u32(0x70_4418),
    ],
    seconds: Interval::new(0.14, 0.32),
    speed: Interval::new(70.0, 230.0),
    spread: 42.0,
    rise: Interval::new(0.0, 80.0),
    gravity: 260.0,
    drag: 4.0,
    bounce: 0.4,
    ..Burst::NONE
};

/// The moment of contact itself.
static BITE: Burst = Burst {
    count: 1,
    shapes: &[Shape::Glint1, Shape::Glint1, Shape::Glint2],
    colors: &[Color::srgb_u32(0xFF_F4CD), Color::srgb_u32(0xDE_CEBC)],
    seconds: about(0.09),
    ..Burst::NONE
};

/// Falls in an arc and lies where it landed.
const FLECKS: Burst = Burst {
    count: 3,
    shapes: &[Shape::Clod, Shape::Dot],
    seconds: Interval::new(0.9, 2.0),
    speed: Interval::new(25.0, 95.0),
    spread: 34.0,
    rise: Interval::new(10.0, 75.0),
    gravity: 330.0,
    ..Burst::NONE
};
static BLOOD: Burst = Burst {
    shapes: &[Shape::Dot, Shape::Clod, Shape::Clod, Shape::Dot, Shape::Dot],
    colors: &[Color::srgb_u32(0x6C_000D), Color::srgb_u32(0x32_0006)],
    ..FLECKS
};
/// What a Risen is full of instead.
static GRAVE_DIRT: Burst = Burst {
    colors: &[Color::srgb_u32(0x72_6862), Color::srgb_u32(0x3B_3237)],
    ..FLECKS
};
static BLUE_THREADS: Burst = Burst {
    count: 2,
    colors: &[Color::srgb_u32(0x38_3F67), Color::srgb_u32(0x1F_2646)],
    gravity: 170.0,
    ..FLECKS
};
static BROWN_THREADS: Burst = Burst {
    colors: &[Color::srgb_u32(0x67_362B), Color::srgb_u32(0x47_2019)],
    ..BLUE_THREADS
};

/// Dust scraped up by the feet of someone shoved.
static SCUFF: Burst = Burst {
    count: 3,
    shapes: &[Shape::Puff3, Shape::Puff2, Shape::Wisp1, Shape::Wisp2],
    seconds: Interval::new(0.3, 0.45),
    speed: Interval::new(15.0, 45.0),
    spread: 25.0,
    rise: Interval::new(4.0, 12.0),
    scatter: 5.0,
    drag: 4.0,
    ..Burst::NONE
};

pub(super) fn on_blow_landed(
    hit: On<DamageDealt>,
    mut particles: ResMut<Particles>,
    targets: Query<(&Transform, Option<&EnemyKind>)>,
    ground: Ground,
) {
    let (Some(impact), Some(direction), Ok((transform, kind))) =
        (hit.impact, hit.direction, targets.get(hit.entity))
    else {
        return;
    };
    let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
    let bite = feet - direction * BITE_DEPTH - Vec2::new(0.0, IN_FRONT);
    let height = CHEST + IN_FRONT;
    particles.throw(&BITE, bite, height, Vec2::ZERO);
    particles.throw(&SPARKS, bite, height, direction);

    let (inside, cloth) = match kind {
        Some(EnemyKind::Risen) => (&GRAVE_DIRT, Some(&BLUE_THREADS)),
        Some(EnemyKind::Warrior) => (&BLOOD, Some(&BLUE_THREADS)),
        Some(EnemyKind::IceMage | EnemyKind::FireMage | EnemyKind::Bat) => (&BLOOD, None),
        None => (&BLOOD, Some(&BROWN_THREADS)),
    };
    particles.throw(inside, feet, CHEST, direction);
    if let Some(cloth) = cloth {
        particles.throw(cloth, feet, CHEST, direction);
    }
    if impact.knockback >= SCUFFING_KNOCKBACK {
        particles.throw_colored(&SCUFF, dust_colors(ground.at(feet)), feet, 0.0, direction);
    }
}
