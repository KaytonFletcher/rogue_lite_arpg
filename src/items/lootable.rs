use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy_firefly::prelude::{Falloff, LightCore, PointLight2d};
use rand::{RngExt, rng};

use crate::interval::Interval;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(on_item_added_make_lootable)
        .add_observer(on_drop_item);
}

/// Seconds a dropped item lies on the ground before it disappears.
const LOOT_LIFESPAN_SECONDS: f32 = 30.0;
/// How far to either side of its holder a dropped item may land, and the strips above and below in
/// which it does: a body lies between them.
const DROP_REACH: f32 = 46.0;
const DROP_STRIPS: [Interval; 2] = [Interval::new(8.0, 34.0), Interval::new(-66.0, -56.0)];

#[derive(Component, Clone, Copy, Debug, Default)]
#[require(
    Lifespan::new(LOOT_LIFESPAN_SECONDS),
    YSort::from_offset(-6.0),
    PointLight2d {
                color: Color::WHITE,
                intensity: 0.3,
                radius: 64.0,
                falloff: Falloff::InverseSquare { intensity: 1.0 },
                core: LightCore::NONE,
                ..default()
    },
)]
struct Lootable;

/// Seconds from one glint of a dropped item to the next.
const GLINT_EVERY: f32 = 1.7;

/// Request to drop an item from its holder's inventory into the world.
#[derive(EntityEvent)]
pub struct DropItem {
    #[event_target]
    pub item: Entity,
}

/// Notes:
/// 1. `DropItem` is for items only!
/// 2. This event will handle unequipping and removing any items dropped from the inventory of the
///    holder
/// 3. Needs parent to be holder for position, then removes parent.
fn on_drop_item(
    item_dropped: On<DropItem>,
    mut commands: Commands,
    item_query: Query<(&ItemOf, &Item)>,
    mut holder_query: Query<&Transform, With<Items>>,
) {
    let item_entity = item_dropped.item;

    let Ok((
        ItemOf {
            holder: holder_entity,
        },
        item,
    )) = item_query.get(item_entity)
    else {
        warn!("Lootable item missing parent");
        return;
    };

    let Ok(parent_transform) = holder_query.get_mut(*holder_entity) else {
        error!("Why does the parent not have a transform or items on drop");
        return;
    };

    // TODO: Make sure we don't drop items out of bounds
    let mut rng = rng();
    let source = parent_transform.translation.truncate();
    let strip = DROP_STRIPS[rng.random_range(0..DROP_STRIPS.len())];
    let offset = Vec2::new(
        rng.random_range(-DROP_REACH..DROP_REACH),
        rng.random_range(strip.min()..strip.max()),
    );
    let place = (source + offset).round();
    // Long things lie down. Only quarter turns keep their pixels square.
    let (rotation, picture) = match item.kind {
        ItemKind::Melee => (Quat::from_rotation_z(-FRAC_PI_2), Vec2::splat(32.0)),
        ItemKind::Staff => (Quat::from_rotation_z(-FRAC_PI_2), Vec2::new(32.0, 64.0)),
        ItemKind::Potion | ItemKind::Shield => (Quat::IDENTITY, Vec2::splat(32.0)),
        ItemKind::Tome => (Quat::IDENTITY, Vec2::splat(16.0)),
    };

    trace!("Dropping item at {place}");

    commands.trigger(Unequip { item: item_entity });

    commands.entity(item_entity).remove::<ItemOf>().insert((
        Lootable,
        Toss::new(source - place, picture),
        Emitter::new(&GLINT, GLINT_EVERY, 0.0),
        PointLight2d {
            color: Color::WHITE,
            intensity: 0.3,
            radius: 64.0,
            falloff: Falloff::InverseSquare { intensity: 1.0 },
            core: LightCore::NONE,
            ..default()
        },
        Visibility::Visible,
        Transform::from_translation(place.extend(ZLayer::OnGround.z())).with_rotation(rotation),
        DespawnOnExit(AppState::Playing),
    ));
    commands.spawn_scene(bsn! {
        ~InteractionZone::ITEM_PICKUP
        ChildOf(item_entity)
    });
}

fn on_lootable_item_interaction(
    interaction: On<PlayerInteraction>,
    mut commands: Commands,
    player: Single<Entity, With<Player>>,
    mut item_visuals: Query<(&mut Anchor, &mut Transform)>,
) {
    let item_entity = interaction.entity;

    // Pick it up straight, so the item looks normal once equipped.
    if let Ok((mut anchor, mut transform)) = item_visuals.get_mut(item_entity) {
        *anchor = Anchor::CENTER;
        transform.rotation = Quat::IDENTITY;
    }

    // Make sure item doesn't despawn and is hidden (since its in inventory)
    commands
        .entity(item_entity)
        .remove::<(
            YSort,
            Lifespan,
            Lootable,
            Toss,
            Emitter,
            PointLight2d,
            DespawnOnExit<AppState>,
        )>()
        .insert((ItemOf { holder: *player }, Visibility::Hidden));

    // Remove interaction zone once itme is picked up
    commands.entity(interaction.zone).despawn();
}

fn on_item_added_make_lootable(item_added: On<Add<Item>>, mut commands: Commands) {
    // We do this to avoid having to manually add this observer to every item we create
    commands
        .entity(item_added.entity)
        .observe(on_lootable_item_interaction);
}
