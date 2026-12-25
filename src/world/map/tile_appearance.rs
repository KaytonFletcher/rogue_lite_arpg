//! Picks tile atlas slots for the map's tilemap layers, and holds the dual-grid and seeded
//! noise helpers the painted ground shares.
//!
//! Ground marks (fissures, scorch) and haze are drawn on a dual grid: every rendered tile
//! sits on the corner where four cells meet and picks one of 16 pieces from which of those
//! cells hold the mark (the corner mask: bit0 north-west, bit1 north-east, bit2 south-west,
//! bit3 south-east). Walls, wood floors and dead zones stay on the cell grid above them. The
//! terrain itself is painted by `ground.rs`.
//!
//! `tools/tileset/build_atlas.py` builds the atlas these offsets point into. Pure grid math
//! with no backend detail; spawning stays in `spawn.rs`.

use bevy::prelude::{IVec2, UVec2};

use super::tiles::{GroundMark, TileGrid, TileKind};

/// Tiles per atlas row.
const ATLAS_COLUMNS: u32 = 16;
/// Fill variants per dual layer, stored on the row after its 16 transition pieces.
const FILL_VARIANTS: u16 = 8;
/// First of the wood floor variants.
const WOOD_FILLS: u32 = 0;
/// Opaque tile drawn over dead-zone cells.
const VOID: u32 = 15;
/// First wall piece; the offsets below index from here.
const WALL_FIRST: u32 = 16;
/// Wall caps for vertical runs, keyed by flank mask (bit0 exposed west, bit1 exposed east):
/// blank, west cap, east cap, both caps.
const WALL_TOP_MID: [u32; 4] = [13, 11, 10, 12];
/// Wall caps for run tops, same flank mask: top, top-left, top-right, all.
const WALL_TOP_EDGE: [u32; 4] = [0, 1, 2, 3];
/// Wall face pieces keyed by side mask (bit0 wall west, bit1 wall east): isolated, east end,
/// west end. Mask 3 (both sides) rolls a straight variant instead.
const WALL_FACE_ENDS: [u32; 3] = [19, 18, 17];
/// Straight face variants with an outlined bottom row.
const WALL_FACE_STRAIGHTS: [u32; 3] = [14, 15, 16];
/// First haze piece. Piece `mask` holds [`HAZE_FRAMES`] consecutive animation frames.
const HAZE_FIRST: u32 = 112;
/// Animation frames per haze piece.
pub(super) const HAZE_FRAMES: u32 = 4;
/// Corner mask with all four cells covered: a fill tile rather than a transition piece.
const FULL: u8 = 15;

/// Variant salts, so layers sharing a corner don't roll in lockstep.
const WOOD_SALT: u32 = 7;
const WALL_SALT: u32 = 8;

/// The four cells around a dual-grid corner and their mask bits. The dual tile at `corner`
/// covers cells `corner - (1, 1)` through `corner`; `+y` is north.
const CORNERS: [(IVec2, u8); 4] = [
    (IVec2::new(-1, 0), 1),  // north-west
    (IVec2::new(0, 0), 2),   // north-east
    (IVec2::new(-1, -1), 4), // south-west
    (IVec2::new(0, -1), 8),  // south-east
];

/// First atlas slot of a ground mark's 16 transition pieces.
fn mark_first(mark: GroundMark) -> u32 {
    match mark {
        GroundMark::Fissure => 48,
        GroundMark::Scorch => 80,
    }
}

/// Size of the dual grid for a map: one more corner than cells on each axis.
pub(super) fn dual_size(map_size: UVec2) -> UVec2 {
    map_size + UVec2::ONE
}

/// Returns which of the four cells around `corner` satisfy `covers`. Cells past the map edge
/// read as the nearest edge cell, so layers run off the map without drawing a border.
pub(super) fn corner_mask<T: Copy>(
    grid: &TileGrid<T>,
    corner: IVec2,
    covers: impl Fn(T) -> bool,
) -> u8 {
    let last_cell = grid.size().as_ivec2() - IVec2::ONE;
    CORNERS.iter().fold(0, |mask, &(offset, bit)| {
        let cell = (corner + offset).clamp(IVec2::ZERO, last_cell);
        let value = grid.get(cell).expect("a clamped cell lies inside the grid");
        if covers(value) { mask | bit } else { mask }
    })
}

/// Picks the piece for a corner mask: nothing when no corner is covered, a seeded fill
/// variant when all four are, and the matching transition piece otherwise.
fn dual_piece(first: u32, mask: u8, seed: u64, salt: u32, corner: IVec2) -> Option<u32> {
    match mask {
        0 => None,
        FULL => {
            Some(first + ATLAS_COLUMNS + u32::from(tile_variant(seed, salt, corner, FILL_VARIANTS)))
        }
        _ => Some(first + u32::from(mask)),
    }
}

