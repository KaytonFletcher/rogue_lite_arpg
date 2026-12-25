//! Finds the roads on a map and lays two broken cart ruts along each.
//!
//! A road is a run of bare earth 2 to 6 cells high that carries on from one column of cells
//! to the next. Only roads that run across the map get ruts, as on the mock's river road; wider
//! earth is a yard, and a path up the map is a footpath. `ground.rs` paints the ruts wherever
//! bare earth shows.

use bevy::math::IVec2;

use super::ground_pieces::GroundCells;
use super::spawn::TILE_SIZE;
use super::tile_appearance::tile_variant;

/// Highest run of earth that still counts as a road, in cells.
const ROAD_MAX: i32 = 6;
const ROAD_MIN: i32 = 2;
/// Shortest road worth rutting, in cells.
const ROAD_LENGTH: usize = 5;
/// Distance of each rut from the middle of the road, in pixels.
const RUT_SIDE: f32 = 9.0;
/// Ruts are drawn or skipped in stretches this long, in pixels.
const DASH: u32 = 18;
const RUT_SALT: u32 = 94;

/// Rut pixels of a map: for each pixel column, the pixel rows, both from the north-west.
pub(super) struct CartRuts {
    rows: Vec<Vec<u32>>,
}

impl CartRuts {
    /// No ruts at all.
    pub(super) fn none() -> Self {
        Self { rows: Vec::new() }
    }

    /// Whether the map pixel lies in a rut.
    pub(super) fn contains(&self, x: u32, y: u32) -> bool {
        self.rows
            .get(x as usize)
            .is_some_and(|rows| rows.contains(&y))
    }

    pub(super) fn new(cells: &GroundCells, seed: u64) -> Self {
        let size = cells.size();
        let mut columns: Vec<Vec<Run>> = (0..size.x as i32).map(|x| runs(cells, x)).collect();
        let mut rows = vec![Vec::new(); (size.x * TILE_SIZE) as usize];
        for start in 0..columns.len() {
            while let Some(first) = columns[start].pop() {
                let mut road = vec![first];
                while let Some(column) = columns.get_mut(start + road.len())
                    && let Some(next) = column
                        .iter()
                        .position(|run| run.meets(road[road.len() - 1]))
                {
                    road.push(column.swap_remove(next));
                }
                if road.len() >= ROAD_LENGTH {
                    lay_ruts(&road, start as u32, size.y, seed, &mut rows);
                }
            }
        }
        Self { rows }
    }
}

/// Bare earth between two rows of one cell column, `top` exclusive, counted from the south.
#[derive(Clone, Copy)]
struct Run {
    bottom: i32,
    top: i32,
}

impl Run {
    fn middle(self) -> f32 {
        (self.bottom + self.top) as f32 / 2.0
    }

    fn meets(self, other: Self) -> bool {
        self.bottom < other.top && other.bottom < self.top
    }
}

/// The runs of earth in cell column `x` that have a road's height.
fn runs(cells: &GroundCells, x: i32) -> Vec<Run> {
    let height = cells.size().y as i32;
    let mut runs = Vec::new();
    let mut bottom = 0;
    for y in 0..=height {
        if y < height && cells.is_earth(IVec2::new(x, y)) {
            continue;
        }
        if (ROAD_MIN..=ROAD_MAX).contains(&(y - bottom)) {
            runs.push(Run { bottom, top: y });
        }
        bottom = y + 1;
    }
    runs
}

/// Adds the two ruts of a road whose first cell column is `start`.
fn lay_ruts(road: &[Run], start: u32, map_height: u32, seed: u64, rows: &mut [Vec<u32>]) {
    let tile = TILE_SIZE as f32;
    // The middle of the road, averaged over five columns so it sweeps instead of stepping.
    let middles: Vec<f32> = (0..road.len())
        .map(|index| {
            let near = &road[index.saturating_sub(2)..(index + 3).min(road.len())];
            near.iter().map(|run| run.middle()).sum::<f32>() / near.len() as f32
        })
        .collect();
    for offset in 0..road.len() as u32 * TILE_SIZE {
        let along = (offset as f32 / tile - 0.5).clamp(0.0, (road.len() - 1) as f32);
        let west = along as usize;
        let east = (west + 1).min(road.len() - 1);
        let middle = middles[west] + (middles[east] - middles[west]) * along.fract();
        let from_north = (map_height as f32 - middle) * tile;
        let x = start * TILE_SIZE + offset;
        for (lane, side) in [(0, -RUT_SIDE), (1, RUT_SIDE)] {
            let dash = IVec2::new((x / DASH) as i32, 0);
            if tile_variant(seed, RUT_SALT + lane, dash, 4) != 0 {
                rows[x as usize].push((from_north + side) as u32);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::UVec2;

    use super::*;
    use crate::world::map::tiles::{TileGrid, TileKind, TileRect};

    fn ruts_of(earth: TileRect) -> CartRuts {
        let mut tiles = TileGrid::new(UVec2::new(20, 12), TileKind::Grass);
        assert!(
            tiles.fill_rect(&earth, TileKind::Ground),
            "the earth fits the map"
        );
        CartRuts::new(&GroundCells::new(&tiles, 1), 1)
    }

    #[test]
    fn a_road_gets_two_ruts_astride_its_middle() {
        let road = TileRect {
            min: IVec2::new(0, 4),
            size: UVec2::new(20, 3),
        };
        let ruts = ruts_of(road);
        let middle = (12.0 - 5.5) * TILE_SIZE as f32;
        let mut drawn = 0;
        for rows in &ruts.rows {
            assert!(rows.len() <= 2, "a road has two ruts, got {rows:?}");
            for &row in rows {
                drawn += 1;
                assert!(
                    ((row as f32 - middle).abs() - RUT_SIDE).abs() <= 1.0,
                    "row {row} is not {RUT_SIDE}px off the middle at {middle}"
                );
            }
        }
        let whole = 2 * ruts.rows.len();
        assert!(
            drawn > whole / 2 && drawn < whole,
            "ruts are broken lines, {drawn} of {whole} pixels drawn"
        );
    }

    #[test]
    fn yards_and_footpaths_have_no_ruts() {
        for size in [UVec2::new(12, 9), UVec2::new(3, 10)] {
            let ruts = ruts_of(TileRect {
                min: IVec2::ONE,
                size,
            });
            assert!(
                ruts.rows.iter().all(Vec::is_empty),
                "earth of {size} cells is no cart road"
            );
        }
    }
}
