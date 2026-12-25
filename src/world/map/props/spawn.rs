use std::collections::BTreeMap;

use avian2d::prelude::{Collider, CollisionLayers, RigidBody};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::critters::Critter;
use super::life::{Frames, Glow, Moving, Occluder, Sway, glow_image, glow_sprite};
use super::plume::{Plume, PlumeKind};
use super::{PropArt, PropCatalog, PropLayer, PropPlacement, PropShadow, PropSpec, Solid};
use crate::prelude::*;
use crate::world::map::air::Shedding;
use crate::world::map::blueprint::PlacementKind;
use crate::world::map::recipe_catalog::RecipeCatalog;
use crate::world::map::spawn::MapCollider;
use crate::world::map::tiles::{TileGrid, TileKind};

/// Heights of what lies on the ground, above every ground layer and under every character shadow.
const FLAT_Z: f32 = 1.0;
const SHADOW_Z: f32 = 1.1;
const DECK_Z: f32 = 1.2;
/// Firelight lies over everything that stands on the ground.
const GLOW_Z: f32 = 7.0;

/// Smoke and embers are drawn this far in front of their prop.
const MOTE_Z: f32 = 0.002;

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
    let mut stage = PropStage {
        glow,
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
    Ok(())
}

/// What every prop of a map is spawned with.
struct PropStage<'a, 'w, 's> {
    glow: Handle<Image>,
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
            PropArt::War if spec.has_war_look() => &self.assets.war,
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
        if spec.sheds && placement.art != PropArt::War {
            let crown = Vec2::new(0.6, 0.35) * size;
            prop.insert(Shedding {
                crown: Rect::from_center_size(center + Vec2::Y * size.y * 0.2, crown),
                foot: foot.y,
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
            let shadow = if placement.flipped {
                look.shadow_flipped
            } else {
                look.shadow
            };
            if let Some(shadow) = shadow {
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
                Glow { phase },
                glow_sprite(self.glow.clone(), light.radius),
                Transform::from_translation(position.extend(GLOW_Z - z)),
                ChildOf(prop),
            ));
        }
        let plume = |kind, height: f32| Plume {
            kind,
            origin: (foot + Vec2::Y * height).round(),
            z: z + MOTE_Z,
        };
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
        let layers = match solid {
            Solid::Low(_) => CollisionLayers::new(
                GameCollisionLayer::LowObstacle,
                GameCollisionLayer::LOW_OBSTACLE_FILTERS,
            ),
            Solid::High(_) => CollisionLayers::new(
                GameCollisionLayer::HighObstacle,
                GameCollisionLayer::HIGH_OBSTACLE_FILTERS,
            ),
        };
        let corner = CORNER.min(size.min_element() / 2.0 - 1.0);
        let core = size - 2.0 * corner;
        let center = foot + Vec2::new(0.0, size.y / 2.0);
        self.commands.spawn((
            MapCollider,
            RigidBody::Static,
            Collider::round_rectangle(core.x, core.y, corner),
            layers,
            Transform::from_translation(center.extend(ZLayer::OnGround.z())),
        ));
    }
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
        let shadow = if placement.flipped {
            look.shadow_flipped
        } else {
            look.shadow
        };
        let Some(PropShadow { rect, offset }) = shadow else {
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
            let image = Image::new(
                Extent3d {
                    width: side as u32,
                    height: side as u32,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                pixels,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::RENDER_WORLD,
            );
            (IVec2::new(x, y), image)
        })
        .collect()
}
