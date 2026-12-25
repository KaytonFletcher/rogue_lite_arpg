//! Picks ground edge pieces: which 32px piece of an edge sheet each layer draws at a corner.
//!
//! Like the walls' atlas, ground layers sit on a dual grid: a tile covers the corner where
//! four cells meet, and its mask says which of them hold the layer (bit0 north-west, bit1
//! north-east, bit2 south-west, bit3 south-east). Sixteen pieces per layer would make every
//! border a chain of the same quarter circles, so a piece also depends on how its border
//! crosses the two tile sides it runs through:
//!
//! ```text
//! crossing state = (curl on the far side + 1) * 3 + offset
//!   curl    which way the border bends past the side: round its own cell (-1), on (0), away (1)
//!   offset  one of three seeded positions along the side
//! ```
//!
//! Both tiles sharing a side read the same six cells and the same seed, so they always agree
//! where and at what slope the border passes, and a staircase of cells is drawn as a slant.
//! `tools/tileset/build_ground.py` draws the pieces in the order of [`piece_index`]. Pure grid
//! math; painting is in `ground.rs`.

use bevy::prelude::{IVec2, UVec2};

use super::tile_appearance::{corner_mask, smooth_noise, tile_variant};
use super::tiles::{TileGrid, TileKind};

/// Pieces per crossing: three curls by three offsets.
const CROSSING_STATES: usize = 9;
/// Masks whose border crosses exactly two sides, in sheet order.
const TWO_CROSSING_MASKS: [u8; 12] = [1, 2, 3, 4, 5, 7, 8, 10, 11, 12, 13, 14];
/// The masks among them with a border straight through the tile.
const STRAIGHT_MASKS: [u8; 4] = [3, 5, 10, 12];
/// Masks with two opposite corners covered. Their four crossings are always plain.
const SADDLE_MASKS: [u8; 2] = [6, 9];
/// First sheet slot of the saddles, after every two-crossing piece.
const SADDLE_FIRST: usize = TWO_CROSSING_MASKS.len() * CROSSING_STATES * CROSSING_STATES;
/// First sheet slot of the second drawings of uncurled straight pieces.
const STRAIGHT_ALT_FIRST: usize = SADDLE_FIRST + SADDLE_MASKS.len();
/// The state both tiles of a side fall back to when either is a saddle: middle offset.
const PLAIN_OFFSET: usize = 1;
/// Deepest water step that has its own fill.
pub(super) const DEEPEST: u8 = 4;

const ALT_SALT: u32 = 77;
const SHORE_SALT: u32 = 90;
const OFFSET_SALT: u32 = 40;
/// Lattice spacing, in cells, of the noise that turns a shore from bank to beach.
const SHORE_CELLS: i32 = 5;
/// Where that noise is above this, silt covers the whole first row of grass beside the water.
const WIDE_BEACH: f32 = 0.52;

/// Bare land a cell shows once walls, water and floors are taken off it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Surface {
    Dirt,
    Mud,
    Stone,
    Grass,
    /// Wide beach. No tile kind has it; [`GroundCells::new`] lays it along the water.
    Silt,
}

impl Surface {
    fn of(kind: TileKind) -> Option<Self> {
        match kind {
            TileKind::Ground => Some(Self::Dirt),
            TileKind::Mud => Some(Self::Mud),
            TileKind::Cobblestone => Some(Self::Stone),
            TileKind::Grass | TileKind::Thicket => Some(Self::Grass),
            TileKind::Water
            | TileKind::Deck
            | TileKind::Pit
            | TileKind::Wall
            | TileKind::Wood
            | TileKind::DeadZone => None,
        }
    }
}

/// What a ground layer covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cover {
    /// Cells of one land surface.
    Surface(Surface),
    /// Silt, and the grass around it, which is painted over it.
    Beach,
    /// Every cell that isn't water. Its border is the shore.
    Land,
    /// Water at least this many steps from land.
    Depth(u8),
    /// Torn holes.
    Pit,
}

