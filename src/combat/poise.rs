//! How firmly a fighter takes a blow. The shove and stagger themselves are [`KnockedBack`].

use avian2d::prelude::Mass;
use bevy::prelude::*;

use super::damage::Knockback;
use crate::prelude::*;
use crate::tuning::{
    COMMITTED_SHOVE, KILL_SHOVE, PROJECTILE_STAGGER_SECONDS, STAGGER_IMMUNITY_SECONDS,
};

/// How firmly a character stands, and until when it can't be staggered again. The default feels
/// every blow in full.
#[derive(Component, Clone, Copy, Debug)]
pub struct Poise {
    /// Fraction of a blow's knockback and stagger felt.
    flinch: f32,
    /// Game time until which blows only push, so a fast weapon can't hold anyone helpless.
    steady_until: f32,
}

impl Default for Poise {
    fn default() -> Self {
        Self {
            flinch: 1.0,
            steady_until: 0.0,
        }
    }
}

impl Poise {
    /// Feels only the fraction `flinch` of each blow.
    pub fn heavy(flinch: f32) -> Self {
        Self {
            flinch,
            ..Self::default()
        }
    }

    /// Takes a blow at game time `now` that would stagger for `stagger` seconds, and returns how
    /// long it does. Nothing staggers a fighter committed to a swing.
    fn take_blow(&mut self, stagger: f32, is_committed: bool, now: f32) -> f32 {
        if is_committed || now < self.steady_until {
            return 0.0;
        }
        let stagger = stagger * self.flinch;
        self.steady_until = now + stagger + STAGGER_IMMUNITY_SECONDS;
        stagger
    }
}

/// Shoves and staggers whoever was hurt. A blade brings its own [`Impact`]; anything else shoves by
/// its [`Knockback`] over the target's mass.
pub(super) fn on_damage_dealt_knockback(
    hit: On<DamageDealt>,
    mut commands: Commands,
    time: Res<Time<Virtual>>,
    knockbacks: Query<&Knockback>,
    mut fighters: Query<
        (
            &Mass,
            &mut Poise,
            &Health,
            Option<&KnockedBack>,
            Option<&Swing>,
        ),
        With<Kinematics>,
    >,
) {
    let Ok((mass, mut poise, health, knocked_back, swing)) = fighters.get_mut(hit.entity) else {
        return;
    };
    let source_knockback = hit
        .source_item
        .and_then(|source_item| knockbacks.get(source_item).ok());
    let (distance, stagger) = match (hit.impact, source_knockback) {
        (Some(impact), _) => (impact.knockback, impact.stagger),
        (None, Some(knockback)) => (knockback.0 / mass.0, PROJECTILE_STAGGER_SECONDS),
        (None, None) => return,
    };
    // The dead are thrown back whole, whatever they were doing and however firmly they stood.
    if health.is_dead() {
        commands.entity(hit.entity).try_insert(KnockedBack::new(
            hit.direction.unwrap_or_default(),
            distance * KILL_SHOVE,
            0.0,
        ));
        return;
    }
    let breaks = hit.impact.is_some_and(|impact| impact.breaks);
    let is_committed = swing.is_some_and(Swing::is_committed) && !breaks;
    let footing = if is_committed { COMMITTED_SHOVE } else { 1.0 };
    let distance = distance * poise.flinch * footing;
    if breaks {
        poise.steady_until = 0.0;
    }
    let stagger = poise.take_blow(stagger, is_committed, time.elapsed_secs());
    // A shove must not cut short the stagger still running.
    if stagger <= 0.0 && knocked_back.is_some_and(KnockedBack::is_staggered) {
        return;
    }
    // Out of a blow he was about to make he is thrown open.
    if swing.is_some() && stagger > 0.0 {
        commands
            .entity(hit.entity)
            .try_insert(ThrownOpen::new(stagger));
    }
    commands.entity(hit.entity).try_insert(KnockedBack::new(
        hit.direction.unwrap_or_default(),
        distance,
        stagger,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_blows_cannot_hold_a_fighter_helpless() {
        let mut poise = Poise::default();
        // A blow every 0.3 s for 3 s.
        let staggered: f32 = (0..10)
            .map(|blow| poise.take_blow(0.2, false, blow as f32 * 0.3))
            .sum();
        assert!(staggered >= 0.2, "the first blow staggers");
        assert!(staggered < 1.0, "helpless for {staggered} s of 3");
    }

    #[test]
    fn nothing_stops_a_committed_swing_and_a_heavy_fighter_feels_less() {
        let mut poise = Poise::heavy(0.4);
        assert_eq!(poise.take_blow(0.5, true, 0.0), 0.0, "it swings on");
        let stagger = poise.take_blow(0.5, false, 0.0);
        assert!((stagger - 0.2).abs() < 0.001, "staggered {stagger} s");
    }
}
