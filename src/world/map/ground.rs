//! Paints a map's ground: dirt, mud, stone, grass, shore and river as one picture per chunk.
//!
//! ```text
//! tilesets/ground/<zone>/*.png ──loaded──▶ GroundSheets (palette indices, per zone)
//! MapBlueprint.tiles ─▶ GroundCells ─▶ one Piece per layer and dual tile (ground_pieces.rs)
//!                                       │
//!                paint_chunk: for each pixel, top layer first ─▶ 512px chunk sprites
//! ```
//!
//! Design notes:
//! - The ground is painted once, when the map spawns, instead of drawn as tilemap layers.
//!   An edge piece only says *where* grass is; the grass itself is one large picture read by map
//!   position. That is what keeps fills from being cut at tile lines, and it can't be done
//!   with tiles that carry their own pixels. It also replaces some 5 tiles per cell with a few
//!   dozen sprites.
//! - A pixel of a sheet is drawn as it is, unless it has one of the colours in `keys.png`;
//!   then that fill shows. Any sheet with the same piece order can be dropped in.
//! - Where a map's `ash` field rises, the same shapes are painted from the `ash` sheets instead.
//!   Ash settles on grass in splotches (`spread_mask.png` ranks how early each pixel goes);
//!   earth, shore and river gray over in a few flat steps.
//! - Edge pieces are read through a slow drift of a few pixels, so no border runs straight.
//! - Collision stays on the cell grid (`spawn.rs`). Borders are drawn within about 8px of it.

use bevy::asset::RenderAssetUsages;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::ComputeTaskPool;

use super::blueprint::{MapBlueprint, Zone};
use super::cart_ruts::CartRuts;
use super::ground_pieces::{Cover, GroundCells, Piece, Surface};
use super::spawn::TILE_SIZE;
use super::tile_appearance::tile_variant;
use super::tiles::TileGrid;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnExit(AppState::AssetLoading), read_ground_sheets);
    app.add_systems(Update, animate_glints.in_set(InGameSystems::Vfx));
}

/// Width and height of a painted ground sprite, in map pixels.
const CHUNK: u32 = 512;
/// Tiles per edge sheet row.
const SHEET_COLUMNS: u32 = 32;
/// Palette index of pixels that let the layer below show.
const CLEAR: u8 = 0;

// ---------------------------------------------------------------------------
// Sheets
// ---------------------------------------------------------------------------

/// Pictures that wrap, in the order of the colours in `keys.png`.
#[derive(Clone, Copy, Debug)]
enum Fill {
    Dirt,
    Grass,
    Mud,
    Stone,
    Silt,
    Shallows,
    River,
    DeepRiver,
    Channel,
    Pit,
}

/// File names of the [`Fill`] pictures, in the same order.
const FILL_FILES: [&str; 10] = [
    "dirt", "grass", "mud", "stone", "silt", "water0", "water1", "water2", "water3", "pit",
];

/// Sheets of edge pieces.
#[derive(Clone, Copy, Debug)]
enum EdgeSheet {
    Pit,
    Depth,
    Shore,
    Grass,
    Stone,
    Mud,
}

/// File names of the [`EdgeSheet`]s, in the same order.
const EDGE_FILES: [&str; 6] = [
    "pit_edge",
    "depth_edge",
    "shore_edge",
    "grass_edge",
    "stone_edge",
    "mud_edge",
];

/// One layer of the ground.
struct Layer {
    cover: Cover,
    sheet: EdgeSheet,
    /// Shown where the layer covers a whole tile; `None` lets the layers below show.
    full: Option<Fill>,
    /// Shown where the layer doesn't reach at all.
    empty: Option<Fill>,
    /// Replaces every fill the sheet asks for, for a sheet shared by several layers.
    shows: Option<Fill>,
    /// How ash takes the layer.
    ash: AshTakes,
}

/// How ash settles on what a pixel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AshTakes {
    /// Splotch by splotch: a pixel is either clean or covered.
    InSplotches,
    /// By graying over a little at a time.
    Slowly,
}