impl Cover {
    fn salt(self) -> u32 {
        match self {
            Self::Surface(Surface::Dirt) => 0,
            Self::Surface(Surface::Grass) => 2,
            Self::Surface(Surface::Mud) => 3,
            Self::Surface(Surface::Stone) => 4,
            Self::Land => 5,
            Self::Depth(steps) => 6 + u32::from(steps),
            Self::Pit => 16,
            Self::Surface(Surface::Silt) | Self::Beach => 17,
        }
    }
}

/// One tile of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Piece {
    /// The layer doesn't reach this tile.
    Nothing,
    /// The layer fills the tile.
    Full,
    /// Slot of an edge piece in the layer's sheet.
    Edge(u16),
}

/// A map's cells as the ground sees them.
pub(super) struct GroundCells {
    seed: u64,
    /// Land under every cell. Water, walls and floors take the nearest open land, so a
    /// border never follows them: the shore, the wall or the floor drawn on top does.
    surface: TileGrid<Surface>,
    /// The same with stone taken off too: what grows up between the slabs of an outcrop.
    under_stone: TileGrid<Surface>,
    /// Steps to the nearest dry cell, diagonals included; 0 on land.
    depth: TileGrid<u8>,
    pits: TileGrid<bool>,
    /// Cells with silt, and grass cells next to one.
    beach: TileGrid<bool>,
}

impl GroundCells {
    pub(super) fn new(tiles: &TileGrid<TileKind>, seed: u64) -> Self {
        let mut pits = TileGrid::new(tiles.size(), false);
        for (cell, kind) in tiles.iter() {
            pits.set(cell, kind == TileKind::Pit);
        }
        Self {
            seed,
            surface: spread_land(tiles, |_| true),
            under_stone: spread_land(tiles, |surface| surface != Surface::Stone),
            depth: water_depth(tiles),
            pits,
            beach: TileGrid::new(tiles.size(), false),
        }
    }

    /// Turns the grass beside some stretches of water into silt, except under `ash`, which hides
    /// the difference.
    pub(super) fn with_beaches(mut self, ash: &TileGrid<u8>) -> Self {
        let is_beach = |cell: IVec2| {
            self.surface.get(cell) == Some(Surface::Grass)
                && ash.get(cell).is_none_or(|ash| ash < 128)
                && self.depth(cell) <= 1
                && STEPS.iter().any(|&step| self.depth(cell + step) == 1)
                && smooth_noise(self.seed, SHORE_SALT, cell, SHORE_CELLS) > WIDE_BEACH
        };
        let beach: Vec<_> = self
            .surface
            .iter()
            .map(|(cell, _)| cell)
            .filter(|&cell| is_beach(cell))
            .collect();
        for cell in beach {
            self.surface.set(cell, Surface::Silt);
            self.under_stone.set(cell, Surface::Silt);
            self.beach.set(cell, true);
            for step in AROUND {
                if self.surface.get(cell + step) == Some(Surface::Grass) {
                    self.beach.set(cell + step, true);
                }
            }
        }
        self
    }

    /// Map size in cells.
    pub(super) fn size(&self) -> UVec2 {
        self.surface.size()
    }

    /// Steps from `cell` to the nearest dry one: 0 on land and off the map.
    pub(super) fn depth(&self, cell: IVec2) -> u8 {
        self.depth.get(cell).unwrap_or(0)
    }

    /// Whether `cell` is bare earth on the map.
    pub(super) fn is_earth(&self, cell: IVec2) -> bool {
        self.surface.get(cell) == Some(Surface::Dirt)
            && self.depth(cell) == 0
            && self.pits.get(cell) == Some(false)
    }

    /// Which of the four cells around `corner` hold `cover`.
    fn mask(&self, cover: Cover, corner: IVec2) -> u8 {
        match cover {
            Cover::Surface(Surface::Stone) => {
                corner_mask(&self.surface, corner, |cell| cell == Surface::Stone)
            }
            Cover::Surface(surface) => {
                corner_mask(&self.under_stone, corner, |cell| cell == surface)
            }
            Cover::Beach => corner_mask(&self.beach, corner, |silty| silty),
            Cover::Land => corner_mask(&self.depth, corner, |depth| depth == 0),
            Cover::Depth(steps) => corner_mask(&self.depth, corner, |depth| depth >= steps),
            Cover::Pit => corner_mask(&self.pits, corner, |pit| pit),
        }
    }

