//! The moor landscape: a river along the south, forest to the north, and a road that joins
//! fighting clearings on its way from a landing in the west to a broken gate in the east. The
//! west is green; ash takes over on the way to the Kingdom's camp.
//!
//! The land follows one curve, the course: open ground runs beside it, wide at each clearing and
//! narrow between them, so every fight has room and every way on is a choke point. Positions are
//! in tiles from the map's bottom-left corner, y up. Big things stand north of the open floor,
//! because a tall sprite hides whatever is behind it.

use std::f32::consts::PI;

use bevy::prelude::*;
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::blueprint::{MapBlueprint, MapError, Placement, PlacementKind};
use super::build::MapResult;
use super::placement::PlaceContext;
use super::props::{PropArt, PropCatalog, PropPlacement};
use super::spawn::TILE_SIZE;
use super::tiles::{TileGrid, TileKind};

/// Structure name that a clearing's center is recorded under, counted from 1 in the west.
pub(super) fn clearing_name(number: u32) -> String {
    format!("Clearing_{number}")
}

/// Tiles from one clearing's center to the next that leave room for a neck between them.
const MIN_SPACING: f32 = 22.0;
/// Rows the river, both banks and the forest need.
const MIN_HEIGHT: u32 = 42;
/// Column where the ferry lands.
const LANDING: f32 = 9.0;
/// Columns between the gate and the east edge.
const GATE_INSET: f32 = 9.0;
/// Rows from the course up to the palisade.
const GATE_RISE: f32 = 5.6;

/// Fills the whole map. Places the player start and the exit, and records each clearing's
/// center by name. Returns the map's center tile.
pub(super) fn build_moor(
    blueprint: &mut MapBlueprint,
    context: &mut PlaceContext,
    catalog: &PropCatalog,
    clearings: u32,
    random_generator: &mut ChaCha8Rng,
) -> Result<IVec2, MapError> {
    let size = blueprint.map_size();
    let spacing = (size.x as f32 - 16.0) / clearings as f32;
    if spacing < MIN_SPACING || size.y < MIN_HEIGHT {
        return Err(format!(
            "a moor with {clearings} clearings does not fit a {}x{} map",
            size.x, size.y
        )
        .into());
    }
    let land = Land::roll(size.as_vec2(), clearings, spacing, random_generator);
    let themes = roll_themes(clearings, random_generator);
    paint_ground(&mut blueprint.tiles, &land, &themes, random_generator);
    let landing = lay_deck(&mut blueprint.tiles, &land);
    for y in 0..size.y as i32 {
        for x in 0..size.x as i32 {
            let tile = IVec2::new(x, y);
            let ash = land.ash_at(tile_center(tile)) * 255.0;
            blueprint.ash.set(tile, ash as u8);
        }
    }

    let start = landing - IVec2::new(1, 2);
    let exit = land.gate_foot().floor().as_ivec2() + IVec2::Y * 2;
    for (tile, kind) in [
        (start, PlacementKind::PlayerStart),
        (exit, PlacementKind::Exit),
    ] {
        context.points.push(tile);
        blueprint.placements.push(Placement { tile, kind });
    }
    for (number, clearing) in (1..).zip(&land.clearings) {
        context.record_structure_center(clearing_name(number), clearing.center.floor().as_ivec2());
    }

    let mut dresser = Dresser {
        land: &land,
        tiles: &blueprint.tiles,
        catalog,
        random_generator,
        exit,
        solids: Vec::new(),
        props: Vec::new(),
    };
    dresser.dress_landing(landing)?;
    dresser.dress_gate()?;
    for (clearing, theme) in land.clearings.iter().zip(&themes) {
        dresser.dress_clearing(clearing, *theme)?;
    }
    dresser.dress_necks()?;
    dresser.drop_litter()?;
    dresser.grow_forest()?;
    dresser.scatter_clutter()?;
    blueprint.props.append(&mut dresser.props);
    Ok(size.as_ivec2() / 2)
}

// ---------------------------------------------------------------------------
// The land's shape
// ---------------------------------------------------------------------------

/// 0 below 0, 1 above 1, and an S-curve between.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth noise in 0..1 with one bump per unit.
struct Noise {
    values: Vec<f32>,
}

impl Noise {
    const SIDE: i32 = 64;

    fn roll(random_generator: &mut ChaCha8Rng) -> Self {
        Self {
            values: (0..Self::SIDE * Self::SIDE)
                .map(|_| random_generator.random_range(0.0..1.0))
                .collect(),
        }
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        let value = |column: f32, row: f32| {
            let column = (column as i32).rem_euclid(Self::SIDE);
            let row = (row as i32).rem_euclid(Self::SIDE);
            self.values[(row * Self::SIDE + column) as usize]
        };
        let (left, bottom) = (x.floor(), y.floor());
        let (across, up) = (ease(x - left), ease(y - bottom));
        let low = value(left, bottom).lerp(value(left + 1.0, bottom), across);
        let high = value(left, bottom + 1.0).lerp(value(left + 1.0, bottom + 1.0), across);
        low.lerp(high, up)
    }
}

/// A wide stretch of open ground, meant for a fight.
struct Clearing {
    center: Vec2,
    /// Half its length along the course.
    reach: f32,
    /// Open ground above and below the center.
    above: f32,
    below: f32,
}

/// The curves that everything else is measured against.
struct Land {
    size: Vec2,
    clearings: Vec<Clearing>,
    /// Corner points of the course, west to east.
    course: Vec<Vec2>,
    /// Points along the road's middle, a quarter tile apart.
    road: Vec<Vec2>,
    noise: Noise,
}

