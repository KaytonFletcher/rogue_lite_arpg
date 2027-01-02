use std::any::TypeId;

use bevy::camera::ScalingMode;
use bevy::camera::visibility::{VisibilitySystems, VisibleEntities};
#[cfg(feature = "dev")]
use bevy::color::palettes::tailwind::{ROSE_400, SKY_400, SLATE_500};
use bevy::prelude::*;
use bevy::window::WindowResolution;
use bevy_firefly::prelude::{Falloff, FireflyConfig, LightCore, LightmapSize, PointLight2d};

use super::assets::{FootShadow, Shadows};
use crate::prelude::*;

pub const CHARACTER_FEET_POS_OFFSET: f32 = -24.0;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, camera.spawn());
    app.init_resource::<IntegerScale>();
    app.init_resource::<CameraShake>();
    app.add_systems(Update, fit_integer_scale);

    // avian recommendeds ordering camera following logic in PostUpdate after transform prop
    app.add_systems(
        PostUpdate,
        follow_player_with_camera.before(TransformSystems::Propagate),
    );

    app.add_systems(
        PostUpdate,
        list_visible_lights
            .after(VisibilitySystems::CheckVisibility)
            .before(VisibilitySystems::MarkNewlyHiddenEntitiesInvisible),
    );

    app.add_systems(FixedUpdate, ysort_transforms.in_set(MainSystems::InGame));

    #[cfg(feature = "dev")]
    app.insert_gizmo_config(
        CameraGizmos,
        GizmoConfig {
            enabled: false,
            ..default()
        },
    )
    .add_systems(
        Update,
        draw_camera_debug_gizmos.in_set(InGameSystems::HudOverlay),
    );
}

/// The gizmo group of the camera's debug drawing.
#[cfg(feature = "dev")]
#[derive(GizmoConfigGroup, Default, Reflect)]
pub struct CameraGizmos;

#[derive(Component, Clone)]
pub struct YSort {
    /// Z layer of sprite, only sprites on the same layer will be y-sorted correctly.
    z: f32,
    /// In some instances we don't want to `YSort` from Sprite anchor, but instead
    /// from the feet or some other position on the sprite.
    height_offset: f32,
}

impl Default for YSort {
    fn default() -> Self {
        Self::from_z(ZLayer::OnGround)
    }
}

impl YSort {
    pub fn from_z(z_layer: ZLayer) -> Self {
        Self {
            z: z_layer.z(),
            height_offset: 0.0,
        }
    }

    pub fn from_offset(height_offset: f32) -> Self {
        Self {
            height_offset,
            ..default()
        }
    }

    /// Moves it `depth` further back than things standing at the same height.
    pub fn sink(&mut self, depth: f32) {
        self.z -= depth;
    }

    /// How far a sprite standing at height `foot_y` moves back within its z layer, on a map
    /// `map_height` world units tall. Things that never move sort by it once, at spawn.
    pub fn sort_depth(foot_y: f32, map_height: f32) -> f32 {
        foot_y / map_height
    }
}

/// Sprites at exactly the same height would tie on z, and Bevy doesn't guarantee the draw order
/// of sprites with equal z. Each entity's sort height is nudged by a fraction of a pixel based on
/// its index (`(index % TIEBREAK_BUCKETS) * TIEBREAK_STEP`, at most a quarter pixel), so their
/// order stays fixed without visibly changing it. The step is kept large enough to survive f32
/// precision once divided by the map height.
const TIEBREAK_BUCKETS: u32 = 16;
const TIEBREAK_STEP: f32 = 1.0 / 64.0;

