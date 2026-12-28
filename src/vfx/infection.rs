//! What the infection does to the picture of a body: it writhes, rows of its pixels slip out of
//! place like in a damaged file, and a few bright specks flicker on it. `flesh.wesl` draws it,
//! `flesh.rs` hands it over; how bad it is at any moment is decided here. It also sheds bits of
//! itself.
//!
//! Its purple and green are the only colors outside the 81, so that nothing else looks like it.
//! They are for single specks, never for lines, areas or smears.

use std::collections::VecDeque;

use bevy::prelude::*;

use super::blows::CHEST;
use super::particles::{Burst, Particles};
use super::specks::{Shape, Specks};
use crate::interval::Interval;
use crate::prelude::*;

pub(super) const PURPLE: Color = Color::srgb_u32(0xB6_24FF);
pub(super) const GREEN: Color = Color::srgb_u32(0x3C_FF5C);

/// How it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Symptoms {
    /// How broken the picture is: 1 is badly torn.
    pub broken: f32,
    /// How far the body winds, in pixels.
    pub writhing: f32,
    /// How many specks there are, from 0 to 1.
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
                writhing: 0.0,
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
            symptoms.broken = 0.95;
            symptoms.writhing = 0.0;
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
                symptoms.broken = symptoms.broken.max(0.3 + 0.45 * wound_up);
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
    shapes: &[Shape::Dot],
    colors: &[PURPLE, GREEN, PURPLE],
    seconds: Interval::new(0.15, 0.45),
    speed: Interval::new(0.0, 14.0),
    rise: Interval::new(0.0, 26.0),
    height: Interval::new(4.0, 40.0),
    scatter: 11.0,
    ..Burst::NONE
};
/// How many of them a second.
const BITS: f32 = 2.5;
/// How many [`Stray`]s get away from him a second, and while he winds up.
const STRAYS: f32 = 0.3;
const STRAYS_WINDING_UP: f32 = 3.0;

pub(super) fn shed(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut strays: ResMut<Strays>,
    bodies: Query<(&EnemyKind, &Transform, Option<&Swing>), Without<Corpse>>,
) {
    let happens = |rate: f32| rand::random::<f32>() < rate * time.delta_secs();
    for (kind, transform, swing) in &bodies {
        if *kind != EnemyKind::Risen {
            continue;
        }
        let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
        if happens(BITS) {
            particles.throw(&BIT, feet, 0.0, Vec2::ZERO);
        }
        let winds_up = swing.is_some_and(|swing| swing.wound_up() < GOES_STILL);
        if happens(if winds_up { STRAYS_WINDING_UP } else { STRAYS }) {
            strays.let_go(feet + Vec2::new(0.0, CHEST));
        }
    }
}

/// A speck that gets away. It flies straight, turns only at right angles, and draws a short trail
/// behind it that comes apart into single pixels.
#[derive(Clone, Debug)]
struct Stray {
    /// The pixels it was on, the latest first.
    trail: VecDeque<Vec2>,
    way: Vec2,
    color: Color,
    /// Pixels it still has to go, and part of the next that it has already covered.
    left: u32,
    owed: f32,
}

/// Every one there is.
#[derive(Resource, Default)]
pub(super) struct Strays(Vec<Stray>);

/// Pixels a second.
const STRAY_SPEED: f32 = 105.0;
/// How far one gets, and how long its trail is.
const STRAY_GOES: std::ops::Range<u32> = 26..64;
const TRAIL: usize = 13;
/// Chance to turn at every pixel.
const TURNS: f32 = 0.09;
/// Pixels of the trail after which every other one is missing.
const COMES_APART: usize = 6;
/// Over fighters and haze, under the damage numbers.
const STRAY_Z: f32 = 8.4;

impl Strays {
    /// Lets one get away from about `place`.
    pub fn let_go(&mut self, place: Vec2) {
        let off = Vec2::new(
            rand::random_range(-12.0..12.0),
            rand::random_range(-7.0..7.0),
        );
        let way = match rand::random_range(0..5) {
            0 => Vec2::X,
            1 => Vec2::NEG_X,
            2 => Vec2::NEG_Y,
            _ => Vec2::Y,
        };
        self.0.push(Stray {
            trail: VecDeque::from([(place + off).floor()]),
            way,
            color: if rand::random::<f32>() < 0.55 {
                PURPLE
            } else {
                GREEN
            },
            left: rand::random_range(STRAY_GOES),
            owed: 0.0,
        });
    }
}

impl Stray {
    /// Goes on by `delta_secs`; false once nothing of it is left.
    fn advance(&mut self, delta_secs: f32, mut roll: impl FnMut() -> f32) -> bool {
        self.owed += STRAY_SPEED * delta_secs;
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            if self.left > 0 {
                self.left -= 1;
                let turn = roll();
                if turn < TURNS {
                    let is_left = turn < TURNS / 2.0;
                    self.way = self.way.perp() * if is_left { 1.0 } else { -1.0 };
                }
                let head = self
                    .trail
                    .front()
                    .map_or(Vec2::ZERO, |head| head + self.way);
                self.trail.push_front(head);
                self.trail.truncate(TRAIL);
            } else {
                // The trail runs into where it went out.
                self.trail.pop_back();
            }
        }
        !self.trail.is_empty()
    }
}

pub(super) fn move_strays(time: Res<Time>, mut strays: ResMut<Strays>, mut specks: ResMut<Specks>) {
    strays
        .0
        .retain_mut(|stray| stray.advance(time.delta_secs(), rand::random::<f32>));
    for stray in &strays.0 {
        for (index, &pixel) in stray.trail.iter().enumerate() {
            if index < COMES_APART || index % 2 == 0 {
                specks.draw(pixel, Vec2::ONE, STRAY_Z, stray.color);
            }
        }
    }
}

pub(super) fn clear_strays(mut strays: ResMut<Strays>) {
    strays.0.clear();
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
    fn a_stray_turns_at_right_angles_and_its_trail_runs_out() {
        let mut stray = Stray {
            trail: VecDeque::from([Vec2::ZERO]),
            way: Vec2::X,
            color: GREEN,
            left: 40,
            owed: 0.0,
        };
        let mut rolls = 0;
        let mut steps = 0;
        // It turns at every tenth pixel.
        while stray.advance(1.0 / STRAY_SPEED + 0.0001, || {
            rolls += 1;
            if rolls % 10 == 0 { 0.0 } else { 1.0 }
        }) {
            steps += 1;
            assert!(steps < 100, "it ends");
            assert!(stray.trail.len() <= TRAIL, "short");
            for (pixel, before) in stray.trail.iter().zip(stray.trail.iter().skip(1)) {
                let step = (pixel - before).abs();
                assert!((step.x + step.y - 1.0).abs() < 0.01, "no gaps, no slant");
            }
        }
        assert_eq!(rolls, 40, "as far as it goes");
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
