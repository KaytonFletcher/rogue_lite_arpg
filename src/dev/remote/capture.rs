use std::time::Duration;

use bevy::camera::ScalingMode;
use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;
use bevy::remote::BrpResult;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::window::PrimaryWindow;
use bevy_ecs_tilemap::prelude::TilemapTexture;
use serde::Deserialize;
use serde_json::{Value, json};

use super::methods::{invalid_params, parse_params};
use crate::prelude::*;

/// Game time each frame of `game/advance` runs, whatever time it takes to draw.
const LOCKSTEP_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// Frames drawn after a map opens under `--lockstep`, before drawing only for screenshots.
const MAP_WARMUP_FRAMES: u32 = 20;

/// Frames drawn before a screenshot under `--lockstep`.
const SCREENSHOT_WARMUP_FRAMES: u32 = 2;

/// Longest side of the window `game/view` sizes to the whole map, in pixels.
const WHOLE_MAP_MAX_PIXELS: u32 = 2048;

pub(super) fn plugin(app: &mut App, lockstep: bool) {
    app.init_resource::<CaptureView>().add_systems(
        PostUpdate,
        (
            hide_ui.before(VisibilitySystems::VisibilityPropagate),
            // Only the drawn camera moves, so the follow camera's own state is untouched.
            show_view
                .after(TransformSystems::Propagate)
                .before(VisibilitySystems::UpdateFrusta),
        ),
    );
    if lockstep {
        app.init_resource::<Lockstep>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .add_systems(PreUpdate, draw_only_what_is_saved)
            // Remote methods run after `Last`, so a request's first frame is the next one.
            .add_systems(Last, (count_down_lockstep_frames, take_warm_screenshot));
    }
}

/// Present with `--lockstep`: time stands still except for the frames `game/advance` asks for.
#[derive(Resource, Debug, Default)]
pub(super) struct Lockstep {
    frames_left: u32,
    /// Where to save a screenshot once the game has been drawn for a few frames.
    pub(super) screenshot_path: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct AdvanceParams {
    frames: u32,
}

pub(super) fn advance(
    In(params): In<Option<Value>>,
    lockstep: Option<ResMut<Lockstep>>,
    mut time_update: ResMut<TimeUpdateStrategy>,
) -> BrpResult {
    let AdvanceParams { frames } = parse_params(params)?;
    let mut lockstep =
        lockstep.ok_or_else(|| invalid_params("the game was started without --lockstep"))?;

    if frames > 0 {
        lockstep.frames_left += frames;
        *time_update = TimeUpdateStrategy::ManualDuration(LOCKSTEP_FRAME);
    }

    Ok(json!({ "frames_left": lockstep.frames_left }))
}

fn count_down_lockstep_frames(
    mut lockstep: ResMut<Lockstep>,
    mut time_update: ResMut<TimeUpdateStrategy>,
) {
    if lockstep.frames_left == 0 {
        return;
    }
    lockstep.frames_left -= 1;
    if lockstep.frames_left == 0 {
        *time_update = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
    }
}

/// Draws the game only while a screenshot is wanted, and for a while after a map opens so its
/// textures and pipelines are ready for the first one. Without a GPU, drawing is nearly all of a
/// frame's cost.
fn draw_only_what_is_saved(
    mut camera: Single<&mut Camera, With<Camera2d>>,
    lockstep: Res<Lockstep>,
    new_maps: Query<(), Added<TilemapTexture>>,
    mut warmup_frames_left: Local<u32>,
) {
    *warmup_frames_left = if new_maps.is_empty() {
        warmup_frames_left.saturating_sub(1)
    } else {
        MAP_WARMUP_FRAMES
    };
    camera.is_active = *warmup_frames_left > 0 || lockstep.screenshot_path.is_some();
}

/// Saves the requested screenshot after [`SCREENSHOT_WARMUP_FRAMES`], since a camera that was off
/// draws nothing in its first frames.
fn take_warm_screenshot(
    mut commands: Commands,
    mut lockstep: ResMut<Lockstep>,
    mut frames_drawn: Local<u32>,
) {
    if lockstep.screenshot_path.is_none() {
        return;
    }
    *frames_drawn += 1;
    if *frames_drawn > SCREENSHOT_WARMUP_FRAMES
        && let Some(path) = lockstep.screenshot_path.take()
    {
        *frames_drawn = 0;
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }
}

/// How `game/view` frames the game for screenshots.
#[derive(Resource, Clone, Copy, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct CaptureView {
    whole_map: bool,
    /// World position to look at instead of the player.
    center: Option<Vec2>,
    zoom_out: Option<f32>,
    hide_ui: bool,
}

pub(super) fn set_view(
    In(params): In<Option<Value>>,
    mut capture_view: ResMut<CaptureView>,
    tile_to_world: Res<TileToWorld>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) -> BrpResult {
    *capture_view = parse_params(params)?;

    if capture_view.whole_map {
        let map_pixels = tile_to_world.map_size * TILE_SIZE;
        // Shrunk by a whole number, so every pixel covers the same count of art texels.
        let shrink = map_pixels
            .max_element()
            .div_ceil(WHOLE_MAP_MAX_PIXELS)
            .max(1);
        let size = (map_pixels / shrink).max(UVec2::ONE);
        window.resolution.set_physical_resolution(size.x, size.y);
    }

    Ok(json!({
        "map_size": tile_to_world.map_size.to_array(),
        "tile_size": TILE_SIZE,
    }))
}

fn show_view(
    capture_view: Res<CaptureView>,
    tile_to_world: Res<TileToWorld>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&mut Projection, &mut GlobalTransform), With<Camera2d>>,
) {
    let (mut projection, mut camera_transform) = camera.into_inner();
    // Maps are centered on the origin.
    let center = capture_view.whole_map.then_some(Vec2::ZERO);
    if let Some(center) = center.or(capture_view.center) {
        let depth = camera_transform.translation().z;
        *camera_transform = GlobalTransform::from_translation(center.extend(depth));
    }

    let shown = if capture_view.whole_map {
        (tile_to_world.map_size * TILE_SIZE).as_vec2()
    } else if let Some(zoom_out) = capture_view.zoom_out {
        window.size() * zoom_out
    } else {
        return;
    };

    if let Projection::Orthographic(orthographic) = &mut *projection {
        orthographic.scaling_mode = ScalingMode::Fixed {
            width: shown.x,
            height: shown.y,
        };
    }
}

/// Hides the HUD, menus and the aim reticle.
fn hide_ui(
    capture_view: Res<CaptureView>,
    mut commands: Commands,
    mut interface: Query<&mut Visibility, (With<Node>, Without<ChildOf>)>,
    // Retained gizmos are drawn whatever their visibility.
    reticle: Query<Entity, (With<PlayerAim>, With<Gizmo>)>,
) {
    if !capture_view.hide_ui {
        return;
    }
    for mut visibility in &mut interface {
        visibility.set_if_neq(Visibility::Hidden);
    }
    for reticle in &reticle {
        commands.entity(reticle).remove::<Gizmo>();
    }
}