impl Layer {
    const fn land(surface: Surface, sheet: EdgeSheet, fill: Fill) -> Self {
        Self {
            cover: Cover::Surface(surface),
            sheet,
            full: Some(fill),
            empty: None,
            shows: None,
            ash: AshTakes::InSplotches,
        }
    }

    const fn water(steps: u8, fill: Fill) -> Self {
        Self {
            cover: Cover::Depth(steps),
            sheet: EdgeSheet::Depth,
            full: Some(fill),
            empty: None,
            shows: Some(fill),
            ash: AshTakes::Slowly,
        }
    }
}

/// Every layer over the dirt, top to bottom.
const LAYERS: [Layer; 8] = [
    Layer {
        cover: Cover::Pit,
        sheet: EdgeSheet::Pit,
        full: Some(Fill::Pit),
        empty: None,
        shows: None,
        ash: AshTakes::InSplotches,
    },
    Layer::water(4, Fill::Channel),
    Layer::water(3, Fill::DeepRiver),
    Layer::water(2, Fill::River),
    // The shore's sheet holds the beach, the bank and the first water, so all of them lie
    // over whatever the land is made of.
    Layer {
        cover: Cover::Land,
        sheet: EdgeSheet::Shore,
        full: None,
        empty: Some(Fill::Shallows),
        shows: None,
        ash: AshTakes::Slowly,
    },
    // Stone over grass: its picture has clear gaps, and the turf shows between the slabs.
    Layer::land(Surface::Stone, EdgeSheet::Stone, Fill::Stone),
    Layer::land(Surface::Grass, EdgeSheet::Grass, Fill::Grass),
    Layer::land(Surface::Mud, EdgeSheet::Mud, Fill::Mud),
];

/// A picture in palette indices.
struct Picture {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Picture {
    fn at(&self, x: u32, y: u32) -> u8 {
        self.pixels[(y * self.width + x) as usize]
    }

    /// The pixel at a map position, repeating the picture.
    fn wrapped(&self, x: u32, y: u32) -> u8 {
        self.at(x % self.width, y % self.height)
    }
}

/// One zone's ground art, ready to paint from.
struct ZoneSheets {
    /// Colour of each palette index. Index 0 is [`CLEAR`].
    colors: Vec<[u8; 4]>,
    /// The fill each palette index stands for in an edge sheet.
    keys: Vec<Option<Fill>>,
    fills: Vec<Picture>,
    edges: Vec<Picture>,
    glint: Color,
    /// Colour of cart ruts.
    rut: [u8; 4],
}

impl ZoneSheets {
    fn read(files: &GroundFiles, images: &Assets<Image>) -> Result<Self> {
        const FILLS: [Fill; 10] = [
            Fill::Dirt,
            Fill::Grass,
            Fill::Mud,
            Fill::Stone,
            Fill::Silt,
            Fill::Shallows,
            Fill::River,
            Fill::DeepRiver,
            Fill::Channel,
            Fill::Pit,
        ];
        let mut palette = Palette::default();
        let mut read = |name: &str| -> Result<Picture> {
            let handle = files
                .get(name)
                .ok_or_else(|| format!("ground sheet {name}.png is not listed in TileAssets"))?;
            let image = images
                .get(handle)
                .ok_or_else(|| format!("ground sheet {name}.png is not loaded"))?;
            palette
                .read(image)
                .map_err(|error| format!("ground sheet {name}.png: {error}").into())
        };
        let key_row = read("keys")?;
        let [.., glint, rut] = key_row.pixels[..] else {
            return Err("keys.png is too short".into());
        };
        if key_row.pixels.len() != FILLS.len() + 2 {
            return Err("keys.png needs one pixel per fill, then the glints and ruts".into());
        }
        let fills = FILL_FILES
            .iter()
            .map(|name| read(name))
            .collect::<Result<_>>()?;
        let edges = EDGE_FILES
            .iter()
            .map(|name| read(name))
            .collect::<Result<_>>()?;
        let mut keys = vec![None; palette.colors.len()];
        for (fill, &index) in FILLS.into_iter().zip(&key_row.pixels) {
            keys[usize::from(index)] = Some(fill);
        }
        let [red, green, blue, _] = palette.colors[usize::from(glint)];
        let rut = palette.colors[usize::from(rut)];
        Ok(Self {
            colors: palette.colors,
            keys,
            fills,
            edges,
            glint: Color::srgb_u8(red, green, blue),
            rut,
        })
    }
}

/// Collects the colours of a zone's pictures.
struct Palette {
    colors: Vec<[u8; 4]>,
    indices: HashMap<[u8; 4], u8>,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            colors: vec![[0; 4]],
            indices: HashMap::default(),
        }
    }
}

