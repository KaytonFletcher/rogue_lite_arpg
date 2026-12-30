mod ability;
mod animation;
mod brain;
mod corpse;
mod enemy;
mod kinematics;
mod motion;
mod npc;
mod perception;
mod player;

use avian2d::prelude::*;
use bevy::prelude::*;

pub(in crate::character) use self::ability::Allies;
use self::animation::{AnimationSheet, CharacterAnimationState, FrameCursor, HeldWeapon};
pub(in crate::character) use self::animation::{CharacterSheet, FacesTarget, WeaponSheets};
pub(in crate::character) use self::corpse::BodyCollider;
pub(in crate::character) use self::kinematics::{BlockedState, physical_collider};
use crate::prelude::*;

pub mod prelude {
    pub use super::Character;
    pub use super::ability::{Abilities, Ability};
    #[cfg(feature = "dev")]
    pub use super::brain::{BehaviorScoreExplanation, ClearBrain, FreezeBrain, StepBrain};
    pub use super::brain::{Brain, ScoreTrace};
    pub use super::corpse::Corpse;
    pub use super::enemy::{
        AtRest, Dive, Enemy, EnemyKind, EnemySpawn, Grounded, Remains, Rising, SpawnEnemies,
    };
    pub use super::kinematics::{
        FacingDirection, InterruptionState, Kinematics, KnockedBack, Vision,
    };
    #[cfg(feature = "dev")]
    pub use super::motion::MotionSources;
    pub use super::motion::{MotionKey, RunningMotion, Wander, WanderProgress};
    pub use super::npc::{EmployNpc, Npc, NpcKind};
    pub use super::perception::Alerted;
    #[cfg(feature = "dev")]
    pub use super::perception::{KnownTargets, TargetInfo};
    #[cfg(feature = "dev_tools")]
    pub use super::perception::{RecentHit, SightRay, VisionCone, attacker_hint};
    #[cfg(feature = "dev")]
    pub use super::player::CombatControls;
    pub use super::player::{
        Attribute, Breathed, Dodge, GameProgress, InteractionZone, Player, PlayerAim,
        PlayerAttributes, PlayerInteraction, PlayerInteractionRadius, Tending,
    };
    #[cfg(feature = "dev_native")]
    pub use super::player::{PlayerMovement, UseMainhand, UseOffhand, place_player_aim};
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((player::plugin, enemy::plugin, npc::plugin));

    app.add_plugins((
        animation::plugin,
        brain::plugin,
        motion::plugin,
        perception::plugin,
    ));

    app.add_observer(ability::on_ability_added)
        .add_observer(corpse::on_defeated_fall)
        .add_systems(
            Update,
            corpse::fall_and_lie.in_set(SimulationSystems::Derive),
        );

    app.add_systems(
        FixedUpdate,
        kinematics::kinematics_to_velocity.in_set(MainSystems::InGame),
    );
}

#[derive(Component, Default)]
#[require(RigidBody,
    LockedAxes = LockedAxes::new().lock_rotation(),
    TransformInterpolation,
    // Set stable mass for characters so speed can be compared numerically
    Mass(50.0),
    NoAutoMass,
    CharacterAnimationState,
    HeldWeapon,
    Vision,
    ItemCapacity(10),
    FrameCursor,
    AnimationSheet,
    Poise,
    Steps,
    YSort::from_offset(CHARACTER_FEET_POS_OFFSET))]
pub struct Character;
