//! Tending, seen: light lifts off a body with every breath given to it. With the last it is at
//! rest: what it was full of goes into the ground, air rushes out over the grass, moss takes it,
//! and reeds grow where it lies.
//!
//! Gold is for this and nothing else in a fight.

use bevy::prelude::*;

use super::dust::dust_colors;
use super::particles::{Burst, Particles, about};
use super::remains::Threads;
use super::specks::{Shape, Specks};
use super::stains::{Goes, Stains};
use crate::interval::Interval;
use crate::prelude::*;

const GOLD: &[Color] = &[
    Color::srgb_u32(0xFF_F4CD),
    Color::srgb_u32(0xE2_BF7B),
    Color::srgb_u32(0xE2_BF7B),
    Color::srgb_u32(0xBF_924F),
    Color::srgb_u32(0x9B_6830),
];
/// Drifts up from under his hands.
static LIFTS: Burst = Burst {
    count: 1,
    shapes: &[Shape::Dot, Shape::Clod, Shape::Dot, Shape::Dot],
    colors: GOLD,
    seconds: Interval::new(0.5, 1.1),
    speed: Interval::new(0.0, 7.0),
    rise: Interval::new(16.0, 38.0),
    height: Interval::new(3.0, 8.0),
    scatter: 11.0,
    gravity: -14.0,
    ..Burst::NONE
};
/// How many a second at the start and at the end of a breath.
const LIFT: (f32, f32) = (6.0, 34.0);
/// With every whole breath.
static BREATH: Burst = Burst {
    count: 9,
    shapes: &[Shape::Glint2, Shape::Clod, Shape::Dot, Shape::Dot],
    seconds: Interval::new(0.35, 0.75),
    speed: Interval::new(20.0, 55.0),
    rise: Interval::new(18.0, 60.0),
    scatter: 6.0,
    drag: 3.0,
    ..LIFTS
};
/// With the last.
static SET_FREE: Burst = Burst {
    count: 30,
    shapes: &[
        Shape::Glint1,
        Shape::Glint2,
        Shape::Clod,
        Shape::Dot,
        Shape::Dot,
    ],
    seconds: Interval::new(0.7, 1.9),
    speed: Interval::new(2.0, 16.0),
    rise: Interval::new(26.0, 96.0),
    scatter: 15.0,
    gravity: 6.0,
    ..LIFTS
};
static GOLDEN_RING: Burst = Burst {
    count: 30,
    shapes: &[Shape::Clod, Shape::Dot, Shape::Dot],
    seconds: Interval::new(0.38, 0.5),
    speed: Interval::new(300.0, 320.0),
    start: 8.0,
    drag: 4.2,
    rise: about(0.0),
    height: about(1.0),
    scatter: 0.0,
    gravity: 0.0,
    ..LIFTS
};
/// The air of it over the ground.
static OUTWARD: Burst = Burst {
    count: 26,
    shapes: &[Shape::Puff2, Shape::Puff3, Shape::Wisp1, Shape::Wisp2],
    seconds: Interval::new(0.35, 0.6),
    speed: Interval::new(210.0, 290.0),
    rise: Interval::new(2.0, 12.0),
    start: 12.0,
    drag: 4.0,
    ..Burst::NONE
};
static BENT_GRASS: Burst = Burst {
    count: 26,
    shapes: &[Shape::Blade, Shape::Dot],
    colors: &[Color::srgb_u32(0x88_804F), Color::srgb_u32(0x63_6438)],
    seconds: Interval::new(0.35, 0.7),
    speed: Interval::new(60.0, 230.0),
    rise: Interval::new(30.0, 90.0),
    start: 14.0,
    gravity: 230.0,
    drag: 2.0,
    ..Burst::NONE
};
/// How far around it the blood goes into the ground.
const DRINKS_WITHIN: f32 = 62.0;

/// Light under the hands of whoever kneels.
pub(super) fn lift_off(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    tending: Query<&Tending>,
    bodies: Query<(&Corpse, &Transform)>,
) {
    for tending in &tending {
        let Ok((corpse, transform)) = bodies.get(tending.body) else {
            continue;
        };
        let rate = LIFT.0.lerp(LIFT.1, tending.breath());
        if rand::random::<f32>() < rate * time.delta_secs() {
            let trunk = transform.translation.xy() + corpse.trunk();
            particles.throw(&LIFTS, trunk, 0.0, Vec2::ZERO);
        }
    }
}