    /// The piece `cover`'s layer draws on the dual tile at `corner`.
    pub(super) fn piece(&self, cover: Cover, corner: IVec2) -> Piece {
        let mask = self.mask(cover, corner);
        match mask {
            0 => return Piece::Nothing,
            15 => return Piece::Full,
            _ => {}
        }
        let Some(mask_index) = TWO_CROSSING_MASKS.iter().position(|&m| m == mask) else {
            let saddle = usize::from(mask == SADDLE_MASKS[1]);
            return Piece::Edge((SADDLE_FIRST + saddle) as u16);
        };
        let mut states = SIDES
            .iter()
            .filter(|side| side.is_crossed(mask))
            .map(|side| self.crossing(cover, corner, mask, side));
        let (Some(first), Some(second)) = (states.next(), states.next()) else {
            unreachable!("every mask but a saddle crosses two sides, {mask} does not");
        };
        let straight = STRAIGHT_MASKS.iter().position(|&m| m == mask);
        if let Some(straight) = straight
            && first.far == 0
            && second.far == 0
            && tile_variant(self.seed, ALT_SALT, corner, 2) == 1
        {
            let slot = STRAIGHT_ALT_FIRST + straight * 9 + first.offset * 3 + second.offset;
            return Piece::Edge(slot as u16);
        }
        Piece::Edge(piece_index(mask_index, first.state(), second.state()) as u16)
    }

    /// How `cover`'s border crosses one side of the dual tile at `corner`.
    fn crossing(&self, cover: Cover, corner: IVec2, mask: u8, side: &Side) -> Crossing {
        let far_mask = self.mask(cover, corner + side.step);
        let near = side.curl(mask, false);
        match side.curl(far_mask, true) {
            Some(far) => Crossing {
                far,
                offset: self.offset(cover, corner + side.cell, side.across),
            },
            // The next tile is a saddle, which only has a plain crossing. Bending on the way
            // this tile already bends gives the same one.
            None => Crossing {
                far: near.unwrap_or(0),
                offset: PLAIN_OFFSET,
            },
        }
    }

    /// Seeded offset of the crossing between `cell` and its neighbour to the east, or to the
    /// south for a side that runs `across` the map.
    fn offset(&self, cover: Cover, cell: IVec2, across: bool) -> usize {
        let salt = cover.salt() * 2 + u32::from(across) + OFFSET_SALT;
        if cover != Cover::Land {
            return usize::from(tile_variant(self.seed, salt, cell, 3));
        }
        // On a shore the offset sets the width of the beach, which should hold for a few
        // cells at a time: smooth noise, roughened a little.
        let rough = f32::from(tile_variant(self.seed, salt, cell, 1000)) / 999.0 - 0.5;
        let noise = smooth_noise(self.seed, SHORE_SALT, cell, SHORE_CELLS) + rough * 0.3;
        match noise {
            n if n < 0.3 => 0,
            n if n < 0.5 => 1,
            _ => 2,
        }
    }
}

/// Sheet slot of the piece for a two-crossing mask and its crossing states.
fn piece_index(mask_index: usize, first: usize, second: usize) -> usize {
    (mask_index * CROSSING_STATES + first) * CROSSING_STATES + second
}

/// One side of a dual tile that a border may cross.
struct Side {
    /// Mask bits of the two corners on the side.
    ends: (u8, u8),
    /// Mask bits of the corners past each end, on this tile's own side.
    past: (u8, u8),
    /// Step to the neighbouring dual tile.
    step: IVec2,
    /// Offset from the corner to the first end's cell.
    cell: IVec2,
    /// Whether the side runs up and down, so its ends sit north and south of each other.
    across: bool,
}

