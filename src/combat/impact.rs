//! Hit-stop: a landed player melee hit freezes game time for a few frames so
//! the blow reads as weight, not as a blade passing through.

use std::time::Duration;

use bevy::prelude::*;

/// How long game time stays frozen after a landed hit.
const HIT_STOP: Duration = Duration::from_millis(70);

/// Requests and runs a short freeze of [`Time<Virtual>`], counted in real
/// time. Only a pause this resource started is undone, so a dev pause (F5)
/// taken during a freeze stays in place.
#[derive(Resource, Default)]
pub struct HitStop {
    requested: bool,
    timer: Option<Timer>,
    paused_here: bool,
}

impl HitStop {
    /// Asks for a freeze; a freeze already running is not extended.
    pub fn request(&mut self) {
        self.requested = true;
    }
}

/// Runs in `PostUpdate`, where writing `Time<Virtual>` doesn't race the
/// `Update` systems that read it.
pub(super) fn apply_hit_stop(
    real_time: Res<Time<Real>>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut hit_stop: ResMut<HitStop>,
) {
    if std::mem::take(&mut hit_stop.requested) && hit_stop.timer.is_none() {
        if !virtual_time.is_paused() {
            virtual_time.pause();
            hit_stop.paused_here = true;
        }
        hit_stop.timer = Some(Timer::new(HIT_STOP, TimerMode::Once));
        return;
    }

    let Some(timer) = hit_stop.timer.as_mut() else {
        return;
    };
    if timer.tick(real_time.delta()).is_finished() {
        if std::mem::take(&mut hit_stop.paused_here) && virtual_time.is_paused() {
            virtual_time.unpause();
        }
        hit_stop.timer = None;
    }
}
