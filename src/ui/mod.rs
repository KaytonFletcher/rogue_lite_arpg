mod art;
mod primitives;
mod screens;

use bevy::prelude::*;

use crate::prelude::*;

pub mod prelude {
    pub use super::art::{
        ART_SCALE, ASH_COLOR, BONE_COLOR, DAMAGE_COLOR, GOLD_COLOR, HEALING_COLOR, ICON_PIXELS,
        Icon, art_px, cord, cropped_art, icon, sliced_art, world_text,
    };
    pub use super::primitives::{
        BACKGROUND_COLOR, BODY_FONT_SIZE, ROW_COLOR, ROW_HOVER_COLOR, board, menu_button,
        menu_footer, menu_screen, muted_text, panel, small_button, spacer, text, unpause_hint,
        width,
    };
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(art::plugin);

    // Loading, start and game over screens
    app.add_systems(OnEnter(AppState::SpawnMap), screens::load_screen.spawn())
        .add_systems(
            OnEnter(AppState::StartScreen),
            screens::start_screen.spawn(),
        )
        .add_systems(
            OnEnter(AppState::GameOver),
            screens::game_over_screen.spawn(),
        );

    // Shared widget behavior
    app.add_systems(
        Update,
        (primitives::style_buttons, primitives::pulse_text).in_set(MainSystems::Shared),
    );
}