/// Piece for one ground mark at a dual-grid corner, or `None` where it draws nothing.
pub(super) fn mark_piece(
    marks: &TileGrid<Option<GroundMark>>,
    seed: u64,
    mark: GroundMark,
    corner: IVec2,
) -> Option<u32> {
    let covered = corner_mask(marks, corner, |cell| cell == Some(mark));
    dual_piece(mark_first(mark), covered, seed, 16 + mark as u32, corner)
}

/// First animation frame of the haze piece at a dual-grid corner, or `None` without haze.
pub(super) fn haze_piece(haze: &TileGrid<bool>, corner: IVec2) -> Option<u32> {
    let mask = corner_mask(haze, corner, |hazy| hazy);
    (mask != 0).then(|| HAZE_FIRST + u32::from(mask) * HAZE_FRAMES)
}

/// Smooth value noise in `0..=1` on a lattice `spacing` cells wide: neighbouring cells read
/// nearly the same value, so what follows it holds for a few cells at a time.
pub(super) fn smooth_noise(seed: u64, salt: u32, cell: IVec2, spacing: i32) -> f32 {
    let lattice = IVec2::new(cell.x.div_euclid(spacing), cell.y.div_euclid(spacing));
    let smooth = |offset: i32| {
        let t = offset as f32 / spacing as f32;
        t * t * (3.0 - 2.0 * t)
    };
    let fx = smooth(cell.x.rem_euclid(spacing));
    let fy = smooth(cell.y.rem_euclid(spacing));
    let value = |offset: IVec2| f32::from(tile_variant(seed, salt, lattice + offset, 1000)) / 999.0;
    let south = value(IVec2::ZERO) * (1.0 - fx) + value(IVec2::X) * fx;
    let north = value(IVec2::Y) * (1.0 - fx) + value(IVec2::ONE) * fx;
    south * (1.0 - fy) + north * fy
}

/// Cell-grid piece drawn above the terrain: walls, wood floors and the dead-zone void.
pub(super) fn cell_piece(tiles: &TileGrid<TileKind>, seed: u64, tile: IVec2) -> Option<u32> {
    match tiles.get(tile)? {
        TileKind::Wall => Some(WALL_FIRST + wall_piece(tiles, seed, tile)),
        TileKind::Wood => {
            Some(WOOD_FILLS + u32::from(tile_variant(seed, WOOD_SALT, tile, FILL_VARIANTS)))
        }
        TileKind::DeadZone => Some(VOID),
        TileKind::Ground
        | TileKind::Mud
        | TileKind::Grass
        | TileKind::Thicket
        | TileKind::Water
        | TileKind::Deck
        | TileKind::Pit
        | TileKind::Cobblestone => None,
    }
}

/// Picks a side-view wall piece from wall neighbours (`+y` is north). Off-map reads as wall,
/// closing the map border ring.
///
/// A wall with more mass to the south shows its cap; north-south runs show only their caps
/// (the camera never sees their faces); otherwise the brick face with a cap lip shows. Caps
/// border only exposed edges: run tops always lip the north side, flanks only where no wall
/// neighbour sits.
fn wall_piece(tiles: &TileGrid<TileKind>, seed: u64, tile: IVec2) -> u32 {
    let wall = |offset: IVec2| {
        tiles
            .get(tile + offset)
            .is_none_or(|kind| kind == TileKind::Wall)
    };
    let north_wall = wall(IVec2::new(0, 1));
    let south_wall = wall(IVec2::new(0, -1));
    let east_wall = wall(IVec2::new(1, 0));
    let west_wall = wall(IVec2::new(-1, 0));
    // Flank mask: bit0 exposed west, bit1 exposed east.
    let flank = usize::from(!west_wall) | (usize::from(!east_wall) << 1);
    if north_wall && south_wall {
        // Cap continues vertically: border only the exposed flanks.
        WALL_TOP_MID[flank]
    } else if south_wall {
        // Run top (no wall north): the north lip always shows; flanks only when exposed.
        WALL_TOP_EDGE[flank]
    } else {
        // Only outlined-base pieces show: a face implies no wall below.
        let side = usize::from(west_wall) | (usize::from(east_wall) << 1);
        if side == 3 {
            let pick = tile_variant(seed, WALL_SALT, tile, WALL_FACE_STRAIGHTS.len() as u16);
            WALL_FACE_STRAIGHTS[usize::from(pick)]
        } else {
            WALL_FACE_ENDS[side]
        }
    }
}