impl Palette {
    fn read(&mut self, image: &Image) -> std::result::Result<Picture, String> {
        if image.texture_descriptor.format != TextureFormat::Rgba8UnormSrgb {
            return Err("expected an 8-bit RGBA picture".to_owned());
        }
        let data = image
            .data
            .as_ref()
            .ok_or("its pixels were already dropped")?;
        let (texels, _) = data.as_chunks::<4>();
        let pixels = texels
            .iter()
            .map(|&texel| self.index(texel))
            .collect::<std::result::Result<_, _>>()?;
        Ok(Picture {
            width: image.width(),
            height: image.height(),
            pixels,
        })
    }

    fn index(&mut self, color: [u8; 4]) -> std::result::Result<u8, String> {
        if color[3] == 0 {
            return Ok(CLEAR);
        }
        if let Some(&index) = self.indices.get(&color) {
            return Ok(index);
        }
        let index = u8::try_from(self.colors.len())
            .map_err(|_| "a zone's ground may use at most 255 colours".to_owned())?;
        self.colors.push(color);
        self.indices.insert(color, index);
        Ok(index)
    }
}

/// Ground art of every zone, decoded once from [`TileAssets`].
#[derive(Resource)]
pub(super) struct GroundSheets {
    village: ZoneSheets,
    moor: ZoneSheets,
    /// Painted in place of a zone's own sheets where ash lies.
    ash: ZoneSheets,
    /// How early ash takes each pixel, 0 first. Any share of the picture lies below that share
    /// of 256.
    ash_spread: Picture,
}

impl GroundSheets {
    fn zone(&self, zone: Zone) -> &ZoneSheets {
        match zone {
            Zone::Village => &self.village,
            Zone::Moor => &self.moor,
        }
    }
}

/// Decodes the ground art and frees the images: only the painted chunks go to the GPU.
fn read_ground_sheets(
    mut commands: Commands,
    tiles: Res<TileAssets>,
    mut images: ResMut<Assets<Image>>,
) -> Result {
    commands.insert_resource(GroundSheets {
        village: ZoneSheets::read(&tiles.village_ground, &images)?,
        moor: ZoneSheets::read(&tiles.moor_ground, &images)?,
        ash: ZoneSheets::read(&tiles.ash_ground, &images)?,
        ash_spread: read_mask(&tiles.ash_spread, &images)?,
    });
    images.remove(&tiles.ash_spread);
    for files in [&tiles.village_ground, &tiles.moor_ground, &tiles.ash_ground] {
        for handle in files.values() {
            images.remove(handle);
        }
    }
    Ok(())
}

/// Reads a gray picture as plain values.
fn read_mask(handle: &Handle<Image>, images: &Assets<Image>) -> Result<Picture> {
    let image = images.get(handle).ok_or("the ash mask is not loaded")?;
    let data = image.data.as_ref().ok_or("the ash mask lost its pixels")?;
    let texel = data.len() / (image.width() * image.height()) as usize;
    Ok(Picture {
        width: image.width(),
        height: image.height(),
        pixels: data.iter().step_by(texel.max(1)).copied().collect(),
    })
}

// ---------------------------------------------------------------------------
// Painting
// ---------------------------------------------------------------------------

/// Spacing of the drift lattice, in map pixels.
const DRIFT_CELLS: u32 = 48;
/// Furthest an edge is drawn from where its piece has it, in pixels, on either axis.
const DRIFT: f32 = 4.0;
const DRIFT_X_SALT: u32 = 91;
const DRIFT_Y_SALT: u32 = 92;

/// Flat steps in which earth and water gray over.
const ASH_STEPS: f32 = 6.0;
/// How far the spread mask roughens those steps, as a share of ash.
const ASH_ROUGHNESS: f32 = 1.4;

