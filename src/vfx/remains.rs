//! The dead coming back: the blood around a body crawls into it, more and faster as time runs
//! out, until it begins to stand up, out of a burst of earth.

use bevy::prelude::*;
use rand::RngExt;

use super::dust::dust_colors;
use super::particles::{Burst, Particles};
use super::specks::{Shape, Specks};
use super::stains::{Goes, Stains};
use crate::interval::Interval;
use crate::prelude::*;

/// What he stands up out of: earth thrown out along the ground, and clods.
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
/// The ground gives up what it drank before, too. By how hard it is drawn: threads a second, pixels
/// a second they come, how long they are, and how far off they start.
const COME_UP: (f32, f32) = (0.4, 30.0);
const SPEED: (f32, f32) = (20.0, 115.0);
const LONG: (f32, f32) = (5.0, 17.0);
const FROM: (f32, f32) = (26.0, 74.0);
/// How hard one has to draw for threads two pixels thick to be among them.
const THICK_FROM: f32 = 0.6;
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
    /// Pixels a second, halfway there, and how many pixels long it is.
    speed: f32,
    long: usize,
    is_thick: bool,
}

/// Its color by pairs of pixels from its head.
const TONES: [u32; 2] = [0xA6_0011, 0x6C_000D];

/// Every one there is.
#[derive(Resource, Default)]
pub(super) struct Threads(Vec<Thread>);

impl Threads {
    /// One on its way from `from` to somewhere under the body at `trunk`, drawn by so much
    /// `thirst`. It waits for so many pixels first.
    fn send(&mut self, from: Vec2, trunk: Vec2, thirst: f32, waits: f32) {
        let mut rng = rand::rng();
        let aside = Vec2::new(rng.random_range(-9.0..9.0), rng.random_range(-3.0..3.0));
        self.0.push(Thread {
            from,
            to: trunk + aside,
            seed: rng.random_range(0.0..6.0),
            come: -waits,
            speed: SPEED.0.lerp(SPEED.1, thirst) * rng.random_range(0.8..1.25),
            long: LONG.0.lerp(LONG.1, thirst) as usize,
            is_thick: thirst > THICK_FROM && rng.random::<f32>() < thirst * 0.35,
        });
    }

    /// What comes up out of the ground all round `trunk` in `delta_secs`, no farther off than
    /// `within`.
    fn come_up(&mut self, trunk: Vec2, thirst: f32, within: f32, delta_secs: f32) {
        let mut rng = rand::rng();
        let count = COME_UP.0.lerp(COME_UP.1, thirst) * delta_secs + rng.random::<f32>();
        for _ in 0..count as usize {
            let way = Vec2::from_angle(rng.random_range(0.0..std::f32::consts::TAU));
            let far = rng.random_range(FROM.0..FROM.0.lerp(FROM.1, thirst) + 8.0);
            if far > within {
                continue;
            }
            self.send(trunk + way * Vec2::new(1.0, 0.7) * far, trunk, thirst, 0.0);
        }
    }
}

/// How many come from one mark while it is drawn gently and once it isn't, and how far apart.
const THREADS: (usize, usize) = (1, 2);
const APART: f32 = 13.0;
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
        self.come - self.long as f32 > self.from.distance(self.to)
    }

    /// Goes on, and faster the nearer it is.
    fn crawl(&mut self, delta_secs: f32) {
        let near = (self.come / self.from.distance(self.to).max(1.0)).clamp(0.0, 1.0);
        self.come += self.speed * (0.6 + 0.8 * near) * delta_secs;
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
        // Nothing more once it begins to stand up, though the old body is still there for a moment.
        if reach > 0.0 && remains.seconds_left() > 0.0 {
            let thirst = remains.thirst();
            stains.let_go(trunk, reach, Goes::Back, now, |place| {
                let count = if thirst > THICK_FROM {
                    THREADS.1
                } else {
                    THREADS.0
                };
                for nth in 0..count {
                    threads.send(place, trunk, thirst, APART * nth as f32);
                }
            });
            // Only from as near as gets there before it stands up.
            let in_time = SPEED.0.lerp(SPEED.1, thirst) * remains.seconds_left();
            threads.come_up(trunk, thirst, in_time, time.delta_secs());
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
        thread.crawl(delta_secs);
        !thread.is_there()
    });
    for thread in &threads.0 {
        for back in 0..thread.long {
            if back >= COMES_APART.max(thread.long / 2) && back % 2 == 0 {
                continue;
            }
            if let Some(place) = thread.at(thread.come - back as f32) {
                let is_thick = thread.is_thick && back < thread.long / 3;
                let size = Vec2::splat(if is_thick { 2.0 } else { 1.0 });
                let color = Color::srgb_u32(TONES[(back / 2).min(1)]);
                specks.draw(place, size, THREAD_Z, color);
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
    mut shake: ResMut<CameraShake>,
    mut threads: ResMut<Threads>,
    ground: Ground,
    risers: Query<(&Transform, &Rising)>,
    player: Single<&Transform, With<Player>>,
) {
    let Ok((transform, rising)) = risers.get(added.entity) else {
        return;
    };
    if rising.waits() {
        return;
    }
    let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
    // It has all it gets.
    threads
        .0
        .retain(|thread| thread.to.distance(feet) > CALLS_WITHIN);
    let colors = dust_colors(ground.at(feet));
    particles.throw_colored(&POP, colors, feet, 0.0, Vec2::ZERO);
    particles.throw_colored(&THROWN_UP, colors, feet, 2.0, Vec2::ZERO);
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
            speed: 50.0,
            long: 11,
            is_thick: false,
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
