//! Where a blade lands: sparks off along the blow, and threads of cloth that fall and lie for a
//! moment. The blood is in `blood.rs`, the flash in `star.rs`.

use bevy::prelude::*;

use super::dust::dust_colors;
use super::particles::{Burst, Particles};
use super::specks::Shape;
use super::stains::Stains;
use crate::interval::Interval;
use crate::prelude::*;
use crate::tuning::KICK_SECONDS;

/// Height of a fighter's chest over its feet, and of its feet over its center.
pub(super) const CHEST: f32 = 18.0;
/// Distance from the target's middle, against the blow, at which the blade bites.
pub(super) const BITE_DEPTH: f32 = 7.0;
/// How far below its feet a blow is sorted, enough to show in front of anyone in the same scuffle.
const IN_FRONT: f32 = 14.0;
/// Fraction of a blow's push over which it also scrapes up dust at the feet.
const SCUFFING_KNOCKBACK: f32 = 14.0;

static SPARKS: Burst = Burst {
    count: 5,
    shapes: &[Shape::Streak, Shape::Dot, Shape::Dot],
    colors: &[
        Color::srgb_u32(0xFF_F4CD),
        Color::srgb_u32(0xE2_BF7B),
        Color::srgb_u32(0xBF_924F),
    ],
    seconds: Interval::new(0.14, 0.32),
    speed: Interval::new(50.0, 150.0),
    spread: 42.0,
    rise: Interval::new(0.0, 80.0),
    gravity: 260.0,
    drag: 4.0,
    bounce: 0.4,
    ..Burst::NONE
};

/// Square bits of light that shoot off flat and stop short, for [`HitMark::WhiteOut`].
static PIXELS: Burst = Burst {
    count: 11,
    shapes: &[Shape::Clod, Shape::Clod, Shape::Dot],
    seconds: Interval::new(0.16, 0.36),
    speed: Interval::new(70.0, 330.0),
    spread: 46.0,
    drag: 9.0,
    ..Burst::NONE
};
const RIVER_LIGHT: &[Color] = &[
    Color::srgb_u32(0xDF_E5EB),
    Color::srgb_u32(0xB8_DACD),
    Color::srgb_u32(0x69_908D),
];
const FIRE_LIGHT: &[Color] = &[
    Color::srgb_u32(0xDF_E5EB),
    Color::srgb_u32(0xF8_B872),
    Color::srgb_u32(0xE3_7845),
];
const GRAY_LIGHT: &[Color] = &[
    Color::srgb_u32(0xDF_E5EB),
    Color::srgb_u32(0xAE_B5BD),
    Color::srgb_u32(0x80_8790),
];
/// The ground where a chop ends.
static CHOPPED: Burst = Burst {
    count: 7,
    shapes: &[Shape::Puff2, Shape::Puff2, Shape::Puff3, Shape::Wisp2],
    seconds: Interval::new(0.28, 0.46),
    speed: Interval::new(20.0, 90.0),
    spread: 62.0,
    rise: Interval::new(6.0, 26.0),
    drag: 5.0,
    ..Burst::NONE
};
static CLODS: Burst = Burst {
    count: 6,
    shapes: &[Shape::Chip, Shape::Clod, Shape::Dot],
    seconds: Interval::new(0.35, 0.6),
    speed: Interval::new(20.0, 95.0),
    spread: 60.0,
    rise: Interval::new(60.0, 135.0),
    gravity: 420.0,
    ..Burst::NONE
};
/// Length and width of the cut it leaves there.
const CHOP_CUT: (f32, f32) = (13.0, 2.4);
/// How far ahead of him a chop meets the ground.
const CHOP_REACH: f32 = 38.0;
/// How far it throws the camera along, in art pixels.
const CHOP_KICK: f32 = 2.0;

/// Off the cloak of someone a blow has just missed.
static TORN_CLOAK: Burst = Burst {
    count: 9,
    shapes: &[Shape::Blade, Shape::Clod, Shape::Dot],
    seconds: Interval::new(0.6, 1.3),
    speed: Interval::new(15.0, 90.0),
    spread: 60.0,
    drag: 3.0,
    ..BROWN_THREADS
};
/// The air the blade cut instead of him.
static MISSED: Burst = Burst {
    count: 14,
    shapes: &[Shape::Streak, Shape::Dot],
    colors: RIVER_LIGHT,
    seconds: Interval::new(0.12, 0.26),
    speed: Interval::new(130.0, 190.0),
    start: 9.0,
    drag: 7.0,
    ..Burst::NONE
};

pub(super) fn on_evaded(
    evaded: On<Evaded>,
    mut particles: ResMut<Particles>,
    dodgers: Query<(&Transform, &Dodge)>,
) {
    if let Ok((transform, dodge)) = dodgers.get(evaded.entity) {
        let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
        particles.throw(&TORN_CLOAK, feet, CHEST, -dodge.direction());
        particles.throw(&MISSED, feet, CHEST, Vec2::ZERO);
    }
}

