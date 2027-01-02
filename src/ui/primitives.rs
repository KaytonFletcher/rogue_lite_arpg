use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::Button;

use super::art::{ASH_COLOR, OUTLINE_COLOR, pixel_font, repeated_art};
use crate::prelude::*;

/// Dims the game behind a menu.
pub const BACKGROUND_COLOR: Color = Color::srgba_u32(0x0C0A_0EB3);
/// Translucent fill behind rows inside a panel.
pub const ROW_COLOR: Color = Color::srgba_u32(0x4933_2666);
/// A row under the cursor.
pub const ROW_HOVER_COLOR: Color = Color::srgba_u32(0x7E65_4F80);
/// The river at night, behind screens that show no world.
pub(super) const NIGHT_COLOR: Color = Color::srgb_u32(0x03_0C15);

const HEADER_HEIGHT: Val = Val::Px(64.0);
const FOOTER_HEIGHT: Val = Val::Px(48.0);

// The pixel font is sharp at multiples of 11, and matches the world's pixels at multiples of 22.
pub(super) const TITLE_FONT_SIZE: f32 = 88.0;
pub(super) const HEADER_FONT_SIZE: f32 = 44.0;
/// Size of all text that isn't a heading.
pub const BODY_FONT_SIZE: f32 = 22.0;

/// UI text at a fixed pixel size.
pub fn text(message: impl Into<String>, font_size: f32) -> impl Scene {
    let message: String = message.into();
    bsn! {
        Text(message)
        @pixel_font(font_size)
        TextColor(BONE_COLOR)
        TextShadow {
            offset: {Vec2::splat(font_size / BODY_FONT_SIZE * ART_SCALE)},
            color: OUTLINE_COLOR,
        }
    }
}

/// Secondary text, such as a description under a label.
pub fn muted_text(message: impl Into<String>, font_size: f32) -> impl Scene {
    let message: String = message.into();
    bsn! {
        @text(message, font_size)
        TextColor(ASH_COLOR)
    }
}

/// Fixes a node's width. Patch it onto text to line up columns.
pub fn width(width: f32) -> impl Scene {
    bsn! {
        Node { width: px(width) }
    }
}

/// Takes up the free space in a row or column, pushing its siblings apart.
pub fn spacer() -> impl Scene {
    bsn! {
        Node { flex_grow: 1.0 }
    }
}

/// A node that fills the screen as a column and despawns when `state` exits.
pub fn screen<S: States + Unpin>(state: S) -> impl Scene {
    bsn! {
        ~{DespawnOnExit(state)}
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
        }
    }
}

/// A full-screen menu, drawn above the game and its HUD, opening with a `title` header.
/// Callers add the body and footer as further `Children`.
pub fn menu_screen(menu: Menu, title: &str) -> impl Scene {
    bsn! {
        @screen(menu)
        GlobalZIndex(2)
        Node {
            align_items: AlignItems::Center,
            row_gap: px(16),
        }
        Children [
            @menu_header(title)
        ]
    }
}

/// The beam across the top of a menu holding its title.
fn menu_header(title: &str) -> impl Scene {
    bsn! {
        @repeated_art("ui/beam.png")
        Node {
            width: percent(100),
            height: HEADER_HEIGHT,
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            padding: {px(32).horizontal()},
        }
        Children [
            @text(title, HEADER_FONT_SIZE)
            TextColor(GOLD_COLOR)
        ]
    }
}

/// The board across the bottom of a menu. Children are spread across it.
pub fn menu_footer() -> impl Scene {
    bsn! {
        @repeated_art("ui/ledge.png")
        Node {
            width: percent(100),
            height: FOOTER_HEIGHT,
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: {px(32).horizontal()},
            column_gap: px(24),
        }
    }
}

/// The footer hint shared by every menu.
pub fn unpause_hint() -> impl Scene {
    bsn! {
        @text("Press ESC to unpause", BODY_FONT_SIZE)
    }
}

/// Dark boards in a wooden frame with iron corners. At least 224 px wide and 128 px tall.
pub fn board() -> impl Scene {
    bsn! {
        @sliced_art("ui/panel.png", BorderRect::all(12.0))
        Node { padding: px(24) }
    }
}

/// A board of rows in the middle of a menu.
pub fn panel(width: f32) -> impl Scene {
    bsn! {
        @board()
        Node {
            width: px(width),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
        }
    }
}

/// Cattails along the bottom of a screen that shows no world.
pub(super) fn reeds() -> impl Scene {
    bsn! {
        @repeated_art("ui/reeds.png")
        Node {
            position_type: PositionType::Absolute,
            bottom: px(0),
            width: percent(100),
            height: art_px(72.0),
        }
    }
}