impl Land {
    /// Half the open height of a neck, above and below the course.
    const NECK_ABOVE: f32 = 3.1;
    const NECK_BELOW: f32 = 2.9;
    const RIVER_WIDTH: f32 = 6.6;

    fn roll(size: Vec2, clearings: u32, spacing: f32, random_generator: &mut ChaCha8Rng) -> Self {
        let noise = Noise::roll(random_generator);
        let mut random = |low: f32, high: f32| random_generator.random_range(low..high);
        // Clearings lie by turns north and south of the middle, so the road winds.
        let mut side = if random(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
        let clearings: Vec<_> = (0..clearings)
            .map(|index| {
                side = -side;
                Clearing {
                    center: Vec2::new(
                        19.0 + spacing * index as f32 + random(-2.0, 2.0),
                        22.0 + side * random(1.0, 3.2),
                    ),
                    reach: random(9.6, 10.8),
                    above: random(6.8, 7.8),
                    below: random(6.0, 6.8),
                }
            })
            .collect();
        let first = clearings[0].center.y - 3.0;
        let last = clearings[clearings.len() - 1].center.y;
        let mut course = vec![Vec2::new(4.0, first)];
        course.extend(clearings.iter().map(|clearing| clearing.center));
        course.push(Vec2::new(size.x - GATE_INSET, last + random(-1.0, 1.0)));
        course.push(Vec2::new(size.x, last));
        let phase = random(0.0, 2.0 * PI);

        let mut land = Self {
            size,
            clearings,
            course,
            road: Vec::new(),
            noise,
        };
        land.lay_road(phase);
        land
    }

    /// The road leaves the landing, winds along the course and turns north through the gate.
    fn lay_road(&mut self, phase: f32) {
        let bank = self.bank(LANDING) + 0.3;
        let gate = self.gate_foot();
        let mut x = LANDING;
        while x <= gate.x {
            let wind = 1.5 * (x / 6.3 + phase).sin() * (1.0 - 0.4 * self.openness(x));
            let onto_course = ease((x - LANDING) / 6.0);
            let y = bank.lerp(self.course_at(x) - 0.6 + wind, onto_course);
            self.road.push(Vec2::new(x, y));
            x += 0.25;
        }
        let mut y = self.road.last().map_or(gate.y, |end| end.y);
        while y < gate.y + 4.0 {
            self.road.push(Vec2::new(gate.x, y));
            y += 0.25;
        }
    }

    /// Height of the course at `x`.
    fn course_at(&self, x: f32) -> f32 {
        self.course.windows(2).find(|ends| x <= ends[1].x).map_or(
            self.course[self.course.len() - 1].y,
            |ends| {
                let across = (x - ends[0].x) / (ends[1].x - ends[0].x);
                ends[0].y.lerp(ends[1].y, ease(across))
            },
        )
    }

    /// Where the middle of the gate touches the ground.
    fn gate_foot(&self) -> Vec2 {
        let x = (self.size.x - GATE_INSET).floor() + 0.5;
        Vec2::new(x, self.course_at(x) + GATE_RISE)
    }

    fn nearest_clearing(&self, x: f32) -> &Clearing {
        self.clearings
            .iter()
            .min_by(|a, b| (a.center.x - x).abs().total_cmp(&(b.center.x - x).abs()))
            .unwrap_or(&self.clearings[0])
    }

    /// How wide the open ground is at `x`: 0 in a neck, 1 in a clearing.
    fn openness(&self, x: f32) -> f32 {
        let clearing = self.nearest_clearing(x);
        ease((clearing.reach - (clearing.center.x - x).abs()) / 4.5)
    }

    /// Where open ground meets the forest.
    fn forest_edge(&self, x: f32) -> f32 {
        let above = Self::NECK_ABOVE.lerp(self.nearest_clearing(x).above, self.openness(x));
        let edge = self.course_at(x) + above + (self.noise.at(x / 4.3, 1.5) - 0.5) * 2.6;
        let gate = self.gate_foot();
        if (x - gate.x).abs() < 3.4 {
            edge.max(gate.y + 4.9)
        } else {
            edge
        }
    }

    /// The river's near bank.
    fn bank(&self, x: f32) -> f32 {
        let below = Self::NECK_BELOW.lerp(self.nearest_clearing(x).below, self.openness(x));
        self.course_at(x) - below + (self.noise.at(x / 3.7, 9.5) - 0.5) * 2.0
    }

    /// The river's far bank.
    fn far_bank(&self, x: f32) -> f32 {
        self.bank(x) - Self::RIVER_WIDTH + (self.noise.at(x / 5.1, 20.5) - 0.5) * 2.4
    }

    fn west_edge(&self, y: f32) -> f32 {
        3.2 + self.noise.at(3.3, y / 3.1) * 2.2
    }

    fn east_edge(&self, y: f32) -> f32 {
        self.size.x - 4.4 - self.noise.at(7.7, y / 2.9) * 1.6
    }

    fn in_forest(&self, at: Vec2) -> bool {
        at.y > self.bank(at.x)
            && (at.y > self.forest_edge(at.x)
                || at.x < self.west_edge(at.y)
                || at.x > self.east_edge(at.y))
    }

    /// How far ash covers the ground: none in the west, a broken fringe, then all of it.
    fn ash_at(&self, at: Vec2) -> f32 {
        let eastward = (at.x / self.size.x - 0.42) / 0.2;
        ease(eastward + (self.noise.at(at.x / 5.0 + 23.0, at.y / 5.0 + 40.0) - 0.5) * 0.7)
    }

    fn road_distance(&self, at: Vec2) -> f32 {
        self.road
            .iter()
            .map(|point| point.distance_squared(at))
            .fold(f32::INFINITY, f32::min)
            .sqrt()
    }
}

// ---------------------------------------------------------------------------
// Ground
// ---------------------------------------------------------------------------

/// What a clearing was used for before the fighting reached it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Theme {
    /// Fenced garden plots, a cart and a wood pile.
    Farm,
    /// A half ring of standing stones on slate.
    Stones,
    /// Stumps, logs and a wrecked cart: the Kingdom took the trees.
    Felled,
    /// Tents, a lit brazier, supplies and barricades.
    Camp,
}

