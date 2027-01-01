//! The dead coming back: the blood around a body crawls into it, and it stands up out of a burst of
//! earth.

use bevy::prelude::*;
use rand::RngExt;

use super::blood::{Filling, Mark};
use super::dust::dust_colors;
use super::particles::{Burst, Particles, Throw};
use super::specks::{Shape, Specks};
use super::stains::{Goes, Stains};
use crate::interval::Interval;
use crate::prelude::*;

/// What he stands up out of: earth thrown out along the ground, clods, and what he had soaked up.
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
static THROWN_UP: Burst = Burst {
    count: 12,
    shapes: &[Shape::Chip, Shape::Clod, Shape::Dot],
    seconds: Interval::new(0.5, 0.9),
    speed: Interval::new(20.0, 90.0),
    rise: Interval::new(80.0, 170.0),
    scatter: 12.0,
    gravity: 420.0,
    bounce: 0.2,
    ..Burst::NONE
};
static SHAKEN_OFF: Burst = Burst {
    count: 16,
    shapes: &[Shape::Clod, Shape::Dot],
    seconds: Interval::new(1.0, 1.1),
    speed: Interval::new(20.0, 100.0),
    rise: Interval::new(50.0, 130.0),
    scatter: 8.0,
    gravity: 430.0,
    leaves: Some(Mark::Drop),
    ..Burst::NONE
};
/// Slips off the cloth of a body every time it jerks.
static STIRRED: Burst = Burst {
    count: 3,
    shapes: &[Shape::Dot, Shape::Clod, Shape::Dot],
    seconds: Interval::new(0.25, 0.5),
    speed: Interval::new(10.0, 45.0),
    rise: Interval::new(20.0, 60.0),
    scatter: 18.0,
    gravity: 300.0,
    ..Burst::NONE
};
/// The jolt of it, in art pixels, for a player nearer than this.
const SHAKE: f32 = 3.5;
const SHAKE_SECONDS: f32 = 0.2;
const FELT_WITHIN: f32 = 180.0;

/// How far around a body its blood comes back from. It starts with the nearest.
const CALLS_WITHIN: f32 = 84.0;
/// Share of its time at which the grass round it begins to die.
const WITHERS_AT: f32 = 0.05;

/// A thread of blood on its way over the ground.
#[derive(Clone, Copy, Debug)]
struct Thread {
    from: Vec2,
    to: Vec2,
    seed: f32,
    /// Pixels it has come; negative while it waits.
    come: f32,
    kind: Kind,
}

/// Blood crawls in; once a body is at rest, light runs out the same ways.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Blood,
    Light,
}

impl Kind {
    /// Pixels a second.
    fn speed(self) -> f32 {
        match self {
            Self::Blood => 46.0,
            Self::Light => 92.0,
        }
    }

    /// The color of a pixel that many behind its head.
    fn color(self, back: usize) -> Color {
        let tones: [u32; 4] = match self {
            Self::Blood => [0xA6_0011, 0x6C_000D, 0x6C_000D, 0x6C_000D],
            Self::Light => [0xFF_F4CD, 0xE2_BF7B, 0xBF_924F, 0x9B_6830],
        };
        Color::srgb_u32(tones[(back / 2).min(3)])
    }
}

/// Every one there is.
#[derive(Resource, Default)]
pub(super) struct Threads(Vec<Thread>);

impl Threads {
    /// Sends light from `trunk` to where blood lay at `place`.
    pub fn run_out(&mut self, trunk: Vec2, place: Vec2) {
        for nth in 0..THREADS {
            self.0.push(Thread {
                from: trunk,
                to: place,
                seed: place.x * 0.7 + nth as f32,
                come: -APART * nth as f32,
                kind: Kind::Light,
            });
        }
    }
}

impl Threads {
    /// Blood that soaked into the ground long ago comes up out of it, all round `middle`.
    fn draw_in(&mut self, middle: Vec2) {
        let mut rng = rand::rng();
        for nth in 0..DRAWN_IN {
            let turn = (nth as f32 + rng.random_range(0.0..0.8)) / DRAWN_IN as f32;
            let way = Vec2::from_angle(turn * std::f32::consts::TAU) * Vec2::new(1.0, 0.7);
            self.0.push(Thread {
                from: middle + way * rng.random_range(38.0..84.0),
                to: middle + way * 6.0,
                seed: rng.random_range(0.0..6.0),
                come: rng.random_range(-14.0..0.0),
                kind: Kind::Blood,
            });
        }
    }
}
const DRAWN_IN: usize = 26;

/// How many come from one mark, and how far apart, and how long they are.
const THREADS: usize = 2;
const APART: f32 = 13.0;
const LONG: usize = 11;
/// Pixels of it after which every other one is missing.
const COMES_APART: usize = 5;
/// It ends that far from the middle of the body, underneath it.
const UNDER: f32 = 7.0;
/// Over the marks, under every shadow.
const THREAD_Z: f32 = 2.4;

