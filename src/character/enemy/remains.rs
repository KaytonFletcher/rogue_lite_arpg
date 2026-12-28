//! A fallen warrior doesn't stay down. His body stirs, more and more, and then he stands up as a
//! Risen.
//!
//! ```text
//! Defeated ─▶ Remains on the body ─▶ stir_remains ─▶ StandUp ─▶ spawn.rs: a Risen with Rising
//!                 ├▶ animation.rs jerks it               Rising ─┬▶ kinematics.rs holds it still
//!                 └▶ vfx/remains.rs, motes                       └▶ animation.rs, vfx/remains.rs
//! ```
//!
//! [`Remains`] is the only clock of the stirring, so what the player sees tells how long is left.

use bevy::prelude::*;

use super::EnemyKind;
use crate::character::perception::Camp;
use crate::prelude::*;
use crate::tuning::{REMAINS_RISE_SECONDS, RISEN_RISE};

impl EnemyKind {
    /// What one of these stands up as once it has fallen.
    pub(super) fn rises_as(self) -> Option<Self> {
        match self {
            Self::Warrior => Some(Self::Risen),
            Self::Risen | Self::IceMage | Self::FireMage | Self::Bat => None,
        }
    }
}

/// How restless a body is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unrest {
    /// Lies still but for a twitch now and then.
    Twitching,
    Stirring,
    Frantic,
    /// Dead still again, for the blink before it stands up.
    Held,
}

/// On a body that will stand up again.
#[derive(Component, Clone, Debug, Default)]
pub struct Remains {
    age: f32,
    previous: f32,
}

/// Shares of the time it lies there at which it gets more restless.
const STIRS_FROM: f32 = 0.5;
const FRANTIC_FROM: f32 = 0.8;
const HELD_FROM: f32 = 0.97;
/// Shares at which it twitches before that, and seconds that takes.
const TWITCHES: [f32; 3] = [0.2, 0.31, 0.42];
const TWITCH_SECONDS: f32 = 0.16;
/// Where the picture jumps to, in art pixels, and seconds for each.
const SWAY: [Vec2; 4] = [Vec2::ZERO, Vec2::X, Vec2::ZERO, Vec2::NEG_X];
const SWAY_SECONDS: f32 = 0.13;
const RATTLE: [Vec2; 6] = [
    Vec2::new(2.0, 0.0),
    Vec2::new(-2.0, 3.0),
    Vec2::new(3.0, 1.0),
    Vec2::new(-1.0, 0.0),
    Vec2::new(1.0, 4.0),
    Vec2::new(-3.0, 0.0),
];
const RATTLE_SECONDS: f32 = 0.04;
/// Shares of its time at which the infection starts to show, and has spread all over.
const SHOWS_FROM: f32 = 0.08;
const SPREAD_BY: f32 = 0.85;
/// Seconds from one mote to the next that rises off it.
const STIRRING_MOTES: f32 = 0.35;
const FRANTIC_MOTES: f32 = 0.09;

impl Remains {
    /// The share of its time that is over.
    fn fraction(&self) -> f32 {
        self.age / REMAINS_RISE_SECONDS
    }

    fn unrest(&self) -> Unrest {
        match self.fraction() {
            fraction if fraction < STIRS_FROM => Unrest::Twitching,
            fraction if fraction < FRANTIC_FROM => Unrest::Stirring,
            fraction if fraction < HELD_FROM => Unrest::Frantic,
            _ => Unrest::Held,
        }
    }

    fn is_over(&self) -> bool {
        self.age >= REMAINS_RISE_SECONDS
    }

    fn tick(&mut self, delta_secs: f32) {
        self.previous = self.age;
        self.age += delta_secs;
    }

    fn is_twitching(&self) -> bool {
        self.unrest() == Unrest::Twitching
            && TWITCHES.iter().any(|share| {
                let since = self.age - share * REMAINS_RISE_SECONDS;
                (0.0..TWITCH_SECONDS).contains(&since)
            })
    }

    /// How far the infection has spread in it, from 0 to 1.
    pub fn infection(&self) -> f32 {
        ((self.fraction() - SHOWS_FROM) / (SPREAD_BY - SHOWS_FROM)).clamp(0.0, 1.0)
    }

    /// How broken it looks, from 0 to 1. In the last quiet moment only the specks are left.
    pub fn distortion(&self) -> f32 {
        match self.unrest() {
            Unrest::Twitching if self.is_twitching() => 0.6,
            Unrest::Twitching | Unrest::Held => 0.0,
            Unrest::Stirring => 0.2,
            Unrest::Frantic => 0.65,
        }
    }

    /// How far it winds where it lies, in pixels.
    pub fn writhing(&self) -> f32 {
        match self.unrest() {
            Unrest::Twitching if self.is_twitching() => 3.0,
            Unrest::Twitching | Unrest::Held => 0.0,
            Unrest::Stirring => 1.6,
            Unrest::Frantic => 3.6,
        }
    }

