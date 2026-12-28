//! The dead coming back: bits of the infection rise off a body that stirs, and it stands up out of
//! a burst of them.

use bevy::prelude::*;

use super::dust::dust_colors;
use super::infection::{GREEN, PURPLE, Strays};
use super::particles::{Burst, Particles};
use super::specks::Shape;
use crate::interval::Interval;
use crate::prelude::*;

/// Jumps up off the body, hangs flickering and goes out.
static MOTE: Burst = Burst {
    count: 1,
    shapes: &[Shape::Dot],
    colors: &[GREEN, PURPLE, PURPLE, GREEN, PURPLE],
    seconds: Interval::new(0.3, 0.8),
    speed: Interval::new(0.0, 9.0),
    rise: Interval::new(18.0, 44.0),
    height: Interval::new(3.0, 11.0),
    scatter: 21.0,
    gravity: -10.0,
    ..Burst::NONE
};
/// What he stands up out of: dust thrown out along the ground, and a few specks.
static POP: Burst = Burst {
    count: 22,
    shapes: &[
        Shape::Cloud2,
        Shape::Puff1,
        Shape::Puff2,
        Shape::Wisp1,
        Shape::Wisp2,
    ],
    seconds: Interval::new(0.35, 0.65),
    speed: Interval::new(70.0, 150.0),
    rise: Interval::new(4.0, 18.0),
    start: 9.0,
    drag: 4.5,
    ..Burst::NONE
};
static SHOWER: Burst = Burst {
    count: 14,
    seconds: Interval::new(0.3, 0.8),
    speed: Interval::new(8.0, 80.0),
    rise: Interval::new(50.0, 170.0),
    scatter: 14.0,
    gravity: 130.0,
    ..MOTE
};
/// How many specks get away from it at once.
const STRAYS: usize = 8;
/// The jolt of it, in art pixels, for a player nearer than this.
const SHAKE: f32 = 3.5;
const SHAKE_SECONDS: f32 = 0.2;
const FELT_WITHIN: f32 = 180.0;

pub(super) fn stir(
    mut particles: ResMut<Particles>,
    mut strays: ResMut<Strays>,
    bodies: Query<(&Remains, &Corpse, &Transform)>,
) {
    for (remains, corpse, transform) in &bodies {
        let trunk = transform.translation.xy() + corpse.trunk();
        if remains.lets_out_mote() {
            particles.throw(&MOTE, trunk, 0.0, Vec2::ZERO);
        }
        if remains.lets_out_trail() {
            strays.let_go(trunk);
        }
    }
}

pub(super) fn on_rising(
    added: On<Add<Rising>>,
    mut particles: ResMut<Particles>,
    mut strays: ResMut<Strays>,
    mut shake: ResMut<CameraShake>,
    ground: Ground,
    risers: Query<&Transform>,
    player: Single<&Transform, With<Player>>,
) {
    if let Ok(transform) = risers.get(added.entity) {
        let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
        particles.throw_colored(&POP, dust_colors(ground.at(feet)), feet, 0.0, Vec2::ZERO);
        particles.throw(&SHOWER, feet, 4.0, Vec2::ZERO);
        for _ in 0..STRAYS {
            strays.let_go(feet);
        }
        let away = player.translation.xy().distance(transform.translation.xy());
        if away < FELT_WITHIN {
            shake.start(SHAKE, SHAKE_SECONDS);
        }
    }
}
