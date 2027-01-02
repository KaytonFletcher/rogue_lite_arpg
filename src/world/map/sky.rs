//! What passes over the land: cloud shadows, faint wisps of light, and smoke trailing over burnt
//! ground; and the [`Warmth`] of tending. One quad over the whole view draws all of it
//! (`assets/shaders/sky.wesl`), above everything that stands and under the interface.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, Extent3d,
    RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension,
    TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{
    AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin,
};

use super::blueprint::{MapBlueprint, Zone};
use super::tiles::TileGrid;
use super::wind::heading;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(Material2dPlugin::<SkyMaterial>::default());
    app.init_resource::<Warmth>();
    app.add_systems(Update, drift_clouds.in_set(VfxSystems::Animate));
}

/// Light on a place that makes what lies there warmer and brighter, by day too: the lights of
/// Firefly can't, since none of theirs is brighter than noon.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Warmth {
    /// Its middle, in the world.
    pub place: Vec2,
    /// How much of it there is, from 0 to 1.
    pub strength: f32,
}

/// How far it reaches, and how much it adds in its middle to the red, green and blue that is
/// there.
const WARMTH_REACH: f32 = 62.0;
const WARMTH: Vec3 = Vec3::new(0.65, 0.36, 0.07);

/// Over characters and firelight, under projectiles and damage numbers.
const SKY_Z: f32 = 8.5;
/// How far the quad reaches past the view, so it still covers the view when the camera jolts.
const OVERHANG: f32 = 48.0;
/// Speed of the low and of the high clouds, in world units a second.
const LOW_CLOUDS: f32 = 17.0;
const HIGH_CLOUDS: f32 = 9.0;
const WISPS: f32 = 30.0;

/// The sky over a zone. Colors are what is left of the light, so black stays black and outlines
/// stay crisp under any cloud; above 1 the light grows.
struct Weather {
    shade: LinearRgba,
    /// A wisp where nothing burnt, and over burnt ground, where it is smoke.
    wisp: LinearRgba,
    smoke: LinearRgba,
    /// Height of the noise from which it counts as cloud: the higher, the fewer clouds.
    clear_below: f32,
}

fn weather_of(zone: Zone) -> Weather {
    match zone {
        Zone::Village => Weather {
            shade: LinearRgba::rgb(0.57, 0.61, 0.72),
            wisp: LinearRgba::rgb(1.22, 1.22, 1.2),
            smoke: LinearRgba::rgb(0.74, 0.74, 0.76),
            clear_below: 0.55,
        },
        Zone::Moor => Weather {
            shade: LinearRgba::rgb(0.54, 0.57, 0.62),
            wisp: LinearRgba::rgb(1.18, 1.18, 1.17),
            smoke: LinearRgba::rgb(0.68, 0.67, 0.68),
            clear_below: 0.57,
        },
    }
}

/// What the shader reads. Four numbers to a field, as WebGL wants it.
#[derive(Clone, Copy, Debug, ShaderType)]
struct SkyUniform {
    shade: LinearRgba,
    wisp: LinearRgba,
    smoke: LinearRgba,
    /// How far the low clouds (xy) and the high ones (zw) have come, in whole art pixels.
    clouds: Vec4,
    /// How far the wisps have come (xy), and [`Weather::clear_below`].
    wisps: Vec4,
    /// Size of the map (xy), in world units.
    map: Vec4,
    /// Where the [`Warmth`] is (xy) and how far it reaches (z), and what it adds.
    warm_place: Vec4,
    warms: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(super) struct SkyMaterial {
    #[uniform(0)]
    uniform: SkyUniform,
    /// [`BurntLand`], one pixel to a tile.
    #[texture(1)]
    #[sampler(2)]
    burnt: Handle<Image>,
}

impl Material2d for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }

    /// Multiplies the picture below by twice the shader's color, so half gray changes nothing.
    fn specialize(
        _pipeline: &Material2dPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let targets = descriptor
            .fragment
            .iter_mut()
            .flat_map(|part| &mut part.targets);
        for target in targets.flatten() {
            target.blend = Some(BlendState {
                color: BlendComponent {
                    src_factor: BlendFactor::Dst,
                    dst_factor: BlendFactor::Src,
                    operation: BlendOperation::Add,
                },
                alpha: BlendComponent {
                    src_factor: BlendFactor::Zero,
                    dst_factor: BlendFactor::One,
                    operation: BlendOperation::Add,
                },
            });
        }
        Ok(())
    }
}

/// How burnt the land around each tile is, 0 to 255: the ash on the ground, averaged over a wide
/// square. It rises slowly on the way into the ashland, where the ash itself is soon everywhere.
#[derive(Component)]
pub(super) struct BurntLand(TileGrid<u8>);

/// Tiles to each side that count.
const BURNT_REACH: i32 = 9;

