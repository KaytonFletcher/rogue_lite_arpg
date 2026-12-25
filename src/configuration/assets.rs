use bevy::asset::RenderAssetUsages;
use bevy::platform::collections::HashMap;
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
            .load_collection::<Shadows>()
            .load_collection::<GameIcons>(),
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
    #[asset(texture_atlas_layout(tile_size_x = 128, tile_size_y = 128, columns = 4, rows = 4))]
    pub sword_swing: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 22, tile_size_y = 17, columns = 7, rows = 1))]
    pub hit_sparks: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 20, tile_size_y = 9, columns = 5, rows = 1))]
    pub dust_puff: Handle<TextureAtlasLayout>,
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
    #[asset(texture_atlas_layout(tile_size_x = 32, tile_size_y = 64, columns = 8, rows = 1))]
    pub flame_vfx: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 100, tile_size_y = 100, columns = 10, rows = 1))]
    pub spell_effect: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 32, tile_size_y = 32, columns = 4, rows = 1))]
    pub shield: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 180, tile_size_y = 74, columns = 8, rows = 1))]
    pub rally_shout: Handle<TextureAtlasLayout>,
    #[asset(texture_atlas_layout(tile_size_x = 48, tile_size_y = 56, columns = 12, rows = 1))]
    pub rallied_aura: Handle<TextureAtlasLayout>,
}

/// Ground pictures of one zone by file name, without the extension.
pub type GroundFiles = HashMap<AssetFileStem, Handle<Image>>;

/// Holds the images used by the map renderer.
#[derive(AssetCollection, Resource)]
pub struct TileAssets {
    /// The 16-column map atlas: mark and haze pieces, wall pieces and wood floors. Built by
    /// `tools/tileset/build_atlas.py`; `tile_appearance.rs` holds the layout.
    #[asset(path = "tilesets/tile_atlas.png")]
    pub atlas: Handle<Image>,
    /// The village's ground art by file name. Built by `tools/tileset/build_ground.py`;
    /// `map/ground.rs` reads it and then frees the images.
    #[asset(
        paths(
            "tilesets/ground/village/keys.png",
            "tilesets/ground/village/dirt.png",
            "tilesets/ground/village/grass.png",
            "tilesets/ground/village/mud.png",
            "tilesets/ground/village/stone.png",
            "tilesets/ground/village/silt.png",
            "tilesets/ground/village/water0.png",
            "tilesets/ground/village/water1.png",
            "tilesets/ground/village/water2.png",
            "tilesets/ground/village/water3.png",
            "tilesets/ground/village/pit.png",
            "tilesets/ground/village/depth_edge.png",
            "tilesets/ground/village/pit_edge.png",
            "tilesets/ground/village/shore_edge.png",
            "tilesets/ground/village/grass_edge.png",
            "tilesets/ground/village/stone_edge.png",
            "tilesets/ground/village/mud_edge.png",
        ),
        collection(typed, mapped)
    )]
    pub village_ground: GroundFiles,
    /// The moor's ground art, the same files in its own colours.
    #[asset(
        paths(
            "tilesets/ground/moor/keys.png",
            "tilesets/ground/moor/dirt.png",
            "tilesets/ground/moor/grass.png",
            "tilesets/ground/moor/mud.png",
            "tilesets/ground/moor/stone.png",
            "tilesets/ground/moor/silt.png",
            "tilesets/ground/moor/water0.png",
            "tilesets/ground/moor/water1.png",
            "tilesets/ground/moor/water2.png",
            "tilesets/ground/moor/water3.png",
            "tilesets/ground/moor/pit.png",
            "tilesets/ground/moor/depth_edge.png",
            "tilesets/ground/moor/pit_edge.png",
            "tilesets/ground/moor/shore_edge.png",
            "tilesets/ground/moor/grass_edge.png",
            "tilesets/ground/moor/stone_edge.png",
            "tilesets/ground/moor/mud_edge.png",
        ),
        collection(typed, mapped)
    )]
    pub moor_ground: GroundFiles,
    /// War ground, painted over a zone's own wherever its ash rises.
    #[asset(
        paths(
            "tilesets/ground/ash/keys.png",
            "tilesets/ground/ash/dirt.png",
            "tilesets/ground/ash/grass.png",
            "tilesets/ground/ash/mud.png",
            "tilesets/ground/ash/stone.png",
            "tilesets/ground/ash/silt.png",
            "tilesets/ground/ash/water0.png",
            "tilesets/ground/ash/water1.png",
            "tilesets/ground/ash/water2.png",
            "tilesets/ground/ash/water3.png",
            "tilesets/ground/ash/pit.png",
            "tilesets/ground/ash/depth_edge.png",
            "tilesets/ground/ash/pit_edge.png",
            "tilesets/ground/ash/shore_edge.png",
            "tilesets/ground/ash/grass_edge.png",
            "tilesets/ground/ash/stone_edge.png",
            "tilesets/ground/ash/mud_edge.png",
        ),
        collection(typed, mapped)
    )]
    pub ash_ground: GroundFiles,
    /// How early ash takes each pixel, in gray.
    #[asset(path = "tilesets/ground/ash/spread_mask.png")]
    pub ash_spread: Handle<Image>,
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
    #[asset(path = "coin.png")]
    pub gold_coin: Handle<Image>,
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
    #[asset(path = "vfx/flame.png")]
    pub flame: Handle<Image>,
    #[asset(path = "vfx/grounded_ice.png")]
    pub grounded_ice: Handle<Image>,
    /// The swing of a one-handed sword: attack frames 3-6 for down, right, up and left.
    #[asset(path = "vfx/sword_swing.png")]
    pub sword_swing: Handle<Image>,
    #[asset(path = "vfx/hit_sparks.png")]
    pub hit_sparks: Handle<Image>,
    #[asset(path = "vfx/dust_puff.png")]
    pub dust_puff: Handle<Image>,
    #[asset(path = "enemies/fallen_warrior.png")]
    pub fallen_warrior: Handle<Image>,
    #[asset(path = "vfx/rally_shout.png")]
    pub rally_shout: Handle<Image>,
    #[asset(path = "vfx/rallied_aura.png")]
    pub rallied_aura: Handle<Image>,
    #[asset(path = "vfx/tome_of_healing_effect.png")]
    pub tome_of_healing_effect: Handle<Image>,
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
pub struct GameIcons {
    #[asset(path = "icons/equip_marker.png")]
    pub equip: Handle<Image>,
    #[asset(path = "icons/potion.png")]
    pub potion: Handle<Image>,
    #[asset(path = "icons/spell-book.png")]
    pub spell_book: Handle<Image>,
    #[asset(path = "icons/shield.png")]
    pub shield: Handle<Image>,
    #[asset(path = "icons/sword-brandish.png")]
    pub melee: Handle<Image>,
    #[asset(path = "icons/wizard-staff.png")]
    pub staff: Handle<Image>,
}

#[derive(AssetCollection, Resource)]
pub struct Shadows {
    pub character: FootShadow,
}

/// The soft shadow at a walker's feet: an ellipse smeared down and to the right, the way every
/// shadow in the world falls. The mock world draws the same 30x14 picture.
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
        Image::new(
            Extent3d {
                width: Self::SIZE.x,
                height: Self::SIZE.y,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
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
