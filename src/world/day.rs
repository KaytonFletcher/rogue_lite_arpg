//! Day and night. The land is lit by the sky: cold before sunrise, warm as the sun comes up and
//! goes down, plain at noon, and at night so dark that little shows but what stands by a light.
//!
//! [`DayClock`] is the only clock of it. What burns is a light of its own (`map/props/life.rs`),
//! and so is whatever shines in a fight (`src/vfx/lights.rs`). The brighter of sky and light wins,
//! so a fire shows more and more as it gets dark, without anyone lighting it.

use bevy::prelude::*;
use bevy_firefly::prelude::FireflyConfig;

use crate::playtest::Playtest;
use crate::prelude::*;

/// Seconds of play from one midnight to the next.
const DAY_SECONDS: f32 = 600.0;
/// The hour a journey begins at.
const STARTS_AT: f32 = 9.0;

/// The light of the sky by the hour: how much is left of red, green and blue.
const SKY: [(f32, Vec3); 12] = [
    (0.0, NIGHT),
    (4.8, NIGHT),
    // First light, still cold, then the sun over the edge of the land.
    (5.9, Vec3::new(0.27, 0.23, 0.31)),
    (7.0, Vec3::new(0.94, 0.58, 0.37)),
    (8.6, Vec3::new(1.0, 0.87, 0.73)),
    (11.0, Vec3::ONE),
    (15.5, Vec3::new(1.0, 0.97, 0.9)),
    (17.5, Vec3::new(1.0, 0.75, 0.48)),
    // Red, then the last of it, violet.
    (18.7, Vec3::new(0.78, 0.38, 0.25)),
    (19.6, Vec3::new(0.27, 0.18, 0.28)),
    (20.8, NIGHT),
    (24.0, NIGHT),
];
const NIGHT: Vec3 = Vec3::new(0.03, 0.046, 0.1);

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<DayClock>().add_systems(
        Update,
        (pass_time, light_the_land)
            .chain()
            .in_set(VfxSystems::Select),
    );
}

/// The time of day.
#[derive(Resource, Clone, Copy, Debug)]
pub struct DayClock {
    hour: f32,
}

impl FromWorld for DayClock {
    fn from_world(world: &mut World) -> Self {
        let wanted = world
            .get_resource::<Playtest>()
            .and_then(|playtest| playtest.hour);
        Self {
            hour: wanted.unwrap_or(STARTS_AT),
        }
    }
}

impl DayClock {
    /// From 0 to 24.
    pub fn hour(self) -> f32 {
        self.hour
    }

    /// What is left of the light: 1 at noon.
    pub fn light(self) -> LinearRgba {
        let after = SKY
            .iter()
            .position(|(hour, _)| *hour > self.hour)
            .unwrap_or(SKY.len() - 1)
            .max(1);
        let ((from, before), (to, next)) = (SKY[after - 1], SKY[after]);
        let share = ((self.hour - from) / (to - from)).clamp(0.0, 1.0);
        let light = before.lerp(next, share * share * (3.0 - 2.0 * share));
        LinearRgba::rgb(light.x, light.y, light.z)
    }

    fn pass(&mut self, seconds: f32) {
        self.hour = (self.hour + seconds * 24.0 / DAY_SECONDS) % 24.0;
    }
}

fn pass_time(time: Res<Time>, playtest: Res<Playtest>, mut clock: ResMut<DayClock>) {
    clock.pass(time.delta_secs() * playtest.haste);
}

fn light_the_land(clock: Res<DayClock>, mut camera: Single<&mut FireflyConfig>) {
    camera.ambient_color = Color::LinearRgba(clock.light());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: f32) -> LinearRgba {
        DayClock { hour }.light()
    }

    #[test]
    fn the_sun_comes_up_and_goes_down_warm_and_the_night_is_cold() {
        for hour in [7.0, 17.5, 18.5] {
            assert!(at(hour).red > at(hour).blue * 1.6, "warm at {hour}");
        }
        for hour in [0.0, 3.0, 22.0, 23.9] {
            let sky = at(hour);
            assert!(sky.blue > sky.red * 2.0, "cold at {hour}");
            assert!(sky.green < 0.06, "and dark at {hour}");
        }
        assert!(at(12.0).blue > 0.95, "plain at noon");
    }

    #[test]
    fn the_light_never_jumps() {
        let mut clock = DayClock { hour: STARTS_AT };
        let mut last = clock.light();
        let frames = (DAY_SECONDS * 30.0) as usize;
        for _ in 0..frames {
            clock.pass(1.0 / 30.0);
            let now = clock.light();
            let step = (now.to_vec3() - last.to_vec3()).abs().max_element();
            assert!(step < 0.002, "{step} at {}", clock.hour());
            last = now;
        }
        assert!((clock.hour() - STARTS_AT).abs() < 0.1, "once round");
    }
}