/// The Kingdom's hand grows heavier to the east: a camp by the gate, felled woods before it,
/// and farmland or old stones in the west.
fn roll_themes(clearings: u32, random_generator: &mut ChaCha8Rng) -> Vec<Theme> {
    let mut wild = [Theme::Farm, Theme::Stones];
    if random_generator.random_bool(0.5) {
        wild.reverse();
    }
    let mut themes: Vec<_> = wild
        .into_iter()
        .cycle()
        .take((clearings as usize).saturating_sub(2))
        .collect();
    if clearings > 1 {
        themes.push(Theme::Felled);
    }
    themes.push(Theme::Camp);
    themes
}

fn tile_center(tile: IVec2) -> Vec2 {
    tile.as_vec2() + 0.5
}

/// Paints river, forest, grass and road, then patches of worn ground, mud and slate.
fn paint_ground(
    tiles: &mut TileGrid,
    land: &Land,
    themes: &[Theme],
    random_generator: &mut ChaCha8Rng,
) {
    let size = tiles.size().as_ivec2();
    let cells: Vec<_> = tiles.iter().map(|(tile, _)| tile).collect();
    let is_rim = |tile: IVec2| tile.min_element() == 0 || (size - tile).min_element() == 1;
    for &tile in &cells {
        let at = tile_center(tile);
        let in_river = at.y < land.bank(at.x) && at.y >= land.far_bank(at.x);
        tiles.set(
            tile,
            if in_river {
                TileKind::Water
            } else {
                TileKind::Grass
            },
        );
    }
    square_off(tiles, &[TileKind::Water], TileKind::Grass);
    square_off(tiles, &[TileKind::Grass], TileKind::Water);
    for &tile in &cells {
        if tiles.get(tile) == Some(TileKind::Water) {
            continue;
        }
        let at = tile_center(tile);
        let road_half = 1.45 + 0.35 * land.noise.at(at.x / 2.2, at.y / 2.2 + 30.0);
        if is_rim(tile) {
            tiles.set(tile, TileKind::Thicket);
        } else if at.y >= land.bank(at.x) && land.road_distance(at) < road_half {
            tiles.set(tile, TileKind::Ground);
        } else if land.in_forest(at) {
            tiles.set(tile, TileKind::Thicket);
        }
    }

    let mut painter = PatchPainter {
        tiles,
        land,
        random_generator,
    };
    let grass = &[TileKind::Grass][..];
    let earth = &[TileKind::Grass, TileKind::Ground][..];
    for (clearing, theme) in land.clearings.iter().zip(themes) {
        let center = clearing.center;
        painter.patch(center, Vec2::new(2.0, 1.0), 5.0, TileKind::Ground, grass);
        if *theme == Theme::Stones {
            let north = center + Vec2::new(0.0, 2.7);
            painter.patch(
                north,
                Vec2::new(3.0, 0.7),
                4.5,
                TileKind::Cobblestone,
                earth,
            );
        }
        painter.patch(center, Vec2::new(5.0, 3.5), 3.5, TileKind::Mud, earth);
        if *theme == Theme::Camp {
            // The ground has torn open beside the floor, clear of the road.
            for side in [-1.0, 1.0] {
                let beside = center + Vec2::new(side * 7.0, side * 3.6);
                if land.road_distance(beside) > 4.2 {
                    painter.patch(beside, Vec2::ZERO, 3.4, TileKind::Pit, grass);
                }
            }
        }
    }
    for _ in 0..=land.clearings.len() {
        let on_road = land.road[painter.random_generator.random_range(0..land.road.len())];
        painter.patch(on_road, Vec2::new(2.0, 1.5), 3.3, TileKind::Mud, earth);
        let x = painter
            .random_generator
            .random_range(14.0..land.size.x - 12.0);
        let outcrop = Vec2::new(x, land.forest_edge(x) - 0.8);
        painter.patch(
            outcrop,
            Vec2::new(0.1, 0.8),
            3.2,
            TileKind::Cobblestone,
            grass,
        );
    }
    square_off(tiles, &[TileKind::Pit], TileKind::Grass);
    square_off(tiles, &[TileKind::Cobblestone], TileKind::Grass);
    square_off(tiles, &[TileKind::Mud], TileKind::Ground);
    square_off(tiles, &[TileKind::Ground, TileKind::Mud], TileKind::Grass);
}

