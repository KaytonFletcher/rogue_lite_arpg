//! Hit-stop: a landed player melee hit freezes game time for a few frames so
//! the blow reads as weight, not as a blade passing through.

use std::time::Duration;

use bevy::prelude::*;

/// How long game time stays frozen after a landed hit.
const HIT_STOP: Duration = Duration::from_millis(70);

/// A short freeze of [`Time<Virtual>`], counted in real time. While one runs, the schedule holds
/// the virtual clock still, the same way it does for the pause menu and a dev pause, so none of
/// them undoes another's pause.
#[derive(Resource, Default)]
pub struct HitStop {
    timer: Option<Timer>,
}

impl HitStop {
    /// Asks for a freeze from the next frame on; a freeze already running is not extended.
    pub fn request(&mut self) {
        self.timer
            .get_or_insert_with(|| Timer::new(HIT_STOP, TimerMode::Once));
    }

    /// Whether game time is frozen, or will be on the next frame.
    pub fn is_active(&self) -> bool {
        self.timer.is_some()
    }
}

/// Counts down a running freeze in real time.
pub(super) fn tick_hit_stop(real_time: Res<Time<Real>>, mut hit_stop: ResMut<HitStop>) {
    let Some(timer) = hit_stop.timer.as_mut() else {
        return;
    };
    if timer.tick(real_time.delta()).is_finished() {
        hit_stop.timer = None;
    }
}