impl BurntLand {
    pub(super) fn new(ash: &TileGrid<u8>) -> Self {
        let last = ash.size().as_ivec2() - IVec2::ONE;
        // A square average is a row average of column averages. Past the edge it is like at the
        // edge.
        let blur = |from: &TileGrid<u8>, along: IVec2| {
            let mut to = from.clone();
            for (tile, _) in from.iter() {
                let sum: u32 = (-BURNT_REACH..=BURNT_REACH)
                    .filter_map(|step| from.get((tile + along * step).clamp(IVec2::ZERO, last)))
                    .map(u32::from)
                    .sum();
                to.set(tile, (sum / (BURNT_REACH as u32 * 2 + 1)) as u8);
            }
            to
        };
        Self(blur(&blur(ash, IVec2::X), IVec2::Y))
    }

    /// Share of burnt land around a place, 0 to 1. Past the map's edge there is none.
    pub(super) fn at(&self, place: Vec2, coordinates: &TileToWorld) -> f32 {
        coordinates
            .world_to_tile_position(place)
            .and_then(|tile| self.0.get(tile))
            .map_or(0.0, |burnt| f32::from(burnt) / 255.0)
    }

    fn image(&self) -> Image {
        let size = self.0.size();
        // Images run top down, the map bottom up.
        let pixels = (0..size.y as i32)
            .rev()
            .flat_map(|y| (0..size.x as i32).map(move |x| IVec2::new(x, y)))
            .map(|tile| self.0.get(tile).unwrap_or(0))
            .collect();
        let mut image = Image::new(
            Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::R8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::linear();
        image
    }
}

/// Hangs the sky over a new map.
pub(super) fn spawn_sky(
    mut commands: Commands,
    map: Single<(&MapBlueprint, Entity)>,
    coordinates: Res<TileToWorld>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    let (blueprint, map) = map.into_inner();
    let burnt = BurntLand::new(&blueprint.ash);
    let weather = weather_of(blueprint.zone);
    let material = SkyMaterial {
        uniform: SkyUniform {
            shade: weather.shade,
            wisp: weather.wisp,
            smoke: weather.smoke,
            clouds: Vec4::ZERO,
            wisps: Vec4::new(0.0, 0.0, weather.clear_below, 0.0),
            map: coordinates.world_size().extend(0.0).extend(0.0),
            warm_place: Vec4::ZERO,
            warms: Vec4::ZERO,
        },
        burnt: images.add(burnt.image()),
    };
    commands.entity(map).insert(burnt);
    commands.spawn((
        Name::new("Sky"),
        Clouds::default(),
        Mesh2d(meshes.add(Rectangle::from_size(Vec2::ONE))),
        MeshMaterial2d(materials.add(material)),
        Transform::from_xyz(0.0, 0.0, SKY_Z),
        ChildOf(map),
        DespawnOnExit::<AppState>(AppState::Playing),
    ));
}

/// How far each layer has drifted.
#[derive(Component, Default)]
struct Clouds {
    low: Vec2,
    high: Vec2,
    wisps: Vec2,
}

/// Carries the clouds along with the wind and keeps their quad over the view. The shader reads
/// places on the map, so moving the quad doesn't move the clouds.
fn drift_clouds(
    time: Res<Time>,
    specks: Res<Specks>,
    warmth: Res<Warmth>,
    sky: Single<(&mut Clouds, &mut Transform, &MeshMaterial2d<SkyMaterial>)>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    let (mut clouds, mut transform, material) = sky.into_inner();
    let step = heading(time.elapsed_secs()) * time.delta_secs();
    clouds.low += step * LOW_CLOUDS;
    clouds.high += step * HIGH_CLOUDS;
    clouds.wisps += step * WISPS;

    let view = specks.seen();
    transform.translation = view.center().extend(SKY_Z);
    transform.scale = (view.size() + OVERHANG).extend(1.0);
    if let Some(mut material) = materials.get_mut(&material.0) {
        let uniform = &mut material.uniform;
        let (low, high) = (clouds.low.round(), clouds.high.round());
        uniform.clouds = Vec4::new(low.x, low.y, high.x, high.y);
        let wisps = clouds.wisps.round();
        (uniform.wisps.x, uniform.wisps.y) = (wisps.x, wisps.y);
        uniform.warm_place = warmth.place.extend(WARMTH_REACH).extend(0.0);
        uniform.warms = (WARMTH * warmth.strength).extend(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn land_burns_more_and_more_on_the_way_east() {
        let size = UVec2::new(80, 27);
        let mut ash = TileGrid::new(size, 0);
        for x in 30..80 {
            for y in 0..27 {
                ash.set(IVec2::new(x, y), 255);
            }
        }
        let burnt = BurntLand::new(&ash);
        let coordinates = TileToWorld {
            map_size: size,
            ..default()
        };
        let at = |x: i32| {
            burnt.at(
                coordinates.tile_center_to_world_position(IVec2::new(x, 13)),
                &coordinates,
            )
        };
        assert!(at(5) < 0.01, "green in the west");
        assert!(at(45) > 0.99, "burnt in the east");
        for x in 21..38 {
            assert!(at(x) < at(x + 1), "thickens from {x} to {}", x + 1);
        }
        assert!(
            burnt.at(Vec2::splat(1e5), &coordinates).abs() < f32::EPSILON,
            "nothing burns off the map"
        );
    }
}
