//! Where characters can stand and walk once props are in the way.

use std::collections::{HashSet, VecDeque};

use bevy::prelude::*;

use super::blueprint::{MapBlueprint, Placement, PlacementKind};
use super::props::{PropCatalog, PropPlacement};
use super::spawn::TILE_SIZE;
use crate::prelude::*;

/// Radius of the collider under every walking character (see `physical_collider`).
const BODY_RADIUS: f32 = 10.0;
/// Side of one walk-grid cell, in pixels.
const CELL: i32 = 8;
const TILE: f32 = TILE_SIZE as f32;
/// Half-extents around an exit's center that the player's feet can touch it from: its portal
/// plus a little of `PlayerInteractionRadius`.
const EXIT_REACH: Vec2 = Vec2::new(24.0, 40.0);

/// Where the feet of a character placed on `tile` land, in map pixels.
fn feet_on(tile: IVec2) -> Vec2 {
    (tile.as_vec2() + 0.5) * TILE + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET)
}

/// Whether a body standing at `feet` would touch the area.
fn touches(feet: Vec2, (min, max): (Vec2, Vec2)) -> bool {
    feet.distance_squared(feet.clamp(min, max)) < BODY_RADIUS * BODY_RADIUS
}

/// Tiles where a character would be spawned inside a solid prop.
pub(super) fn standing_room(props: &[PropPlacement], catalog: &PropCatalog) -> HashSet<IVec2> {
    let mut taken = HashSet::new();
    for area in props
        .iter()
        .filter_map(|prop| prop.blocked_area(catalog.spec(prop.prop)))
    {
        // Feet land below their tile, so look one tile further up.
        let first = (area.0 / TILE).floor().as_ivec2() - IVec2::ONE;
        let last = (area.1 / TILE).floor().as_ivec2() + IVec2::new(1, 2);
        for y in first.y..=last.y {
            for x in first.x..=last.x {
                let tile = IVec2::new(x, y);
                if touches(feet_on(tile), area) {
                    taken.insert(tile);
                }
            }
        }
    }
    taken
}

/// The map as a fine grid of places where a character's feet fit.
pub(super) struct WalkGrid<'a> {
    blueprint: &'a MapBlueprint,
    size: IVec2,
    open: Vec<bool>,
}

impl<'a> WalkGrid<'a> {
    pub(super) fn new(blueprint: &'a MapBlueprint, catalog: &PropCatalog) -> Self {
        let size = blueprint.map_size().as_ivec2() * TILE_SIZE as i32 / CELL;
        let mut grid = Self {
            blueprint,
            size,
            open: vec![true; (size.x * size.y) as usize],
        };
        for (tile, kind) in blueprint.tiles.iter() {
            if kind.blocks_ground() {
                let min = tile.as_vec2() * TILE;
                grid.block((min, min + TILE));
            }
        }
        for prop in &blueprint.props {
            if let Some(area) = prop.blocked_area(catalog.spec(prop.prop)) {
                grid.block(area);
            }
        }
        grid
    }

    fn index(&self, cell: IVec2) -> Option<usize> {
        (cell.cmpge(IVec2::ZERO).all() && cell.cmplt(self.size).all())
            .then(|| (cell.y * self.size.x + cell.x) as usize)
    }

    fn center(cell: IVec2) -> Vec2 {
        (cell.as_vec2() + 0.5) * CELL as f32
    }

    fn cell_at(position: Vec2) -> IVec2 {
        (position / CELL as f32).floor().as_ivec2()
    }

    fn block(&mut self, area: (Vec2, Vec2)) {
        let first = Self::cell_at(area.0 - BODY_RADIUS);
        let last = Self::cell_at(area.1 + BODY_RADIUS);
        for y in first.y..=last.y {
            for x in first.x..=last.x {
                let cell = IVec2::new(x, y);
                if touches(Self::center(cell), area)
                    && let Some(index) = self.index(cell)
                {
                    self.open[index] = false;
                }
            }
        }
    }

    /// Every open cell a character placed on `start` can walk to.
    fn flood(&self, start: IVec2) -> Vec<bool> {
        let mut seen = vec![false; self.open.len()];
        let mut queue = VecDeque::new();
        let origin = Self::cell_at(feet_on(start));
        // The start may sit a pixel into a cell that the grid counts as blocked.
        for y in -1..=1 {
            for x in -1..=1 {
                queue.push_back(origin + IVec2::new(x, y));
            }
        }
        while let Some(cell) = queue.pop_front() {
            let Some(index) = self.index(cell) else {
                continue;
            };
            if seen[index] || !self.open[index] {
                continue;
            }
            seen[index] = true;
            queue.extend([IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y].map(|step| cell + step));
        }
        seen
    }

    /// Tiles where a character would be placed out of the player's reach.
    pub(super) fn cut_off_tiles(&self) -> Vec<IVec2> {
        let Ok(start) = self.blueprint.player_start() else {
            return Vec::new();
        };
        let reached = self.flood(start);
        self.blueprint
            .tiles
            .iter()
            .map(|(tile, _)| tile)
            .filter(|&tile| {
                let cell = self.index(Self::cell_at(feet_on(tile)));
                !cell.is_some_and(|cell| reached[cell])
            })
            .collect()
    }

    /// Placements whose tile the player cannot walk to.
    pub(super) fn cut_off(&self) -> Vec<Placement> {
        let Ok(start) = self.blueprint.player_start() else {
            return Vec::new();
        };
        let reached = self.flood(start);
        self.blueprint
            .placements
            .iter()
            .filter(|placement| {
                // A way out works from anywhere the player touches it; the rest is walked up to.
                let (middle, reach) = match placement.kind {
                    PlacementKind::Exit => ((placement.tile.as_vec2() + 0.5) * TILE, EXIT_REACH),
                    _ => (feet_on(placement.tile), Vec2::splat(CELL as f32)),
                };
                let first = Self::cell_at(middle - reach);
                let last = Self::cell_at(middle + reach);
                !(first.y..=last.y).any(|y| {
                    (first.x..=last.x).any(|x| {
                        self.index(IVec2::new(x, y))
                            .is_some_and(|cell| reached[cell])
                    })
                })
            })
            .copied()
            .collect()
    }

    /// Whether the player can walk to every exit.
    pub(super) fn has_way_out(&self) -> bool {
        !self
            .cut_off()
            .iter()
            .any(|placement| matches!(placement.kind, PlacementKind::Exit))
    }
}

#[cfg(test)]
impl WalkGrid<'_> {
    /// Share of a tile rectangle where a character's feet fit.
    pub(super) fn open_share(&self, min: IVec2, size: IVec2) -> f32 {
        let per_tile = TILE_SIZE as i32 / CELL;
        let (first, count) = (min * per_tile, size * per_tile);
        let open = (0..count.y)
            .flat_map(|y| (0..count.x).map(move |x| first + IVec2::new(x, y)))
            .filter(|&cell| self.index(cell).is_some_and(|index| self.open[index]))
            .count();
        open as f32 / (count.x * count.y) as f32
    }
}