/// Everything needed to paint any part of one map's ground.
struct GroundPainter<'a> {
    zone: &'a ZoneSheets,
    sheets: &'a GroundSheets,
    ash: &'a TileGrid<u8>,
    /// Map size in pixels.
    size: UVec2,
    /// Dual tiles per row: one more than the map has cells.
    columns: u32,
    /// Pieces of each layer by dual tile, row by row from the north-west.
    pieces: Vec<Vec<Piece>>,
    ruts: CartRuts,
    /// Drift at each lattice point, row by row from the north-west.
    drift: Vec<Vec2>,
    drift_columns: u32,
}

impl<'a> GroundPainter<'a> {
    fn new(sheets: &'a GroundSheets, blueprint: &'a MapBlueprint, cells: &GroundCells) -> Self {
        let seed = blueprint.seed;
        let map_size = cells.size();
        let size = map_size * TILE_SIZE;
        let pieces = LAYERS
            .iter()
            .map(|layer| {
                (0..=map_size.y)
                    .rev()
                    .flat_map(|y| (0..=map_size.x).map(move |x| IVec2::new(x as i32, y as i32)))
                    .map(|corner| cells.piece(layer.cover, corner))
                    .collect()
            })
            .collect();
        let lattice = size / DRIFT_CELLS + 2;
        let roll = |salt, point| f32::from(tile_variant(seed, salt, point, 1000)) / 499.5 - 1.0;
        let drift = (0..lattice.y)
            .flat_map(|y| (0..lattice.x).map(move |x| IVec2::new(x as i32, y as i32)))
            .map(|point| Vec2::new(roll(DRIFT_X_SALT, point), roll(DRIFT_Y_SALT, point)) * DRIFT)
            .collect();
        Self {
            zone: sheets.zone(blueprint.zone),
            sheets,
            ash: &blueprint.ash,
            size,
            columns: map_size.x + 1,
            pieces,
            ruts: match blueprint.zone {
                Zone::Village => CartRuts::none(),
                Zone::Moor => CartRuts::new(cells, seed),
            },
            drift,
            drift_columns: lattice.x,
        }
    }

    /// Paints the `size` pixels whose north-west corner is at `origin`, as RGBA rows. Map
    /// pixels count from the map's north-west corner.
    fn paint(&self, origin: UVec2, size: UVec2) -> Vec<u8> {
        let mut picture = Vec::with_capacity((size.x * size.y * 4) as usize);
        for y in origin.y..origin.y + size.y {
            for x in origin.x..origin.x + size.x {
                picture.extend_from_slice(&self.pixel(x, y));
            }
        }
        picture
    }

    /// Colour of one map pixel.
    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        // Dual tiles sit half a tile off the cells, and the map's rim reaches into them.
        let edge = self.size + UVec2::splat(TILE_SIZE - 1);
        let at = UVec2::new(x, y) + TILE_SIZE / 2;
        let at = (at.as_ivec2() + self.drift_at(x, y)).clamp(IVec2::ZERO, edge.as_ivec2());
        let at = at.as_uvec2();

