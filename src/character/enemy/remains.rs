//! A fallen warrior doesn't stay down, nor does a heap of bones. What he lost comes back to him,
//! his body stirs, more and more, and then he stands up as a Risen; unless someone gives him rest
//! before that.
//!
//! ```text
//! Defeated ─▶ Remains on the body ─▶ stir_remains ─▶ StandUp ─▶ spawn.rs: a Risen with Rising
//!                 ├▶ player/tending.rs ─▶ GivenRest ─▶ AtRest, for good
//!                 ├▶ vfx/unreturned.rs: how it looks       Rising ─┬▶ kinematics.rs holds it still
//!                 └▶ vfx/remains.rs: what is seen around it       └▶ animation.rs, vfx/remains.rs
//! ```
//!
//! [`Remains`] is the only clock of the stirring, so what the player sees tells how long is left.

use bevy::prelude::*;

use super::{EnemyKind, Experience};
use crate::character::perception::Camp;
use crate::prelude::*;
use crate::tuning::{
    FIRE_HURRIES, LEAVINGS_RISE, LEAVINGS_WAKES, MOST_RISEN, REMAINS_RISE_SECONDS, RISEN_RISE,
    RISES_APART, TEND_BREATHS,
};

impl EnemyKind {
    /// What one of these stands up as once it has fallen.
    pub(super) fn rises_as(self) -> Option<Self> {
        match self {
            Self::Warrior => Some(Self::Risen),
            Self::Leavings => Some(Self::Leavings),
            Self::Risen | Self::IceMage | Self::FireMage | Self::Bat => None,
        }
    }
}

/// On a body that will stand up again.
#[derive(Component, Clone, Debug, Default)]
pub struct Remains {
    age: f32,
    previous: f32,
    /// Whole breaths someone has given it.
    breaths: usize,
    /// Whether someone kneels by it in this frame, so that its time stands still.
    is_calmed: bool,
    /// Its age when fire got to it.
    caught_at: Option<f32>,
    /// How far it has been brought back to rest, from 0 to 1. It follows the breaths and slips
    /// back.
    rest: f32,
}

/// Shares of the time it lies there at which it starts to stir, and stops.
const STIRS_FROM: f32 = 0.42;
const HELD_FROM: f32 = 0.965;
/// Shares at which it jerks once before that.
const TWITCHES: [f32; 2] = [0.2, 0.32];
/// Seconds of a jerk, and from one to the next as it starts to stir and just before it stops.
const JERK_SECONDS: f32 = 0.17;
const JERK_EVERY: (f32, f32) = (0.85, 0.2);
/// Share of its time at which what it lost starts to come back. It goes on until it begins to
/// stand.
const CALLS_FROM: f32 = 0.08;
/// How fast it finds rest while someone kneels there, and loses it again, per second.
const EASES: f32 = 3.0;
const SLIPS: f32 = 0.8;

/// A jerk of a body: how much of it is over, and which one it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jerk {
    pub share: f32,
    pub nth: usize,
}

impl Remains {
    /// The share of its time that is over.
    pub fn fraction(&self) -> f32 {
        (self.age / REMAINS_RISE_SECONDS).min(1.0)
    }

    /// Fire hurries it, once. The last moment of quiet stays.
    fn catch_fire(&mut self) {
        if self.caught_at.is_none() {
            let latest = (HELD_FROM - 0.1) * REMAINS_RISE_SECONDS;
            self.age = self.age.max((self.age + FIRE_HURRIES).min(latest));
            self.previous = self.age;
            self.caught_at = Some(self.age);
        }
    }

    /// Whether it still burns.
    pub fn is_burning(&self) -> bool {
        self.caught_at
            .is_some_and(|caught| self.age - caught < BURNS)
    }

    fn is_over(&self) -> bool {
        self.age >= REMAINS_RISE_SECONDS
    }

    fn tick(&mut self, delta_secs: f32) {
        self.previous = self.age;
        let is_calmed = std::mem::take(&mut self.is_calmed);
        if is_calmed {
            self.rest = (self.rest + EASES * delta_secs).min(1.0);
        } else {
            let held = self.breaths as f32 / TEND_BREATHS as f32;
            self.rest = (self.rest - SLIPS * delta_secs).max(held);
            self.age += delta_secs;
        }
    }

