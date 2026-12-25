use bevy::prelude::*;

mod bat;
mod fallen;
mod mage;
mod pack;
mod risen;
mod spawn;
mod warrior;

pub(super) use self::pack::AttackTurn;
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
        .add_observer(pack::on_swing_started_use_turn)
        .add_observer(pack::on_swing_finished_rest)
        .add_observer(pack::on_hurt_cut_rest_short)
        .add_systems(
            Update,
            (
                pack::hand_out_turns.in_set(SimulationSystems::Upkeep),
                fallen::show_fallen_bodies.in_set(VfxSystems::Animate),
            ),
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