        let (clean, takes) = self.pixel_from(self.zone, UVec2::new(x, y), at);
        let ash = self.ash_at(x, y);
        if ash <= 0.0 {
            return clean;
        }
        let rank = (f32::from(self.sheets.ash_spread.wrapped(x, y)) + 0.5) / 256.0;
        let share = match takes {
            AshTakes::InSplotches => f32::from(u8::from(rank < ash)),
            AshTakes::Slowly => {
                // Rough in the middle, clean at both ends.
                let rough = (rank - 0.5) * ASH_ROUGHNESS * ash * (1.0 - ash);
                ((ash + rough).clamp(0.0, 1.0) * ASH_STEPS).round() / ASH_STEPS
            }
        };
        if share <= 0.0 {
            return clean;
        }
        let (ashen, _) = self.pixel_from(&self.sheets.ash, UVec2::new(x, y), at);
        if share >= 1.0 {
            return ashen;
        }
        std::array::from_fn(|channel| {
            let (clean, ashen) = (f32::from(clean[channel]), f32::from(ashen[channel]));
            (clean + (ashen - clean) * share).round() as u8
        })
    }

    /// One pixel painted from `art`: the topmost layer that has something there. `map` is its
    /// place on the map, which the fills go by, and `at` its place among the edge pieces.
    fn pixel_from(&self, art: &ZoneSheets, map: UVec2, at: UVec2) -> ([u8; 4], AshTakes) {
        let fill = |fill: Fill| art.fills[fill as usize].wrapped(map.x, map.y);
        let color = |index: u8| art.colors[usize::from(index)];
        let (tile, inside) = (at / TILE_SIZE, at % TILE_SIZE);
        let tile_index = (tile.y * self.columns + tile.x) as usize;
        for (layer, pieces) in LAYERS.iter().zip(&self.pieces) {
            let whole = match pieces[tile_index] {
                Piece::Nothing => layer.empty,
                Piece::Full => layer.full,
                Piece::Edge(slot) => {
                    let slot = u32::from(slot);
                    let piece = UVec2::new(slot % SHEET_COLUMNS, slot / SHEET_COLUMNS) * TILE_SIZE;
                    let texel = piece + inside;
                    let index = art.edges[layer.sheet as usize].at(texel.x, texel.y);
                    if index == CLEAR {
                        continue;
                    }
                    match art.keys[usize::from(index)] {
                        Some(key) => Some(layer.shows.unwrap_or(key)),
                        None => return (color(index), layer.ash),
                    }
                }
            };
            if let Some(whole) = whole
                && let index = fill(whole)
                && index != CLEAR
            {
                return (color(index), layer.ash);
            }
        }
        if self.ruts.contains(map.x, map.y) {
            return (art.rut, AshTakes::Slowly);
        }
        (color(fill(Fill::Dirt)), AshTakes::Slowly)
    }

    /// Share of ash at a map pixel, 0 to 1, blended between the middles of the cells.
    fn ash_at(&self, x: u32, y: u32) -> f32 {
        let cells = self.ash.size();
        let place = Vec2::new(x as f32, (self.size.y - y) as f32) / TILE_SIZE as f32 - 0.5;
        let last = cells.as_ivec2() - IVec2::ONE;
        let cell = place.floor().as_ivec2();
        let along = place - place.floor();
        let value = |offset: IVec2| {
            let cell = (cell + offset).clamp(IVec2::ZERO, last);
            f32::from(self.ash.get(cell).unwrap_or(0)) / 255.0
        };
        let south = value(IVec2::ZERO).lerp(value(IVec2::X), along.x);
        let north = value(IVec2::Y).lerp(value(IVec2::ONE), along.x);
        south.lerp(north, along.y)
    }

    /// Whole-pixel drift of the edge sheets at a map pixel.
    fn drift_at(&self, x: u32, y: u32) -> IVec2 {
        let smooth = |along: u32| {
            let t = (along % DRIFT_CELLS) as f32 / DRIFT_CELLS as f32;
            t * t * (3.0 - 2.0 * t)
        };
        let row = (y / DRIFT_CELLS * self.drift_columns) as usize;
        let west = row + (x / DRIFT_CELLS) as usize;
        let south_west = west + self.drift_columns as usize;
        let (fx, fy) = (smooth(x), smooth(y));
        let north = self.drift[west].lerp(self.drift[west + 1], fx);
        let south = self.drift[south_west].lerp(self.drift[south_west + 1], fx);
        (north.lerp(south, fy) + 0.5).floor().as_ivec2()
    }
}