    /// Whether it reaches `share` of its time in this frame.
    pub fn passes(&self, share: f32) -> bool {
        let at = share * REMAINS_RISE_SECONDS;
        self.previous < at && at <= self.age
    }

    /// Someone kneels by it.
    pub fn calm(&mut self) {
        self.is_calmed = true;
    }

    /// Takes a whole breath, and returns how many it has had.
    pub fn breathe(&mut self) -> usize {
        self.breaths += 1;
        self.breaths
    }

    pub fn breaths(&self) -> usize {
        self.breaths
    }

    /// Has it wait that many seconds more.
    pub fn set_back(&mut self, seconds: f32) {
        self.age = (self.age - seconds).max(0.0);
        self.previous = self.age;
    }

    /// How much of what it lost has come back into it, from 0 to 1. Whoever tends it has it let go
    /// of that again.
    pub fn called_back(&self) -> f32 {
        let share = (self.fraction() - CALLS_FROM) / (1.0 - CALLS_FROM);
        share.clamp(0.0, 1.0) * (1.0 - self.rest)
    }

    /// How hard it draws blood in, from 0 to 1: hardly at first, and harder toward the end. Not
    /// even the last quiet moment stops that.
    pub fn thirst(&self) -> f32 {
        self.called_back().powf(2.4)
    }

    /// Until it stands up, if no one tends it.
    pub fn seconds_left(&self) -> f32 {
        (REMAINS_RISE_SECONDS - self.age).max(0.0)
    }

    /// How far it is on the way from its first stirring to the last, from 0 to 1.
    pub fn restlessness(&self) -> f32 {
        ((self.fraction() - STIRS_FROM) / (HELD_FROM - STIRS_FROM)).clamp(0.0, 1.0)
            * (1.0 - self.rest)
    }

    /// Dead still again, for the blink before it stands up.
    pub fn is_held(&self) -> bool {
        self.fraction() >= HELD_FROM
    }

    /// The jerk it is in: one now and then, then ever quicker ones. None in the last quiet moment,
    /// nor while someone kneels by it.
    pub fn jerk(&self) -> Option<Jerk> {
        if self.is_held() || self.rest > 0.6 {
            return None;
        }
        let since = |start: f32| (self.age - start) / JERK_SECONDS;
        for (nth, share) in TWITCHES.iter().enumerate() {
            let share = since(share * REMAINS_RISE_SECONDS);
            if (0.0..1.0).contains(&share) {
                return Some(Jerk { share, nth });
            }
        }
        let span = (HELD_FROM - STIRS_FROM) * REMAINS_RISE_SECONDS;
        let mut start = STIRS_FROM * REMAINS_RISE_SECONDS;
        let mut nth = TWITCHES.len();
        while start <= self.age {
            let share = since(start);
            if share < 1.0 {
                return Some(Jerk { share, nth });
            }
            let far = (start / REMAINS_RISE_SECONDS - STIRS_FROM) * REMAINS_RISE_SECONDS / span;
            start += JERK_EVERY.0.lerp(JERK_EVERY.1, far);
            nth += 1;
        }
        None
    }
}

/// A body that was given rest. It stays where it lies.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct AtRest {
    pub age: f32,
}

/// The last breath was given to a body.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct GivenRest {
    pub entity: Entity,
}

/// It stays down.
pub(super) fn on_given_rest(
    rest: On<GivenRest>,
    mut commands: Commands,
    bodies: Query<(), With<Remains>>,
) {
    if bodies.contains(rest.entity) {
        commands
            .entity(rest.entity)
            .try_remove::<Remains>()
            .try_insert(AtRest::default());
    }
}

/// Seconds after which it pays, once the moment itself has passed.
const PAYS_AFTER: f32 = 0.9;

/// Only one at rest pays: nothing does for a kill.
pub(super) fn lie_at_rest(
    time: Res<Time>,
    mut bodies: Query<(&mut AtRest, &Experience)>,
    mut player: Single<&mut Player>,
) {
    for (mut body, experience) in &mut bodies {
        let before = body.age;
        body.age += time.delta_secs();
        if before < PAYS_AFTER && body.age >= PAYS_AFTER {
            player.experience += **experience;
        }
    }
}

/// On one that was a warrior before. It leaves nothing: what stands up has nothing left to give
/// back. And it stays down.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct Raised;

