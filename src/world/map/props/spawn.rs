use std::collections::BTreeMap;

use avian2d::prelude::Collider;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use super::critters::Critter;
use super::life::{FIRELIGHT, Frames, Glow, Moving, Occluder, Sway, glow_image, glow_sprite};
use super::plume::{Plume, PlumeKind};
use super::{PropArt, PropCatalog, PropLayer, PropPlacement, PropShadow, PropSpec, Solid};
use crate::prelude::*;
use crate::world::map::blueprint::PlacementKind;
use crate::world::map::drift::Shedding;
use crate::world::map::recipe_catalog::RecipeCatalog;
use crate::world::map::spawn::obstacle;
use crate::world::map::tile_appearance::tile_variant;
use crate::world::map::tiles::{TileGrid, TileKind};

/// Heights of what lies on the ground, above every ground layer and under every character shadow.
const FLAT_Z: f32 = 1.0;
const SHADOW_Z: f32 = 1.1;
const DECK_Z: f32 = 1.2;
/// Firelight lies over everything that stands on the ground.
const GLOW_Z: f32 = 7.0;

/// Smoke and embers are drawn this far in front of their prop.
const MOTE_Z: f32 = 0.002;

/// How many of ten charred props still burn, and how far their light reaches.
const BURNS_OF_10: (u16, u16) = (5, 10);
const KINDLING_SALT: u32 = 131;
const KINDLING_REACH: f32 = 34.0;
const KINDLING_LIGHT: f32 = 0.05;
/// One burnt tile in this many has a spot that still smolders.
const SCORCHED_EVERY: u16 = 40;

/// Side of one baked shadow image, in pixels.
const SHADOW_CHUNK: i32 = 512;

/// How far a collider's corners are rounded, so characters slide around props.
const CORNER: f32 = 4.0;

/// Spawns the map's props: sprites and shadows under the map entity, colliders beside it.
pub(in crate::world::map) fn spawn_props(
    mut commands: Commands,
    map: Single<(&MapBlueprint, Entity)>,
    catalog: Res<RecipeCatalog>,
    coordinates: Res<TileToWorld>,
    assets: Res<PropAssets>,
    mut images: ResMut<Assets<Image>>,
) -> Result {
    let _span = info_span!("map::spawn_props").entered();
    let (blueprint, map) = map.into_inner();
    let catalog = &catalog.library.props;
    let origin = coordinates.tile_space_to_world_position(Vec2::ZERO);

    let shadows = images
        .get(&assets.shadows)
        .and_then(ShadowSheet::new)
        .map(|sheet| bake_shadows(&blueprint.props, catalog, &sheet))
        .ok_or("the prop shadow sheet is not a loaded RGBA image")?;
    for (chunk, image) in shadows {
        let center = (chunk.as_vec2() + 0.5) * SHADOW_CHUNK as f32;
        commands.spawn((
            Name::new("Prop Shadows"),
            Sprite::from_image(images.add(image)),
            Transform::from_translation((origin + center).extend(SHADOW_Z)),
            ChildOf(map),
            DespawnOnExit::<AppState>(AppState::Playing),
        ));
    }

    let glow = images.add(glow_image());
    let scorched = images.add(scorched_image());
    let mut stage = PropStage {
        glow,
        scorched,
        commands: &mut commands,
        assets: &assets,
        catalog,
        tiles: &blueprint.tiles,
        map,
        origin,
        map_height: (blueprint.map_size().y * TILE_SIZE) as f32,
    };
    let people = blueprint
        .placements
        .iter()
        .filter_map(|placement| match placement.kind {
            PlacementKind::Npc(kind) => Some((placement.tile, kind)),
            _ => None,
        });
    for (tile, kind) in people {
        let prop = catalog
            .person(kind)
            .ok_or_else(|| format!("no villager in props.ron does the work of {kind:?}"))?;
        stage.spawn(&PropPlacement {
            prop,
            foot: tile * TILE_SIZE as i32 + IVec2::splat(TILE_SIZE as i32 / 2),
            flipped: false,
            art: PropArt::Home,
        });
    }
    for placement in &blueprint.props {
        stage.spawn(placement);
    }
    for (tile, ash) in blueprint.ash.iter() {
        let is_open = matches!(
            blueprint.tiles.get(tile),
            Some(TileKind::Grass | TileKind::Ground)
        );
        if is_open
            && ash > 200
            && tile_variant(blueprint.seed, KINDLING_SALT, tile, SCORCHED_EVERY) == 0
        {
            stage.scorch(tile);
        }
    }
    Ok(())
}

