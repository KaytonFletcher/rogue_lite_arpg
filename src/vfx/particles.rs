//! One small particle system for everything that flies, puffs, drips or glows for a moment.
//!
//! A [`Burst`] describes a handful of particles; [`Particles::throw`] sends one off. A particle has
//! a place on the ground and a height over it, so it falls, bounces and comes to rest where its
//! shadow would be, and sorts by that place like everyone standing there. It is always one of the
//! tiny [`Shape`]s below in one flat color on whole art pixels, and it fades by getting smaller or
//! thinner, never by turning see-through.
//!
//! The particles live in a fixed ring of [`CAPACITY`] sprites that share one picture. A burst only
//! writes into the ring; when it is full the oldest particles make room.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use rand::{Rng, RngExt};

use crate::interval::Interval;
use crate::prelude::*;

/// Most particles in the air or on the ground at once.
pub const CAPACITY: usize = 240;
/// Longest step a particle takes in one frame, so a hitch doesn't fling them.
const LONGEST_STEP: f32 = 0.05;
/// How much of a sideways burst shows up and down the screen: the ground is seen at a slant.
const GROUND_SLANT: f32 = 0.6;
/// Falling slower than this, a particle stays down.
const SETTLE_SPEED: f32 = 24.0;

/// The pictures a particle can be. A name's number is its size, 1 for the largest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Dot,
    /// Two by two.
    Clod,
    Chip,
    Blade,
    /// A short streak along the way it flies.
    Streak,
    Glint1,
    Glint2,
    Puff1,
    Puff2,
    Puff3,
    /// A puff coming apart.
    Wisp1,
    Wisp2,
    Flame1,
    Flame2,
    Flame3,
    Ripple1,
    Ripple2,
    Ripple3,
}

/// `#` is the particle's color, `+` its shaded side. In the order of [`Shape`]; the streaks for the
/// other three directions come last.
const PICTURES: [&[&str]; 21] = [
    &["#"],
    &["##", "#+"],
    &["##+", ".#+"],
    &["#", "#", "+"],
    &["###"],
    &["..#..", "..#..", "#####", "..#..", "..#.."],
    &[".#.", "###", ".#."],
    &[
        "...##....",
        ".#####.#.",
        "########.",
        "#########",
        "+####+##+",
        ".+++++++.",
    ],
    &["..##..", ".####.", "######", "+###++", ".++++."],
    &[".##.", "####", "+##+", ".++."],
    &[
        "..#.#.#..",
        ".#.#.#.#.",
        "#.#...#.#",
        ".+.#.#.+.",
        "..+.+.+..",
    ],
    &["..#...#..", ".........", "#...#...#", "..+...+.."],
    &[
        "...#..", "..##..", ".###..", ".####.", "#####+", "####++", ".##++.",
    ],
    &["..#.", ".##.", "###.", "###+", ".#+."],
    &[".#", "##", "#+"],
    &[".###.", "#...#", ".###."],
    &[
        "..#####..",
        ".#.....#.",
        "#.......#",
        ".#.....#.",
        "..#####..",
    ],
    &[
        "...#.#.#.#...",
        ".#.........#.",
        "#...........#",
        ".#.........#.",
        "...#.#.#.#...",
    ],
    // Streaks: up and down, rising to the right, falling to the right.
    &["#", "#", "#"],
    &["..#", ".#.", "#.."],
    &["#..", ".#.", "..#"],
];
const UPRIGHT_STREAK: usize = 18;
/// How dark the shaded side is, in the picture's own gray.
const SHADED: u8 = 176;

impl Shape {
    /// The picture of a particle flying along `velocity` on screen.
    fn picture(self, velocity: Vec2) -> usize {
        if self != Self::Streak || velocity == Vec2::ZERO {
            return self as usize;
        }
        // Eighths of a turn from flying right.
        match (velocity.to_angle() * 4.0 / std::f32::consts::PI).round() as i32 & 3 {
            0 => self as usize,
            1 => UPRIGHT_STREAK + 1,
            2 => UPRIGHT_STREAK,
            _ => UPRIGHT_STREAK + 2,
        }
    }
}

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
    };
}

#[derive(Clone, Copy, Debug)]
struct Particle {
    burst: &'static Burst,
    colors: &'static [Color],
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
        at: Vec2,
        height: f32,
        toward: Vec2,
        rng: &mut impl Rng,
    ) -> Self {
        let mut roll = |range: Interval| rng.random_range(range.min()..range.max());
        let speed = roll(burst.speed);
        let seconds = roll(burst.seconds);
        let rise = roll(burst.rise);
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

    fn shape(&self) -> Shape {
        step_at(self.burst.shapes, self.age / self.seconds)
    }

    fn color(&self) -> Color {
        step_at(self.colors, self.age / self.seconds)
    }

    /// Its center, so that its edges lie on whole pixels.
    fn center(&self, size: Vec2) -> Vec2 {
        let middle = self.ground + Vec2::new(0.0, self.height);
        (middle - size / 2.0).round() + size / 2.0
    }
}

