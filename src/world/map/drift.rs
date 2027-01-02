//! Light things the wind carries off: petals and leaves from the trees, seeds of dandelions,
//! embers from every fire, sparks over burnt ground, and the pale streaks of a gust itself.
//!
//! Each has a place on the ground and a height over it, and moves with [`wind`]. They come down,
//! lie for a moment or float off down the river, and are gone.

use bevy::prelude::*;
use rand::{Rng, RngExt};

use super::blueprint::MapBlueprint;
use super::sky::BurntLand;
use super::tiles::TileKind;
use super::wind::{GUST_SPEED, gust, heading, wind};
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Drift>().add_systems(
        Update,
        (
            (shed, scatter_seeds, blow_sparks).before(carry_motes),
            carry_motes,
            draw_gusts,
        )
            .in_set(VfxSystems::Animate),
    );
}

/// A crown or bush that sheds petals, and leaves if it is a tree.
#[derive(Component)]
pub(super) struct Shedding {
    /// The crown, in world units.
    pub(super) crown: Rect,
    /// Where its trunk stands.
    pub(super) foot: f32,
    pub(super) is_tree: bool,
    /// Petals it lets go per second in still air.
    pub(super) petals: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MoteKind {
    Petal,
    Leaf,
    Seed,
    Ember,
}

/// How a kind flies.
struct Flight {
    /// Share of the wind it is carried at.
    carry: f32,
    /// Pixels a second it comes down by.
    fall: f32,
    /// How far it swings to each side, and how often a second, in radians.
    swing: f32,
    swings: f32,
    /// Most of them at once.
    most: usize,
}

impl MoteKind {
    fn flight(self) -> Flight {
        match self {
            Self::Petal => Flight {
                carry: 0.95,
                fall: 11.0,
                swing: 12.0,
                swings: 2.6,
                most: 180,
            },
            Self::Leaf => Flight {
                carry: 0.6,
                fall: 17.0,
                swing: 16.0,
                swings: 2.4,
                most: 12,
            },
            Self::Seed => Flight {
                carry: 0.8,
                fall: 0.5,
                swing: 4.0,
                swings: 0.9,
                most: 16,
            },
            Self::Ember => Flight {
                carry: 0.9,
                fall: 0.0,
                swing: 10.0,
                swings: 5.0,
                most: 130,
            },
        }
    }
}

struct Mote {
    kind: MoteKind,
    ground: Vec2,
    height: f32,
    /// Speed upward, which wears off.
    rise: f32,
    age: f32,
    /// Seconds in the air for what burns out or blows off; the rest come down first.
    lasts: f32,
    /// Seconds since it came down.
    lies: Option<f32>,
    on_water: bool,
    /// Makes each turn and flicker in its own time.
    phase: f32,
    color: Color,
}

/// Everything adrift.
#[derive(Resource, Default)]
pub(super) struct Drift {
    motes: Vec<Mote>,
}

/// Seconds a petal or leaf lies where it came down.
const LIES: f32 = 7.0;
/// Speed of the river, in world units a second.
const RIVER_SPEED: f32 = 6.0;
/// Embers glow in front of whatever they fly over, and no cloud dims them.
const EMBER_Z: f32 = 8.9;
/// Something afloat lies on the water, just over its glints.
const AFLOAT_Z: f32 = 0.12;
/// Seconds in which an ember's upward speed wears off.
const RISE_WEARS_OFF: f32 = 1.4;

impl Drift {
    fn count(&self, kind: MoteKind) -> usize {
        self.motes.iter().filter(|mote| mote.kind == kind).count()
    }

    fn send(&mut self, kind: MoteKind, ground: Vec2, height: f32, color: Color) {
        self.push(kind, ground, height, 0.0, 14.0, color);
    }

