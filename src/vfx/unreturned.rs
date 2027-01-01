//! What the dead come back with: the blood that was lost, which crawls back into them and stands
//! high in a Risen. And the stillness before they move.
//!
//! How that shows on the body is decided here, handed over by `flesh.rs` and drawn by `flesh.wesl`.

use bevy::prelude::*;

use crate::prelude::*;

/// What soaks into a body, from dark to its glint.
pub(super) const BLOOD: [u32; 4] = [0x27_0D0A, 0x4E_0009, 0x6C_000D, 0xA6_0011];
/// How high it stands in one on his feet, in pixels, and how much farther it climbs as he draws his
/// sword back.
const STANDS: f32 = 12.0;
const CLIMBS: f32 = 15.0;

/// How it shows on a body.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Symptoms {
    /// How far the back of one on the ground is arched, in whole pixels, y down.
    pub arch: f32,
    /// How high the blood it takes back has soaked, in pixels.
    pub soaked: f32,
}

/// What a body is doing, as far as it matters here.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Condition<'a> {
    pub kind: Option<&'a EnemyKind>,
    pub corpse: Option<&'a Corpse>,
    pub remains: Option<&'a Remains>,
    pub swing: Option<&'a Swing>,
    pub rising: Option<&'a Rising>,
}

/// How high it soaks into a body on the ground.
const LYING: f32 = 13.0;
/// How far the back of one is arched by a jerk, and how much farther by every next, in pixels.
const ARCH: (f32, f32) = (2.6, 0.55);
const MOST_ARCH: f32 = 9.0;
/// Seconds after his last fall in which the blood has run out of a Risen.
const RUNS_OUT: f32 = 0.8;

impl Symptoms {
    /// Those of a body in `condition`.
    pub fn of(condition: Condition<'_>) -> Self {
        if let Some(remains) = condition.remains {
            return Self::lying(remains);
        }
        if condition.kind != Some(&EnemyKind::Risen) {
            return Self::default();
        }
        let mut soaked = STANDS;
        if let Some(corpse) = condition.corpse {
            soaked *= 1.0 - (corpse.age() / RUNS_OUT).min(1.0);
        } else if let Some(rising) = condition.rising {
            soaked *= 2.0 - rising.share();
        } else if let Some(swing) = condition.swing
            && swing.wound_up() < 1.0
        {
            // It climbs as he draws back.
            soaked += CLIMBS * (swing.wound_up() / swing.still_from()).min(1.0);
        }
        Self { arch: 0.0, soaked }
    }

    fn lying(remains: &Remains) -> Self {
        let arch = remains.jerk().map_or(0.0, |jerk| {
            let arch = (ARCH.0 + ARCH.1 * jerk.nth as f32).min(MOST_ARCH);
            -(arch * (jerk.share * std::f32::consts::PI).sin()).round()
        });
        Self {
            arch,
            soaked: LYING * remains.called_back(),
        }
    }
}

/// The wind stops around whoever is about to strike, to stand up or to give the alarm, and is let
/// go when he does.
pub(super) fn hold_the_wind(
    time: Res<Time<Virtual>>,
    mut hush: ResMut<Hush>,
    swinging: Query<(&EnemyKind, &Swing, &Transform)>,
    lying: Query<(&Remains, &Transform)>,
    waking: Query<(&Alerted, &Transform)>,
) {
    let now = time.elapsed_secs();
    for (alerted, transform) in &waking {
        if alerted.holds_breath(now) {
            hush.hold(transform.translation.xy());
        }
    }
    for (kind, swing, transform) in &swinging {
        let wound_up = swing.wound_up();
        let is_dead = matches!(kind, EnemyKind::Risen | EnemyKind::Leavings);
        if is_dead && wound_up < 1.0 && wound_up >= swing.still_from() {
            hush.hold(transform.translation.xy());
        }
    }
    for (remains, transform) in &lying {
        if remains.is_held() {
            hush.hold(transform.translation.xy());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::RISEN_SWORD;

    #[test]
    fn only_the_dead_show_it() {
        for kind in EnemyKind::ALL {
            let condition = Condition {
                kind: Some(kind),
                ..default()
            };
            let shows = Symptoms::of(condition) != Symptoms::default();
            assert_eq!(shows, *kind == EnemyKind::Risen, "{kind}");
        }
        let player = Symptoms::of(Condition::default());
        assert_eq!(player, Symptoms::default(), "nor does the player");
    }

    #[test]
    fn he_goes_still_before_every_blow() {
        for (index, blow) in RISEN_SWORD.iter().enumerate() {
            let facing = FacingDirection::Down;
            let swing = Swing::new(
                blow,
                index,
                Entity::PLACEHOLDER,
                facing,
                facing.to_vec2(),
                1.0,
            );
            let still = (1.0 - swing.still_from()) * blow.start_of(blow.strike[0].0);
            assert!(still > 0.2, "long enough to see, {still} s");
        }
    }
}
