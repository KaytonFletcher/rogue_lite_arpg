//! A bat's teeth: two rows of them snap shut where it bit, and what it drank goes with it.

use bevy::prelude::*;

use super::blows::CHEST;
use super::particles::{Burst, Particles};
use super::specks::{Shape, Specks};
use crate::interval::Interval;
use crate::prelude::*;

/// Teeth closing on a place.
#[derive(Clone, Copy, Debug)]
struct Jaws {
    place: Vec2,
    age: f32,
}

/// A drop on its way from a wound to whoever drinks it.
#[derive(Clone, Copy, Debug)]
struct Sip {
    from: Vec2,
    drinker: Entity,
    age: f32,
    /// How far to the side it swings out.
    aside: f32,
}

#[derive(Resource, Default)]
pub(super) struct Bites {
    jaws: Vec<Jaws>,
    sips: Vec<Sip>,
}

/// Real seconds the teeth take to close, and stay.
const CLOSES: f32 = 0.05;
const STAYS: f32 = 0.12;
/// How far apart they start, and the rows of each jaw from its middle to a side: how high it stands
/// there. The upper one is the lower one upside down.
const GAPE: f32 = 9.0;
const JAW: [f32; 7] = [0.0, 0.0, 1.0, 1.0, 2.0, 4.0, 6.0];
const FANGS: [i32; 2] = [2, 5];
const TOOTH: Color = Color::srgb_u32(0xDF_E5EB);
const GUM: Color = Color::srgb_u32(0xAE_B5BD);
/// Over fighters and haze, under the damage numbers.
const BITE_Z: f32 = 8.45;

const DROPS: usize = 7;
const SIP_SECONDS: f32 = 0.34;
const FRESH: Color = Color::srgb_u32(0xA6_0011);
const DARK: Color = Color::srgb_u32(0x6C_000D);

/// Streaks of air behind a dive.
static RUSH: Burst = Burst {
    count: 1,
    shapes: &[Shape::Streak, Shape::Dot],
    colors: &[
        Color::srgb_u32(0xAE_A39A),
        Color::srgb_u32(0x79_5E7F),
        Color::srgb_u32(0x57_3D5D),
    ],
    seconds: Interval::new(0.14, 0.26),
    speed: Interval::new(8.0, 30.0),
    spread: 14.0,
    scatter: 7.0,
    drag: 3.0,
    ..Burst::NONE
};
/// Hair and skin off a bat that was hit.
static FUR: Burst = Burst {
    count: 6,
    shapes: &[Shape::Blade, Shape::Dot, Shape::Dot],
    colors: &[Color::srgb_u32(0x57_3D5D), Color::srgb_u32(0x33_223E)],
    seconds: Interval::new(0.5, 1.1),
    speed: Interval::new(15.0, 70.0),
    spread: 70.0,
    rise: Interval::new(10.0, 60.0),
    gravity: 110.0,
    drag: 2.5,
    ..Burst::NONE
};
/// Height a bat flies at, over its shadow.
const FLIES: f32 = 14.0;

pub(super) fn on_bite(
    hit: On<DamageDealt>,
    mut bites: ResMut<Bites>,
    mut particles: ResMut<Particles>,
    kinds: Query<&EnemyKind>,
    places: Query<&Transform>,
) {
    let Ok(victim) = places.get(hit.entity) else {
        return;
    };
    let below = victim.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
    if kinds.get(hit.entity) == Ok(&EnemyKind::Bat) {
        let way = hit.direction.unwrap_or_default();
        particles.throw(&FUR, below, FLIES, way);
    }
    let is_bitten = hit
        .impact
        .is_some_and(|impact| impact == crate::tuning::BITE);
    let Some(biter) = hit.attacker.filter(|_| is_bitten) else {
        return;
    };
    let place = below + Vec2::new(0.0, CHEST + 4.0);
    bites.jaws.push(Jaws { place, age: 0.0 });
    for nth in 0..DROPS {
        bites.sips.push(Sip {
            from: place,
            drinker: biter,
            age: -0.035 * nth as f32,
            aside: rand::random_range(-10.0..10.0),
        });
    }
}

pub(super) fn show_bites(
    real_time: Res<Time<Real>>,
    time: Res<Time>,
    mut bites: ResMut<Bites>,
    mut specks: ResMut<Specks>,
    places: Query<&Transform>,
) {
    let Bites { jaws, sips } = &mut *bites;
    // The teeth close while time stands still.
    jaws.retain_mut(|jaw| {
        jaw.age += real_time.delta_secs();
        jaw.age < STAYS
    });
    for jaw in jaws {
        let open = GAPE * (1.0 - (jaw.age / CLOSES).min(1.0));
        for side in [-1.0f32, 1.0] {
            for (step, high) in JAW.iter().enumerate() {
                for way in [-1, 1] {
                    let along = step as i32 * way;
                    let is_fang = FANGS.contains(&(step as i32));
                    let far = side * (open + 5.0 - high);
                    let corner = jaw.place + Vec2::new(along as f32, far).round();
                    specks.draw(corner, Vec2::ONE, BITE_Z, TOOTH);
                    specks.draw(corner + Vec2::new(0.0, side), Vec2::ONE, BITE_Z, GUM);
                    if is_fang {
                        let reach = Vec2::new(1.0, 3.0);
                        let from = if side > 0.0 { -3.0 } else { 1.0 };
                        specks.draw(corner + Vec2::new(0.0, from), reach, BITE_Z, TOOTH);
                    }
                }
            }
        }
    }
    sips.retain_mut(|sip| {
        sip.age += time.delta_secs();
        sip.age < SIP_SECONDS && places.contains(sip.drinker)
    });
    for sip in sips {
        let Ok(drinker) = places.get(sip.drinker) else {
            continue;
        };
        if sip.age < 0.0 {
            continue;
        }
        let share = sip.age / SIP_SECONDS;
        let way = drinker.translation.xy() - sip.from;
        // It starts slowly and is drawn in.
        let bow = way.normalize_or_zero().perp() * sip.aside * (share * std::f32::consts::PI).sin();
        let place = sip.from + way * share * share + bow;
        let size = if share < 0.7 {
            Vec2::splat(2.0)
        } else {
            Vec2::ONE
        };
        let color = if share < 0.5 { FRESH } else { DARK };
        specks.draw(place, size, BITE_Z, color);
    }
}

pub(super) fn trail_dives(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    bats: Query<(&Dive, &Transform, &Kinematics), Without<Corpse>>,
) {
    for (dive, transform, kinematics) in &bats {
        if dive.is_hanging() || rand::random::<f32>() > 70.0 * time.delta_secs() {
            continue;
        }
        let below = transform.translation.xy() - Vec2::new(0.0, FLIES + 8.0);
        particles.throw(&RUSH, below, FLIES, -kinematics.direction);
    }
}
