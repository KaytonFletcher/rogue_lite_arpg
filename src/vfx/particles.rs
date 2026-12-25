//! One small particle system for everything that flies, puffs, drips or glows for a moment.
//!
//! A [`Burst`] describes a handful of particles; [`Particles::throw`] sends one off. A particle has
//! a place on the ground and a height over it, so it falls, bounces and comes to rest where its
//! shadow would be, and sorts by that place like everyone standing there. It is always one of the
//! tiny [`Shape`]s in one flat color on whole art pixels, and it fades by getting smaller or
//! thinner, never by turning see-through.
//!
//! The particles live in a fixed ring of [`CAPACITY`]; when it is full the oldest make room. One
//! that leaves a [`Mark`] ends where it lands, and `blood.rs` picks it up from
//! [`Particles::landed`].

use bevy::prelude::*;
use rand::{Rng, RngExt};

use super::blood::{Filling, Mark};
use super::specks::{Shape, Specks};
use crate::interval::Interval;
use crate::prelude::*;

/// Most particles in the air or on the ground at once.
pub const CAPACITY: usize = 480;
/// Longest step a particle takes in one frame, so a hitch doesn't fling them.
const LONGEST_STEP: f32 = 0.05;
/// How much of a sideways burst shows up and down the screen: the ground is seen at a slant.
const GROUND_SLANT: f32 = 0.6;
/// Falling slower than this, a particle stays down.
const SETTLE_SPEED: f32 = 24.0;

/// A handful of particles thrown at once. Fields left out come from [`Burst::NONE`].
#[derive(Debug)]
pub struct Burst {
    pub count: u8,
    /// What a particle looks like over its life, in equal parts.
    pub shapes: &'static [Shape],
    /// Its color over its life, in equal parts.
    pub colors: &'static [Color],
    /// How long it lasts.
    pub seconds: Interval,
    /// Speed over the ground when thrown.
    pub speed: Interval,
    /// Degrees either way from the direction of the throw. A throw without a direction goes all
    /// around along the ground.
    pub spread: f32,
    /// Speed upward when thrown.
    pub rise: Interval,
    /// Height it starts at, over the height of the throw.
    pub height: Interval,
    /// Distance from the place of the throw it may start at.
    pub scatter: f32,
    /// Distance it starts at on its way, so a throw all around opens as a ring.
    pub start: f32,
    /// Pull downward; negative for smoke and embers.
    pub gravity: f32,
    /// Share of its speed over the ground it loses, per second.
    pub drag: f32,
    /// Share of its speed kept when it hits the ground. Without any it stays where it lands.
    pub bounce: f32,
    /// What stays on the ground where it comes to rest.
    pub leaves: Option<Mark>,
}

/// A range a constant can use for "always `value`".
pub const fn about(value: f32) -> Interval {
    Interval::new(value, value + 0.01)
}

impl Burst {
    pub const NONE: Self = Self {
        count: 0,
        shapes: &[Shape::Dot],
        colors: &[Color::WHITE],
        seconds: about(0.3),
        speed: about(0.0),
        spread: 0.0,
        rise: about(0.0),
        height: about(0.0),
        scatter: 0.0,
        start: 0.0,
        gravity: 0.0,
        drag: 0.0,
        bounce: 0.0,
        leaves: None,
    };
}

/// How a burst is thrown.
#[derive(Clone, Copy, Debug)]
pub struct Throw {
    /// The place on the ground it is thrown from, and the height over it.
    pub at: Vec2,
    pub height: f32,
    /// Which way; all around if zero.
    pub toward: Vec2,
    /// How many times its particles, and how many times as fast.
    pub amount: f32,
    pub force: f32,
}

/// A particle that came to rest and leaves something there.
#[derive(Clone, Copy, Debug)]
pub(super) struct Landed {
    pub place: Vec2,
    /// Its speed over the ground as it hit.
    pub drift: Vec2,
    pub mark: Mark,
    pub filling: Filling,
}

#[derive(Clone, Copy, Debug)]
struct Particle {
    burst: &'static Burst,
    colors: &'static [Color],
    filling: Filling,
    /// Where on the ground it is, or is over.
    ground: Vec2,
    height: f32,
    drift: Vec2,
    rise: f32,
    age: f32,
    seconds: f32,
}

/// The item of `steps` shown after `share` of a life.
fn step_at<T: Copy>(steps: &[T], share: f32) -> T {
    steps[((share * steps.len() as f32) as usize).min(steps.len() - 1)]
}