    /// How far its picture is off where it lies, in whole pixels.
    pub(in crate::character) fn jerk(&self) -> Vec2 {
        let step = |seconds: f32| (self.age / seconds) as usize;
        match self.unrest() {
            Unrest::Twitching if self.is_twitching() => Vec2::new(1.0, 2.0),
            Unrest::Stirring => SWAY[step(SWAY_SECONDS) % SWAY.len()],
            Unrest::Frantic => RATTLE[step(RATTLE_SECONDS) % RATTLE.len()],
            Unrest::Twitching | Unrest::Held => Vec2::ZERO,
        }
    }

    /// Whether a mote rises off it in this frame.
    pub fn lets_out_mote(&self) -> bool {
        let every = match self.unrest() {
            Unrest::Stirring => STIRRING_MOTES,
            Unrest::Frantic => FRANTIC_MOTES,
            Unrest::Twitching | Unrest::Held => return false,
        };
        (self.age / every).floor() > (self.previous / every).floor()
    }
}

/// On one that was a warrior before. It was paid for when that one fell, so it leaves nothing and
/// stays down.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct Raised;

/// Getting to its feet. It does nothing else, but can be hurt.
#[derive(Component, Clone, Debug, Default)]
pub struct Rising {
    age: f32,
}

/// Has a new enemy stand up where a body lay.
#[derive(Event, Clone, Copy, Debug)]
pub(super) struct StandUp {
    pub kind: EnemyKind,
    pub position: Vec2,
    pub facing: FacingDirection,
    /// That of the fallen one.
    pub camp: Camp,
}

/// Runs down the time of every body, and swaps it for the one that stands up.
pub(super) fn stir_remains(
    time: Res<Time>,
    mut commands: Commands,
    mut bodies: Query<(Entity, &mut Remains, &EnemyKind, &Transform, &Sprite, &Camp)>,
) {
    for (body, mut remains, kind, transform, sprite, &camp) in &mut bodies {
        remains.tick(time.delta_secs());
        if !remains.is_over() {
            continue;
        }
        commands.entity(body).try_despawn();
        if let Some(kind) = kind.rises_as() {
            // The fall is drawn facing right.
            let facing = if sprite.flip_x {
                FacingDirection::Left
            } else {
                FacingDirection::Right
            };
            commands.trigger(StandUp {
                kind,
                position: transform.translation.xy(),
                facing,
                camp,
            });
        }
    }
}

/// Lets those go that are on their feet. They come up looking for the player, so that anyone still
/// near is noticed at once.
pub(super) fn finish_rising(
    time: Res<Time>,
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    mut risers: Query<(Entity, &mut Rising, &Transform, &mut FacingDirection)>,
) {
    for (riser, mut rising, transform, mut facing) in &mut risers {
        rising.age += time.delta_secs();
        if rising.age < RISEN_RISE.iter().sum::<f32>() {
            continue;
        }
        commands.entity(riser).try_remove::<Rising>();
        let to_player = (player.translation - transform.translation).xy();
        if to_player != Vec2::ZERO {
            *facing = FacingDirection::from_nearest_axis(to_player);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every frame of a body lying there.
    fn lie(mut each: impl FnMut(&Remains)) {
        let mut remains = Remains::default();
        while !remains.is_over() {
            remains.tick(1.0 / 60.0);
            each(&remains);
        }
    }

    #[test]
    fn a_body_moves_more_and_more_and_then_holds_still() {
        // Frames in each quarter in which it is off its place.
        let mut moved = [0; 4];
        let mut held = 0;
        lie(|remains| {
            if remains.jerk() == Vec2::ZERO {
                held += 1;
            } else {
                held = 0;
                moved[((remains.fraction() * 4.0) as usize).min(3)] += 1;
            }
        });
        assert!(0 < moved[0] + moved[1], "it twitches early on");
        assert!(moved[1] < moved[2] && moved[2] < moved[3], "{moved:?}");
        assert!((10..20).contains(&held), "a last moment of quiet, {held}");
    }

    #[test]
    fn motes_come_faster_toward_the_end() {
        let (mut early, mut stirring, mut frantic) = (0, 0, 0);
        lie(|remains| {
            let motes = u32::from(remains.lets_out_mote());
            match remains.unrest() {
                Unrest::Twitching | Unrest::Held => early += motes,
                Unrest::Stirring => stirring += motes,
                Unrest::Frantic => frantic += motes,
            }
        });
        assert_eq!(early, 0, "none while it lies still");
        assert!(0 < stirring && stirring < frantic, "{stirring}, {frantic}");
    }

    #[test]
    fn only_warriors_stand_up_again() {
        for &kind in EnemyKind::ALL {
            let expected = (kind == EnemyKind::Warrior).then_some(EnemyKind::Risen);
            assert_eq!(kind.rises_as(), expected, "{kind}");
        }
    }
}