/// What every prop of a map is spawned with.
struct PropStage<'a, 'w, 's> {
    glow: Handle<Image>,
    scorched: Handle<Image>,
    commands: &'a mut Commands<'w, 's>,
    assets: &'a PropAssets,
    catalog: &'a PropCatalog,
    tiles: &'a TileGrid,
    map: Entity,
    /// World position of the map's bottom-left corner.
    origin: Vec2,
    map_height: f32,
}

impl PropStage<'_, '_, '_> {
    fn spawn(&mut self, placement: &PropPlacement) {
        let spec = self.catalog.spec(placement.prop);
        let foot = self.origin + placement.foot.as_vec2();
        self.spawn_sprite(placement, spec, foot);
        self.spawn_collider(placement, spec, foot);
    }

    fn spawn_sprite(&mut self, placement: &PropPlacement, spec: &PropSpec, foot: Vec2) {
        let look = spec.look(placement.art);
        let in_grass = matches!(
            self.tiles.get(placement.tile()),
            Some(TileKind::Grass | TileKind::Thicket)
        );
        let rect = look.on_grass.filter(|_| in_grass).unwrap_or(look.frames[0]);
        let size = rect.size.as_vec2();
        // `foot.0` is a pixel column, so mirroring moves it to the opposite column.
        let foot_column = if placement.flipped {
            rect.size.x as i32 - 1 - look.foot.0
        } else {
            look.foot.0
        };
        let below_foot = rect.size.y as i32 - 1 - look.foot.1;
        let bottom_left = foot - Vec2::new(foot_column as f32, below_foot as f32);
        let z = match spec.layer {
            PropLayer::Flat => FLAT_Z,
            PropLayer::Deck => DECK_Z,
            PropLayer::Stand => ZLayer::OnGround.z() - YSort::sort_depth(foot.y, self.map_height),
        };

        let sheet = match placement.art {
            PropArt::War if spec.war.is_some() => &self.assets.war,
            PropArt::Faded => &self.assets.faded,
            _ => &self.assets.home,
        };
        let mut sprite = Sprite::from_image(sheet.clone());
        sprite.rect = Some(rect.region());
        sprite.flip_x = placement.flipped;
        let center = bottom_left + size / 2.0;
        let mut prop = self.commands.spawn((
            Name::new("Prop"),
            sprite,
            Transform::from_translation(center.extend(z)),
            ChildOf(self.map),
            // Like the ground: game over clears the props so its screen shows no half-empty map.
            DespawnOnExit::<AppState>(AppState::Playing),
        ));
        let cover = Rect::from_corners(bottom_left, bottom_left + size);
        if spec.tall {
            prop.insert(Occluder { foot, cover });
        }
        if spec.sheds > 0.0 && placement.art != PropArt::War {
            let crown = Vec2::new(0.6, 0.35) * size;
            prop.insert(Shedding {
                crown: Rect::from_center_size(center + Vec2::Y * size.y * 0.2, crown),
                foot: foot.y,
                is_tree: spec.tall,
                petals: spec.sheds,
            });
        }
        // Neighbouring fires and villagers must not move in step.
        let phase = placement.foot.x as f32;
        let mut regions = look.frames.iter().map(|frame| frame.region());
        if let Some(kind) = spec.critter {
            prop.insert(Critter::new(
                kind,
                regions.collect(),
                foot,
                placement.flipped,
            ));
        } else if spec.sways
            && let (Some(upright), Some(leaning)) = (regions.next(), regions.next())
        {
            prop.insert(Sway {
                upright,
                leaning,
                foot,
            });
        } else if look.frames.len() > 1 {
            prop.insert(Frames {
                regions: regions.collect(),
                per_second: spec.fps,
                phase: phase * 0.13,
            });
        }
        let prop = prop.id();
        self.bring_to_life(prop, placement, spec, foot, center.extend(z));
    }

    /// Adds what a prop does besides standing there: move, serve the player, burn, smoke. Its
    /// sprite's middle is at `rest`.
    fn bring_to_life(
        &mut self,
        prop: Entity,
        placement: &PropPlacement,
        spec: &PropSpec,
        foot: Vec2,
        rest: Vec3,
    ) {
        let look = spec.look(placement.art);
        let z = rest.z;
        let phase = placement.foot.x as f32;
        let from_center = |height: f32| foot + Vec2::new(0.0, height) - rest.truncate();
        if let Some(motion) = spec.motion {
            self.commands.entity(prop).insert(Moving {
                motion,
                rest,
                phase,
                flipped: placement.flipped,
            });
            if let Some(shadow) = look.shadow(placement.flipped) {
                let offset = Vec2::new(shadow.offset.0 as f32, -shadow.offset.1 as f32 + 1.0);
                let size = shadow.rect.size.as_vec2();
                let middle = offset + size * Vec2::new(0.5, -0.5);
                let mut sprite = Sprite::from_image(self.assets.shadows.clone());
                sprite.rect = Some(shadow.rect.region());
                self.commands.spawn((
                    sprite,
                    Transform::from_translation((from_center(0.0) + middle).extend(SHADOW_Z - z)),
                    ChildOf(prop),
                ));
            }
        }
        if let Some(kind) = spec.npc {
            self.commands.trigger(EmployNpc { entity: prop, kind });
        }
        if let Some(light) = spec.light {
            let position = from_center(light.height);
            self.commands.spawn((
                Glow {
                    phase,
                    strength: FIRELIGHT,
                },
                glow_sprite(self.glow.clone(), light.radius),
                Transform::from_translation(position.extend(GLOW_Z - z)),
                ChildOf(prop),
            ));
        }
        let plume = |kind, height| Plume::new(kind, foot, height, 0.0, z + MOTE_Z);
        let kindling = spec.kindling.filter(|_| {
            placement.art == PropArt::War
                && tile_variant(0, KINDLING_SALT, placement.foot, BURNS_OF_10.1) < BURNS_OF_10.0
        });
        if let Some((spread, height)) = kindling {
            self.commands.spawn((
                Plume::new(PlumeKind::Kindling, foot, height, spread, z + MOTE_Z),
                Glow {
                    phase,
                    strength: KINDLING_LIGHT,
                },
                glow_sprite(self.glow.clone(), KINDLING_REACH),
                Transform::from_translation((foot + Vec2::Y * height).extend(GLOW_Z)),
                ChildOf(self.map),
                DespawnOnExit::<AppState>(AppState::Playing),
            ));
        }
        let mut prop = self.commands.entity(prop);
        if let Some(light) = spec.light.filter(|_| look.frames.len() > 1) {
            prop.insert(plume(PlumeKind::Fire, light.height));
        }
        if let Some(height) = spec.smoke {
            prop.insert(plume(PlumeKind::Hearth, height));
        }
        if let Some(height) = spec.smolder.filter(|_| placement.art == PropArt::War) {
            prop.insert(plume(PlumeKind::Smolder, height));
        }
    }

    /// Leaves a small black spot on a tile, with the last of a fire in it.
    fn scorch(&mut self, tile: IVec2) {
        let foot = self.origin + (tile.as_vec2() + 0.5) * TILE_SIZE as f32;
        let z = FLAT_Z + 0.05;
        self.commands.spawn((
            Name::new("Scorched Ground"),
            Sprite {
                flip_x: tile.x % 2 == 0,
                ..Sprite::from_image(self.scorched.clone())
            },
            Transform::from_translation(foot.extend(FLAT_Z)),
            Plume::new(PlumeKind::Kindling, foot, 0.0, 4.0, z),
            ChildOf(self.map),
            DespawnOnExit::<AppState>(AppState::Playing),
        ));
    }

    /// Gives a solid prop its body, unless the ground around its foot already blocks: trees deep
    /// in a thicket need none.
    fn spawn_collider(&mut self, placement: &PropPlacement, spec: &PropSpec, foot: Vec2) {
        let Some(solid) = spec.solid else {
            return;
        };
        if is_buried(placement, spec, self.tiles) {
            return;
        }
        let size = solid.size().as_vec2();
        let corner = CORNER.min(size.min_element() / 2.0 - 1.0);
        let core = size - 2.0 * corner;
        let center = foot + Vec2::new(0.0, size.y / 2.0);
        self.commands.spawn(obstacle(
            Collider::round_rectangle(core.x, core.y, corner),
            center,
            matches!(solid, Solid::High(_)),
        ));
    }
}