/// Returns a deterministic variant in `0..variant_count` for a tile or corner.
///
/// Identical `(seed, salt, tile)` triples always map to the same variant; adjacent tiles get
/// decorrelated values. The splitmix64 finalizer is what spreads the low bits of
/// `tile.x`/`tile.y` so neighbouring tiles don't all pick the same variant. Each layer passes
/// its own salt, so layers sharing a corner don't roll in lockstep.
pub(super) fn tile_variant(seed: u64, salt: u32, tile: IVec2, variant_count: u16) -> u16 {
    debug_assert!(
        variant_count > 0,
        "the hash is reduced modulo variant_count, which divides by zero"
    );

    let mut hash = seed
        ^ u64::from(salt).wrapping_mul(0x9E37_79B1_85EB_CA87)
        ^ u64::from(tile.x as u32).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ u64::from(tile.y as u32).wrapping_mul(0x1656_67B1_9E37_79F9);

    hash ^= hash >> 30;
    hash = hash.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    hash ^= hash >> 27;
    hash = hash.wrapping_mul(0x94D0_49BB_1331_11EB);
    hash ^= hash >> 31;

    (hash % u64::from(variant_count)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_noise_is_smooth_and_bounded() {
        for x in -8..8 {
            for y in -8..8 {
                let here = smooth_noise(7, 61, IVec2::new(x, y), 4);
                let next = smooth_noise(7, 61, IVec2::new(x + 1, y), 4);
                assert!((0.0..=1.0).contains(&here), "noise {here} is out of range");
                assert!(
                    (here - next).abs() < 0.5,
                    "neighbouring cells read close values, {here} vs {next}"
                );
            }
        }
    }

    #[test]
    fn corner_mask_bits_follow_compass_corners() {
        // Marked only in the north-west cell of a 2x2 map: the middle corner sees bit0.
        for (cell, bit) in [
            (IVec2::new(0, 1), 1),
            (IVec2::new(1, 1), 2),
            (IVec2::new(0, 0), 4),
            (IVec2::new(1, 0), 8),
        ] {
            let mut cells = TileGrid::new(UVec2::new(2, 2), false);
            cells.set(cell, true);
            let mask = corner_mask(&cells, IVec2::ONE, |marked| marked);
            assert_eq!(mask, bit, "only cell {cell} is marked");
        }
    }

    #[test]
    fn lone_mark_gets_its_four_corner_pieces() {
        let mut marks = TileGrid::new(UVec2::new(3, 3), None);
        marks.set(IVec2::ONE, Some(GroundMark::Scorch));
        let first = mark_first(GroundMark::Scorch);
        let mut corners_drawn: Vec<_> = (0..4)
            .flat_map(|y| (0..4).map(move |x| IVec2::new(x, y)))
            .filter_map(|corner| mark_piece(&marks, 0, GroundMark::Scorch, corner))
            .map(|piece| piece - first)
            .collect();
        corners_drawn.sort_unstable();
        assert_eq!(
            corners_drawn,
            [1, 2, 4, 8],
            "a lone cell is drawn by its four corner pieces"
        );
    }

    #[test]
    fn covered_corners_pick_a_fill_variant() {
        let marks = TileGrid::new(UVec2::new(2, 2), Some(GroundMark::Fissure));
        let fills = mark_first(GroundMark::Fissure) + ATLAS_COLUMNS;
        for corner in [IVec2::ONE, IVec2::ZERO] {
            let piece = mark_piece(&marks, 3, GroundMark::Fissure, corner)
                .expect("the mark covers every corner, edge cells reaching past the map");
            assert!(
                (fills..fills + u32::from(FILL_VARIANTS)).contains(&piece),
                "a covered corner draws a fill, got {piece}"
            );
        }
    }

    #[test]
    fn haze_frames_follow_the_mask() {
        let mut haze = TileGrid::new(UVec2::new(2, 2), false);
        haze.set(IVec2::new(0, 1), true);
        assert_eq!(
            haze_piece(&haze, IVec2::new(1, 1)),
            Some(HAZE_FIRST + HAZE_FRAMES),
            "mask 1 starts one block of frames in"
        );
        assert_eq!(
            haze_piece(&haze, IVec2::new(2, 0)),
            None,
            "no haze, no tile"
        );
    }

    #[test]
    fn variants_are_deterministic_and_in_range() {
        for x in -4..4 {
            for y in -4..4 {
                let tile = IVec2::new(x, y);
                let variant = tile_variant(42, 3, tile, FILL_VARIANTS);
                assert!(variant < FILL_VARIANTS, "variant {variant} is out of range");
                assert_eq!(
                    variant,
                    tile_variant(42, 3, tile, FILL_VARIANTS),
                    "same inputs roll the same variant"
                );
            }
        }
    }
}