/// Turns tiles of `kinds` that belong to no 2x2 block of them into `other`. One-tile bites and
/// spits would draw as notches; steps two tiles long draw as slants.
fn square_off(tiles: &mut TileGrid, kinds: &[TileKind], other: TileKind) {
    const CORNERS: [IVec2; 4] = [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE];
    let is_member = |tiles: &TileGrid, tile: IVec2| {
        // Shapes run on past the map's edge.
        tiles.get(tile).is_none_or(|kind| kinds.contains(&kind))
    };
    let stray: Vec<_> = tiles
        .iter()
        .filter(|(_, kind)| kinds.contains(kind))
        .map(|(tile, _)| tile)
        .filter(|&tile| {
            !CORNERS.iter().any(|&corner| {
                CORNERS
                    .iter()
                    .all(|&step| is_member(tiles, tile - corner + step))
            })
        })
        .collect();
    for tile in stray {
        tiles.set(tile, other);
    }
}

struct PatchPainter<'a> {
    tiles: &'a mut TileGrid,
    land: &'a Land,
    random_generator: &'a mut ChaCha8Rng,
}

impl PatchPainter<'_> {
    /// Paints a ragged oval about `reach` tiles long to each side, near `center` give or take
    /// `spread`. It leans on a diagonal, because upright patches look like tiles.
    fn patch(&mut self, center: Vec2, spread: Vec2, reach: f32, kind: TileKind, over: &[TileKind]) {
        let mut random = |low: f32, high: f32| self.random_generator.random_range(low..high);
        let center = center + spread * Vec2::new(random(-1.0, 1.0), random(-1.0, 1.0));
        let length = reach * random(0.85, 1.15);
        let width = (length * random(0.5, 0.62)).max(1.6);
        let lean = random(0.45, 0.95) * if random(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
        let ragged = random(0.0, 50.0);
        let along = Vec2::from_angle(lean);
        let first = (center - length - 1.0).floor().as_ivec2();
        let last = (center + length + 1.0).ceil().as_ivec2();
        for y in first.y..=last.y {
            for x in first.x..=last.x {
                let tile = IVec2::new(x, y);
                let at = tile_center(tile);
                let from_center = at - center;
                let shape = Vec2::new(
                    from_center.dot(along) / length,
                    from_center.perp_dot(along) / width,
                );
                let wobble = (self.land.noise.at(at.x / 1.9 + ragged, at.y / 1.9) - 0.5) * 0.9;
                if shape.length_squared() < 1.0 + wobble
                    && at.y >= self.land.bank(at.x)
                    && self.tiles.get(tile).is_some_and(|old| over.contains(&old))
                {
                    self.tiles.set(tile, kind);
                }
            }
        }
    }
}

/// Lays the landing's boards over the river, two tiles wide. Returns the first land tile past
/// their right-hand column.
fn lay_deck(tiles: &mut TileGrid, land: &Land) -> IVec2 {
    const LENGTH: i32 = 4;
    let right = LANDING as i32;
    let mut shore = (land.bank(LANDING) + 0.5) as i32;
    while [right - 1, right]
        .iter()
        .any(|&x| tiles.get(IVec2::new(x, shore)) == Some(TileKind::Water))
    {
        shore += 1;
    }
    for x in [right - 1, right] {
        for y in shore - LENGTH..shore {
            tiles.set(IVec2::new(x, y), TileKind::Deck);
        }
        for y in shore..shore + 2 {
            tiles.set(IVec2::new(x, y), TileKind::Ground);
        }
    }
    IVec2::new(right, shore)
}

// ---------------------------------------------------------------------------
// Props
// ---------------------------------------------------------------------------

