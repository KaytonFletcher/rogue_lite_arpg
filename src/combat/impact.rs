//! Hit-stop: a landed melee hit the player deals or takes freezes game time for a few frames so
//! the blow reads as weight, not as a blade passing through.

use std::time::Duration;

use bevy::prelude::*;

use crate::tuning::{LAST_KILL_SECONDS, LAST_KILL_SPEED};

/// A short freeze of [`Time<Virtual>`], counted in real time. While one runs, the schedule holds
/// the virtual clock still, the same way it does for the pause menu and a dev pause, so none of
/// them undoes another's pause.
#[derive(Resource, Default)]
pub struct HitStop {
    timer: Option<Timer>,
    /// Time runs slow once the freeze is over.
    slows_after: bool,
    slow: Option<Timer>,
}

impl HitStop {
    /// Asks for a freeze of `seconds` from the next frame on. One already running goes on for as
    /// long as the longer of the two would have, counted from its own start.
    pub fn request(&mut self, seconds: f32) {
        let timer = self
            .timer
            .get_or_insert_with(|| Timer::from_seconds(seconds, TimerMode::Once));
        timer.set_duration(timer.duration().max(Duration::from_secs_f32(seconds)));
    }

    /// Has the freeze end in a moment of slow motion.
    pub(super) fn slow_down_after(&mut self) {
        self.slows_after = true;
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
        if std::mem::take(&mut hit_stop.slows_after) {
            hit_stop.slow = Some(Timer::from_seconds(LAST_KILL_SECONDS, TimerMode::Once));
        }
    }
}

/// Runs game time at [`LAST_KILL_SPEED`] of its usual speed while a slow motion lasts.
pub(super) fn slow_time(
    real_time: Res<Time<Real>>,
    mut hit_stop: ResMut<HitStop>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut usual_speed: Local<Option<f32>>,
) {
    let is_slow = hit_stop
        .slow
        .as_mut()
        .is_some_and(|timer| !timer.tick(real_time.delta()).is_finished());
    if is_slow && usual_speed.is_none() {
        let speed = *usual_speed.insert(virtual_time.relative_speed());
        virtual_time.set_relative_speed(speed * LAST_KILL_SPEED);
    } else if !is_slow && let Some(speed) = usual_speed.take() {
        virtual_time.set_relative_speed(speed);
        hit_stop.slow = None;
    }
}