    fn push(
        &mut self,
        kind: MoteKind,
        ground: Vec2,
        height: f32,
        rise: f32,
        lasts: f32,
        color: Color,
    ) {
        if self.count(kind) < kind.flight().most {
            self.motes.push(Mote {
                kind,
                ground,
                height,
                rise,
                age: 0.0,
                lasts,
                lies: None,
                on_water: false,
                phase: rand::rng().random_range(0.0..std::f32::consts::TAU),
                color,
            });
        }
    }

    /// Lets an ember go from a fire at `ground`, `height` above it.
    pub(super) fn send_ember(&mut self, ground: Vec2, height: f32) {
        let mut random = rand::rng();
        let rise = random.random_range(18.0..58.0);
        let lasts = random.random_range(1.2..3.4);
        self.push(MoteKind::Ember, ground, height, rise, lasts, Color::WHITE);
    }
}

const PETALS: [Color; 5] = [
    Color::srgb_u32(0xDE_CEBC),
    Color::srgb_u32(0xD9_B6AE),
    Color::srgb_u32(0xC9_9C98),
    Color::srgb_u32(0xE6_DCCB),
    Color::srgb_u32(0xD9_B6AE),
];
const LEAVES: [Color; 4] = [
    Color::srgb_u32(0x63_6438),
    Color::srgb_u32(0x88_804F),
    Color::srgb_u32(0x8D_502D),
    Color::srgb_u32(0x9B_6830),
];
/// How many times as many petals the strongest gust tears off.
const TORN_OFF: f32 = 5.0;
/// Petals per second that blow into view from trees further off.
const STRAY_PETALS_PER_SECOND: f32 = 7.0;
const LEAVES_PER_SECOND: f32 = 0.9;

/// Whether something that happens `per_second` times a second on average happens in this frame.
pub(super) fn happens(per_second: f32, delta_secs: f32, random: &mut impl Rng) -> bool {
    random.random::<f32>() < per_second * delta_secs
}

fn pick<T: Copy>(from: &[T], random: &mut impl Rng) -> T {
    from[random.random_range(0..from.len())]
}

fn random_in(area: Rect, random: &mut impl Rng) -> Vec2 {
    area.min + area.size() * Vec2::new(random.random(), random.random())
}

/// Sends off petals and leaves from the trees and bushes in view, and lets some that let go
/// further off blow in over the near edge.
fn shed(
    time: Res<Time>,
    burnt: Single<&BurntLand>,
    coordinates: Res<TileToWorld>,
    specks: Res<Specks>,
    plants: Query<&Shedding>,
    mut drift: ResMut<Drift>,
) {
    let mut random = rand::rng();
    let (seconds, step) = (time.elapsed_secs(), time.delta_secs());
    let seen = specks.seen();
    let mut trees = 0;
    for plant in &plants {
        if plant.crown.intersect(seen).is_empty() {
            continue;
        }
        trees += u8::from(plant.is_tree);
        let blows = gust(plant.crown.center(), seconds);
        let petal = happens(plant.petals * (1.0 + TORN_OFF * blows), step, &mut random);
        // Trees take turns, so a forest drops no more leaves than an orchard.
        let leaf =
            plant.is_tree && happens(LEAVES_PER_SECOND / f32::from(trees), step, &mut random);
        if petal || leaf {
            let from = random_in(plant.crown, &mut random);
            let ground = Vec2::new(from.x, plant.foot - random.random_range(-4.0..16.0));
            let height = (from.y - ground.y).max(2.0);
            if petal {
                drift.send(MoteKind::Petal, ground, height, pick(&PETALS, &mut random));
            }
            if leaf {
                drift.send(MoteKind::Leaf, ground, height, pick(&LEAVES, &mut random));
            }
        }
    }

    let place = random_in(seen, &mut random);
    let blows = gust(place, seconds);
    let strays = STRAY_PETALS_PER_SECOND * (1.0 + TORN_OFF * blows);
    if happens(strays, step, &mut random) && burnt.at(place, &coordinates) < 0.25 {
        // Half of them come over the edge, half over the trees further north.
        let ground = if random.random_bool(0.5) {
            Vec2::new(seen.min.x + 2.0, place.y)
        } else {
            place
        };
        let height = random.random_range(30.0..80.0);
        drift.send(MoteKind::Petal, ground, height, pick(&PETALS, &mut random));
    }
}

fn ground_at(place: Vec2, map: &MapBlueprint, coordinates: &TileToWorld) -> Option<TileKind> {
    let tile = coordinates.world_to_tile_position(place)?;
    map.tiles.get(tile)
}

const SEEDS_PER_SECOND: f32 = 0.9;

/// Lifts seeds of dandelions out of the grass.
fn scatter_seeds(
    time: Res<Time>,
    map: Single<(&MapBlueprint, &BurntLand)>,
    coordinates: Res<TileToWorld>,
    specks: Res<Specks>,
    mut drift: ResMut<Drift>,
) {
    let mut random = rand::rng();
    if !happens(SEEDS_PER_SECOND, time.delta_secs(), &mut random) {
        return;
    }
    let (map, burnt) = map.into_inner();
    let place = random_in(specks.seen(), &mut random);
    let on_grass = ground_at(place, map, &coordinates) == Some(TileKind::Grass);
    if on_grass && burnt.at(place, &coordinates) < 0.3 {
        drift.push(
            MoteKind::Seed,
            place,
            4.0,
            random.random_range(8.0..20.0),
            random.random_range(6.0..11.0),
            Color::srgb_u32(0xE6_DCCB),
        );
    }
}

/// Sparks per second that a full gust chases over the ground in view, where all of it is burnt.
const SPARKS_PER_SECOND: f32 = 26.0;

fn blow_sparks(
    time: Res<Time>,
    burnt: Single<&BurntLand>,
    coordinates: Res<TileToWorld>,
    specks: Res<Specks>,
    mut drift: ResMut<Drift>,
) {
    let mut random = rand::rng();
    let place = random_in(specks.seen(), &mut random);
    let blows = gust(place, time.elapsed_secs()) + 0.04;
    let rate = SPARKS_PER_SECOND * blows * burnt.at(place, &coordinates).powi(2);
    if happens(rate, time.delta_secs(), &mut random) {
        let (rise, lasts) = (
            random.random_range(2.0..14.0),
            random.random_range(0.8..1.9),
        );
        drift.push(MoteKind::Ember, place, 3.0, rise, lasts, Color::WHITE);
    }
}

/// An ember as it cools.
const COOLING: [Color; 8] = [
    Color::srgb_u32(0xFF_ECBA),
    Color::srgb_u32(0xF8_B872),
    Color::srgb_u32(0xF8_B872),
    Color::srgb_u32(0xE3_7845),
    Color::srgb_u32(0xE3_7845),
    Color::srgb_u32(0xB9_4324),
    Color::srgb_u32(0x86_1309),
    Color::srgb_u32(0x57_4B4E),
];

impl Mote {
    /// Moves on by `step` seconds; false once it is gone.
    fn advance(&mut self, seconds: f32, step: f32, is_water: impl Fn(Vec2) -> bool) -> bool {
        self.age += step;
        if let Some(lies) = &mut self.lies {
            *lies += step;
            let push = if self.on_water {
                Vec2::X * RIVER_SPEED
            } else {
                // A hard gust drags it on over the ground.
                wind(self.ground, seconds) * (gust(self.ground, seconds) - 0.35).max(0.0)
            };
            self.ground += push * step;
            return *lies < LIES;
        }
        let flight = self.kind.flight();
        let swing = seconds * flight.swings + self.phase;
        self.ground += (wind(self.ground, seconds) * flight.carry
            + Vec2::X * swing.sin() * flight.swing)
            * step;
        self.rise -= self.rise * step / RISE_WEARS_OFF;
        // A gust holds up what is light.
        let held = 1.0 - 1.3 * gust(self.ground, seconds);
        self.height += (self.rise - flight.fall * held) * step;
        if self.height <= 0.0 {
            self.height = 0.0;
            if matches!(self.kind, MoteKind::Petal | MoteKind::Leaf) {
                self.lies = Some(0.0);
                self.on_water = is_water(self.ground);
            }
        }
        self.age < self.lasts
    }

