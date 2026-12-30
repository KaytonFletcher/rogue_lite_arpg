//! Blood: it sprays from a blow, the more the worse the wound; drips behind the wounded; stains the
//! ground where it lands; and runs out from under the dead.
//!
//! In the air it is [`Particles`]; on the ground, `stains.rs`; on the body, `flesh.rs`.

use bevy::prelude::*;

use super::blows::CHEST;
use super::dust::{LANDING, dust_colors};
use super::particles::{Burst, Particles, Throw};
use super::specks::Shape;
use super::stains::Stains;
use crate::interval::Interval;
use crate::prelude::*;
use crate::tuning::{BLEEDS_BELOW, DRIP_SPACING, PLAYER_GORE};

/// What a body is full of. `stains.rs` has the colors of each, in this order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filling {
    #[default]
    Blood,
    /// Black water, which wells up under the dead.
    Ichor,
    Bat,
    /// Not of a body: earth laid open by a blade or by heels.
    Scar,
    /// Nor this: grass that has died round someone who wasn't given rest.
    Withered,
}

impl Filling {
    /// What an enemy, or with no kind the player, is full of.
    pub(super) fn of(kind: Option<&EnemyKind>) -> Self {
        match kind {
            Some(EnemyKind::Bat) => Self::Bat,
            // A Risen has all of it back that he ever lost.
            Some(_) | None => Self::Blood,
        }
    }

    /// Its color in the air.
    pub(super) fn colors(self) -> &'static [Color] {
        const BLOOD: &[Color] = &[
            Color::srgb_u32(0xA6_0011),
            Color::srgb_u32(0x6C_000D),
            Color::srgb_u32(0x6C_000D),
        ];
        const ICHOR: &[Color] = &[
            Color::srgb_u32(0x57_4B4E),
            Color::srgb_u32(0x20_1A21),
            Color::srgb_u32(0x20_1A21),
        ];
        const BAT: &[Color] = &[Color::srgb_u32(0x6C_000D), Color::srgb_u32(0x32_0006)];
        const EARTH: &[Color] = &[Color::srgb_u32(0x49_3326), Color::srgb_u32(0x2F_1D14)];
        match self {
            Self::Blood => BLOOD,
            Self::Ichor => ICHOR,
            Self::Bat => BAT,
            Self::Scar | Self::Withered => EARTH,
        }
    }
}

/// What a particle leaves where it lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A drop, or a smear if it came in fast and low.
    Drop,
    Splat,
    /// A bit of a body.
    Flesh,
    Cloth,
}

const FLYING: Burst = Burst {
    count: 1,
    shapes: &[Shape::Clod, Shape::Dot],
    seconds: Interval::new(1.5, 1.6),
    speed: Interval::new(15.0, 135.0),
    spread: 30.0,
    rise: Interval::new(15.0, 105.0),
    gravity: 430.0,
    ..Burst::NONE
};
/// The fine spray of a blow, gone when it lands.
static SPRAY: Burst = Burst {
    shapes: &[Shape::Streak, Shape::Dot],
    seconds: Interval::new(0.18, 0.4),
    speed: Interval::new(60.0, 210.0),
    ..FLYING
};
static DROPS: Burst = Burst {
    leaves: Some(Mark::Drop),
    ..FLYING
};
static GOBS: Burst = Burst {
    shapes: &[Shape::Chip, Shape::Clod],
    speed: Interval::new(10.0, 90.0),
    leaves: Some(Mark::Splat),
    ..FLYING
};
static FLESH: Burst = Burst {
    shapes: &[Shape::Chip],
    speed: Interval::new(35.0, 125.0),
    spread: 50.0,
    rise: Interval::new(60.0, 140.0),
    bounce: 0.3,
    leaves: Some(Mark::Flesh),
    ..FLYING
};
static CLOTH: Burst = Burst {
    leaves: Some(Mark::Cloth),
    gravity: 260.0,
    ..FLESH
};
/// What falls from a wound.
static DRIP: Burst = Burst {
    speed: Interval::new(0.0, 14.0),
    rise: Interval::new(0.0, 10.0),
    ..DROPS
};

/// What one blow lets out.
#[derive(Clone, Copy, Debug)]
struct Wound {
    spray: f32,
    drops: f32,
    gobs: f32,
    force: f32,
}

impl Wound {
    /// A blow that took `share` of all the health there was and left all but `missing` of it.
    fn new(missing: f32, share: f32) -> Self {
        let severity = missing.clamp(0.0, 1.0).powf(1.4);
        if missing >= 1.0 {
            return Self {
                spray: 34.0,
                drops: 20.0,
                gobs: 6.0,
                force: 1.35,
            };
        }
        Self {
            spray: 3.0 + 18.0 * severity + 10.0 * share,
            drops: 1.0 + 8.0 * severity + 5.0 * share,
            gobs: 3.0 * severity,
            force: 0.75 + 0.45 * severity,
        }
    }
}

/// How much less blood there is in a bat than in a man.
const BAT_HAS: f32 = 0.35;