/// Every particle there is. Anything that has it can throw a [`Burst`].
#[derive(Resource)]
pub struct Particles {
    ring: Vec<Option<Particle>>,
    next: usize,
}

impl Default for Particles {
    fn default() -> Self {
        Self {
            ring: vec![None; CAPACITY],
            next: 0,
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
        let mut rng = rand::rng();
        for _ in 0..burst.count {
            self.ring[self.next] = Some(Particle::new(burst, colors, at, height, toward, &mut rng));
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

/// Shows the particle in this place of the ring.
#[derive(Component)]
pub(super) struct Grain(usize);

/// Where each picture lies in the one all particles share.
#[derive(Resource)]
pub(super) struct Pictures(Vec<Rect>);

/// Draws the shapes side by side into one picture, and makes the sprites that show them.
pub(super) fn make_grains(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut left = 0;
    let areas: Vec<URect> = PICTURES
        .iter()
        .map(|rows| {
            let size = UVec2::new(rows[0].len() as u32, rows.len() as u32);
            let area = URect::from_corners(UVec2::new(left, 0), UVec2::new(left, 0) + size);
            left = area.max.x;
            area
        })
        .collect();
    let height = areas.iter().map(|area| area.max.y).max().unwrap_or(1);
    let mut pixels = vec![0; (left * height * 4) as usize];
    for (rows, area) in PICTURES.iter().zip(&areas) {
        for (y, row) in rows.iter().enumerate() {
            for (x, letter) in row.bytes().enumerate() {
                let gray = match letter {
                    b'#' => 255,
                    b'+' => SHADED,
                    _ => continue,
                };
                let pixel = (y * left as usize + area.min.x as usize + x) * 4;
                pixels[pixel..pixel + 4].copy_from_slice(&[gray, gray, gray, 255]);
            }
        }
    }
    let image = images.add(Image::new(
        Extent3d {
            width: left,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ));
    commands.insert_resource(Pictures(areas.iter().map(URect::as_rect).collect()));
    commands.spawn_batch((0..CAPACITY).map(move |index| {
        (
            Name::new("Particle"),
            Grain(index),
            Sprite::from_image(image.clone()),
            Visibility::Hidden,
        )
    }));
}

pub(super) fn clear_particles(mut particles: ResMut<Particles>) {
    particles.clear();
}

/// Moves every particle and shows it. Their clock runs on through a [`HitStop`], so the sparks of a
/// blow fly while the fighters hang still.
pub(super) fn move_particles(
    real_time: Res<Time<Real>>,
    map: Res<TileToWorld>,
    pictures: Res<Pictures>,
    mut particles: ResMut<Particles>,
    mut grains: Query<(&Grain, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let delta_secs = real_time.delta_secs().min(LONGEST_STEP);
    let map_height = map.map_size.y as f32 * map.tile_size.y;
    for (&Grain(index), mut sprite, mut transform, mut visibility) in &mut grains {
        let slot = &mut particles.bypass_change_detection().ring[index];
        if !slot
            .as_mut()
            .is_some_and(|particle| particle.advance(delta_secs))
        {
            *slot = None;
        }
        let Some(particle) = slot else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let velocity = particle.drift + Vec2::new(0.0, particle.rise);
        let area = pictures.0[particle.shape().picture(velocity)];
        if sprite.rect != Some(area) {
            sprite.rect = Some(area);
        }
        let color = particle.color();
        if sprite.color != color {
            sprite.color = color;
        }
        let depth = ZLayer::OnGround.z() - YSort::sort_depth(particle.ground.y, map_height);
        transform.translation = particle.center(area.size()).extend(depth);
        visibility.set_if_neq(Visibility::Inherited);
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
            Vec2::ZERO,
            10.0,
            Vec2::X,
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

    #[test]
    fn particles_sit_on_whole_pixels() {
        let particle = Particle {
            ground: Vec2::new(3.3, -7.8),
            ..Particle::new(
                &PEBBLES,
                PEBBLES.colors,
                Vec2::ZERO,
                0.0,
                Vec2::ZERO,
                &mut rand::rng(),
            )
        };
        for size in [Vec2::ONE, Vec2::new(2.0, 2.0), Vec2::new(9.0, 6.0)] {
            let corner = particle.center(size) - size / 2.0;
            assert_eq!(corner, corner.round(), "corner of a {size} picture");
        }
    }

    #[test]
    fn a_streak_lies_along_its_flight() {
        let pictures = [
            (Vec2::X, 4),
            (Vec2::NEG_X, 4),
            (Vec2::ONE, 19),
            (Vec2::NEG_ONE, 19),
            (Vec2::Y, 18),
            (Vec2::new(1.0, -1.0), 20),
        ];
        for (velocity, picture) in pictures {
            assert_eq!(
                Shape::Streak.picture(velocity),
                picture,
                "flying {velocity}"
            );
        }
        assert_eq!(Shape::Ripple3 as usize + 1, UPRIGHT_STREAK, "shapes match");
        for rows in PICTURES {
            assert!(
                rows.iter().all(|row| row.len() == rows[0].len()),
                "rows of one length"
            );
        }
    }
}
