use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy_asset_loader::prelude::*;

use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_loading_state(
        LoadingState::new(AppState::AssetLoading)
            .continue_to_state(AppState::SpawnPlayer)
            .load_collection::<SpriteAssets>()
            .load_collection::<SpriteSheetLayouts>()
            .load_collection::<TileAssets>()
            .load_collection::<PropAssets>()
            .load_collection::<Shadows>(),
    );
}

#[derive(AssetCollection, Resource)]
pub struct SpriteSheetLayouts {
    #[asset(texture_atlas_layout(tile_size_x = 64, tile_size_y = 64, columns = 13, rows = 21))]
    pub player: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 64, tile_size_y = 64, columns = 13, rows = 21))]
    pub enemy: Handle<TextureAtlasLayout>,
    /// Every character sheet `tools/sprites/sheet34.py` packs.
    #[asset(texture_atlas_layout(tile_size_x = 96, tile_size_y = 96, columns = 10, rows = 13))]
    pub three_quarter: Handle<TextureAtlasLayout>,
    /// The same with the warrior's attacks in the other sword looks.
    #[asset(texture_atlas_layout(tile_size_x = 96, tile_size_y = 96, columns = 10, rows = 29))]
    pub warrior: Handle<TextureAtlasLayout>,
    /// The same with four more rows for his dodge, and his attacks in the other looks.
    #[asset(texture_atlas_layout(tile_size_x = 96, tile_size_y = 96, columns = 10, rows = 45))]
    pub knight_sword: Handle<TextureAtlasLayout>,
    /// Blade smears: 3 frames by 4 directions for each of 3 fighters and the knight's heavy blow
    /// (`tools/sprites/draw_fx.py`).
    #[asset(texture_atlas_layout(tile_size_x = 128, tile_size_y = 128, columns = 4, rows = 16))]
    pub sword_swing: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 48, tile_size_y = 48, columns = 4, rows = 8))]
    pub impact: Handle<TextureAtlasLayout>,
    /// The smears and hit marks of one [`SwordLook`] (`tools/sprites/looks`).
    #[asset(texture_atlas_layout(tile_size_x = 160, tile_size_y = 160, columns = 10, rows = 16))]
    pub look_swing: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 96, tile_size_y = 96, columns = 6, rows = 16))]
    pub look_impact: Handle<TextureAtlasLayout>,
    /// Copper, silver and gold, each with a glint of 4 frames.
    #[asset(texture_atlas_layout(tile_size_x = 10, tile_size_y = 10, columns = 4, rows = 3))]
    pub coins: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(
        tile_size_x = 40,
        tile_size_y = 32,
        columns = 5,
        rows = 1,
        offset_x = 24,
        padding_x = 24,
    ))]
    pub fireball: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 64, tile_size_y = 32, columns = 3, rows = 1))]
    pub ice_bolt: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 32, tile_size_y = 32, columns = 4, rows = 4))]
    pub bat: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(
        tile_size_x = 48,
        tile_size_y = 24,
        columns = 5,
        rows = 8,
        padding_y = 8,
        offset_y = 8,
    ))]
    pub chest: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 32, tile_size_y = 32, columns = 4, rows = 1))]
    pub shield: Handle<TextureAtlasLayout>,
}

/// Holds the shared tile atlas used by the map renderer.
#[derive(AssetCollection, Resource)]
pub struct TileAssets {
    /// The 16-column map atlas: mark and haze pieces, wall pieces and wood floors. Built by
    /// `tools/tileset/build_atlas.py`; `tile_appearance.rs` holds the layout.
    #[asset(path = "tilesets/tile_atlas.png")]
    pub atlas: Handle<Image>,
}

/// Prop sheets built by `tools/art/pack_props.py`; `config/props.ron` holds their layout.
#[derive(AssetCollection, Resource)]
pub struct PropAssets {
    /// The village's muted colors, and the villagers.
    #[asset(path = "props/home.png")]
    pub home: Handle<Image>,
    /// The same drawings half drained of color.
    #[asset(path = "props/faded.png")]
    pub faded: Handle<Image>,
    /// Gothic redraws for ash ground.
    #[asset(path = "props/war.png")]
    pub war: Handle<Image>,
    /// Ground shadows of every prop, read on the CPU to bake one shadow layer per map.
    #[asset(path = "props/shadows.png")]
    pub shadows: Handle<Image>,
}

