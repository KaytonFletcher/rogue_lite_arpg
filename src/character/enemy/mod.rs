use bevy::prelude::*;

mod bat;
mod haul;
mod mage;
mod pack;
mod remains;
mod risen;
mod spawn;
mod warrior;

pub use self::bat::{Dive, Grounded};
pub(in crate::character) use self::haul::Haul;
pub(super) use self::pack::AttackTurn;
pub(super) use self::remains::GivenRest;
pub use self::remains::{AtRest, Remains, Rising};
pub use self::spawn::{EnemyKind, EnemySpawn, SpawnEnemies};
use self::spawn::{
    Experience, enemy_children, enemy_motion_sources, ground_sight_ray, spawn_enemy_with_equipment,
};
use crate::character::Character;
use crate::character::brain::{Consideration, ConsiderationInput, flag};
use crate::character::perception::VisionCone;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(spawn::on_spawn_enemies)
        .add_observer(spawn::on_stand_up)
        .add_observer(remains::on_given_rest)
        .add_observer(remains::on_fire_catch)
        .add_observer(bat::on_evaded_plough)
        .add_observer(haul::on_hurt_let_go)
        .add_observer(haul::on_defeated_let_go)
        .add_observer(pack::on_comrade_fell)
        .add_observer(pack::on_turn_choose_blow)
        .add_observer(pack::on_swing_started_use_turn)
        .add_observer(pack::on_swing_started_go_on)
        .add_observer(pack::on_swing_finished_rest)
        .add_observer(pack::on_hurt_cut_rest_short)
        .add_systems(
            Update,
            (
                pack::hand_out_turns,
                remains::finish_rising,
                (
                    haul::choose_bodies,
                    haul::haul_bodies,
                    remains::stir_remains,
                )
                    .chain(),
                remains::lie_at_rest,
                (bat::follow_dives, bat::flap_on_the_ground).chain(),
            )
                .in_set(SimulationSystems::Upkeep),
        );
}

const HAS_TURN: Consideration = flag("has a turn", ConsiderationInput::HasAttackTurn);
const WAITING_FOR_TURN: Consideration = HAS_TURN.inverted("waiting for a turn");

#[derive(Component, Default, Clone)]
#[require(
    Character,
    VisionCone,
    Purse { amount: 50 },
    CombatSide = CombatSide::Enemy,
    DespawnOnExit::<AppState>(AppState::Playing)
)]
pub struct Enemy;