/// A ragged patch of burnt ground, thinning out at its edge.
fn scorched_image() -> Image {
    const SIZE: IVec2 = IVec2::new(30, 18);
    let pixels = (0..SIZE.y)
        .flat_map(|y| (0..SIZE.x).map(move |x| IVec2::new(x, y)))
        .flat_map(|pixel| {
            let out = ((pixel.as_vec2() + 0.5) / SIZE.as_vec2() * 2.0 - 1.0).length();
            // Neighbouring pairs of pixels go together, so it frays in flecks rather than dust.
            let fleck = IVec2::new(pixel.x / 2, pixel.y);
            let frays = f32::from(tile_variant(0, KINDLING_SALT, fleck, 100)) / 100.0;
            match out + frays * 0.45 {
                ..0.62 => [32, 29, 30, 255],
                0.62..0.98 => [62, 58, 58, 255],
                _ => [0; 4],
            }
        })
        .collect();
    pixel_image(SIZE.as_uvec2(), pixels)
}

/// Whether every tile a solid prop touches already blocks movement (or lies off the map).
fn is_buried(placement: &PropPlacement, spec: &PropSpec, tiles: &TileGrid) -> bool {
    let Some((min, max)) = placement.blocked_area(spec) else {
        return true;
    };
    let tile = TILE_SIZE as f32;
    let first = (min / tile).floor().as_ivec2();
    let last = (max / tile).floor().as_ivec2();
    (first.y..=last.y)
        .flat_map(|y| (first.x..=last.x).map(move |x| IVec2::new(x, y)))
        .all(|cell| tiles.get(cell).is_none_or(TileKind::blocks_ground))
}

