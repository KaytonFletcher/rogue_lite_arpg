//! The dead coming back: bits of the infection rise off a body that stirs, and it stands up out of
//! a burst of them.

use bevy::prelude::*;

use super::infection::{ACID, DEEP_PURPLE, GREEN, PURPLE};
use super::particles::{Burst, Particles};
use super::specks::Shape;
use crate::interval::Interval;
use crate::prelude::*;

/// Jumps up off the body, hangs flickering and goes out.
static MOTE: Burst = Burst {
    count: 1,
    shapes: &[Shape::Chip, Shape::Clod, Shape::Clod, Shape::Dot],
    colors: &[GREEN, PURPLE, PURPLE, GREEN, PURPLE, DEEP_PURPLE],
    seconds: Interval::new(0.6, 1.3),
    speed: Interval::new(0.0, 9.0),
    rise: Interval::new(22.0, 48.0),
    height: Interval::new(3.0, 11.0),
    scatter: 21.0,
    gravity: -10.0,
    ..Burst::NONE
};
/// The burst he stands up in: a ring of bits along the ground, and what shoots up.
static POP: Burst = Burst {
    count: 44,
    shapes: &[
        Shape::Chip,
        Shape::Streak,
        Shape::Clod,
        Shape::Clod,
        Shape::Dot,
    ],
    colors: &[ACID, GREEN, PURPLE, PURPLE, DEEP_PURPLE],
    seconds: Interval::new(0.3, 0.75),
    speed: Interval::new(90.0, 300.0),
    rise: Interval::new(0.0, 30.0),
    start: 8.0,
    drag: 6.0,
    ..Burst::NONE
};
static SHOWER: Burst = Burst {
    count: 40,
    seconds: Interval::new(0.5, 1.2),
    speed: Interval::new(8.0, 70.0),
    rise: Interval::new(60.0, 190.0),
    scatter: 14.0,
    gravity: 130.0,
    ..MOTE
};
/// The jolt of it, in art pixels, for a player nearer than this.
const SHAKE: f32 = 3.5;
const SHAKE_SECONDS: f32 = 0.2;
const FELT_WITHIN: f32 = 180.0;

pub(super) fn stir(
    mut particles: ResMut<Particles>,
    bodies: Query<(&Remains, &Corpse, &Transform)>,
) {
    for (remains, corpse, transform) in &bodies {
        if remains.lets_out_mote() {
            let trunk = transform.translation.xy() + corpse.trunk();
            particles.throw(&MOTE, trunk, 0.0, Vec2::ZERO);
        }
    }
}

pub(super) fn on_rising(
    added: On<Add<Rising>>,
    mut particles: ResMut<Particles>,
    mut shake: ResMut<CameraShake>,
    risers: Query<&Transform>,
    player: Single<&Transform, With<Player>>,
) {
    if let Ok(transform) = risers.get(added.entity) {
        let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
        particles.throw(&POP, feet, 0.0, Vec2::ZERO);
        particles.throw(&SHOWER, feet, 4.0, Vec2::ZERO);
        let away = player.translation.xy().distance(transform.translation.xy());
        if away < FELT_WITHIN {
            shake.start(SHAKE, SHAKE_SECONDS);
        }
    }
}
