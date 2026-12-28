//! What the infection does to the picture of a body: it writhes, bright veins spread in it, and it
//! breaks up like a damaged file. `flesh.wesl` draws it, `flesh.rs` hands it over; how bad it is at
//! any moment is decided here. It also sheds bits of itself.
//!
//! Its purple and green are the only colors outside the 81, so that nothing else looks like it.

use bevy::prelude::*;

use super::particles::{Burst, Particles};
use super::specks::Shape;
use crate::interval::Interval;
use crate::prelude::*;

pub(super) const PURPLE: Color = Color::srgb_u32(0xB6_24FF);
pub(super) const GREEN: Color = Color::srgb_u32(0x3C_FF5C);
pub(super) const DEEP_PURPLE: Color = Color::srgb_u32(0x6A_0FB4);
pub(super) const ACID: Color = Color::srgb_u32(0xB6_FF3C);

/// How it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Symptoms {
    /// How broken the picture is, from 0 to 1.
    pub broken: f32,
    /// How far the body winds, in pixels.
    pub writhing: f32,
    /// How far the veins have spread, from 0 to 1.
    pub spread: f32,
}

/// What a body is doing, as far as it matters here.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Condition<'a> {
    pub kind: Option<&'a EnemyKind>,
    pub corpse: Option<&'a Corpse>,
    pub remains: Option<&'a Remains>,
    pub swing: Option<&'a Swing>,
    pub is_rising: bool,
    /// Whether a blow is still felt.
    pub is_hurt: bool,
}

/// Seconds after his last fall in which it leaves a Risen.
const LEAVES_SECONDS: f32 = 1.4;
/// Every so many seconds a Risen may have a fit, and how often he does.
const FIT_SECONDS: f32 = 0.31;
const FIT_CHANCE: f32 = 0.3;
/// Share of the wind-up after which all of it stops at once: he hangs there sharp and still, only
/// the veins glowing, and then it comes.
const GOES_STILL: f32 = 0.72;

impl Symptoms {
    /// Those of a body in `condition` at `clock` seconds. `seed` sets one apart from the next.
    pub fn of(condition: Condition<'_>, clock: f32, seed: f32) -> Self {
        if let Some(remains) = condition.remains {
            return Self {
                broken: remains.distortion(),
                writhing: remains.writhing(),
                spread: remains.infection(),
            };
        }
        if condition.kind != Some(&EnemyKind::Risen) {
            return Self::default();
        }
        if let Some(corpse) = condition.corpse {
            let left = 1.0 - (corpse.age() / LEAVES_SECONDS).min(1.0);
            return Self {
                broken: left,
                writhing: 0.0,
                spread: left,
            };
        }
        let mut symptoms = Self::standing(clock, seed);
        if condition.is_rising {
            symptoms.broken = 0.75;
            symptoms.writhing = 3.5;
        } else if let Some(swing) = condition.swing {
            let wound_up = swing.wound_up();
            if swing.is_cutting() {
                symptoms.broken = 0.9;
                symptoms.writhing = 0.0;
            } else if (GOES_STILL..1.0).contains(&wound_up) {
                // The same warning as that of a body about to stand up.
                symptoms = Self {
                    broken: 0.0,
                    writhing: 0.0,
                    spread: 1.0,
                };
            } else if wound_up < 1.0 {
                symptoms.broken = symptoms.broken.max(0.2 + 0.4 * wound_up);
                symptoms.writhing = 2.0 + 2.5 * wound_up;
            }
        }
        if condition.is_hurt {
            symptoms.broken = symptoms.broken.max(0.8);
        }
        symptoms
    }

    /// Never quite still, and now and then a fit.
    fn standing(clock: f32, seed: f32) -> Self {
        let slot = (clock / FIT_SECONDS).floor() + seed * 7.0;
        let roll = (slot * 12.9898).sin().abs() * 437.585;
        let has_fit = roll.fract() < FIT_CHANCE;
        Self {
            broken: if has_fit { 0.5 } else { 0.1 },
            writhing: if has_fit { 2.4 } else { 1.3 },
            spread: 0.7,
        }
    }
}

/// Bits that come off a Risen: they hang, flicker and are gone.
static BIT: Burst = Burst {
    count: 1,
    shapes: &[Shape::Chip, Shape::Clod, Shape::Dot],
    colors: &[PURPLE, GREEN, PURPLE, DEEP_PURPLE],
    seconds: Interval::new(0.25, 0.7),
    speed: Interval::new(0.0, 14.0),
    rise: Interval::new(0.0, 26.0),
    height: Interval::new(4.0, 40.0),
    scatter: 11.0,
    ..Burst::NONE
};
/// How many of them a second.
const BITS: f32 = 7.0;

pub(super) fn shed(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    bodies: Query<(&EnemyKind, &Transform), Without<Corpse>>,
) {
    for (kind, transform) in &bodies {
        if *kind == EnemyKind::Risen && rand::random::<f32>() < BITS * time.delta_secs() {
            let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
            particles.throw(&BIT, feet, 0.0, Vec2::ZERO);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::RISEN_SWORD;

    #[test]
    fn he_goes_still_on_the_last_frame_before_the_blow() {
        let [blow] = &RISEN_SWORD;
        let (hits, _) = blow.strike[0];
        let last = blow.start_of(hits - 1) / blow.start_of(hits);
        assert!((GOES_STILL - last).abs() < 0.03, "{last}");
    }

    #[test]
    fn only_the_dead_are_infected() {
        for kind in EnemyKind::ALL {
            let condition = Condition {
                kind: Some(kind),
                is_hurt: true,
                ..default()
            };
            let is_well = Symptoms::of(condition, 2.0, 5.0) == Symptoms::default();
            assert_eq!(is_well, *kind != EnemyKind::Risen, "{kind}");
        }
        assert_eq!(
            Symptoms::of(Condition::default(), 2.0, 5.0),
            Symptoms::default(),
            "nor is the player"
        );
    }

    #[test]
    fn a_risen_has_fits_but_not_all_the_time() {
        let fits = (0..1000)
            .filter(|&slot| Symptoms::standing(slot as f32 * FIT_SECONDS, 3.0).broken > 0.3)
            .count();
        assert!((150..450).contains(&fits), "{fits} of 1000");
    }
}
