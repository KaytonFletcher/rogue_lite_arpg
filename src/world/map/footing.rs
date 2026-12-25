//! What someone walking the map has under their feet.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::blueprint::MapBlueprint;
use super::spawn::TileToWorld;
use super::tiles::TileKind;

/// The ground as feet stir it up. Purely visual.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    Earth,
    /// Churned earth, and the wet edge of the river.
    Mud,
    Grass,
    /// Any ground the war has buried in ash.
    Ash,
    /// Cobbles and boards, which hold little dust.
    Hard,
}

/// Ash covering more of the ground than this, of 255, is what feet meet.
const ASH_UNDERFOOT: u8 = 110;
/// How far from the river's tiles the ground is wet.
const SHORE: f32 = 14.0;

/// Tells what lies at a place of the current map.
#[derive(SystemParam)]
pub struct Ground<'w, 's> {
    map: Query<'w, 's, &'static MapBlueprint>,
    tiles: Res<'w, TileToWorld>,
}

impl Ground<'_, '_> {
    /// Whether something wet that falls at `place` stays there to be seen.
    pub fn takes_stains(&self, place: Vec2) -> bool {
        let tile = self.tiles.world_to_tile_position(place);
        let kind = tile.and_then(|tile| self.map.single().ok()?.tiles.get(tile));
        !matches!(
            kind,
            None | Some(TileKind::Water | TileKind::Pit | TileKind::DeadZone | TileKind::Wall)
        )
    }

    /// The footing for feet at `place`, in the world.
    pub fn at(&self, place: Vec2) -> Footing {
        let Ok(map) = self.map.single() else {
            return Footing::Earth;
        };
        let kind = |offset: Vec2| {
            self.tiles
                .world_to_tile_position(place + offset)
                .and_then(|tile| map.tiles.get(tile))
        };
        let here = kind(Vec2::ZERO);
        let is_wet = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
            .into_iter()
            .any(|side| kind(side * SHORE) == Some(TileKind::Water));
        let ash = self
            .tiles
            .world_to_tile_position(place)
            .and_then(|tile| map.ash.get(tile))
            .unwrap_or(0);
        match here {
            Some(TileKind::Cobblestone | TileKind::Wood | TileKind::Deck) => Footing::Hard,
            _ if is_wet => Footing::Mud,
            _ if ash > ASH_UNDERFOOT => Footing::Ash,
            Some(TileKind::Grass | TileKind::Thicket) => Footing::Grass,
            Some(TileKind::Mud) => Footing::Mud,
            _ => Footing::Earth,
        }
    }
}