/// The layout the start and loading screens share: a pulsing title, a `centerpiece` in the
/// middle, and a `tagline` above the reeds along the bottom.
pub(super) fn splash_screen<S: States + Unpin>(
    state: S,
    title: &str,
    centerpiece: impl Scene,
    tagline: &str,
) -> impl Scene {
    bsn! {
        @screen(state)
        BackgroundColor(NIGHT_COLOR)
        Children [
            @reeds()
            --
            Node {
                width: percent(100),
                height: px(300),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
            }
            Children [
                @board()
                Node { padding: {UiRect::axes(px(56), px(24))} }
                Children [
                    @text(title, TITLE_FONT_SIZE)
                    PulsingText
                ]
            ]
            --
            Node {
                width: percent(100),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
            }
            Children [
                @{centerpiece}
            ]
            --
            Node {
                width: percent(100),
                justify_content: JustifyContent::Center,
                margin: {px(176).bottom()},
            }
            Children [
                @muted_text(tagline, BODY_FONT_SIZE)
            ]
        ]
    }
}

/// Text whose color pulses like embers, between rust and dull gold.
#[derive(Component, Default, Clone)]
pub(super) struct PulsingText;

/// The dim end of [`PulsingText`].
const EMBER_COLOR: Color = Color::srgb_u32(0xAA_6C3D);

pub(super) fn pulse_text(
    // Real time, so the text keeps pulsing in menus while game time is paused.
    time: Res<Time<Real>>,
    mut query: Query<&mut TextColor, With<PulsingText>>,
) {
    let glow = (time.elapsed_secs() * 2.0).sin() * 0.5 + 0.5;
    for mut color in &mut query {
        color.0 = EMBER_COLOR.mix(&GOLD_COLOR, glow);
    }
}

/// The fill a button shows at rest, under the cursor, and while pressed.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct ButtonColors {
    pub idle: Color,
    pub hovered: Color,
    pub pressed: Color,
}

/// Bare wood that lightens under the cursor and darkens when pressed.
const WOOD_BUTTON_COLORS: ButtonColors = ButtonColors {
    idle: Color::srgb_u32(0x49_3326),
    hovered: Color::srgb_u32(0x64_4B3A),
    pressed: Color::srgb_u32(0x2F_1D14),
};

/// A small button that lights up under the cursor.
const LIT_BUTTON_COLORS: ButtonColors = ButtonColors {
    idle: WOOD_BUTTON_COLORS.idle,
    hovered: Color::srgb_u32(0x9B_6830),
    pressed: Color::srgb_u32(0x70_4418),
};

/// A small button that can't be used right now.
const DULL_BUTTON_COLORS: ButtonColors = ButtonColors {
    idle: Color::srgb_u32(0x20_1A21),
    hovered: Color::srgb_u32(0x3B_3237),
    pressed: Color::srgb_u32(0x20_1A21),
};

/// A headless [`Button`] with a centered label that recolors itself as it's hovered and pressed.
/// React to clicks with `on(|_: On<Activate>, ..| ..)` at the call site.
fn button(label: &str, font_size: f32, text_color: Color, colors: ButtonColors) -> impl Scene {
    bsn! {
        Button
        Hovered
        colors
        BackgroundColor({colors.idle})
        Node {
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        Children [
            @text(label, font_size)
            TextColor(text_color)
        ]
    }
}

/// A wide plank to click, for menus.
pub fn menu_button(label: &str) -> impl Scene {
    bsn! {
        @plank_button(label, BODY_FONT_SIZE)
        Node {
            width: px(240),
            height: px(48),
        }
    }
}

/// A plank with nailed ends, 128 px wide or more and 48 px tall or 16, 32, .. px taller.
pub(super) fn plank_button(label: &str, font_size: f32) -> impl Scene {
    bsn! {
        @button(label, font_size, GOLD_COLOR, WOOD_BUTTON_COLORS)
        @sliced_art("ui/button.png", BorderRect::all(8.0))
    }
}

/// A square button for one character, that lights up under the cursor if it is `useful`.
pub fn small_button(label: &str, useful: bool) -> impl Scene {
    let (text_color, colors) = if useful {
        (GOLD_COLOR, LIT_BUTTON_COLORS)
    } else {
        (ASH_COLOR, DULL_BUTTON_COLORS)
    };
    bsn! {
        @button(label, BODY_FONT_SIZE, text_color, colors)
        @sliced_art("ui/button_small.png", BorderRect::all(4.0))
        Node {
            width: px(32),
            height: px(32),
        }
    }
}

/// Recolors every button with [`ButtonColors`] to match its hover and press state.
pub(super) fn style_buttons(
    mut buttons: Query<(&Hovered, Has<Pressed>, &ButtonColors, &mut BackgroundColor)>,
) {
    for (hovered, pressed, colors, mut background) in &mut buttons {
        let fill = if pressed {
            colors.pressed
        } else if hovered.get() {
            colors.hovered
        } else {
            colors.idle
        };
        background.set_if_neq(BackgroundColor(fill));
    }
}