fn ysort_transforms(
    mut transform_query: Query<(Entity, &mut Transform, &YSort)>,
    tile_to_world: Res<TileToWorld>,
) {
    let map_height = tile_to_world.world_size().y;
    for (entity, mut transform, ysort) in &mut transform_query {
        let tiebreak = (entity.index_u32() % TIEBREAK_BUCKETS) as f32 * TIEBREAK_STEP;
        let foot_y = transform.translation.y + ysort.height_offset + tiebreak;

        transform.translation.z = ysort.z - YSort::sort_depth(foot_y, map_height);
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ZLayer {
    Ground,
    OnGround,
    InAir,
    /// Low haze over the map: above characters, below projectiles.
    Haze,

    SpriteBackground,
    BehindSprite,
    AboveSprite,
    SpriteForeground,
    /// The smear of a blow: over everyone and everything that stands on the ground, whoever
    /// strikes it.
    Smear,
}

impl ZLayer {
    pub fn z(self) -> f32 {
        match self {
            Self::Ground => 0.0,
            Self::OnGround => 5.0,
            Self::InAir => 10.0,
            Self::Haze => 8.0,

            // Z layer is additive in parent/child hierarchies
            // Parent 1 + child entity weapon of 0.1 = 1.1
            // These are the relative z layers
            Self::SpriteBackground => -2.0,
            Self::BehindSprite => -0.001,
            Self::AboveSprite => 0.001,
            Self::SpriteForeground => 2.0,
            // What stands on the ground is sorted within 1.
            Self::Smear => 1.0,
        }
    }
}

pub(super) fn window_plugin() -> WindowPlugin {
    WindowPlugin {
        primary_window: Some(Window {
            title: String::from("Blood and Bones"),
            fit_canvas_to_parent: cfg!(target_arch = "wasm32"),
            resizable: false,
            resolution: if cfg!(target_arch = "wasm32") {
                WindowResolution::default() // No resolution for wasm32
            } else {
                WindowResolution::new(1280, 720) // Set resolution for non-WASM
            },
            ..default()
        }),
        ..default()
    }
}

fn camera() -> impl Scene {
    // Initial view; fit_integer_scale snaps it to exact integer
    // scaling on the first frame (and every resize after that).
    let projection = Projection::Orthographic(OrthographicProjection {
        scaling_mode: ScalingMode::Fixed {
            width: 1280.0,
            height: 720.0,
        },
        ..OrthographicProjection::default_2d()
    });

    bsn! {
        Camera2d
        projection
        FireflyConfig {
            // Plain daylight: the art shows in the colors it was painted in.
            ambient_color: Color::WHITE,
            ambient_brightness: 1.0,
            // Half-resolution lightmap with linear filtering: cheaper, and softens light edges
            // the way bevy_lit's blur did.
            lightmap_size: LightmapSize::Scaled(0.5),
            lightmap_filtering: true,
            // The game has no occluders, so shadow features are off.
            soft_shadows: false,
            z_sorting: false,
        }
    }
}

/// Lists the lights in view for the renderer again. Firefly adds them to [`VisibleEntities`] in no
/// set order with Bevy's own culling, which empties that list first; whenever Firefly happened to
/// run before it, the frame had no lights.
///
/// Those that the sky outshines are left out. Firefly goes over the whole screen for every light,
/// whether it shows or not.
fn list_visible_lights(
    clock: Res<DayClock>,
    lights: Query<(Entity, &ViewVisibility, &PointLight2d)>,
    mut camera: Single<&mut VisibleEntities, With<FireflyConfig>>,
) {
    let sky = clock.light().to_vec3();
    let listed = camera.get_mut(TypeId::of::<PointLight2d>());
    listed.clear();
    listed.extend(
        lights
            .iter()
            .filter(|(_, visibility, light)| {
                let most = light.color.to_linear().to_vec3() * light.intensity;
                visibility.get() && most.cmpgt(sky).any()
            })
            .map(|(light, ..)| light),
    );
    // Bevy compares the list with the last frame's in order.
    listed.sort_unstable();
}

/// Target vertical view size in world units. The shown height snaps to the
/// nearest value that maps physical window pixels onto whole art texels.
/// 360 shows 20x11 tiles at 2x on a 720p window; larger values zoom out.
const VIEW_HEIGHT: f32 = 360.0;

/// Screen pixels per world unit; one art texel spans this many screen pixels.
#[derive(Resource, Clone, Copy)]
struct IntegerScale {
    steps: u32,
    /// World units the window shows.
    view: Vec2,
    seen_width: u32,
    seen_height: u32,
}

impl Default for IntegerScale {
    fn default() -> Self {
        Self {
            steps: 2,
            view: Vec2::ZERO,
            seen_width: 0,
            seen_height: 0,
        }
    }
}

/// Picks the integer scale nearest the target view whenever the window size
/// changes, so 1px tile lines sample evenly at any window size or OS scaling.
fn fit_integer_scale(
    window: Single<&Window>,
    mut projection: Single<&mut Projection, With<Camera>>,
    mut scale: ResMut<IntegerScale>,
) {
    let physical_width = window.resolution.physical_width();
    let physical_height = window.resolution.physical_height();
    // A minimized window or a hidden canvas has no height.
    if physical_height == 0
        || (physical_width, physical_height) == (scale.seen_width, scale.seen_height)
    {
        return;
    }
    scale.seen_width = physical_width;
    scale.seen_height = physical_height;
    scale.steps = ((physical_height as f32 / VIEW_HEIGHT).round().max(1.0)) as u32;
    let shown_height = physical_height as f32 / scale.steps as f32;
    let aspect = physical_width as f32 / physical_height as f32;
    scale.view = Vec2::new(shown_height * aspect, shown_height);
    if let Projection::Orthographic(ortho) = &mut **projection {
        ortho.scaling_mode = ScalingMode::Fixed {
            width: shown_height * aspect,
            height: shown_height,
        };
    }
}

const DECAY_RATE: f32 = 2.3; // f32::ln(10.0);
// 0.5 is middle of the two positions between the player and the aim position.
const TARGET_BIAS: f32 = 0.35;
// The camera will not go further than this distance from the player.
const CAMERA_DISTANCE_CONSTRAINT: f32 = 72.0;
// Farther than this and the camera cuts instead of gliding: the player just entered another map.
const CUT_DISTANCE: f32 = 600.0;
// The camera stops this far inside the map's edge, so a shake never shows what lies beyond.
const EDGE_MARGIN: f32 = 10.0;

/// Short camera jolt for impacts. It counts down in real time, so it still
/// plays while a hit-stop has game time frozen.
#[derive(Resource, Default)]
pub struct CameraShake {
    timer: Option<Timer>,
    /// Peak offset in world units (one art pixel each).
    strength: f32,
    kick: Vec2,
    kick_timer: Option<Timer>,
}

/// Where a kicked camera is over the time of a kick: held out for a moment, then back past its
/// place and still.
const KICK_SWING: [f32; 10] = [1.0, 1.0, 0.8, 0.55, 0.3, 0.1, -0.15, -0.2, -0.1, 0.0];

impl CameraShake {
    /// Starts a shake that fades out over `seconds`; a stronger shake
    /// replaces a weaker one still running.
    pub fn start(&mut self, strength: f32, seconds: f32) {
        if self.timer.is_some() && strength < self.strength {
            return;
        }
        self.strength = strength;
        self.timer = Some(Timer::from_seconds(seconds, TimerMode::Once));
    }

    /// Throws the camera along `kick`, in world units, and lets it swing back over `seconds`; a
    /// stronger kick replaces a weaker one still running.
    pub fn kick(&mut self, kick: Vec2, seconds: f32) {
        if self.kick_timer.is_some() && kick.length() < self.kick.length() {
            return;
        }
        self.kick = kick;
        self.kick_timer = Some(Timer::from_seconds(seconds, TimerMode::Once));
    }

    /// Ticks shake and kick and returns this frame's offset, in whole art pixels and never past
    /// the map's edge.
    fn offset(&mut self, real_delta: std::time::Duration) -> Vec2 {
        let kick = self.kick_offset(real_delta);
        (self.jitter(real_delta) + kick).clamp(Vec2::splat(-EDGE_MARGIN), Vec2::splat(EDGE_MARGIN))
    }

    fn kick_offset(&mut self, real_delta: std::time::Duration) -> Vec2 {
        let Some(timer) = self.kick_timer.as_mut() else {
            return Vec2::ZERO;
        };
        // Shown from its first moment on.
        let step = (timer.fraction() * KICK_SWING.len() as f32) as usize;
        if timer.tick(real_delta).is_finished() {
            self.kick_timer = None;
        }
        (self.kick * KICK_SWING[step.min(KICK_SWING.len() - 1)]).round()
    }

    fn jitter(&mut self, real_delta: std::time::Duration) -> Vec2 {
        let Some(timer) = self.timer.as_mut() else {
            return Vec2::ZERO;
        };
        if timer.tick(real_delta).is_finished() {
            self.timer = None;
            return Vec2::ZERO;
        }
        let left = 1.0 - timer.fraction();
        let t = timer.elapsed_secs();
        // Two unrelated frequencies give a jitter that doesn't read as a circle.
        let jitter = Vec2::new((t * 97.0).sin(), (t * 71.0).cos());
        (jitter * self.strength * left).round()
    }
}

fn follow_player_with_camera(
    player_transform: Single<&Transform, (With<Player>, Without<PlayerAim>, Without<Camera>)>,
    // Gone once the player is dying.
    player_aim: Option<Single<&Transform, With<PlayerAim>>>,
    mut camera: Single<&mut Transform, (With<Camera>, Without<PlayerAim>, Without<Player>)>,
    time: Res<Time>,
    real_time: Res<Time<Real>>,
    scale: Res<IntegerScale>,
    map: Res<TileToWorld>,
    mut shake: ResMut<CameraShake>,
    // Where the camera would be without shake, so a shake never drags the follow.
    mut rest: Local<Option<Vec3>>,
) {
    let mut base = rest.unwrap_or(camera.translation);
    let target = find_camera_target(
        player_transform.translation.xy(),
        player_aim.map_or(Vec2::ZERO, |aim| aim.translation.xy()),
    )
    .extend(base.z);
    if base.distance(target) > CUT_DISTANCE {
        base = target;
    }
    base.smooth_nudge(&target, DECAY_RATE, time.delta_secs());
    base = keep_view_on_map(base.xy(), scale.view, &map).extend(base.z);
    let moved = rest.replace(base).map_or(Vec3::ZERO, |last| base - last);

    // Whole screen pixels only, or 1px lines shimmer. While the camera follows, its distance to
    // the player is what is rounded, so the two don't take turns stepping and he doesn't shake.
    let steps = scale.steps as f32;
    let snap = |place: f32| (place * steps).round() / steps;
    let follow = |base: f32, player: f32, moved: f32| {
        if moved == 0.0 {
            snap(base)
        } else {
            snap(player) + snap(base - player)
        }
    };
    let player = player_transform.translation;
    let shown = Vec3::new(
        follow(base.x, player.x, moved.x),
        follow(base.y, player.y, moved.y),
        base.z,
    );
    camera.translation = shown + shake.offset(real_time.delta()).extend(0.0);
}

/// Moves a camera position so that the view stays on the map; a map smaller than the view is
/// centered.
fn keep_view_on_map(camera: Vec2, view: Vec2, map: &TileToWorld) -> Vec2 {
    let reach = ((map.world_size() - view) / 2.0 - EDGE_MARGIN).max(Vec2::ZERO);
    camera.clamp(-reach, reach)
}

/// Where the camera heads: [`TARGET_BIAS`] of the way from the player along `aim`, kept within
/// [`CAMERA_DISTANCE_CONSTRAINT`] of the player.
fn find_camera_target(player_position: Vec2, aim: Vec2) -> Vec2 {
    player_position + (aim * TARGET_BIAS).clamp_length_max(CAMERA_DISTANCE_CONSTRAINT)
}

/// Draws the camera target, its distance limit and the player's pull radius.
#[cfg(feature = "dev")]
fn draw_camera_debug_gizmos(
    player: Single<&Transform, (With<Player>, Without<PlayerAim>, Without<Camera>)>,
    player_aim: Single<&Transform, With<PlayerAim>>,
    mut gizmos: Gizmos<CameraGizmos>,
) {
    let player_position = player.translation.xy();
    let aim = player_aim.translation.xy();
    let unconstrained_target = player_position + aim * TARGET_BIAS;
    let target = find_camera_target(player_position, aim);

    gizmos
        .circle_2d(unconstrained_target, 5.0, ROSE_400.with_alpha(0.8))
        .resolution(64);
    gizmos
        .circle_2d(target, 10.0, SKY_400.with_alpha(0.8))
        .resolution(64);
    gizmos
        .circle_2d(
            player_position,
            CAMERA_DISTANCE_CONSTRAINT,
            SLATE_500.with_alpha(0.4),
        )
        .resolution(64);
}

/// The shadow under a character. Unlike its other parts it stays with the body.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct GroundShadow;

/// The [`FootShadow`] of a character whose feet are `feet_height` over its center.
pub fn shadow(shadows: &Shadows, feet_height: f32) -> impl Scene {
    let image = shadows.character.handle.clone();
    let from_feet = FootShadow::SIZE.as_vec2() / 2.0 - FootShadow::FEET;
    bsn! {
        GroundShadow
        Sprite { image }
        Transform::from_xyz(
            from_feet.x,
            feet_height - from_feet.y,
            {ZLayer::SpriteBackground.z()},
        )
    }
}

/// A point light with an inverse-square falloff and no bright core, the look every light in
/// the game shares. No channel of it gets past 1, so more `intensity` than that shifts its color.
pub fn point_light(color: Color, intensity: f32, radius: f32, falloff: f32) -> impl Scene {
    bsn! {
        PointLight2d {
            color,
            intensity,
            radius,
            falloff: Falloff::InverseSquare { intensity: falloff },
            core: LightCore::NONE,
        }
    }
}
