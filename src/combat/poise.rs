//! How firmly a fighter takes a blow. The shove and stagger themselves are [`KnockedBack`].

use avian2d::prelude::Mass;
use bevy::prelude::*;

use super::damage::Knockback;
use crate::prelude::*;
use crate::tuning::{PROJECTILE_STAGGER_SECONDS, STAGGER_IMMUNITY_SECONDS};

/// How firmly a character stands, and until when it can't be staggered again. The default feels
/// every blow in full.
#[derive(Component, Clone, Copy, Debug)]
pub struct Poise {
    /// Fraction of a blow's knockback and stagger felt.
    flinch: f32,
    /// Whether a swing in progress goes on through a blow.
    swings_through: bool,
    /// Game time until which blows only push, so a fast weapon can't hold anyone helpless.
    steady_until: f32,
}

impl Default for Poise {
    fn default() -> Self {
        Self {
            flinch: 1.0,
            swings_through: false,
            steady_until: 0.0,
        }
    }
}

impl Poise {
    /// Feels only the fraction `flinch` of each blow, and swings on through it.
    pub fn heavy(flinch: f32) -> Self {
        Self {
            flinch,
            swings_through: true,
            ..Self::default()
        }
    }

    /// Takes a blow at game time `now` that would stagger for `stagger` seconds, and returns how
    /// long it does.
    fn take_blow(&mut self, stagger: f32, is_swinging: bool, now: f32) -> f32 {
        if now < self.steady_until || (is_swinging && self.swings_through) {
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
    mut fighters: Query<(&Mass, &mut Poise, Option<&KnockedBack>, Has<Swing>), With<Kinematics>>,
) {
    let Ok((mass, mut poise, knocked_back, is_swinging)) = fighters.get_mut(hit.entity) else {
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
    let distance = distance * poise.flinch;
    let stagger = poise.take_blow(stagger, is_swinging, time.elapsed_secs());
    // A shove must not cut short the stagger still running.
    if stagger <= 0.0 && knocked_back.is_some_and(KnockedBack::is_staggered) {
        return;
    }
    commands.entity(hit.entity).try_insert(
        KnockedBack::new(hit.direction.unwrap_or_default(), distance).with_stagger(stagger),
    );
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
    fn a_heavy_fighter_swings_on_through_a_blow() {
        let mut poise = Poise::heavy(0.4);
        assert!(
            poise.take_blow(0.5, true, 0.0) <= 0.0,
            "nothing stops its swing"
        );
        let stagger = poise.take_blow(0.5, false, 0.0);
        assert!(
            (stagger - 0.2).abs() < 0.001,
            "between swings it feels less, {stagger} s"
        );
    }

    #[test]
    fn a_warrior_is_knocked_out_of_its_swing() {
        let mut poise = Poise::default();
        assert!(
            poise.take_blow(0.2, true, 0.0) > 0.0,
            "a solid blow interrupts"
        );
    }
}