/// Getting to its feet. It does nothing else, but can be hurt.
#[derive(Component, Clone, Debug)]
pub struct Rising {
    age: f32,
    /// Seconds of each frame of it, before the one it stands on.
    pace: &'static [f32],
    /// Whether it lies there until someone comes near.
    waits: bool,
}

impl Rising {
    pub(super) fn new(kind: EnemyKind) -> Self {
        Self {
            age: 0.0,
            pace: match kind {
                EnemyKind::Leavings => &LEAVINGS_RISE,
                _ => &RISEN_RISE,
            },
            waits: false,
        }
    }

    /// One that hasn't begun, and lies there as it will again once it has fallen.
    pub(super) fn waiting(kind: EnemyKind) -> Self {
        Self {
            waits: true,
            ..Self::new(kind)
        }
    }

    pub fn waits(&self) -> bool {
        self.waits
    }

    /// How much of it is over, from 0 to 1.
    pub fn share(&self) -> f32 {
        (self.age / self.pace.iter().sum::<f32>()).min(1.0)
    }

    /// The frame it is in.
    pub fn frame(&self) -> usize {
        let mut left = self.age;
        self.pace
            .iter()
            .take_while(|seconds| {
                left -= **seconds;
                left >= 0.0
            })
            .count()
    }
}

/// Has a new enemy stand up where a body lay.
#[derive(Event, Clone, Copy, Debug)]
pub(super) struct StandUp {
    pub kind: EnemyKind,
    pub position: Vec2,
    pub facing: FacingDirection,
    /// That of the fallen one.
    pub camp: Camp,
    /// How many whole breaths the body had. Each has weakened it.
    pub breaths: usize,
}

/// Seconds it burns, and how near a spell has to go out for it to catch.
const BURNS: f32 = 1.6;
const CATCHES_WITHIN: f32 = 24.0;
/// How high over the ground spells fly.
const SPELL_HEIGHT: f32 = 18.0;

/// Fire that goes out over a body gets to it.
pub(super) fn on_fire_catch(
    gone: On<Remove<Element>>,
    spells: Query<(&Element, &Transform), Without<CutInTwo>>,
    mut bodies: Query<(&mut Remains, &Corpse, &Transform)>,
) {
    let Ok((Element::Fire, spell)) = spells.get(gone.entity) else {
        return;
    };
    let below = spell.translation.xy() - Vec2::new(0.0, SPELL_HEIGHT);
    for (mut remains, corpse, transform) in &mut bodies {
        let trunk = transform.translation.xy() + corpse.trunk();
        if trunk.distance(below) < CATCHES_WITHIN {
            remains.catch_fire();
        }
    }
}

/// Seconds for which one goes on that can't stand up yet.
const WRITHES_ON: f32 = 1.2;

/// Only those count as a crowd that are this near to it, about a screen and a half.
const CROWD_WITHIN: f32 = 560.0;

/// Seconds for which the body still lies under the one that stands up. That one can't be drawn in
/// its first frame, and without this there would be nothing at all.
const GIVES_WAY: f32 = 0.05;

/// Runs down the time of every body, and swaps it for the one that stands up. They don't all come
/// at once: one whose time is over writhes on for a bit, until it is long enough since the last.
pub(super) fn stir_remains(
    time: Res<Time>,
    mut commands: Commands,
    mut last_rise: Local<f32>,
    standing: Query<(&EnemyKind, &Health, &Transform)>,
    mut bodies: Query<
        (Entity, &mut Remains, &EnemyKind, &Transform, &Sprite, &Camp),
        Without<Lifespan>,
    >,
) {
    let now = time.elapsed_secs();
    for (body, mut remains, kind, transform, sprite, &camp) in &mut bodies {
        remains.tick(time.delta_secs());
        if !remains.is_over() {
            continue;
        }
        let here = transform.translation.xy();
        let risen = standing
            .iter()
            .filter(|(kind, health, place)| {
                **kind == EnemyKind::Risen
                    && !health.is_dead()
                    && place.translation.xy().distance(here) < CROWD_WITHIN
            })
            .count();
        let is_crowded = kind.rises_as() == Some(EnemyKind::Risen) && risen >= MOST_RISEN
            || (*last_rise > 0.0 && now - *last_rise < RISES_APART);
        if is_crowded {
            remains.set_back(WRITHES_ON);
            continue;
        }
        *last_rise = now;
        commands.entity(body).try_insert(Lifespan::new(GIVES_WAY));
        if let Some(kind) = kind.rises_as() {
            // The fall is drawn facing right.
            let facing = if sprite.flip_x {
                FacingDirection::Left
            } else {
                FacingDirection::Right
            };
            commands.trigger(StandUp {
                kind,
                position: here,
                facing,
                camp,
                breaths: remains.breaths,
            });
        }
    }
}