/// Sides in sheet order: north, west, east, south.
const SIDES: [Side; 4] = [
    Side {
        ends: (1, 2),
        past: (4, 8),
        step: IVec2::new(0, 1),
        cell: IVec2::new(-1, 0),
        across: false,
    },
    Side {
        ends: (1, 4),
        past: (2, 8),
        step: IVec2::new(-1, 0),
        cell: IVec2::new(-1, 0),
        across: true,
    },
    Side {
        ends: (2, 8),
        past: (1, 4),
        step: IVec2::new(1, 0),
        cell: IVec2::new(0, 0),
        across: true,
    },
    Side {
        ends: (4, 8),
        past: (1, 2),
        step: IVec2::new(0, -1),
        cell: IVec2::new(-1, -1),
        across: false,
    },
];

impl Side {
    fn is_crossed(&self, mask: u8) -> bool {
        (mask & self.ends.0 != 0) != (mask & self.ends.1 != 0)
    }

    /// How the border bends after crossing into the tile with `mask`: -1 round its own cell, 0
    /// straight on, 1 the other way, `None` in a saddle. `far` reads the neighbour's mask,
    /// where this side is the opposite one.
    fn curl(&self, mask: u8, far: bool) -> Option<i32> {
        let (ends, past) = if far {
            (self.past, self.ends)
        } else {
            (self.ends, self.past)
        };
        // In the neighbour the shared corners sit where this tile has its past corners.
        let (inside, outside) = if mask & ends.0 != 0 {
            (past.0, past.1)
        } else {
            (past.1, past.0)
        };
        match (mask & inside != 0, mask & outside != 0) {
            (false, false) => Some(-1),
            (true, false) => Some(0),
            (true, true) => Some(1),
            (false, true) => None,
        }
    }
}

/// How a border passes a tile side, seen from one of the two tiles.
struct Crossing {
    /// Curl past the side.
    far: i32,
    offset: usize,
}

impl Crossing {
    fn state(&self) -> usize {
        (self.far + 1) as usize * 3 + self.offset
    }
}

/// Steps to the eight cells around one.
const AROUND: [IVec2; 8] = [
    IVec2::new(-1, 1),
    IVec2::new(0, 1),
    IVec2::new(1, 1),
    IVec2::new(-1, 0),
    IVec2::new(1, 0),
    IVec2::new(-1, -1),
    IVec2::new(0, -1),
    IVec2::new(1, -1),
];

/// Four orthogonal steps.
const STEPS: [IVec2; 4] = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];

/// Land that passes `keep` under every cell: its own, or that of the nearest cell which has
/// some.
fn spread_land(tiles: &TileGrid<TileKind>, keep: impl Fn(Surface) -> bool) -> TileGrid<Surface> {
    let mut found = TileGrid::new(tiles.size(), None);
    let mut front = Vec::new();
    for (cell, kind) in tiles.iter() {
        if let Some(surface) = Surface::of(kind).filter(|&surface| keep(surface)) {
            found.set(cell, Some(surface));
            front.push((cell, surface));
        }
    }
    while !front.is_empty() {
        let mut next = Vec::new();
        for (cell, surface) in front {
            for step in STEPS {
                if found.get(cell + step) == Some(None) {
                    found.set(cell + step, Some(surface));
                    next.push((cell + step, surface));
                }
            }
        }
        front = next;
    }
    let mut land = TileGrid::new(tiles.size(), Surface::Dirt);
    for (cell, surface) in found.iter() {
        land.set(cell, surface.unwrap_or(Surface::Dirt));
    }
    land
}

/// Steps from each water cell to the nearest dry one, capped at [`DEEPEST`]. Past the map
/// edge the water is taken to run on.
fn water_depth(tiles: &TileGrid<TileKind>) -> TileGrid<u8> {
    let mut depth = TileGrid::new(tiles.size(), 0);
    for (cell, kind) in tiles.iter() {
        if matches!(kind, TileKind::Water | TileKind::Deck) {
            depth.set(cell, DEEPEST);
        }
    }
    for step in 1..DEEPEST {
        let last = depth.clone();
        for (cell, value) in last.iter() {
            let near_shore = value == DEEPEST
                && (-1..=1)
                    .any(|y| (-1..=1).any(|x| last.get(cell + IVec2::new(x, y)) == Some(step - 1)));
            if near_shore {
                depth.set(cell, step);
            }
        }
    }
    depth
}