#[derive(AssetCollection, Resource)]
pub struct SpriteAssets {
    #[asset(path = "items/coins.png")]
    pub coins: Handle<Image>,
    #[asset(path = "items/tome_of_healing.png")]
    pub tome_of_healing: Handle<Image>,
    #[asset(path = "items/knight_shield.png")]
    pub knight_shield: Handle<Image>,
    #[asset(path = "items/magic_shield.png")]
    pub magic_shield: Handle<Image>,
    #[asset(path = "items/sword.png")]
    pub sword: Handle<Image>,
    #[asset(path = "items/axe.png")]
    pub axe: Handle<Image>,
    #[asset(path = "items/fire_staff.png")]
    pub fire_staff: Handle<Image>,
    #[asset(path = "items/ice_staff.png")]
    pub ice_staff: Handle<Image>,
    #[asset(path = "items/health_potion.png")]
    pub health_potion: Handle<Image>,
    #[asset(path = "projectiles/ice_bolt.png")]
    pub ice_bolt: Handle<Image>,
    #[asset(path = "projectiles/fireball.png")]
    pub fire_ball: Handle<Image>,
    #[asset(path = "door.png")]
    pub exit_door: Handle<Image>,
    #[asset(path = "door.png")]
    pub run_start_door: Handle<Image>,
    #[asset(path = "chests.png")]
    pub chests_sprite_sheet: Handle<Image>,
    #[asset(path = "vfx/grounded_ice.png")]
    pub grounded_ice: Handle<Image>,
    /// The smear a blade leaves, by fighter and direction.
    #[asset(path = "vfx/sword_swing.png")]
    pub sword_swing: Handle<Image>,
    /// The slash where a blade bites (`tools/sprites/draw_impact.py`).
    #[asset(path = "vfx/impact.png")]
    pub impact: Handle<Image>,
    /// By [`SwordLook::sheet`].
    #[asset(
        paths(
            "vfx/swing_drifter.png",
            "vfx/swing_penitent.png",
            "vfx/swing_ribbon.png",
            "vfx/swing_headsman.png"
        ),
        collection(typed)
    )]
    pub look_swings: Vec<Handle<Image>>,
    #[asset(path = "vfx/impact_penitent.png")]
    pub penitent_impact: Handle<Image>,
    #[asset(path = "vfx/impact_ribbon.png")]
    pub ribbon_impact: Handle<Image>,
    #[asset(path = "vfx/impact_headsman.png")]
    pub headsman_impact: Handle<Image>,
    #[asset(path = "player/knight_unarmed.png")]
    pub knight_unarmed_sprite_sheet: Handle<Image>,
    #[asset(path = "player/knight_sword_34.png")]
    pub knight_sword_sprite_sheet: Handle<Image>,
    #[asset(path = "player/knight_axe.png")]
    pub knight_axe_sprite_sheet: Handle<Image>,
    #[asset(path = "player/knight_staff.png")]
    pub knight_staff_sprite_sheet: Handle<Image>,
    #[asset(path = "enemies/ice_mage_enemy.png")]
    pub ice_mage_enemy_sprite_sheet: Handle<Image>,
    #[asset(path = "enemies/warrior_34.png")]
    pub warrior_sprite_sheet: Handle<Image>,
    #[asset(path = "enemies/risen_34.png")]
    pub risen_sprite_sheet: Handle<Image>,
    #[asset(path = "enemies/fire_mage_enemy.png")]
    pub fire_mage_enemy_sprite_sheet: Handle<Image>,
    #[asset(path = "enemies/bat.png")]
    pub bat_enemy_sprite_sheet: Handle<Image>,
}

#[derive(AssetCollection, Resource)]
pub struct Shadows {
    pub character: FootShadow,
}

/// A picture made in code from rows of RGBA pixels.
pub fn pixel_image(size: UVec2, pixels: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// The soft shadow at a walker's feet: an ellipse smeared down and to the right, the way every
/// shadow in the world falls.
pub struct FootShadow {
    pub handle: Handle<Image>,
}

impl FootShadow {
    pub const SIZE: UVec2 = UVec2::new(30, 14);
    /// The feet's pixel in the picture, from its top left.
    pub const FEET: Vec2 = Vec2::new(8.0, 4.0);
    const COLOR: [u8; 4] = [6, 10, 18, 77];

    /// Whether the shadow covers this pixel: the foot ellipse, slid one across for every half
    /// down and shrinking on the way.
    fn covers(x: i32, y: i32) -> bool {
        (0..=11).any(|step| {
            let shrink = 1.0 - step as f32 * 0.025;
            let across = (x - 8 - step) as f32 / (7.4 * shrink);
            let down = (y - 3 - step / 2) as f32 / (2.5 * shrink);
            across * across + down * down < 1.0
        })
    }

    fn draw() -> Image {
        let pixels = (0..Self::SIZE.y as i32)
            .flat_map(|y| (0..Self::SIZE.x as i32).map(move |x| Self::covers(x, y)))
            .flat_map(|covered| if covered { Self::COLOR } else { [0; 4] })
            .collect();
        pixel_image(Self::SIZE, pixels)
    }
}

impl FromWorld for FootShadow {
    fn from_world(world: &mut World) -> Self {
        let mut images = world
            .get_resource_mut::<Assets<Image>>()
            .expect("Assets<Image> exists before asset collections load");
        Self {
            handle: images.add(Self::draw()),
        }
    }
}
