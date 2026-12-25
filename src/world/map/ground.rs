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
//! - The ground is painted once, when the map spawns, instead of drawn as tilemap layers. An edge
//!   piece only says *where* grass is; the grass itself is one large picture read by map position.
//!   That is what keeps fills from being cut at tile lines, and it can't be done with tiles that
//!   carry their own pixels.
//! - A pixel of a sheet is drawn as it is, unless it has one of the colours in `keys.png`; then
//!   that fill shows. Any sheet with the same piece order can be dropped in.
//! - Where a map's `ash` field rises, the same shapes are painted from the `ash` sheets instead.
//!   Ash settles on grass in splotches (`spread_mask.png` ranks how early each pixel goes); earth,
//!   shore and river gray over in a few flat steps.
//! - Edge pieces are read through a slow drift of a few pixels, so no border runs straight.
//! - Collision stays on the cell grid (`spawn.rs`). Borders are drawn within about 8px of it.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::tasks::ComputeTaskPool;
use bevy_asset_loader::prelude::*;

use super::blueprint::{MapBlueprint, Zone};
use super::cart_ruts::CartRuts;
use super::ground_pieces::{Cover, GroundCells, Piece, Surface};
use super::spawn::TILE_SIZE;
use super::tile_appearance::tile_variant;
use super::tiles::TileGrid;
use super::water::RiverLight;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.configure_loading_state(
        LoadingStateConfig::new(AppState::AssetLoading).load_collection::<GroundImages>(),
    )
    .add_systems(OnExit(AppState::AssetLoading), read_ground_sheets);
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

/// The ground pictures by path under `tilesets/ground`, without the extension. Built by
/// `tools/tileset/build_ground.py`, the same files in every folder: one for each zone, and `ash`.
#[derive(Resource)]
struct GroundImages(HashMap<String, Handle<Image>>);

impl GroundImages {
    fn get<'a>(&self, path: &str, images: &'a Assets<Image>) -> Result<&'a Image> {
        let image = self.0.get(path).and_then(|handle| images.get(handle));
        image.ok_or_else(|| format!("ground picture {path}.png is not loaded").into())
    }
}

impl AssetCollection for GroundImages {
    fn create(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        let paths = ["village", "moor", "ash"].into_iter().flat_map(|folder| {
            let fills = FILLS.iter().map(|(_, name)| *name);
            let names = fills.chain(EDGE_FILES).chain(["keys"]);
            names.map(move |name| format!("{folder}/{name}"))
        });
        let paths = paths.chain([ASH_SPREAD.to_owned()]);
        Self(
            paths
                .map(|path| {
                    let image = server.load(format!("tilesets/ground/{path}.png"));
                    (path, image)
                })
                .collect(),
        )
    }

    fn load(world: &mut World) -> Vec<UntypedHandle> {
        let images = Self::create(world).0.into_values();
        images.map(Handle::untyped).collect()
    }
}

/// Ranks how early ash takes each pixel, in gray.
const ASH_SPREAD: &str = "ash/spread_mask";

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

