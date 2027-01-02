use avian2d::prelude::*;
use bevy::prelude::*;

use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, enter_portal.in_set(InGameSystems::Collision));
}

/// Portals represent any "warping device" in the game, currently spawning a new zone when entered.
#[derive(Component, Default, Clone)]
#[require(
    RigidBody::Static,
    Collider::rectangle(TILE_SIZE as f32, 2.0 * TILE_SIZE as f32),
    CollidingEntities,
    CollisionLayers::new(
        GameCollisionLayer::Interaction,
        GameCollisionLayer::PlayerInteractionRadius
    ),
    YSort,
    DespawnOnExit::<AppState>(AppState::Playing)
)]
pub struct Portal;

pub(super) fn portal(sprites: &SpriteAssets, position: Vec2) -> impl Scene {
    let image = sprites.exit_door.clone();
    bsn! {
        Portal
        Name::new("Portal")
        Sprite { image }
        Transform::from_translation({position.extend(ZLayer::OnGround.z())})
    }
}

/// A portal with no door of its own, for exits that the map's props already show.
pub fn way_out(position: Vec2) -> impl Scene {
    bsn! {
        Portal
        Transform::from_translation({position.extend(ZLayer::OnGround.z())})
    }
}

fn enter_portal(
    portal_query: Query<&CollidingEntities, With<Portal>>,
    player_collider: Single<Entity, With<PlayerInteractionRadius>>,
    map: Single<&MapBlueprint>,
    mut next_map: NextMap,
) -> Result {
    for portal_colliding_entities in &portal_query {
        if portal_colliding_entities.contains(&*player_collider) {
            let request =
                map.next
                    .clone()
                    .map_or(MapRequest::Weighted, |recipe| MapRequest::Named {
                        recipe,
                        seed: None,
                    });
            return next_map.set(request);
        }
    }

    Ok(())
}