/// Lets those go that are on their feet. They come up looking for the player, so that anyone still
/// near is noticed at once. One that waits begins once he is near, or strikes it.
pub(super) fn finish_rising(
    time: Res<Time>,
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    mut risers: Query<(
        Entity,
        &EnemyKind,
        &mut Rising,
        &Transform,
        &Health,
        &mut FacingDirection,
    )>,
) {
    for (riser, kind, mut rising, transform, health, mut facing) in &mut risers {
        let to_player = (player.translation - transform.translation).xy();
        if rising.waits {
            let is_hurt = health.fraction().is_some_and(|left| left < 1.0);
            if is_hurt || to_player.length() < LEAVINGS_WAKES {
                facing.set_if_neq(if to_player.x < 0.0 {
                    FacingDirection::Left
                } else {
                    FacingDirection::Right
                });
                // Anew, for those who watch for one to begin.
                commands
                    .entity(riser)
                    .remove::<Rising>()
                    .insert(Rising::new(*kind));
            }
            continue;
        }
        rising.age += time.delta_secs();
        if rising.share() < 1.0 {
            continue;
        }
        commands.entity(riser).try_remove::<Rising>();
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
    fn a_body_jerks_more_and_more_and_then_holds_still() {
        // Frames in each quarter in which it is in a jerk.
        let mut moved = [0; 4];
        let mut held = 0;
        let mut last = 0;
        lie(|remains| {
            if let Some(jerk) = remains.jerk() {
                assert!(jerk.nth >= last, "one after the other");
                last = jerk.nth;
                held = 0;
                moved[((remains.fraction() * 4.0) as usize).min(3)] += 1;
            } else {
                held += 1;
            }
        });
        assert!(0 < moved[0] + moved[1], "it twitches early on");
        assert!(moved[1] < moved[2] && moved[2] < moved[3], "{moved:?}");
        assert!((10..25).contains(&held), "a last moment of quiet, {held}");
        assert!(last > 8, "many, {last}");
    }

    #[test]
    fn what_it_lost_comes_back_until_someone_tends_it() {
        let mut remains = Remains::default();
        let step = 1.0 / 60.0;
        while remains.fraction() < 0.5 {
            remains.tick(step);
        }
        let before = remains.called_back();
        assert!((0.35..0.6).contains(&before), "about half of it, {before}");
        let age = remains.age;
        for _ in 0..30 {
            remains.calm();
            remains.tick(step);
        }
        assert!(remains.called_back() < 0.1, "it lets go of it");
        assert!((remains.age - age).abs() < 0.001, "its time stands still");
        remains.breathe();
        for _ in 0..120 {
            remains.tick(step);
        }
        let after = remains.called_back();
        assert!(after > 0.3, "left alone it goes on, {after}");
        assert!(after < 0.75, "but the breath it had counts, {after}");
    }

    #[test]
    fn it_draws_blood_in_harder_until_it_stands() {
        let (mut last, mut halfway) = (0.0, 0.0);
        lie(|remains| {
            let thirst = remains.thirst();
            assert!(thirst >= last, "never less");
            last = thirst;
            if remains.fraction() < 0.5 {
                halfway = thirst;
            }
        });
        assert!(0.0 < halfway && halfway < 0.2, "gently at first, {halfway}");
        assert!(last > 0.95, "and with all it has, {last}");
    }

    #[test]
    fn warriors_and_the_leavings_stand_up_again() {
        for &kind in EnemyKind::ALL {
            let expected = match kind {
                EnemyKind::Warrior => Some(EnemyKind::Risen),
                EnemyKind::Leavings => Some(kind),
                _ => None,
            };
            assert_eq!(kind.rises_as(), expected, "{kind}");
        }
    }
}
