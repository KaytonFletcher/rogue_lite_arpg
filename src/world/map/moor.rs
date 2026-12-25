//! The moor landscape: a river along the south, forest to the north, and a road that joins
//! fighting clearings on its way from a landing in the west to a broken gate in the east. The
//! west is green; ash takes over on the way to the Kingdom's camp.
//!
//! The land follows one curve, the course: open ground runs beside it, wide at each clearing and
//! narrow between them, so every fight has room and every way on is a choke point. Positions are
//! in tiles from the map's bottom-left corner, y up. Big things stand north of the open floor,
//! because a tall sprite hides whatever is behind it.

mod dress;
mod land;

use bevy::prelude::*;
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use self::dress::Dresser;
use self::land::{LANDING, Land};
use super::blueprint::{MapBlueprint, MapError, Placement, PlacementKind};
use super::placement::PlaceContext;
use super::props::PropCatalog;
use super::tiles::{TileGrid, TileKind};

/// Structure name that a clearing's center is recorded under, counted from 1 in the west.
pub(super) fn clearing_name(number: u32) -> String {
    format!("Clearing_{number}")
}

/// Tiles from one clearing's center to the next that leave room for a neck between them.
const MIN_SPACING: f32 = 22.0;
/// Rows the river, both banks and the forest need.
const MIN_HEIGHT: u32 = 42;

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
            assert!(camps.count() >= 12, "seed {seed} lacks enemies");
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
