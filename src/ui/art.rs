//! The interface's material: colors, pixel art and font. `tools/ui/build_ui.py` draws the
//! images in `assets/ui/` and `tools/ui/build_font.py` builds the font.

use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::sprite::Text2dShadow;
use bevy::text::FontSourceTemplate;

use crate::prelude::*;

/// Screen pixels per pixel of interface art, the scale the world is shown at.
pub const ART_SCALE: f32 = 2.0;

/// A length of `pixels` pixels of art.
pub fn art_px(pixels: f32) -> Val {
    px(pixels * ART_SCALE)
}

/// Pale bone, for text that should be read first.
pub const BONE_COLOR: Color = Color::srgb_u32(0xDE_CEBC);
/// Ash gray, for secondary text.
pub const ASH_COLOR: Color = Color::srgb_u32(0xAE_A39A);
/// Dull gold, for titles, buttons and level-ups.
pub const GOLD_COLOR: Color = Color::srgb_u32(0xE2_BF7B);
/// Muted red, for the damage the player takes.
pub const DAMAGE_COLOR: Color = Color::srgb_u32(0xB9_4324);
/// Moss green, for healing numbers.
pub const HEALING_COLOR: Color = Color::srgb_u32(0x99_B05C);
/// The dark brown around everything drawn, and behind text.
pub(super) const OUTLINE_COLOR: Color = Color::srgb_u32(0x16_0A05);

/// Pixelify Sans on a whole-pixel grid. Sharp at [`FONT_PIXELS`] and its multiples.
const PIXEL_FONT: Handle<Font> = uuid_handle!("6d0f4a3e-6f0c-4b8e-9d1a-2c7b8f5e4a10");
/// Font size at which the font's pixels are one pixel wide.
const FONT_PIXELS: f32 = 11.0;

/// Puts the font in place before the first screen, so no text waits for a file.
pub(super) fn plugin(app: &mut App) {
    app.world_mut()
        .resource_mut::<Assets<Font>>()
        .insert(
            &PIXEL_FONT,
            Font::from_bytes(include_bytes!("../../assets/ui/pixelify_sans_grid.ttf").to_vec()),
        )
        .expect("a handle made from a UUID can always be inserted");
}

/// The pixel font at `font_size`, without the smoothing that would blur it.
pub(super) fn pixel_font(font_size: f32) -> impl Scene {
    bsn! {
        TextFont {
            font: FontSourceTemplate::Handle(PIXEL_FONT),
            font_size: FontSize::Px(font_size),
            font_smoothing: FontSmoothing::None,
        }
    }
}

/// Text standing in the world, `scale` world pixels per pixel of the font.
pub fn world_text(message: impl Into<String>, scale: f32, color: Color) -> impl Scene {
    let message: String = message.into();
    bsn! {
        Text2d(message)
        @pixel_font({FONT_PIXELS * scale})
        TextColor(color)
        Text2dShadow {
            offset: {Vec2::new(scale, -scale)},
            color: OUTLINE_COLOR,
        }
    }
}

/// Art cut in nine: the corners keep their size and the rest repeats. `border` is the corners'
/// size in art pixels. The node must be at least as large as the image, or it shrinks.
pub fn sliced_art(path: &'static str, border: BorderRect) -> impl Scene {
    let repeat = SliceScaleMode::Tile {
        stretch_value: ART_SCALE,
    };
    let image_mode = NodeImageMode::Sliced(TextureSlicer {
        border,
        center_scale_mode: repeat,
        sides_scale_mode: repeat,
        max_corner_scale: ART_SCALE,
    });
    bsn! {
        ImageNode { image: path, image_mode }
    }
}

/// Art that repeats sideways. The node must be as tall as the image.
pub(super) fn repeated_art(path: &'static str) -> impl Scene {
    let image_mode = NodeImageMode::Tiled {
        tile_x: true,
        tile_y: false,
        stretch_value: ART_SCALE,
    };
    bsn! {
        ImageNode { image: path, image_mode }
    }
}

/// The art's `area`, stretched over the node.
pub fn cropped_art(path: &'static str, area: Rect) -> impl Scene {
    bsn! {
        ImageNode {
            image: path,
            rect: {Some(area)},
            image_mode: NodeImageMode::Stretch,
        }
    }
}

/// Twisted cord across its parent, dividing what is above from what is below.
pub fn cord() -> impl Scene {
    bsn! {
        @repeated_art("ui/cord.png")
        Node {
            width: percent(100),
            height: art_px(5.0),
            flex_shrink: 0.0,
        }
    }
}

/// Side of an icon in art pixels.
pub const ICON_PIXELS: f32 = 20.0;

/// The icons in `ui/icons.png`, from the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Sword,
    Axe,
    FireStaff,
    IceStaff,
    KnightShield,
    MagicShield,
    Tome,
    Potion,
    /// Marks an item in use.
    Equipped,
}

impl Icon {
    /// The icon of an item of `kind` that is drawn in the world with `image`.
    pub fn of_item(kind: ItemKind, image: &Handle<Image>, sprites: &SpriteAssets) -> Self {
        match kind {
            ItemKind::Melee if *image == sprites.axe => Self::Axe,
            ItemKind::Melee => Self::Sword,
            ItemKind::Staff if *image == sprites.ice_staff => Self::IceStaff,
            ItemKind::Staff => Self::FireStaff,
            ItemKind::Shield if *image == sprites.magic_shield => Self::MagicShield,
            ItemKind::Shield => Self::KnightShield,
            ItemKind::Tome => Self::Tome,
            ItemKind::Potion => Self::Potion,
        }
    }

    /// Where the icon is in `ui/icons.png`.
    pub fn area(self) -> Rect {
        let left = f32::from(self as u8) * ICON_PIXELS;
        Rect::new(left, 0.0, left + ICON_PIXELS, ICON_PIXELS)
    }
}

/// An icon at the size it was drawn for.
pub fn icon(icon: Icon) -> impl Scene {
    bsn! {
        @cropped_art("ui/icons.png", icon.area())
        Node {
            width: art_px(ICON_PIXELS),
            height: art_px(ICON_PIXELS),
            flex_shrink: 0.0,
        }
    }
}