/// Spawns the map's painted ground and the glints on its river as children of `map`.
pub(super) fn spawn_ground(
    commands: &mut Commands,
    map: Entity,
    blueprint: &MapBlueprint,
    sheets: &GroundSheets,
    images: &mut Assets<Image>,
) {
    let _span = info_span!("map::spawn_ground").entered();
    let cells = GroundCells::new(&blueprint.tiles, blueprint.seed);
    let painter = GroundPainter::new(sheets, blueprint, &cells);
    let map_pixels = painter.size;
    let origins: Vec<UVec2> = (0..map_pixels.y)
        .step_by(CHUNK as usize)
        .flat_map(|y| {
            (0..map_pixels.x)
                .step_by(CHUNK as usize)
                .map(move |x| UVec2::new(x, y))
        })
        .collect();
    let chunks = ComputeTaskPool::get().scope(|scope| {
        for &origin in &origins {
            let painter = &painter;
            scope.spawn(async move {
                let size = (map_pixels - origin).min(UVec2::splat(CHUNK));
                (origin, size, painter.paint(origin, size))
            });
        }
    });

    let north_west = map_pixels.as_vec2() * Vec2::new(-0.5, 0.5);
    for (origin, size, pixels) in chunks {
        let image = Image::new(
            Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        let middle = origin.as_vec2() + size.as_vec2() / 2.0;
        let position = north_west + middle * Vec2::new(1.0, -1.0);
        commands.spawn((
            Name::new("Ground Chunk"),
            Sprite::from_image(images.add(image)),
            Transform::from_translation(position.extend(0.0)),
            ChildOf(map),
            DespawnOnExit::<AppState>(AppState::Playing),
        ));
    }
    spawn_glints(commands, map, &cells, blueprint.seed, painter.zone.glint);
}

// ---------------------------------------------------------------------------
// River glints
// ---------------------------------------------------------------------------

/// Draw height of the glints, just over the ground.
const GLINT_Z: f32 = 0.1;
const GLINT_SALT: u32 = 93;
/// One water cell in this many gets a glint.
const GLINT_EVERY: u16 = 3;
/// Glint cycles per second. A glint shows for the first [`GLINT_SHOWN`] of its cycle.
const GLINT_RATE: f32 = 0.15;
const GLINT_SHOWN: f32 = 1.0 / 3.0;
/// How far a glint slides downstream while it shows, in pixels.
const GLINT_SLIDE: f32 = 9.0;

/// A short light on the river that opens, slides downstream and closes.
#[derive(Component)]
struct RiverGlint {
    /// West end at the start of the cycle, in map pixels.
    start: Vec2,
    /// Cycle offset, so the glints don't blink together.
    phase: f32,
    /// Width while open, in pixels.
    width: f32,
}

fn spawn_glints(
    commands: &mut Commands,
    map: Entity,
    cells: &GroundCells,
    seed: u64,
    color: Color,
) {
    let size = cells.size();
    let south_west = size.as_vec2() * TILE_SIZE as f32 * -0.5;
    let roll = |salt: u32, cell: IVec2, count: u16| {
        f32::from(tile_variant(seed, GLINT_SALT + salt, cell, count))
    };
    for y in 0..size.y as i32 {
        for x in 0..size.x as i32 {
            let cell = IVec2::new(x, y);
            if cells.depth(cell) < 2 || tile_variant(seed, GLINT_SALT, cell, GLINT_EVERY) != 0 {
                continue;
            }
            let inside = Vec2::new(roll(1, cell, 32), roll(2, cell, 32));
            commands.spawn((
                Name::new("River Glint"),
                RiverGlint {
                    start: south_west + cell.as_vec2() * TILE_SIZE as f32 + inside,
                    phase: roll(3, cell, 1000) / 1000.0,
                    width: 4.0 + roll(4, cell, 3),
                },
                Sprite::from_color(color, Vec2::ONE),
                Transform::from_xyz(0.0, 0.0, GLINT_Z),
                Visibility::Hidden,
                ChildOf(map),
                DespawnOnExit::<AppState>(AppState::Playing),
            ));
        }
    }
}

fn animate_glints(
    time: Res<Time>,
    mut glints: Query<(&RiverGlint, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let cycles = time.elapsed_secs() * GLINT_RATE;
    for (glint, mut sprite, mut transform, mut visibility) in &mut glints {
        let shown = (cycles + glint.phase).fract() / GLINT_SHOWN;
        if shown >= 1.0 {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        visibility.set_if_neq(Visibility::Inherited);
        let open = (0.25..0.75).contains(&shown);
        let width = if open { glint.width } else { 2.0 };
        let west = glint.start.x + (shown * GLINT_SLIDE).round();
        sprite.custom_size = Some(Vec2::new(width, 1.0));
        transform.translation.x = west + width / 2.0;
        transform.translation.y = glint.start.y + 0.5;
    }
}