/// Every [`Fill`] with the name of its picture, in declaration order.
const FILLS: [(Fill, &str); 10] = [
    (Fill::Dirt, "dirt"),
    (Fill::Grass, "grass"),
    (Fill::Mud, "mud"),
    (Fill::Stone, "stone"),
    (Fill::Silt, "silt"),
    (Fill::Shallows, "water0"),
    (Fill::River, "water1"),
    (Fill::DeepRiver, "water2"),
    (Fill::Channel, "water3"),
    (Fill::Pit, "pit"),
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
const LAYERS: [Layer; 9] = [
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
    // Wide beaches run on under the grass, whose blades lie over them.
    Layer {
        cover: Cover::Beach,
        sheet: EdgeSheet::Mud,
        full: Some(Fill::Silt),
        empty: None,
        shows: Some(Fill::Silt),
        ash: AshTakes::Slowly,
    },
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
    fn read(folder: &str, sources: &GroundImages, images: &Assets<Image>) -> Result<Self> {
        let mut palette = Palette::default();
        let mut read_sheet = |name: &str| -> Result<Picture> {
            let path = format!("{folder}/{name}");
            let picture = palette.read(sources.get(&path, images)?);
            picture.map_err(|error| format!("ground picture {path}.png: {error}").into())
        };
        let key_row = read_sheet("keys")?;
        let [.., glint, rut] = key_row.pixels[..] else {
            return Err("keys.png is too short".into());
        };
        if key_row.pixels.len() != FILLS.len() + 2 {
            return Err("keys.png needs one pixel per fill, then the glints and ruts".into());
        }
        let fills = FILLS
            .iter()
            .map(|(_, name)| read_sheet(name))
            .collect::<Result<_>>()?;
        let edges = EDGE_FILES
            .iter()
            .map(|name| read_sheet(name))
            .collect::<Result<_>>()?;
        let mut keys = vec![None; palette.colors.len()];
        for ((fill, _), &index) in FILLS.into_iter().zip(&key_row.pixels) {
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

/// Ground art of every zone, decoded once from [`GroundImages`].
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

/// Decodes the ground art and lets go of the images: only the painted chunks go to the GPU.
fn read_ground_sheets(
    mut commands: Commands,
    sources: Res<GroundImages>,
    images: Res<Assets<Image>>,
) -> Result {
    commands.insert_resource(GroundSheets {
        village: ZoneSheets::read("village", &sources, &images)?,
        moor: ZoneSheets::read("moor", &sources, &images)?,
        ash: ZoneSheets::read("ash", &sources, &images)?,
        ash_spread: read_mask(sources.get(ASH_SPREAD, &images)?)?,
    });
    commands.remove_resource::<GroundImages>();
    Ok(())
}

/// Reads a gray picture as plain values.
fn read_mask(image: &Image) -> Result<Picture> {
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
/// Earth and water keep their colours up to this much ash.
const ASH_SPARES: f32 = 0.4;
/// How gray grass turns that the ash all around has not covered.
const ASH_DRAINS: f32 = 0.3;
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

/// What one map pixel shows before ash settles on it.
struct Pixel {
    color: [u8; 4],
    /// How ash takes it.
    ash: AshTakes,
    is_water: bool,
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
        let at = self.edge_pixel(x, y);
        let clean = self.pixel_from(self.zone, UVec2::new(x, y), at);
        let ash = self.ash_at(x, y);
        if ash <= 0.0 {
            return clean.color;
        }
        let rank = (f32::from(self.sheets.ash_spread.wrapped(x, y)) + 0.5) / 256.0;
        let share = match clean.ash {
            AshTakes::InSplotches if rank < ash => 1.0,
            // What it hasn't covered yet has lost some of its green.
            AshTakes::InSplotches => (ash * ASH_STEPS).ceil() / ASH_STEPS * ASH_DRAINS,
            AshTakes::Slowly => {
                // Rough in the middle, clean at both ends.
                let ash = ((ash - ASH_SPARES) / (1.0 - ASH_SPARES)).max(0.0);
                let rough = (rank - 0.5) * ASH_ROUGHNESS * ash * (1.0 - ash);
                ((ash + rough).clamp(0.0, 1.0) * ASH_STEPS).round() / ASH_STEPS
            }
        };
        if share <= 0.0 {
            return clean.color;
        }
        let ashen = self
            .pixel_from(&self.sheets.ash, UVec2::new(x, y), at)
            .color;
        if share >= 1.0 {
            return ashen;
        }
        std::array::from_fn(|channel| {
            let (clean, ashen) = (f32::from(clean.color[channel]), f32::from(ashen[channel]));
            (clean + (ashen - clean) * share).round() as u8
        })
    }

    /// Where among the edge pieces a map pixel looks.
    fn edge_pixel(&self, x: u32, y: u32) -> UVec2 {
        // Dual tiles sit half a tile off the cells, and the map's rim reaches into them.
        let edge = self.size + UVec2::splat(TILE_SIZE - 1);
        let at = UVec2::new(x, y) + TILE_SIZE / 2;
        let at = (at.as_ivec2() + self.drift_at(x, y)).clamp(IVec2::ZERO, edge.as_ivec2());
        at.as_uvec2()
    }

    /// Whether a map pixel shows open water.
    fn is_wet(&self, at: UVec2) -> bool {
        let edge = self.edge_pixel(at.x, at.y);
        self.pixel_from(self.zone, at, edge).is_water
    }

    /// One pixel painted from `art`: the topmost layer that has something there. `map` is its
    /// place on the map, which the fills go by, and `at` its place among the edge pieces.
    fn pixel_from(&self, art: &ZoneSheets, map: UVec2, at: UVec2) -> Pixel {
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
                        None => {
                            return Pixel {
                                color: color(index),
                                ash: layer.ash,
                                is_water: false,
                            };
                        }
                    }
                }
            };
            if let Some(whole) = whole
                && let index = fill(whole)
                && index != CLEAR
            {
                return Pixel {
                    color: color(index),
                    ash: layer.ash,
                    is_water: matches!(
                        whole,
                        Fill::Shallows | Fill::River | Fill::DeepRiver | Fill::Channel
                    ),
                };
            }
        }
        Pixel {
            color: if self.ruts.contains(map.x, map.y) {
                art.rut
            } else {
                color(fill(Fill::Dirt))
            },
            ash: AshTakes::Slowly,
            is_water: false,
        }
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

/// Spawns the map's painted ground as children of `map`, and lights its river.
pub(super) fn spawn_ground(
    commands: &mut Commands,
    map: Entity,
    blueprint: &MapBlueprint,
    sheets: &GroundSheets,
    images: &mut Assets<Image>,
) {
    let _span = info_span!("map::spawn_ground").entered();
    let cells = GroundCells::new(&blueprint.tiles, blueprint.seed).with_beaches(&blueprint.ash);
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
        let middle = origin.as_vec2() + size.as_vec2() / 2.0;
        let position = north_west + middle * Vec2::new(1.0, -1.0);
        commands.spawn((
            Name::new("Ground Chunk"),
            Sprite::from_image(images.add(pixel_image(size, pixels))),
            Transform::from_translation(position.extend(0.0)),
            ChildOf(map),
            DespawnOnExit::<AppState>(AppState::Playing),
        ));
    }
    let from_south = |at: IVec2| UVec2::new(at.x as u32, map_pixels.y - 1 - at.y as u32);
    commands.entity(map).insert(RiverLight::new(
        cells.size(),
        blueprint.seed,
        |cell| cells.depth(cell),
        |at| painter.is_wet(from_south(at)),
        |cell| match blueprint.ash.get(cell) {
            Some(ash) if ash > 127 => sheets.ash.glint,
            _ => painter.zone.glint,
        },
    ));
}