/// The shadow sheet's pixels.
struct ShadowSheet<'a> {
    pixels: &'a [u8],
    width: usize,
}

impl<'a> ShadowSheet<'a> {
    fn new(image: &'a Image) -> Option<Self> {
        let is_rgba = matches!(
            image.texture_descriptor.format,
            TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm
        );
        is_rgba.then_some(Self {
            pixels: image.data.as_deref()?,
            width: image.width() as usize,
        })
    }

    fn pixel(&self, x: u32, y: u32) -> Option<&[u8]> {
        let start = (y as usize * self.width + x as usize) * 4;
        self.pixels.get(start..start + 4)
    }
}

/// Merges every prop's shadow into chunk images keyed by chunk coordinate. The darkest shadow
/// wins at each pixel, so overlapping trees cast one even shade instead of stacking up.
fn bake_shadows(
    props: &[PropPlacement],
    catalog: &PropCatalog,
    sheet: &ShadowSheet,
) -> Vec<(IVec2, Image)> {
    let side = SHADOW_CHUNK as usize;
    let mut chunks = BTreeMap::<(i32, i32), Vec<u8>>::new();
    for placement in props {
        let spec = catalog.spec(placement.prop);
        if spec.is_mobile() {
            continue; // It carries its shadow along.
        }
        let look = spec.look(placement.art);
        let Some(PropShadow { rect, offset }) = look.shadow(placement.flipped) else {
            continue;
        };
        // The foot is the bottom edge of its pixel row, so that row sits just above it.
        let left = placement.foot.x + offset.0;
        let top = placement.foot.y - offset.1;
        for row in 0..rect.size.y {
            for column in 0..rect.size.x {
                let Some(pixel) = sheet.pixel(rect.min.x + column, rect.min.y + row) else {
                    continue;
                };
                if pixel[3] == 0 {
                    continue;
                }
                let at = IVec2::new(left + column as i32, top - row as i32);
                let chunk = at.div_euclid(IVec2::splat(SHADOW_CHUNK));
                let inside = at.rem_euclid(IVec2::splat(SHADOW_CHUNK)).as_uvec2();
                let image = chunks
                    .entry((chunk.x, chunk.y))
                    .or_insert_with(|| vec![0; side * side * 4]);
                // Images run top down, the map bottom up.
                let start = ((side - 1 - inside.y as usize) * side + inside.x as usize) * 4;
                if image[start + 3] < pixel[3] {
                    image[start..start + 4].copy_from_slice(pixel);
                }
            }
        }
    }
    chunks
        .into_iter()
        .map(|((x, y), pixels)| {
            let image = pixel_image(UVec2::splat(SHADOW_CHUNK as u32), pixels);
            (IVec2::new(x, y), image)
        })
        .collect()
}