    fn draw(&self, map_height: f32, specks: &mut Specks) {
        let place = self.ground + Vec2::Y * self.height;
        let z = if self.on_water {
            AFLOAT_Z
        } else {
            ZLayer::OnGround.z() - YSort::sort_depth(self.ground.y, map_height)
        };
        let flat = Vec2::new(2.0, 1.0);
        let turn = (self.age * 4.0 + self.phase).sin();
        match (self.kind, self.lies) {
            (MoteKind::Petal | MoteKind::Leaf, Some(lies)) => {
                let is_big = self.phase < 2.5;
                let size = match lies {
                    lies if lies > LIES - 1.2 => Vec2::ONE,
                    _ if is_big => Vec2::splat(2.0),
                    _ => flat,
                };
                specks.draw(place, size, z, self.color);
            }
            (MoteKind::Petal, None) => {
                // It shows its face, its edge and its shaded back by turns.
                let shape = match turn {
                    turn if turn > 0.35 => Shape::Chip,
                    turn if turn > -0.4 => Shape::Clod,
                    _ => Shape::Dot,
                };
                specks.draw_shape(shape, Vec2::ZERO, place, z, self.color);
            }
            (MoteKind::Leaf, None) => {
                let size = if turn.abs() > 0.5 { flat } else { Vec2::ONE };
                specks.draw(place, size, z, self.color);
            }
            (MoteKind::Seed, _) => {
                specks.draw(place, Vec2::new(3.0, 1.0), z, self.color.with_alpha(0.75));
                let stalk = place + Vec2::new(1.0, -2.0);
                specks.draw(stalk, Vec2::new(1.0, 2.0), z, self.color.with_alpha(0.4));
            }
            (MoteKind::Ember, _) => {
                let spent = self.age / self.lasts;
                let flickers = (self.age * 17.0 + self.phase * 5.0).sin() > 0.55;
                let step = (spent * COOLING.len() as f32) as usize + usize::from(flickers);
                // Two in three start out bigger.
                let size = match spent {
                    spent if spent < 0.35 && self.phase < 4.2 => Vec2::splat(2.0),
                    spent if spent < 0.65 => Vec2::new(2.0, 1.0),
                    _ => Vec2::ONE,
                };
                specks.draw(place, size, EMBER_Z, COOLING[step.min(COOLING.len() - 1)]);
            }
        }
    }
}

fn carry_motes(
    time: Res<Time>,
    map: Single<Ref<MapBlueprint>>,
    coordinates: Res<TileToWorld>,
    mut drift: ResMut<Drift>,
    mut specks: ResMut<Specks>,
) {
    if map.is_added() {
        drift.motes.clear(); // They flew over the last map.
    }
    let map_height = coordinates.world_size().y;
    let (seconds, step) = (time.elapsed_secs(), time.delta_secs());
    let is_water = |place| ground_at(place, &map, &coordinates) == Some(TileKind::Water);
    let seen = specks.seen();
    drift.motes.retain_mut(|mote| {
        let goes_on = mote.advance(seconds, step, is_water);
        mote.draw(map_height, &mut specks);
        goes_on && seen.contains(mote.ground + Vec2::Y * mote.height)
    });
}

/// A gust made visible: a thin pale line that runs along its path and is gone.
struct Streak {
    from: Vec2,
    /// How long it is, how far it runs, and the height and length of its waves.
    length: f32,
    wave: f32,
    waves: f32,
    age: f32,
    lasts: f32,
}

const MOST_STREAKS: usize = 9;
/// Streaks per second where a full gust blows over the whole view.
const STREAKS_PER_SECOND: f32 = 45.0;
/// Weaker gusts than this stay unseen.
const VISIBLE_GUST: f32 = 0.45;
const STREAK_Z: f32 = 8.8;
const STREAK_COLOR: Color = Color::srgb(0.87, 0.9, 0.92);
const STREAK_ALPHA: f32 = 0.3;

fn draw_gusts(
    time: Res<Time>,
    hush: Res<Hush>,
    mut specks: ResMut<Specks>,
    mut streaks: Local<Vec<Streak>>,
) {
    let mut random = rand::rng();
    let seconds = time.elapsed_secs();
    let place = random_in(specks.seen(), &mut random);
    let strength = hush.gust(place, seconds, gust(place, seconds));
    if strength > VISIBLE_GUST
        && streaks.len() < MOST_STREAKS
        && happens(
            STREAKS_PER_SECOND * strength,
            time.delta_secs(),
            &mut random,
        )
    {
        streaks.push(Streak {
            from: place,
            length: random.random_range(34.0..80.0),
            wave: random.random_range(2.0..6.0),
            waves: random.random_range(55.0..95.0),
            age: 0.0,
            lasts: random.random_range(0.7..1.15),
        });
    }
    let way = heading(seconds);
    let slope = way.y / way.x;
    streaks.retain_mut(|streak| {
        streak.age += time.delta_secs();
        let head = streak.age * GUST_SPEED;
        // Fades in and out over its life, and from its middle to both ends.
        let shown = (streak.age / streak.lasts * std::f32::consts::PI).sin();
        let height = |along: f32| {
            (along * slope + (along * std::f32::consts::TAU / streak.waves).sin() * streak.wave)
                .round() as i32
        };
        // Runs of pixels on one row are one speck.
        let mut start = 0;
        for column in 1..=streak.length as i32 {
            let row = height(head + start as f32);
            let ends = column == streak.length as i32;
            if ends || height(head + column as f32) != row || column - start >= 12 {
                let part = (start + column) as f32 / 2.0 / streak.length;
                let alpha = STREAK_ALPHA * shown * (1.0 - (part * 2.0 - 1.0).powi(2));
                specks.draw(
                    streak.from + Vec2::new((head + start as f32).floor(), row as f32),
                    Vec2::new((column - start) as f32, 1.0),
                    STREAK_Z,
                    STREAK_COLOR.with_alpha(alpha),
                );
                start = column;
            }
        }
        streak.age < streak.lasts
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn drop_one(kind: MoteKind, on_water: bool) -> (Mote, usize) {
        let mut drift = Drift::default();
        drift.send(kind, Vec2::ZERO, 40.0, Color::WHITE);
        let mut mote = drift.motes.remove(0);
        let mut frames = 0;
        while mote.advance(frames as f32 * FRAME, FRAME, |_| on_water) {
            frames += 1;
            assert!(frames < 60 * 30, "{kind:?} never goes away");
        }
        (mote, frames)
    }

    #[test]
    fn petals_come_down_with_the_wind_and_go() {
        for kind in [MoteKind::Petal, MoteKind::Leaf] {
            let (mote, frames) = drop_one(kind, false);
            assert!(mote.lies.is_some(), "{kind:?} came down");
            assert!(mote.ground.x > 8.0, "{kind:?} blew to {}", mote.ground);
            assert!(frames > 120, "{kind:?} was gone after {frames} frames");
        }
    }

    #[test]
    fn a_petal_on_the_river_floats_off() {
        let (mote, _) = drop_one(MoteKind::Petal, true);
        assert!(mote.on_water, "it fell on water");
    }

    #[test]
    fn each_kind_has_its_limit() {
        let mut drift = Drift::default();
        for _ in 0..500 {
            drift.send_ember(Vec2::ZERO, 10.0);
        }
        assert_eq!(drift.motes.len(), MoteKind::Ember.flight().most, "embers");
        drift.send(MoteKind::Petal, Vec2::ZERO, 10.0, Color::WHITE);
        assert_eq!(drift.count(MoteKind::Petal), 1, "a fire leaves petals room");
    }
}