pub(super) fn on_hurt_spray(
    hit: On<DamageDealt>,
    mut particles: ResMut<Particles>,
    targets: Query<(&Transform, &Health, Option<&EnemyKind>)>,
) {
    let (Some(direction), Ok((transform, health, kind))) = (hit.direction, targets.get(hit.entity))
    else {
        return;
    };
    let missing = 1.0 - health.fraction().unwrap_or(1.0);
    let wound = Wound::new(missing, hit.damage / health.max_hp);
    let filling = Filling::of(kind);
    let has = if filling == Filling::Bat {
        BAT_HAS
    } else {
        1.0
    };
    let throw = |amount: f32, force: f32| Throw {
        at: transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET),
        height: CHEST,
        toward: direction,
        amount: amount * has,
        force,
    };
    particles.spill(&SPRAY, filling, throw(wound.spray, wound.force));
    particles.spill(&DROPS, filling, throw(wound.drops, wound.force));
    particles.spill(&GOBS, filling, throw(wound.gobs, wound.force));
    if health.is_dead() {
        particles.spill(&FLESH, filling, throw(4.0, 1.0));
        particles.spill(&CLOTH, filling, throw(2.0, 1.0));
    }
}

/// Seconds after the last blow at which a body falling lets out a second gout, and a third.
const GOUTS: [(f32, f32); 2] = [(0.2, 11.0), (0.36, 7.0)];

/// A dying character bleeds on as it goes down, and splashes when it lands on what it lost.
pub(super) fn spill_from_the_fallen(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut stains: ResMut<Stains>,
    ground: Ground,
    fallen: Query<(&Corpse, &Transform, &Sprite, Option<&EnemyKind>)>,
) {
    for (corpse, transform, sprite, kind) in &fallen {
        let filling = Filling::of(kind);
        let has = if filling == Filling::Bat {
            BAT_HAS
        } else {
            1.0
        };
        let center = transform.translation.xy();
        // It falls away from where it was hit.
        let fall = Vec2::new(if sprite.flip_x { 1.0 } else { -1.0 }, 0.2);
        for (seconds, amount) in GOUTS {
            if corpse.passes(seconds) {
                let throw = Throw {
                    at: center + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET),
                    height: 14.0,
                    toward: fall,
                    amount: amount * has,
                    force: 0.8,
                };
                particles.spill(&SPRAY, filling, throw);
                particles.spill(&DROPS, filling, throw);
            }
        }
        if corpse.lands() {
            let trunk = center + corpse.trunk();
            particles.throw_colored(
                &LANDING,
                dust_colors(ground.at(trunk)),
                trunk,
                0.0,
                Vec2::ZERO,
            );
            let throw = Throw {
                at: trunk,
                height: 3.0,
                toward: Vec2::ZERO,
                amount: 9.0 * has,
                force: 0.7,
            };
            particles.spill(&DROPS, filling, throw);
            stains.run_out(filling, trunk, &ground, time.elapsed_secs_wrapped());
        }
    }
}

/// Drops falling from the wounded, on everyone who can bleed.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct Dripping {
    last: Vec2,
    /// Ground left to cover until the next drop.
    left: f32,
}

/// Standing still drips like walking at this speed.
const STANDING_DRIP_SPEED: f32 = 12.0;

/// How badly someone with this fraction of health left bleeds: 0 to 1.
pub(super) fn bleeding(health_fraction: f32) -> f32 {
    ((BLEEDS_BELOW - health_fraction) / BLEEDS_BELOW).clamp(0.0, 1.0)
}

/// Lays a trail of drops behind everyone badly hurt.
pub(super) fn drip(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut wounded: Query<(
        &mut Dripping,
        &Transform,
        &Health,
        Option<&EnemyKind>,
        Has<Player>,
    )>,
) {
    for (mut dripping, transform, health, kind, is_player) in &mut wounded {
        let center = transform.translation.xy();
        let moved = center.distance(std::mem::replace(&mut dripping.last, center));
        let bleeds = bleeding(health.fraction().unwrap_or(1.0));
        if bleeds <= 0.0 || health.is_dead() {
            continue;
        }
        dripping.left -= moved.min(DRIP_SPACING.0) + STANDING_DRIP_SPEED * time.delta_secs();
        if dripping.left > 0.0 {
            continue;
        }
        let gore = if is_player { PLAYER_GORE } else { 1.0 };
        dripping.left = DRIP_SPACING.0.lerp(DRIP_SPACING.1, bleeds) / gore;
        let throw = Throw {
            at: center + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET - 2.0),
            height: 12.0,
            toward: Vec2::ZERO,
            amount: 1.0,
            force: 1.0,
        };
        particles.spill(&DRIP, Filling::of(kind), throw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worse_wound_bleeds_more_and_the_last_one_most() {
        let drops: Vec<f32> = [0.18, 0.36, 0.54, 0.72, 0.9, 1.0]
            .map(|missing| {
                let wound = Wound::new(missing, 0.18);
                wound.spray + wound.drops + wound.gobs
            })
            .to_vec();
        assert!(drops.is_sorted(), "more with every blow, {drops:?}");
        assert!(drops[0] < 12.0, "a first blow lets out little");
        assert!(drops[5] > drops[4] * 1.5, "the last one bursts");
    }

    #[test]
    fn only_the_badly_hurt_bleed_on() {
        assert!(bleeding(0.8) <= 0.0, "a scratch closes");
        assert!(bleeding(0.4) > 0.0, "a wound doesn't");
        assert!(bleeding(0.1) > bleeding(0.4), "worse near death");
    }
}