pub(super) fn on_breath(
    breath: On<Breathed>,
    mut particles: ResMut<Particles>,
    bodies: Query<(&Corpse, &Transform)>,
) {
    if let Ok((corpse, transform)) = bodies.get(breath.entity) {
        let trunk = transform.translation.xy() + corpse.trunk();
        particles.throw(&BREATH, trunk, 4.0, Vec2::ZERO);
    }
}

pub(super) fn on_at_rest(
    rest: On<Add<AtRest>>,
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut stains: ResMut<Stains>,
    mut threads: ResMut<Threads>,
    ground: Ground,
    bodies: Query<(&Corpse, &Transform)>,
) {
    let Ok((corpse, transform)) = bodies.get(rest.entity) else {
        return;
    };
    let trunk = transform.translation.xy() + corpse.trunk();
    let footing = ground.at(trunk);
    particles.throw(&SET_FREE, trunk, 0.0, Vec2::ZERO);
    particles.throw(&GOLDEN_RING, trunk, 0.0, Vec2::ZERO);
    particles.throw_colored(&OUTWARD, dust_colors(footing), trunk, 0.0, Vec2::ZERO);
    if footing == Footing::Grass {
        particles.throw(&BENT_GRASS, trunk, 0.0, Vec2::ZERO);
    }
    let now = time.elapsed_secs_wrapped();
    stains.let_go(trunk, DRINKS_WITHIN, Goes::IntoTheGround, now, |place| {
        threads.run_out(trunk, place);
    });
}

/// What grows over one at rest.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moss {
    /// How high it has grown on him, in pixels.
    pub height: f32,
}

impl Moss {
    pub const TONES: [u32; 4] = [0x21_2F17, 0x3D_4A29, 0x63_6438, 0x88_804F];

    /// After `age` seconds at rest. In whole pixels, since every change is drawn anew.
    pub fn after(age: f32) -> Self {
        let share = ((age - 0.5) / 3.5).clamp(0.0, 1.0);
        Self {
            height: (share * 11.0).round(),
        }
    }
}

/// A reed: where it stands, seen from the trunk, how high it gets, and when it starts, in seconds.
const REEDS: [(Vec2, f32, f32); 4] = [
    (Vec2::new(-9.0, 3.0), 15.0, 0.7),
    (Vec2::new(-5.0, 5.0), 21.0, 0.9),
    (Vec2::new(-1.0, 4.0), 12.0, 1.3),
    (Vec2::new(11.0, 4.0), 16.0, 1.1),
];
const GROWS: f32 = 13.0;
const STEM: Color = Color::srgb_u32(0x88_804F);
const STEM_LIGHT: Color = Color::srgb_u32(0xAF_9D6C);
const SEED: Color = Color::srgb_u32(0xE2_BF7B);

/// Reeds with a seed at the tip, bending in the wind.
pub(super) fn grow_reeds(
    time: Res<Time>,
    map: Res<TileToWorld>,
    mut specks: ResMut<Specks>,
    bodies: Query<(&AtRest, &Corpse, &Transform)>,
) {
    let map_height = map.world_size().y;
    let clock = time.elapsed_secs_wrapped();
    for (at_rest, corpse, transform) in &bodies {
        let trunk = (transform.translation.xy() + corpse.trunk()).round();
        for (nth, (place, most, starts)) in REEDS.iter().enumerate() {
            let high = ((at_rest.age - starts) * GROWS).clamp(0.0, *most);
            let root = trunk + *place;
            let depth = ZLayer::OnGround.z() - YSort::sort_depth(root.y, map_height);
            let wind = (clock * 1.3 + root.x * 0.05 + nth as f32).sin() * 1.6;
            for step in 0..high as i32 {
                let up = step as f32;
                let bend = (wind * (up / most).powi(2)).round();
                let color = if step % 5 == 4 { STEM_LIGHT } else { STEM };
                specks.draw(root + Vec2::new(bend, up), Vec2::ONE, depth, color);
            }
            if high >= *most {
                let tip = root + Vec2::new(wind.round(), *most);
                specks.draw(tip, Vec2::new(1.0, 3.0), depth, SEED);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::RELEASE_RANGE;

    #[test]
    fn moss_grows_over_him_and_stops() {
        assert_eq!(Moss::after(0.0).height, 0.0);
        assert!(Moss::after(2.0).height < Moss::after(4.0).height);
        assert_eq!(Moss::after(9.0).height, Moss::after(90.0).height);
    }

    #[test]
    fn the_ring_goes_about_as_far_as_the_shove() {
        // Drag takes this share of its speed over the ground per second.
        let far = GOLDEN_RING.start + GOLDEN_RING.speed.max() / GOLDEN_RING.drag;
        assert!((far - RELEASE_RANGE).abs() < 12.0, "{far}");
    }
}