#[cfg(test)]
mod tests {
    use super::*;

    const COVERS: [Cover; 7] = [
        Cover::Surface(Surface::Grass),
        Cover::Surface(Surface::Stone),
        Cover::Surface(Surface::Mud),
        Cover::Beach,
        Cover::Land,
        Cover::Depth(2),
        Cover::Pit,
    ];

    /// Builds a grid from text rows, top row north.
    fn grid(rows: &[&str]) -> TileGrid<TileKind> {
        let size = UVec2::new(rows[0].len() as u32, rows.len() as u32);
        let mut tiles = TileGrid::new(size, TileKind::Ground);
        for (row_index, row) in rows.iter().enumerate() {
            for (x, glyph) in row.chars().enumerate() {
                let y = rows.len() - 1 - row_index;
                let kind = TileKind::from_glyph(glyph).expect("test glyphs are tile glyphs");
                tiles.set(IVec2::new(x as i32, y as i32), kind);
            }
        }
        tiles
    }

    /// A map of random cells: every mask and every neighbourhood turns up somewhere.
    fn random_cells(seed: u64) -> GroundCells {
        let kinds = [
            TileKind::Grass,
            TileKind::Grass,
            TileKind::Ground,
            TileKind::Mud,
            TileKind::Cobblestone,
            TileKind::Water,
            TileKind::Water,
            TileKind::Pit,
        ];
        let mut tiles = TileGrid::new(UVec2::new(40, 40), TileKind::Grass);
        for y in 0..40 {
            for x in 0..40 {
                let cell = IVec2::new(x, y);
                let roll = tile_variant(seed, 1, cell / 2, kinds.len() as u16);
                tiles.set(cell, kinds[usize::from(roll)]);
            }
        }
        GroundCells::new(&tiles, seed).with_beaches(&TileGrid::new(tiles.size(), 0))
    }

    fn corners(cells: &GroundCells) -> impl Iterator<Item = IVec2> {
        let size = cells.size().as_ivec2();
        (0..=size.y).flat_map(move |y| (0..=size.x).map(move |x| IVec2::new(x, y)))
    }

    /// Place, slope and offset of a crossing, the way the sheets draw it: (near curl + far
    /// curl) moves it along the side, (far - near) tilts it.
    fn drawn_crossing(
        cells: &GroundCells,
        cover: Cover,
        corner: IVec2,
        side: &Side,
    ) -> (i32, i32, usize) {
        let mask = cells.mask(cover, corner);
        if SADDLE_MASKS.contains(&mask) {
            return (0, 0, PLAIN_OFFSET);
        }
        let crossing = cells.crossing(cover, corner, mask, side);
        let near = side.curl(mask, false).expect("only saddles have no curl");
        let sum = near + crossing.far;
        // Two curls the same way cancel to a plain middle, see SHIFT in build_ground.py.
        let shift = if sum.abs() == 1 { sum } else { 0 };
        (shift, crossing.far - near, crossing.offset)
    }

