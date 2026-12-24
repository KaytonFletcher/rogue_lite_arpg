use std::collections::BTreeMap;

use avian2d::prelude::{Collider, CollisionLayers, RigidBody};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::life::{Flicker, Frames, Occluder, PlumeKind, plume};
use super::{PropCatalog, PropLayer, PropPlacement, PropShadow, PropSpec, Solid};
use crate::prelude::*;
use crate::world::map::blueprint::{MapBlueprint, Zone};
use crate::world::map::recipe::RecipeCatalog;
use crate::world::map::spawn::MapCollider;
use crate::world::map::tiles::{TileGrid, TileKind};

/// Heights of what lies on the ground, above every ground layer and under every character shadow.
const FLAT_Z: f32 = 1.0;
const SHADOW_Z: f32 = 1.1;
const DECK_Z: f32 = 1.2;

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
        .and_then(|sheet| ShadowSheet::new(sheet))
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

    let sheet = match blueprint.zone {
        Zone::Village => &assets.village,
        Zone::Moor => &assets.moor,
    };
    let map_height = (blueprint.map_size().y * TILE_SIZE) as f32;
    for placement in &blueprint.props {
        let spec = catalog.spec(placement.prop);
        let foot = origin + placement.foot.as_vec2();
        spawn_sprite(
            &mut commands,
            map,
            sheet,
            spec,
            placement,
            foot,
            &blueprint.tiles,
            map_height,
        );
        spawn_collider(&mut commands, spec, placement, foot, &blueprint.tiles);
    }
    Ok(())
}

fn spawn_sprite(
    commands: &mut Commands,
    map: Entity,
    sheet: &Handle<Image>,
    spec: &PropSpec,
    placement: &PropPlacement,
    foot: Vec2,
    tiles: &TileGrid,
    map_height: f32,
) {
    let in_grass = matches!(
        tiles.get(placement.tile()),
        Some(TileKind::Grass | TileKind::Thicket)
    );
    let first = spec.frames[0];
    let rect = spec.on_grass.filter(|_| in_grass).unwrap_or(first);
    let size = rect.size.as_vec2();
    // `foot.0` is a pixel column, so mirroring moves it to the opposite column.
    let foot_column = if placement.flipped {
        rect.size.x as i32 - 1 - spec.foot.0
    } else {
        spec.foot.0
    };
    let below_foot = rect.size.y as i32 - 1 - spec.foot.1;
    let bottom_left = foot - Vec2::new(foot_column as f32, below_foot as f32);
    let z = match spec.layer {
        PropLayer::Flat => FLAT_Z,
        PropLayer::Deck => DECK_Z,
        PropLayer::Stand => ZLayer::OnGround.z() - YSort::sort_depth(foot.y, map_height),
    };

    let mut sprite = Sprite::from_image(sheet.clone());
    sprite.rect = Some(rect.region());
    sprite.flip_x = placement.flipped;
    let center = bottom_left + size / 2.0;
    let mut prop = commands.spawn((
        Name::new("Prop"),
        sprite,
        Transform::from_translation(center.extend(z)),
        ChildOf(map),
        // Like the ground: game over clears the props so its screen shows no half-empty map.
        DespawnOnExit::<AppState>(AppState::Playing),
    ));
    if spec.tall {
        prop.insert(Occluder {
            foot,
            cover: Rect::from_corners(bottom_left, bottom_left + size),
        });
    }
    if spec.frames.len() > 1 {
        prop.insert(Frames {
            regions: spec.frames.iter().map(|frame| frame.region()).collect(),
            per_second: spec.fps,
            // Neighbouring fires and villagers must not move in step.
            phase: placement.foot.x as f32 * 0.37,
        });
    }
    let prop = prop.id();
    let from_center = |height: f32| foot + Vec2::new(0.0, height) - center;
    if let Some(light) = spec.light {
        let position = from_center(light.height);
        let glow = commands
            .spawn_scene(point_light(
                Color::srgb_u8(255, 196, 110),
                Flicker::INTENSITY,
                light.radius,
                3.0,
            ))
            .id();
        commands.entity(glow).insert((
            Transform::from_translation(position.extend(0.0)),
            Flicker {
                phase: placement.foot.x as f32,
            },
            ChildOf(prop),
        ));
        if spec.frames.len() > 1 {
            plume(commands, prop, PlumeKind::Fire, position);
        }
    }
    if let Some(height) = spec.smoke {
        plume(commands, prop, PlumeKind::Hearth, from_center(height));
    }
}

/// Gives a solid prop its body, unless the ground around its foot already blocks: trees deep in
/// a thicket need none.
fn spawn_collider(
    commands: &mut Commands,
    spec: &PropSpec,
    placement: &PropPlacement,
    foot: Vec2,
    tiles: &TileGrid,
) {
    let Some(solid) = spec.solid else {
        return;
    };
    if is_buried(placement, spec, tiles) {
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
    commands.spawn((
        MapCollider,
        RigidBody::Static,
        Collider::round_rectangle(core.x, core.y, corner),
        layers,
        Transform::from_translation(center.extend(ZLayer::OnGround.z())),
    ));
}

/// Whether every tile a solid prop touches already blocks movement (or lies off the map).
pub(in crate::world::map) fn is_buried(
    placement: &PropPlacement,
    spec: &PropSpec,
    tiles: &TileGrid,
) -> bool {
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
        let shadow = if placement.flipped {
            spec.shadow_flipped
        } else {
            spec.shadow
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