impl Particle {
    fn new(
        burst: &'static Burst,
        colors: &'static [Color],
        filling: Filling,
        throw: Throw,
        rng: &mut impl Rng,
    ) -> Self {
        let Throw {
            at,
            height,
            toward,
            force,
            ..
        } = throw;
        let mut roll = |range: Interval| rng.random_range(range.min()..range.max());
        let speed = roll(burst.speed) * force;
        let seconds = roll(burst.seconds);
        let rise = roll(burst.rise) * force;
        let height = height + roll(burst.height);
        let around = Vec2::from_angle(rng.random_range(0.0..std::f32::consts::TAU))
            * Vec2::new(1.0, GROUND_SLANT);
        let way = toward.try_normalize().map_or(around, |toward| {
            let turn = rng.random_range(-1.0..=1.0) * burst.spread.to_radians();
            Vec2::from_angle(turn).rotate(toward)
        });
        let scatter = Vec2::from_angle(rng.random_range(0.0..std::f32::consts::TAU))
            * Vec2::new(1.0, GROUND_SLANT)
            * rng.random_range(0.0..=1.0)
            * burst.scatter;
        Self {
            burst,
            colors,
            filling,
            ground: at + scatter + way * burst.start,
            height,
            drift: way * speed,
            rise,
            age: 0.0,
            seconds,
        }
    }

    /// Moves on by `delta_secs`; false once its life is over.
    fn advance(&mut self, delta_secs: f32) -> bool {
        self.age += delta_secs;
        self.rise -= self.burst.gravity * delta_secs;
        self.height += self.rise * delta_secs;
        self.ground += self.drift * delta_secs;
        self.drift *= (-self.burst.drag * delta_secs).exp();
        if self.height < 0.0 {
            self.height = 0.0;
            let bounced = -self.rise * self.burst.bounce;
            let settles = bounced < SETTLE_SPEED;
            self.rise = if settles { 0.0 } else { bounced };
            self.drift *= if settles { 0.0 } else { self.burst.bounce };
        }
        self.age < self.seconds
    }

    /// What it leaves behind if it has just come to rest, having flown at `drift`.
    fn landed(&self, drift: Vec2) -> Option<Landed> {
        let rests = self.height <= 0.0 && self.rise <= 0.0;
        self.burst.leaves.filter(|_| rests).map(|mark| Landed {
            place: self.ground,
            drift,
            mark,
            filling: self.filling,
        })
    }

    fn shape(&self) -> Shape {
        step_at(self.burst.shapes, self.age / self.seconds)
    }

    fn color(&self) -> Color {
        step_at(self.colors, self.age / self.seconds)
    }
}

/// Every particle there is. Anything that has it can throw a [`Burst`].
#[derive(Resource)]
pub struct Particles {
    ring: Vec<Option<Particle>>,
    next: usize,
    /// What came to rest this frame and leaves a mark.
    pub(super) landed: Vec<Landed>,
}

impl Default for Particles {
    fn default() -> Self {
        Self {
            ring: vec![None; CAPACITY],
            next: 0,
            landed: Vec::new(),
        }
    }
}

impl Particles {
    /// Throws `burst` from `height` over the ground at `at`, in the direction `toward`, or all
    /// around if that is zero.
    pub fn throw(&mut self, burst: &'static Burst, at: Vec2, height: f32, toward: Vec2) {
        self.throw_colored(burst, burst.colors, at, height, toward);
    }

    /// The same burst in other colors, such as the ground's.
    pub fn throw_colored(
        &mut self,
        burst: &'static Burst,
        colors: &'static [Color],
        at: Vec2,
        height: f32,
        toward: Vec2,
    ) {
        let throw = Throw {
            at,
            height,
            toward,
            amount: 1.0,
            force: 1.0,
        };
        self.send(burst, colors, Filling::default(), throw);
    }

    /// A burst of what `filling` a body is full of.
    pub(super) fn spill(&mut self, burst: &'static Burst, filling: Filling, throw: Throw) {
        self.send(burst, filling.colors(), filling, throw);
    }

    fn send(
        &mut self,
        burst: &'static Burst,
        colors: &'static [Color],
        filling: Filling,
        throw: Throw,
    ) {
        let mut rng = rand::rng();
        for _ in 0..(f32::from(burst.count) * throw.amount).round() as u32 {
            self.ring[self.next] = Some(Particle::new(burst, colors, filling, throw, &mut rng));
            self.next = (self.next + 1) % CAPACITY;
        }
    }

