use bevy::prelude::*;

use super::action_bar::update_action_bar;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        fade_over_player
            .after(update_action_bar)
            .in_set(InGameSystems::HudOverlay),
    );
}

/// A part of the HUD that turns see-through while the player is behind it.
#[derive(Component, Default, Clone)]
pub(super) struct FadesOverPlayer;

const FADED_ALPHA: f32 = 0.6;
const FADE_SECONDS: f32 = 0.15;
/// The player's body around the middle of the sprite, in world units.
const PLAYER_BODY: Rect = Rect {
    min: Vec2::new(-16.0, -28.0),
    max: Vec2::new(16.0, 24.0),
};

fn fade_over_player(
    player: Single<&GlobalTransform, With<Player>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    parts: Query<(Entity, &ComputedNode, &UiGlobalTransform), With<FadesOverPlayer>>,
    children: Query<&Children>,
    mut images: Query<&mut ImageNode>,
    time: Res<Time>,
) {
    let (camera, camera_transform) = *camera;
    let on_screen = |corner: Vec2| {
        camera.world_to_viewport(camera_transform, player.translation() + corner.extend(0.0))
    };
    let (Ok(bottom_left), Ok(top_right)) = (on_screen(PLAYER_BODY.min), on_screen(PLAYER_BODY.max))
    else {
        return;
    };
    let player_area = Rect::from_corners(bottom_left, top_right);
    let step = (1.0 - FADED_ALPHA) * time.delta_secs() / FADE_SECONDS;

    for (part, node, transform) in &parts {
        let part_area = Rect::from_center_size(
            transform.translation * node.inverse_scale_factor(),
            node.size() * node.inverse_scale_factor(),
        );
        let covers_player = !part_area.intersect(player_area).is_empty();
        let target = if covers_player { FADED_ALPHA } else { 1.0 };

        for entity in std::iter::once(part).chain(children.iter_descendants(part)) {
            let Ok(mut image) = images.get_mut(entity) else {
                continue;
            };
            let alpha = image.color.alpha();
            if alpha.to_bits() != target.to_bits() {
                image
                    .color
                    .set_alpha(target.clamp(alpha - step, alpha + step));
            }
        }
    }
}