impl Thread {
    /// The place `come` pixels on its way, winding a little.
    fn at(&self, come: f32) -> Option<Vec2> {
        let way = self.to - self.from;
        let far = way.length();
        if come < 0.0 || come > far - UNDER {
            return None;
        }
        let along = way / far;
        let wind =
            (come * 0.33 + self.seed).sin() * 1.7 + (come * 0.11 + self.seed * 3.0).sin() * 1.3;
        Some(self.from + along * come + along.perp() * wind)
    }

    fn is_there(&self) -> bool {
        self.come - LONG as f32 > self.from.distance(self.to)
    }
}

pub(super) fn call_back(
    time: Res<Time>,
    mut stains: ResMut<Stains>,
    mut threads: ResMut<Threads>,
    mut particles: ResMut<Particles>,
    ground: Ground,
    bodies: Query<(&Remains, &Corpse, &Transform)>,
) {
    let now = time.elapsed_secs_wrapped();
    let mut rng = rand::rng();
    for (remains, corpse, transform) in &bodies {
        let trunk = transform.translation.xy() + corpse.trunk();
        let reach = CALLS_WITHIN * remains.called_back();
        if reach > 0.0 {
            stains.let_go(trunk, reach, Goes::Back, now, |place| {
                for nth in 0..THREADS {
                    let aside = Vec2::new(rng.random_range(-9.0..9.0), rng.random_range(-3.0..3.0));
                    threads.0.push(Thread {
                        from: place,
                        to: trunk + aside,
                        seed: rng.random_range(0.0..6.0),
                        come: -APART * nth as f32,
                        kind: Kind::Blood,
                    });
                }
            });
        }
        if remains.passes(WITHERS_AT) && ground.at(trunk) == Footing::Grass {
            stains.wither(trunk, now);
        }
        if remains.jerk().is_some_and(|jerk| jerk.share < 0.12) && rng.random::<f32>() < 0.5 {
            let colors = dust_colors(ground.at(trunk));
            particles.throw_colored(&STIRRED, colors, trunk, 2.0, Vec2::ZERO);
        }
    }
}

pub(super) fn crawl(time: Res<Time>, mut threads: ResMut<Threads>, mut specks: ResMut<Specks>) {
    let delta_secs = time.delta_secs();
    threads.0.retain_mut(|thread| {
        thread.come += thread.kind.speed() * delta_secs;
        !thread.is_there()
    });
    for thread in &threads.0 {
        for back in 0..LONG {
            if back >= COMES_APART && back % 2 == 0 {
                continue;
            }
            if let Some(place) = thread.at(thread.come - back as f32) {
                specks.draw(place, Vec2::ONE, THREAD_Z, thread.kind.color(back));
            }
        }
    }
}

pub(super) fn clear_threads(mut threads: ResMut<Threads>) {
    threads.0.clear();
}

pub(super) fn on_rising(
    added: On<Add<Rising>>,
    mut particles: ResMut<Particles>,
    mut threads: ResMut<Threads>,
    mut shake: ResMut<CameraShake>,
    ground: Ground,
    risers: Query<(&Transform, &Rising, &EnemyKind)>,
    player: Single<&Transform, With<Player>>,
) {
    let Ok((transform, rising, kind)) = risers.get(added.entity) else {
        return;
    };
    if rising.waits() {
        return;
    }
    let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
    if *kind == EnemyKind::Leavings {
        threads.draw_in(feet);
    }
    let colors = dust_colors(ground.at(feet));
    particles.throw_colored(&POP, colors, feet, 0.0, Vec2::ZERO);
    particles.throw_colored(&THROWN_UP, colors, feet, 2.0, Vec2::ZERO);
    particles.spill(
        &SHAKEN_OFF,
        Filling::Blood,
        Throw {
            at: feet,
            height: 6.0,
            toward: Vec2::ZERO,
            amount: 1.0,
            force: 1.0,
        },
    );
    let away = player.translation.xy().distance(transform.translation.xy());
    if away < FELT_WITHIN {
        shake.start(SHAKE, SHAKE_SECONDS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_ends_under_the_body() {
        let mut thread = Thread {
            from: Vec2::new(60.0, 20.0),
            to: Vec2::ZERO,
            seed: 1.0,
            come: 0.0,
            kind: Kind::Blood,
        };
        assert!(thread.at(0.0).expect("starts").distance(thread.from) < 4.0);
        let mut last = thread.from;
        let mut steps = 0;
        while !thread.is_there() {
            if let Some(place) = thread.at(thread.come) {
                assert!(place.distance(last) < 3.0 || steps == 0, "no gaps");
                last = place;
            }
            thread.come += 1.0;
            steps += 1;
            assert!(steps < 200, "it gets there");
        }
        assert!(last.length() < UNDER + 4.0, "under it, {last}");
    }
}