/// Blades that stopped each other: a ring of light, sparks to all sides, and a glint that hangs
/// there.
static CLASH_RING: Burst = Burst {
    count: 16,
    shapes: &[Shape::Clod, Shape::Dot],
    colors: &[
        Color::srgb_u32(0xDF_E5EB),
        Color::srgb_u32(0xAE_B5BD),
        Color::srgb_u32(0x80_8790),
    ],
    seconds: Interval::new(0.2, 0.28),
    speed: Interval::new(230.0, 260.0),
    drag: 8.0,
    ..Burst::NONE
};
static CLASH_SPARKS: Burst = Burst {
    count: 18,
    colors: &[
        Color::srgb_u32(0xDF_E5EB),
        Color::srgb_u32(0xDF_E5EB),
        Color::srgb_u32(0xAE_B5BD),
    ],
    seconds: Interval::new(0.2, 0.6),
    speed: Interval::new(40.0, 230.0),
    spread: 180.0,
    rise: Interval::new(20.0, 150.0),
    ..SPARKS
};
static CLASH_GLINT: Burst = Burst {
    count: 1,
    shapes: &[Shape::Glint1, Shape::Glint1, Shape::Glint2, Shape::Dot],
    colors: &[Color::WHITE],
    seconds: Interval::new(0.2, 0.21),
    ..Burst::NONE
};

pub(super) fn on_clash(
    clash: On<Clash>,
    mut particles: ResMut<Particles>,
    fighters: Query<&Transform>,
) {
    let Ok(transform) = fighters.get(clash.entity) else {
        return;
    };
    let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
    // Halfway between them.
    let place = feet - clash.direction * CLASH_GAP - Vec2::new(0.0, IN_FRONT);
    let height = CHEST + IN_FRONT + 4.0;
    particles.throw(&CLASH_RING, place, height, Vec2::ZERO);
    particles.throw(&CLASH_SPARKS, place, height, clash.direction);
    particles.throw(&CLASH_GLINT, place, height, Vec2::ZERO);
}
/// How far from the one who is stopped the blades meet.
const CLASH_GAP: f32 = 18.0;

/// Falls in an arc and lies where it landed.
const FLECKS: Burst = Burst {
    count: 2,
    shapes: &[Shape::Clod, Shape::Dot],
    seconds: Interval::new(0.9, 2.0),
    speed: Interval::new(25.0, 95.0),
    spread: 34.0,
    rise: Interval::new(10.0, 75.0),
    gravity: 330.0,
    ..Burst::NONE
};
static BLUE_THREADS: Burst = Burst {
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
    attackers: Query<&EnemyKind>,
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
    match impact.mark {
        HitMark::Bare => {}
        HitMark::Slash => particles.throw(&SPARKS, bite, height, direction),
        HitMark::WhiteOut => {
            let attacker = hit.attacker.and_then(|by| attackers.get(by).ok());
            let light = match attacker {
                None => RIVER_LIGHT,
                Some(EnemyKind::Risen) => GRAY_LIGHT,
                Some(_) => FIRE_LIGHT,
            };
            particles.throw_colored(&PIXELS, light, bite, height, direction);
        }
    }

    let cloth = match kind {
        Some(EnemyKind::Risen | EnemyKind::Warrior) => Some(&BLUE_THREADS),
        Some(EnemyKind::IceMage | EnemyKind::FireMage | EnemyKind::Bat) => None,
        None => Some(&BROWN_THREADS),
    };
    if let Some(cloth) = cloth {
        particles.throw(cloth, feet, CHEST, direction);
    }
    if impact.knockback >= SCUFFING_KNOCKBACK {
        particles.throw_colored(&SCUFF, dust_colors(ground.at(feet)), feet, 0.0, direction);
    }
}

/// A chop goes on into the ground, whether it hits anyone or not.
pub(super) fn chop_the_ground(
    time: Res<Time>,
    mut stains: ResMut<Stains>,
    mut particles: ResMut<Particles>,
    mut shake: ResMut<CameraShake>,
    ground: Ground,
    fighters: Query<(&Swing, &Transform, Has<Player>)>,
) {
    for (swing, transform, is_player) in &fighters {
        if !swing.spec.ends_in_ground || !swing.starts_striking() {
            continue;
        }
        let ahead = swing.facing.to_vec2();
        let feet = transform.translation.xy()
            + swing.sprite_offset()
            + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
        // The ground is seen at a slant, so ahead is less far up and down the screen.
        let place = feet + ahead * CHOP_REACH * Vec2::new(1.0, 0.7);
        let colors = dust_colors(ground.at(place));
        particles.throw_colored(&CHOPPED, colors, place, 0.0, ahead);
        particles.throw_colored(&CLODS, colors, place, 0.0, ahead);
        if ground.takes_stains(place) {
            stains.cut_into(
                place,
                ahead,
                CHOP_CUT.0,
                CHOP_CUT.1,
                time.elapsed_secs_wrapped(),
            );
        }
        if is_player {
            shake.kick(ahead * CHOP_KICK, KICK_SECONDS);
        }
    }
}