/// Prop names with how often each is picked.
type Mix<'a> = &'a [(&'a str, f32)];

/// How a prop is placed.
#[derive(Clone, Copy)]
struct Fit {
    /// Mirrors the prop: `None` tosses a coin. Lettering and fronts keep their side.
    flipped: Option<bool>,
    /// Free pixels a solid prop keeps to every other one, so nobody gets wedged between them.
    gap: f32,
    /// Tiles a solid prop keeps from the middle of the road.
    road: f32,
    /// Skips every check; for forest and for fences that must join up.
    forced: bool,
}

const LOOSE: Fit = Fit {
    flipped: None,
    gap: 22.0,
    road: 1.75,
    forced: false,
};
const FRONT: Fit = Fit {
    flipped: Some(false),
    ..LOOSE
};
const FORCED: Fit = Fit {
    forced: true,
    ..LOOSE
};

/// Places props on painted ground.
struct Dresser<'a> {
    land: &'a Land,
    tiles: &'a TileGrid,
    catalog: &'a PropCatalog,
    random_generator: &'a mut ChaCha8Rng,
    exit: IVec2,
    /// Ground taken by solid props, as (minimum, maximum) corners in pixels.
    solids: Vec<(Vec2, Vec2)>,
    props: Vec<PropPlacement>,
}

impl Dresser<'_> {
    fn random(&mut self, low: f32, high: f32) -> f32 {
        self.random_generator.random_range(low..high)
    }

    fn pick<'a>(&mut self, mix: Mix<'a>) -> &'a str {
        let total = mix.iter().map(|(_, weight)| weight).sum::<f32>();
        let mut left = self.random(0.0, total);
        for (name, weight) in mix {
            left -= weight;
            if left < 0.0 {
                return name;
            }
        }
        mix[0].0
    }

    /// Stands a prop with its foot at `at`, if there is room. Returns whether there was.
    fn put(&mut self, name: &str, at: Vec2, fit: Fit) -> MapResult<bool> {
        let id = self.catalog.id(name)?;
        let flipped = fit
            .flipped
            .unwrap_or_else(|| self.random_generator.random_bool(0.5));
        let placement = PropPlacement {
            prop: id,
            foot: (at * TILE_SIZE as f32).round().as_ivec2(),
            flipped,
            art: if self.land.ash_at(at) > 0.5 {
                PropArt::War
            } else {
                PropArt::Faded
            },
        };
        if let Some(area) = placement.blocked_area(self.catalog.spec(id)) {
            if !fit.forced && !self.has_room(area, fit) {
                return Ok(false);
            }
            self.solids.push(area);
        }
        self.props.push(placement);
        Ok(true)
    }

    fn has_room(&self, (min, max): (Vec2, Vec2), fit: Fit) -> bool {
        let tile_size = TILE_SIZE as f32;
        let middle = f32::midpoint(min.x, max.x);
        let on_open_ground = [min.x, middle, max.x].iter().all(|&x| {
            [min.y, max.y].iter().all(|&y| {
                let at = Vec2::new(x, y) / tile_size;
                self.tiles.get(at.floor().as_ivec2()).is_some_and(|kind| {
                    !matches!(kind, TileKind::Water | TileKind::Deck | TileKind::Pit)
                }) && self.land.road_distance(at) >= fit.road
                    && at.distance(tile_center(self.exit)) >= 2.0
            })
        });
        on_open_ground
            && self.solids.iter().all(|(other_min, other_max)| {
                min.x - fit.gap >= other_max.x
                    || other_min.x - fit.gap >= max.x
                    || min.y - fit.gap >= other_max.y
                    || other_min.y - fit.gap >= max.y
            })
    }

    /// The boards the player arrives on, and what a ferryman leaves beside them.
    fn dress_landing(&mut self, landing: IVec2) -> MapResult<()> {
        let shore = landing.as_vec2();
        // The boards' lower end reaches two pixels past the last deck tile.
        let boards = shore - Vec2::new(0.0, 4.0 + 2.0 / TILE_SIZE as f32);
        self.put("dock_short", boards, FRONT)?;
        self.put("canoe", shore + Vec2::new(-2.6, -2.2), FRONT)?;
        self.put("mooring", shore + Vec2::new(1.6, 0.35), FRONT)?;
        self.put("signpost", shore + Vec2::new(2.0, 1.4), FRONT)?;
        Ok(())
    }

    /// The Kingdom's palisade across the road, its gate broken in.
    fn dress_gate(&mut self) -> MapResult<()> {
        let foot = self.land.gate_foot();
        for (across, flipped, name) in [
            (0.0, false, "gate_broken"),
            (-2.45, false, "palisade"),
            (2.45, true, "palisade"),
            (-4.85, false, "palisade"),
            (4.85, true, "palisade"),
        ] {
            let fit = Fit {
                flipped: Some(flipped),
                ..FORCED
            };
            self.put(name, foot + Vec2::new(across, 0.0), fit)?;
        }
        self.put("banner", foot + Vec2::new(-1.9, -1.1), FRONT)?;
        self.put("brazier", foot + Vec2::new(2.2, -1.3), FRONT)?;
        Ok(())
    }

    /// Stands a prop on the ring around a clearing's floor, `angle` degrees from the east,
    /// trying a few spots. `stretch` moves it in or out.
    fn ring(
        &mut self,
        clearing: &Clearing,
        name: &str,
        angle: f32,
        stretch: f32,
        fit: Fit,
    ) -> MapResult<()> {
        const RING: Vec2 = Vec2::new(7.6, 5.4);
        for _ in 0..6 {
            let direction = Vec2::from_angle(angle.to_radians() + self.random(-0.16, 0.16));
            let at = clearing.center + direction * RING * stretch * self.random(0.9, 1.08);
            if self.put(name, at, fit)? {
                break;
            }
        }
        Ok(())
    }

    /// Rings a clearing with what its theme left there. The floor inside stays clear.
    fn dress_clearing(&mut self, clearing: &Clearing, theme: Theme) -> MapResult<()> {
        // Half of all clearings are mirrored, so two of a theme differ.
        let mirrored = self.random_generator.random_bool(0.5);
        let turn = |angle: f32| if mirrored { 180.0 - angle } else { angle };
        let side = if mirrored { -1.0 } else { 1.0 };
        let center = clearing.center;
        let rings: &[(&str, f32, f32, Fit)] = match theme {
            Theme::Farm => &[
                ("cart", 150.0, 1.0, LOOSE),
                ("chopping_block", 175.0, 1.0, LOOSE),
                ("stump", 205.0, 1.0, LOOSE),
                ("rock_moss", 235.0, 1.0, LOOSE),
                ("log_pile", 300.0, 1.0, LOOSE),
                ("hollow_log", 325.0, 1.0, LOOSE),
            ],
            Theme::Stones => &[
                ("boulders", 12.0, 1.05, LOOSE),
                ("standing_stone", 35.0, 1.0, LOOSE),
                ("standing_stone", 62.0, 1.0, LOOSE),
                ("standing_stone", 90.0, 1.0, LOOSE),
                ("standing_stone", 118.0, 1.0, LOOSE),
                ("standing_stone", 146.0, 1.0, LOOSE),
                ("cairn", 168.0, 1.0, LOOSE),
                ("boulder", 200.0, 1.0, LOOSE),
                ("boulder", 245.0, 1.05, LOOSE),
                ("low_stone", 325.0, 1.0, LOOSE),
            ],
            Theme::Felled => &[
                ("cart_broken", 8.0, 1.0, LOOSE),
                ("stump", 25.0, 0.9, LOOSE),
                ("stump", 50.0, 1.1, LOOSE),
                ("log", 65.0, 0.85, LOOSE),
                ("stump", 80.0, 1.05, LOOSE),
                ("coppice", 105.0, 0.95, LOOSE),
                ("log_pile", 120.0, 1.05, LOOSE),
                ("stump", 135.0, 0.85, LOOSE),
                ("log", 160.0, 1.0, LOOSE),
                ("stump", 195.0, 1.0, LOOSE),
                ("stump", 215.0, 1.1, LOOSE),
                ("log", 300.0, 1.0, LOOSE),
                ("stump", 320.0, 0.95, LOOSE),
                ("crate_broken", 350.0, 0.95, LOOSE),
            ],
            Theme::Camp => &[
                ("tent", 62.0, 1.05, FRONT),
                ("tent", 100.0, 1.05, FRONT),
                ("tent", 140.0, 1.08, FRONT),
                ("brazier", 85.0, 0.6, FRONT),
                ("banner", 80.0, 0.8, FRONT),
                ("banner", 170.0, 0.95, FRONT),
                ("chest_looted", 45.0, 0.78, FRONT),
                ("crate_row", 28.0, 1.0, FRONT),
                ("barrel", 12.0, 1.0, FRONT),
                ("crates", 345.0, 0.95, FRONT),
                ("barricade", 198.0, 1.0, LOOSE),
                ("barricade", 222.0, 1.0, LOOSE),
                ("barricade", 318.0, 1.0, LOOSE),
            ],
        };
        for &(name, angle, stretch, fit) in rings {
            self.ring(clearing, name, turn(angle), stretch, fit)?;
        }
        match theme {
            Theme::Farm => {
                for (x, y) in [(1.35, 4.9), (3.2, 5.0), (5.05, 5.1)] {
                    let fence = center + Vec2::new(side * x, y);
                    self.put(
                        "wattle",
                        fence,
                        Fit {
                            flipped: Some(false),
                            ..FORCED
                        },
                    )?;
                }
                for x in [2.6, 4.7] {
                    self.put("garden", center + Vec2::new(side * x, 6.3), FRONT)?;
                }
                self.put("crop_sparse", center + Vec2::new(-side * 1.5, -3.0), FRONT)?;
            }
            Theme::Stones => {
                self.put("low_stone", center + Vec2::new(side * 0.6, 2.8), LOOSE)?;
                self.put("old_remains", center + Vec2::new(side * 3.0, -3.2), LOOSE)?;
            }
            Theme::Felled => {
                for name in ["wood_chips", "faggot", "twigs", "wood_chips"] {
                    self.drop_near(center, name)?;
                }
                self.drop_near(center, "shield")?;
            }
            Theme::Camp => {
                for name in ["shield", "helm", "arrows", "shield", "bones", "crow"] {
                    self.drop_near(center, name)?;
                }
                self.put("fallen", center + Vec2::new(-side * 4.0, -3.4), LOOSE)?;
            }
        }
        Ok(())
    }

    /// Drops something flat somewhere on a clearing's floor.
    fn drop_near(&mut self, center: Vec2, name: &str) -> MapResult<()> {
        let at = center + Vec2::new(self.random(-7.0, 7.0), self.random(-4.5, 3.5));
        self.put(name, at, LOOSE)?;
        Ok(())
    }

    /// Pinches each neck with something solid on both sides of the road.
    fn dress_necks(&mut self) -> MapResult<()> {
        const NORTH: Mix = &[
            ("boulders", 1.0),
            ("boulder", 1.0),
            ("thicket", 1.0),
            ("hollow_log", 1.0),
        ];
        const SOUTH: Mix = &[
            ("boulder", 1.0),
            ("log", 1.0),
            ("stump_big", 0.6),
            ("rock_moss", 1.0),
        ];
        let close = Fit { road: 1.5, ..LOOSE };
        let land = self.land;
        for ends in land.clearings.windows(2) {
            let middle = f32::midpoint(ends[0].center.x, ends[1].center.x);
            for _ in 0..2 {
                let x = middle + self.random(-3.0, 3.0);
                let north = Vec2::new(x, land.forest_edge(x) - self.random(0.4, 1.1));
                let name = self.pick(NORTH);
                self.put(name, north, close)?;
                let x = middle + self.random(-3.5, 3.5);
                let south = Vec2::new(x, land.bank(x) + self.random(0.6, 1.1));
                let name = self.pick(SOUTH);
                self.put(name, south, close)?;
            }
        }
        Ok(())
    }

    /// What the Kingdom's soldiers left behind, thicker toward the gate.
    fn drop_litter(&mut self) -> MapResult<()> {
        const LITTER: Mix = &[
            ("stump", 4.0),
            ("shield", 2.0),
            ("arrows", 2.0),
            ("helm", 1.0),
            ("bones", 1.0),
            ("stake", 1.0),
            ("crow", 1.0),
            ("burnt_sticks", 1.0),
        ];
        let land = self.land;
        for _ in 0..5 * land.clearings.len() {
            let x = 12.0 + (land.size.x - 22.0) * self.random(0.0, 1.0).sqrt();
            let at = Vec2::new(x, land.course_at(x) + self.random(-4.0, 4.0));
            if self.random(0.0, 1.0) < x / land.size.x {
                let name = self.pick(LITTER);
                self.put(name, at, LOOSE)?;
            }
        }
        let last = land.clearings[land.clearings.len() - 1].center.x;
        let x = f32::midpoint(last, land.gate_foot().x) - 1.0;
        let wreck = Vec2::new(x, land.forest_edge(x) - 1.6);
        self.put("cart_broken", wreck, LOOSE)?;
        Ok(())
    }

    /// Fills the thicket with trees, lines the far bank, and lets a few stand in the open.
    fn grow_forest(&mut self) -> MapResult<()> {
        /// Rows of forest worth growing past what the player can see from open ground.
        const DEPTH: f32 = 12.0;
        const FAR_BANK: Mix = &[("oak", 4.0), ("thicket", 1.4), ("slim_tree", 0.5)];
        let land = self.land;
        let gate = land.gate_foot();
        let mut y = -1.2;
        while y < land.size.y + 2.5 {
            let mut x = self.random(-0.6, 0.4);
            while x < land.size.x + 0.6 {
                let at = Vec2::new(x + self.random(-0.5, 0.5), y + self.random(-0.45, 0.45));
                x += 2.15;
                let edge = land.forest_edge(at.x);
                // A trunk on the very edge would stand in a tile that does not block.
                let deep = land.in_forest(at - Vec2::new(0.0, 0.15));
                let on_way_out = (at.x - gate.x).abs() < 2.4 && at.y < gate.y + 5.0;
                if deep && !on_way_out && at.y < edge + DEPTH {
                    let front = at.y < edge + 2.5;
                    let dead = 5.0 * land.ash_at(at);
                    let crowded = front && (at.x - gate.x).abs() < 5.0;
                    let mix = [
                        ("pine", 3.0),
                        ("oak", if crowded { 0.0 } else { 2.6 }),
                        ("thicket", if front { 2.2 } else { 1.4 }),
                        ("slim_tree", if front { 1.8 } else { 0.5 }),
                        ("dead_tree", dead),
                        ("ember_tree", 0.25 * dead),
                    ];
                    let name = self.pick(&mix);
                    self.put(name, at, FORCED)?;
                } else if at.y < land.far_bank(at.x) - 3.0 && self.random(0.0, 1.0) < 0.8 {
                    let name = self.pick(FAR_BANK);
                    self.put(name, at, FORCED)?;
                }
            }
            y += 1.45;
        }
        for _ in 0..7 * land.clearings.len() {
            let x = self.random(13.0, land.size.x - 12.0);
            let at = Vec2::new(x, land.forest_edge(x) - self.random(0.8, 2.6));
            let mix = [
                ("slim_tree", 3.0),
                ("pine", 2.0),
                ("coppice", 1.5),
                ("stump", 1.5),
                ("shrub_flower", 1.5),
                ("dead_tree", 2.0 * x / land.size.x),
            ];
            let name = self.pick(&mix);
            self.put(name, at, Fit { gap: 40.0, ..LOOSE })?;
        }
        Ok(())
    }

    /// Grows grass, flowers and stones in drifts: thick along the forest and the water, thin
    /// where people fight, so enemies stay easy to read.
    fn scatter_clutter(&mut self) -> MapResult<()> {
        const STEP: f32 = 0.72;
        const ROAD: Mix = &[
            ("pebbles", 5.0),
            ("pebble", 2.0),
            ("twigs", 1.0),
            ("gravel_heap", 0.4),
        ];
        let columns = (self.land.size.x / STEP) as i32;
        let rows = (self.land.size.y / STEP) as i32;
        for row in 0..rows {
            for column in 0..columns {
                let jitter = Vec2::new(self.random(0.0, 0.7), self.random(0.0, 0.7));
                let at = IVec2::new(column, row).as_vec2() * STEP + jitter;
                let Some(kind) = self.tiles.get(at.floor().as_ivec2()) else {
                    continue;
                };
                let roll = self.random(0.0, 1.0);
                let name = match kind {
                    TileKind::Water => {
                        let from_banks =
                            (self.land.bank(at.x) - at.y).min(at.y - self.land.far_bank(at.x));
                        (from_banks > 1.1 && roll < 0.022).then_some("lily")
                    }
                    TileKind::Ground | TileKind::Mud | TileKind::Cobblestone => {
                        (roll < 0.035).then(|| self.pick(ROAD))
                    }
                    TileKind::Grass | TileKind::Thicket => {
                        (roll < self.growth(at)).then(|| self.pick_growth(at))
                    }
                    _ => None,
                };
                if let Some(name) = name {
                    self.put(name, at, Fit { gap: 26.0, ..LOOSE })?;
                }
            }
        }
        Ok(())
    }

    /// Chance that something grows at a spot of grass.
    fn growth(&self, at: Vec2) -> f32 {
        let land = self.land;
        let bank = land.bank(at.x);
        let thickness = if at.y < bank {
            0.30
        } else {
            let edge = (land.forest_edge(at.x) - at.y)
                .min(at.x - land.west_edge(at.y))
                .min(land.east_edge(at.y) - at.x);
            if edge < -1.2 {
                return 0.0;
            }
            0.05 + 0.42 * ease(1.0 - edge.abs() / 2.6) + 0.30 * ease(1.0 - (at.y - bank) / 2.0)
        };
        let on_floor = land
            .clearings
            .iter()
            .any(|clearing| ((at - clearing.center) / Vec2::new(7.2, 5.2)).length_squared() < 1.0);
        let between_drifts = land.noise.at(at.x / 3.4 + 11.0, at.y / 3.4) < 0.45;
        let floor_share = if on_floor { 0.25 } else { 1.0 };
        let drift_share = if between_drifts { 0.25 } else { 1.0 };
        thickness * floor_share * drift_share
    }

    /// What grows at a spot: neighbours share a kind, so plants stand in families.
    fn pick_growth(&mut self, at: Vec2) -> &'static str {
        const BANK: Mix<'static> = &[
            ("cattail", 4.0),
            ("grass_green", 2.0),
            ("river_stones", 1.5),
            ("reeds", 1.2),
            ("rock_moss", 1.0),
        ];
        const WAR: Mix<'static> = &[
            ("grass_dead", 5.0),
            ("bush_burnt", 1.5),
            ("bush_dry", 1.5),
            ("pebbles", 2.0),
            ("burnt_sticks", 0.8),
            ("stump_burnt", 0.6),
            ("rock_grey", 1.0),
        ];
        const DRY: Mix<'static> = &[
            ("grass_tall", 3.0),
            ("grass_brown", 3.0),
            ("grass_dead", 2.0),
            ("bush_dry", 1.5),
            ("rock_grey", 0.8),
        ];
        const SHADY: Mix<'static> = &[
            ("fern", 4.0),
            ("mushrooms", 2.0),
            ("ground_leaf", 2.0),
            ("bush", 1.5),
            ("rock_moss", 1.0),
        ];
        const FLOWERS: Mix<'static> = &[
            ("grass_green", 3.0),
            ("flowers_white", 2.0),
            ("flowers_blue", 2.0),
            ("bush_flower", 1.0),
        ];
        const GREEN: Mix<'static> = &[
            ("grass_green", 4.0),
            ("grass_tall", 2.0),
            ("bush", 1.4),
            ("bush_round", 1.0),
            ("bush_berry", 1.0),
            ("flowers_yellow", 0.8),
        ];
        if self.land.ash_at(at) > 0.6 {
            return self.pick(WAR);
        }
        let bank = self.land.bank(at.x);
        let from_water = if at.y >= bank {
            at.y - bank
        } else {
            self.land.far_bank(at.x) - at.y
        };
        if from_water < 1.0 && self.random(0.0, 1.0) < 0.75 {
            return self.pick(BANK);
        }
        let family = self.land.noise.at(at.x / 7.5 + 40.0, at.y / 7.5 + 5.0);
        self.pick(if family < 0.36 {
            DRY
        } else if family < 0.5 {
            SHADY
        } else if family < 0.62 {
            FLOWERS
        } else {
            GREEN
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::build::build_from_recipe;
    use crate::world::map::reach::WalkGrid;
    use crate::world::map::recipe_catalog::{RecipeCatalog, load_recipe_catalog};

    const SEEDS: std::ops::Range<u64> = 0..120;

    fn catalog() -> RecipeCatalog {
        load_recipe_catalog().expect("the shipped recipes load")
    }

    fn moor(catalog: &RecipeCatalog, seed: u64) -> MapBlueprint {
        let recipe = catalog.named("WildMoor").expect("the recipe ships");
        build_from_recipe(recipe, seed, &catalog.library).expect("every seed builds")
    }

    #[test]
    fn everything_on_the_moor_can_be_walked_to() {
        let catalog = catalog();
        for seed in SEEDS {
            let blueprint = moor(&catalog, seed);
            let cut_off = WalkGrid::new(&blueprint, &catalog.library.props).cut_off();
            assert!(cut_off.is_empty(), "seed {seed} cuts off {cut_off:?}");
        }
    }

    #[test]
    fn everyone_on_the_drawn_maps_can_be_walked_to() {
        let catalog = catalog();
        let moor = catalog.named("Moor").expect("the recipe ships");
        for recipe in [catalog.hub(), moor] {
            let map = build_from_recipe(recipe, 1, &catalog.library).expect("the map builds");
            let cut_off = WalkGrid::new(&map, &catalog.library.props).cut_off();
            assert!(cut_off.is_empty(), "a drawn map cuts off {cut_off:?}");
        }
    }

    #[test]
    fn every_clearing_has_room_for_a_pack() {
        const FLOOR: IVec2 = IVec2::new(12, 9);
        let catalog = catalog();
        for seed in SEEDS {
            let blueprint = moor(&catalog, seed);
            let grid = WalkGrid::new(&blueprint, &catalog.library.props);
            let camps = blueprint
                .placements
                .iter()
                .filter(|placement| matches!(placement.kind, PlacementKind::Enemy(_)));
            assert!(camps.count() >= 10, "seed {seed} lacks enemies");
            // The land is the first thing rolled, so the same seed gives the same clearings.
            let mut context = PlaceContext::new(blueprint.map_size());
            let mut copy = MapBlueprint::new(
                blueprint.map_size(),
                TileKind::Grass,
                blueprint.zone,
                blueprint.recipe.clone(),
                seed,
            );
            let mut generator = crate::world::map::build::Stage::Structures
                .random_generator(catalog.named("WildMoor").expect("the recipe ships"), seed);
            build_moor(
                &mut copy,
                &mut context,
                &catalog.library.props,
                4,
                &mut generator,
            )
            .expect("every seed builds");
            assert_eq!(
                copy.props, blueprint.props,
                "seed {seed} replays differently"
            );
            for number in 1..=4 {
                let center = context.structure_centers_by_name[&clearing_name(number)];
                let share = grid.open_share(center - FLOOR / 2, FLOOR);
                assert!(
                    share > 0.85,
                    "seed {seed}: only {share:.2} of clearing {number}'s floor is open"
                );
            }
        }
    }
}
