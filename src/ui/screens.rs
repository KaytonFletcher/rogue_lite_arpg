use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use super::primitives::{
    HEADER_FONT_SIZE, NIGHT_COLOR, TITLE_FONT_SIZE, plank_button, reeds, screen, splash_screen,
};
use crate::prelude::*;

#[derive(Component, Default, Clone)]
struct LoadScreen;

pub(super) fn load_screen() -> impl Scene {
    bsn! {
        @splash_screen(AppState::SpawnMap, "Loading Map", loading_badge(), "I'm loading")
        LoadScreen
        // Covers the map while it's built underneath.
        GlobalZIndex(1)
    }
}

fn loading_badge() -> impl Scene {
    bsn! {
        @text("Loading Map", HEADER_FONT_SIZE)
        TextColor(GOLD_COLOR)
    }
}

#[derive(Component, Default, Clone)]
pub struct StartScreen;

pub(super) fn start_screen() -> impl Scene {
    bsn! {
        @splash_screen(
            AppState::StartScreen,
            "Blood and Bones",
            begin_button(),
            "She is a mysterious witch and ogress from Slavic folklore",
        )
        StartScreen
    }
}

fn begin_button() -> impl Scene {
    bsn! {
        @plank_button("BEGIN", HEADER_FONT_SIZE)
        Node {
            width: px(240),
            height: px(80),
        }
        on(|_: On<Activate>, mut next_app_state: ResMut<NextState<AppState>>| {
            next_app_state.set(AppState::AssetLoading);
        })
    }
}

#[derive(Component, Default, Clone)]
struct GameOverScreen;

pub(super) fn game_over_screen() -> impl Scene {
    bsn! {
        @screen(AppState::GameOver)
        GameOverScreen
        Node {
            align_items: AlignItems::Center,
            padding: {px(200).top()},
            row_gap: px(20),
        }
        BackgroundColor(NIGHT_COLOR)
        // Render above in-game UI such as player health and score.
        GlobalZIndex(1)
        Children [
            @reeds()
            --
            @text("Game Over!", TITLE_FONT_SIZE)
            --
            @plank_button("Restart", BODY_FONT_SIZE)
            Node {
                width: px(200),
                height: px(48),
            }
            on(on_restart)
        ]
    }
}

/// Passes the player's current level to the next run, despawns everything and starts again.
fn on_restart(_: On<Activate>, mut commands: Commands, player: Single<&Player>) {
    commands.trigger(Restart {
        player_level: player.level(),
    });
}
