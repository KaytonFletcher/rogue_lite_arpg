use bevy::prelude::*;
use serde::Deserialize;

use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(on_employ_npc);
}

/// Someone the player can talk to. Props draw the villagers; this makes one of them useful.
#[derive(Component, Default, Clone)]
pub struct Npc;

/// Recipes name these directly, e.g. `(what: Npc(Shopkeeper), ...)` in `map_recipes.ron`, and
/// `props.ron` says which villager does each one's work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum NpcKind {
    Helper,
    Shopkeeper,
    StatTrainer,
}

/// Gives the villager `entity` the work of `kind`: the player can walk up and talk to them.
#[derive(EntityEvent)]
pub struct EmployNpc {
    pub entity: Entity,
    pub kind: NpcKind,
}

fn on_employ_npc(employ: On<EmployNpc>, mut commands: Commands) {
    let mut villager = commands.entity(employ.entity);
    villager.insert((Npc, Name::new(format!("{:?}", employ.kind))));
    match employ.kind {
        NpcKind::Helper => villager.observe(on_game_guide_start),
        NpcKind::Shopkeeper => villager.observe(on_shop_keeper_store_open),
        NpcKind::StatTrainer => villager.observe(on_stat_trainer_store_open),
    };
    villager.with_child((InteractionZone::NPC, Transform::from_xyz(0.0, -10.0, 0.0)));
}

fn on_shop_keeper_store_open(
    _: On<PlayerInteraction>,
    mut next_menu_state: ResMut<NextState<Menu>>,
) {
    next_menu_state.set(Menu::Inventory);
}

fn on_stat_trainer_store_open(
    _: On<PlayerInteraction>,
    mut next_menu_state: ResMut<NextState<Menu>>,
) {
    next_menu_state.set(Menu::StatsShop);
}

fn on_game_guide_start(_: On<PlayerInteraction>) {
    info!("The Helper has nothing to say yet");
}