    #[cfg(test)]
    fn alive(&self) -> usize {
        self.ring.iter().flatten().count()
    }

    fn clear(&mut self) {
        self.ring.fill(None);
    }
}

/// Throws a burst again and again from wherever this entity is, along the way it has come: a
/// spell's trail, or embers off someone burning.
#[derive(Component, Clone, Debug)]
pub struct Emitter {
    burst: &'static Burst,
    /// Seconds from one burst to the next.
    every: f32,
    /// Height over the ground its entity is at.
    height: f32,
    left: f32,
    last: Option<Vec2>,
}

impl Emitter {
    pub fn new(burst: &'static Burst, every: f32, height: f32) -> Self {
        Self {
            burst,
            every,
            height,
            left: every,
            last: None,
        }
    }
}

pub(super) fn run_emitters(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut emitters: Query<(Ref<GlobalTransform>, &mut Emitter)>,
) {
    let delta_secs = time.delta_secs().min(LONGEST_STEP);
    for (transform, mut emitter) in &mut emitters {
        // A new entity isn't where it belongs until its transform has been worked out.
        if transform.is_added() {
            continue;
        }
        let here = transform.translation().xy() - Vec2::new(0.0, emitter.height);
        let before = emitter.last.replace(here).unwrap_or(here);
        emitter.left -= delta_secs;
        while emitter.left <= 0.0 {
            let back = (-emitter.left / delta_secs.max(f32::EPSILON)).min(1.0);
            emitter.left += emitter.every;
            particles.throw(
                emitter.burst,
                here.lerp(before, back),
                emitter.height,
                Vec2::ZERO,
            );
        }
    }
}

pub(super) fn clear_particles(mut particles: ResMut<Particles>) {
    particles.clear();
}

/// Moves every particle and shows it. Their clock runs on through a [`HitStop`], so the sparks of a
/// blow fly while the fighters hang still, but slow motion slows them too.
pub(super) fn move_particles(
    real_time: Res<Time<Real>>,
    virtual_time: Res<Time<Virtual>>,
    map: Res<TileToWorld>,
    mut particles: ResMut<Particles>,
    mut specks: ResMut<Specks>,
) {
    let delta_secs = (real_time.delta_secs() * virtual_time.relative_speed()).min(LONGEST_STEP);
    let map_height = map.world_size().y;
    let Particles { ring, landed, .. } = &mut *particles;
    for slot in ring {
        let Some(particle) = slot else {
            continue;
        };
        let drift = particle.drift;
        let lives_on = particle.advance(delta_secs);
        let mark = particle.landed(drift);
        landed.extend(mark);
        if !lives_on || mark.is_some() {
            *slot = None;
            continue;
        }
        let up = |height: f32| Vec2::new(0.0, height);
        specks.draw_shape(
            particle.shape(),
            particle.drift + up(particle.rise),
            particle.ground + up(particle.height),
            ZLayer::OnGround.z() - YSort::sort_depth(particle.ground.y, map_height),
            particle.color(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static PEBBLES: Burst = Burst {
        count: 4,
        seconds: about(1.0),
        speed: Interval::new(20.0, 40.0),
        rise: Interval::new(40.0, 60.0),
        gravity: 300.0,
        ..Burst::NONE
    };

    #[test]
    fn a_full_ring_drops_the_oldest() {
        let mut particles = Particles::default();
        for _ in 0..CAPACITY {
            particles.throw(&PEBBLES, Vec2::ZERO, 0.0, Vec2::X);
        }
        assert_eq!(
            particles.alive(),
            CAPACITY,
            "never more than the ring holds"
        );
    }

    #[test]
    fn a_thrown_pebble_lands_and_stays_down() {
        let mut pebble = Particle::new(
            &PEBBLES,
            PEBBLES.colors,
            Filling::default(),
            Throw {
                at: Vec2::ZERO,
                height: 10.0,
                toward: Vec2::X,
                amount: 1.0,
                force: 1.0,
            },
            &mut rand::rng(),
        );
        let mut steps = 0;
        while pebble.advance(1.0 / 60.0) {
            assert!(pebble.height >= 0.0, "never under the ground");
            steps += 1;
        }
        assert!((58..=61).contains(&steps), "lasts a second, {steps} frames");
        assert!(
            pebble.height <= 0.0 && pebble.ground.x > 1.0,
            "lies further on"
        );
        assert_eq!(pebble.drift, Vec2::ZERO, "came to rest");
    }
}
