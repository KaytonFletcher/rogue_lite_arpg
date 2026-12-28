//! The dead coming back: dark motes rise off a body that stirs, and it stands up out of a burst of
//! them.

use bevy::prelude::*;

use super::particles::{Burst, Particles};
use super::specks::Shape;
use crate::interval::Interval;
use crate::prelude::*;

const GRAVE: &[Color] = &[
    Color::srgb_u32(0x79_5E7F),
    Color::srgb_u32(0x57_3D5D),
    Color::srgb_u32(0x33_223E),
];

/// Drifts up off the body and goes out.
static MOTE: Burst = Burst {
    count: 1,
    shapes: &[Shape::Clod, Shape::Clod, Shape::Dot],
    colors: GRAVE,
    seconds: Interval::new(0.5, 1.0),
    speed: Interval::new(0.0, 7.0),
    rise: Interval::new(16.0, 34.0),
    height: Interval::new(2.0, 9.0),
    scatter: 15.0,
    gravity: -14.0,
    ..Burst::NONE
};
/// The burst he stands up in: a ring along the ground, and what shoots up.
static POP: Burst = Burst {
    count: 16,
    shapes: &[
        Shape::Cloud1,
        Shape::Puff1,
        Shape::Puff2,
        Shape::Wisp1,
        Shape::Wisp2,
    ],
    colors: &[
        Color::srgb_u32(0x57_3D5D),
        Color::srgb_u32(0x33_223E),
        Color::srgb_u32(0x20_1A21),
    ],
    seconds: Interval::new(0.35, 0.6),
    speed: Interval::new(45.0, 95.0),
    rise: Interval::new(4.0, 16.0),
    start: 8.0,
    drag: 4.5,
    ..Burst::NONE
};
static SHOWER: Burst = Burst {
    count: 14,
    seconds: Interval::new(0.4, 0.9),
    speed: Interval::new(5.0, 40.0),
    rise: Interval::new(50.0, 120.0),
    scatter: 12.0,
    gravity: 90.0,
    ..MOTE
};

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
    risers: Query<&Transform>,
) {
    if let Ok(transform) = risers.get(added.entity) {
        let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
        particles.throw(&POP, feet, 0.0, Vec2::ZERO);
        particles.throw(&SHOWER, feet, 4.0, Vec2::ZERO);
    }
}