    #[test]
    fn neighbouring_tiles_agree_on_every_crossing() {
        for seed in 0..14 {
            let cells = random_cells(seed);
            for cover in COVERS {
                for corner in corners(&cells) {
                    // North pairs with the next tile's south, east with its west.
                    for (here, there) in [(&SIDES[0], &SIDES[3]), (&SIDES[2], &SIDES[1])] {
                        if !here.is_crossed(cells.mask(cover, corner)) {
                            continue;
                        }
                        let (shift, tilt, offset) = drawn_crossing(&cells, cover, corner, here);
                        let (their_shift, their_tilt, their_offset) =
                            drawn_crossing(&cells, cover, corner + here.step, there);
                        assert_eq!(
                            (shift, tilt, offset),
                            (their_shift, -their_tilt, their_offset),
                            "seed {seed}, {cover:?}: tiles at {corner} and its neighbour across \
                             {} draw the border at different places",
                            here.step
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn slots_stay_inside_the_sheet() {
        let last = STRAIGHT_ALT_FIRST + STRAIGHT_MASKS.len() * 9;
        assert!(
            last <= 32 * 32,
            "a sheet holds 1024 pieces, {last} are used"
        );
        let mut used = std::collections::BTreeSet::new();
        for seed in 0..14 {
            let cells = random_cells(seed);
            for cover in COVERS {
                for corner in corners(&cells) {
                    if let Piece::Edge(slot) = cells.piece(cover, corner) {
                        assert!(usize::from(slot) < last, "slot {slot} is past the sheet");
                        used.insert(slot);
                    }
                }
            }
        }
        assert!(
            used.len() > 700,
            "random maps should reach most pieces, only {} came up",
            used.len()
        );
    }

    #[test]
    fn long_edges_do_not_repeat_one_piece() {
        let row = ",".repeat(40);
        let dirt = ".".repeat(40);
        let cells = GroundCells::new(&grid(&[&row, &dirt]), 9);
        let pieces: Vec<_> = (1..40)
            .map(|x| cells.piece(Cover::Surface(Surface::Grass), IVec2::new(x, 1)))
            .collect();
        let mut distinct = pieces.clone();
        distinct.sort_by_key(|piece| format!("{piece:?}"));
        distinct.dedup();
        assert!(
            distinct.len() >= 8,
            "a straight edge should mix many drawings, got {}",
            distinct.len()
        );
    }

    #[test]
    fn staircase_is_drawn_as_a_slant() {
        // Grass above a one-in-one staircase of dirt: no tile along it may be a straight run.
        let cells = GroundCells::new(
            &grid(&[",,,,,,", ",,,,,.", ",,,,..", ",,,...", ",,....", ",....."]),
            3,
        );
        // The map's edge straightens the first step.
        for step in 2..5 {
            let corner = IVec2::new(step, step);
            let cover = Cover::Surface(Surface::Grass);
            let mask = cells.mask(cover, corner);
            for side in SIDES.iter().filter(|side| side.is_crossed(mask)) {
                let (shift, tilt, _) = drawn_crossing(&cells, cover, corner, side);
                assert_eq!(
                    (shift, tilt.abs()),
                    (0, 2),
                    "a diagonal crosses at {corner} half way along and at 45 degrees"
                );
            }
        }
    }

    #[test]
    fn water_and_walls_take_the_land_beside_them() {
        let cells = GroundCells::new(&grid(&[",,~~..", "##~~.."]), 0);
        for (x, surface) in [(0, Surface::Grass), (3, Surface::Dirt), (5, Surface::Dirt)] {
            assert_eq!(
                cells.surface.get(IVec2::new(x, 0)),
                Some(surface),
                "cell {x} of the bottom row"
            );
        }
    }

    #[test]
    fn stone_lies_over_the_land_around_it() {
        let cells = GroundCells::new(&grid(&[",,,,", ",cc,", ",,,,"]), 0);
        let middle = IVec2::new(2, 1);
        assert_eq!(
            cells.piece(Cover::Surface(Surface::Grass), middle),
            Piece::Full,
            "turf runs on under an outcrop, to show between its slabs"
        );
        assert!(
            matches!(
                cells.piece(Cover::Surface(Surface::Stone), middle),
                Piece::Edge(_)
            ),
            "the outcrop itself has a rim"
        );
    }

    #[test]
    fn water_deepens_away_from_land_but_not_from_the_map_edge() {
        let cells = GroundCells::new(&grid(&["~~~~~~,"; 5]), 0);
        let depths: Vec<_> = (0..7).map(|x| cells.depth(IVec2::new(x, 2))).collect();
        assert_eq!(
            depths,
            [4, 4, 4, 3, 2, 1, 0],
            "depth counts steps from land"
        );
    }

    #[test]
    fn docks_are_water_to_the_ground() {
        let cells = GroundCells::new(&grid(&["~=~,"]), 0);
        assert_eq!(
            cells.depth(IVec2::new(1, 0)),
            2,
            "the river runs under a dock"
        );
    }
}
