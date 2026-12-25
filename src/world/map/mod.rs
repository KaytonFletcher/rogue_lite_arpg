//! Map pipeline: recipe -> blueprint -> spawned world.
//!
//! ```text
//! map_recipes.ron ──load (recipe_catalog.rs)──▶ RecipeCatalog { recipes, structures }
//!                               │ MapRequest (Hub | Weighted | Named)
//!                               ▼
//! build_from_recipe(recipe, seed) ──▶ MapBlueprint { tiles, placements, recipe, seed }
//!   │ PlaceRule::{Fixed, Random, NearStructure, Edge}
//!   │ + PlaceContext { reserved, structure_centers_by_name, points, keep_clear }
//!   ▼ OnEnter(SpawnMap), chained:
//!   populate_map_tiles ─▶ spawn_ground: dirt, mud, stone, grass, shore and river painted into
//!   │                        one sprite per 512px chunk (ground.rs, pieces picked in
//!   │                        ground_pieces.rs), then tilemap layer children (bevy_ecs_tilemap,
//!   │                        tile_atlas.png): ground marks, the cell grid (walls, wood, void)
//!   │                        and haze above characters (picked in tile_appearance.rs)
//!   spawn_colliders    ─▶ merged Static rects over blocking runs (Wall/Water/DeadZone)
//!   spawn_props        ─▶ prop sprites, baked shadow layer, colliders (props/)
//!   (while playing)       water.rs: glints, laps, fish │ air.rs: ash, leaves │ props/: flames,
//!                         smoke, gusts, crows, hens. Loose pixels go through `world::specks`
//!   spawn_placements   ─▶ player transform │ SpawnEnemies/Npcs/Chests │ portal Exit
//!   TileToWorld: tile ◄──► world conversions (single source of truth)
//! ```
//!
//! Design notes:
//! - `build.rs` owns determinism: the same (recipe, seed) maps to the same blueprint, and the
//!   blueprint keeps both, so `MapRequest::Named { recipe, seed }` replays it.
//! - Recipes list everything they place in `spawns` (what, count, at, separation); structures and
//!   spawns pick their location from the same `Location` options.
//! - Build order: size, structures, fixed-anchor spawns, player start (kept the recipe's
//!   `start_clearance` from enemies), exits, enemies, chests, NPCs (see `Stage`).
//! - `MapBlueprint` is renderer-agnostic data (`TileGrid<TileKind>`, mark and haze grids,
//!   placements). All backend detail (`TilemapBundle`, atlas slots) stays inside `spawn.rs` and
//!   `tile_appearance.rs`.
//! - Structures are glyph grids (: = transparent, letters = placements over floor); builtin
//!   features (`EmptySquare`, `Pond`, ...) are picked by reserved kind name and share footprint
//!   reservation. Portals sit one tile inside a solid wall border; no doorway is carved.
//! - Props (trees, houses, clutter) come from structures' `props` lists and from landscapes such as
//!   `Moor`; `props.ron` holds what each one looks like, blocks and casts. The border of a map with
//!   a landscape is `Thicket` (forest) and `Water` instead of `Wall`.
//! - `validate()` (single `PlayerStart`, at least one `Exit`, solid border, spawnable disjoint
//!   placements) runs at generation time; startup additionally rebuilds seeds 0..=8 per recipe as a
//!   smoke test.
//! - Dev builds: editing `map_recipes.ron` rebuilds the current map in place; the workbench's World
//!   panel loads any recipe, and rebuilds or rerolls the current one.

mod air;
mod blueprint;
mod build;
mod cart_ruts;
mod footing;
mod ground;
mod ground_pieces;
mod moor;
mod placement;
mod props;
mod reach;
mod recipe;
mod recipe_catalog;
mod spawn;
mod structures;
mod tile_appearance;
mod tiles;
mod water;

use ::bevy::prelude::*;

pub use self::blueprint::{MapBlueprint, Zone};
pub use self::build::{MapRequest, NextMap};
pub use self::footing::{Footing, Ground};
#[cfg(feature = "dev_tools")]
pub use self::recipe::MapRecipe;
#[cfg(feature = "dev")]
pub use self::recipe_catalog::RecipeCatalog;
pub use self::spawn::{TILE_SIZE, TileToWorld};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((
        air::plugin,
        build::plugin,
        ground::plugin,
        props::plugin,
        spawn::plugin,
        water::plugin,
    ));
}
