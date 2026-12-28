//! The dead coming back: dark motes rise off a body that stirs, and it stands up out of a burst of
//! them.

use bevy::prelude::*;

use super::particles::{Burst, Particles};
use super::specks::Shape;
use crate::interval::Interval;
use crate::prelude::*;

const GRAVE: &[Color] = &[
    Color::srgb_u32(0x79_5E7F),
    Color::srgb_u32(0x79_5E7F),
    Color::srgb_u32(0x57_3D5D),
    Color::srgb_u32(0x33_223E),
];

/// Drifts up off the body and goes out.
static MOTE: Burst = Burst {
    count: 1,
    shapes: &[Shape::Chip, Shape::Clod, Shape::Clod, Shape::Dot],
    colors: GRAVE,
    seconds: Interval::new(0.7, 1.4),
    speed: Interval::new(0.0, 9.0),
    rise: Interval::new(22.0, 44.0),
    height: Interval::new(3.0, 11.0),
    scatter: 21.0,
    gravity: -10.0,
    ..Burst::NONE
};
/// The burst he stands up in: a ring along the ground, and what shoots up.
static POP: Burst = Burst {
    count: 30,
    shapes: &[
        Shape::Cloud1,
        Shape::Cloud1,
        Shape::Cloud2,
        Shape::Puff1,
        Shape::Puff2,
        Shape::Wisp1,
        Shape::Wisp2,
    ],
    colors: &[
        Color::srgb_u32(0x79_5E7F),
        Color::srgb_u32(0x57_3D5D),
        Color::srgb_u32(0x33_223E),
        Color::srgb_u32(0x20_1A21),
    ],
    seconds: Interval::new(0.45, 0.8),
    speed: Interval::new(70.0, 170.0),
    rise: Interval::new(6.0, 26.0),
    start: 9.0,
    drag: 4.5,
    ..Burst::NONE
};
static SHOWER: Burst = Burst {
    count: 34,
    seconds: Interval::new(0.5, 1.1),
    speed: Interval::new(8.0, 70.0),
    rise: Interval::new(60.0, 170.0),
    scatter: 14.0,
    gravity: 130.0,
    ..MOTE
};
/// The jolt of it, in art pixels, for a player nearer than this.
const SHAKE: f32 = 2.5;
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
