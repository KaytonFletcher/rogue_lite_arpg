use avian2d::prelude::Mass;
use bevy::prelude::*;

use super::pack::TakesTurns;
use super::{
    Experience, HAS_TURN, WAITING_FOR_TURN, enemy_children, enemy_motion_sources, ground_sight_ray,
    spawn_enemy_with_equipment,
};
use crate::character::animation::AnimationSheet;
use crate::character::brain::{
    ACTION_BASELINE_IDLE, Behavior, BrainDefinition, CommitPolicy, HAS_TARGET, IN_MAINHAND_REACH,
    MAINHAND, RETURN_TO_HOME, SEEK_LOST_TARGET, WANDER,
};
use crate::character::motion::{CrowdSense, Idle, KeepDistance, MotionKey, MotionSources};
use crate::character::{CharacterSheet, FacesTarget, WeaponSheets};
use crate::prelude::*;
use crate::tuning::{
    RISEN_FLINCH, RISEN_HEALTH, RISEN_HOVER_RANGE, RISEN_REST, RISEN_SPEED, RISEN_SWORD,
    TURN_DISTANCE,
};

/// Shambles straight in once it may.
const SHAMBLE_IN: Behavior = Behavior::new(
    "shamble in",
    Some(MotionKey::Chase),
    None,
    CommitPolicy::ContinuouslyScored,
    4.0,
    &[HAS_TARGET, HAS_TURN],
);

/// Hangs back just outside its own reach, swaying.
const HOVER: Behavior = Behavior::new(
    "hover",
    Some(MotionKey::KeepDistance),
    None,
    CommitPolicy::ContinuouslyScored,
    4.0,
    &[HAS_TARGET, WAITING_FOR_TURN],
);

/// Starts its heavy swing the moment something is in reach.
const HEAVY_SWING: Behavior = Behavior::new(
    "heavy swing",
    Some(MotionKey::Idle),
    Some(MAINHAND),
    CommitPolicy::UntilFinished { interrupt_tier: 1 },
    8.0,
    &[HAS_TURN, IN_MAINHAND_REACH],
);

/// Relentless and slow: it never flees, drinks or circles, and nothing stops its swing.
pub(super) static RISEN: BrainDefinition = BrainDefinition {
    behaviors: &[
        WANDER,
        ACTION_BASELINE_IDLE,
        RETURN_TO_HOME,
        SEEK_LOST_TARGET,
        SHAMBLE_IN,
        HOVER,
        HEAVY_SWING,
    ],
};

/// Spawns a Risen on top of the shared enemy `base` scene.
pub(super) fn spawn_risen(
    commands: &mut Commands,
    base: impl Scene,
    sprites: &SpriteAssets,
    sprite_layouts: &SpriteSheetLayouts,
    shadows: &Shadows,
) {
    spawn_enemy_with_equipment(
        commands,
        bsn! {
            @risen(sprites, sprite_layouts)
            @{base}
            @enemy_children(shadows)
        },
        sword(sprites),
    );
}

fn risen(sprites: &SpriteAssets, sprite_layouts: &SpriteSheetLayouts) -> impl Scene {
    let sheet = CharacterSheet {
        image: sprites.risen_sprite_sheet.clone(),
        layout: sprite_layouts.three_quarter.clone(),
        clips: AnimationSheet::risen(),
    };
    let sheets = WeaponSheets::sword_only(sheet);
    bsn! {
        @atlas_sprite(sprites.risen_sprite_sheet.clone(), sprite_layouts.three_quarter.clone())
        ~AnimationSheet::risen()
        template(move |_| Ok(sheets.clone()))
        ~Kinematics::new(RISEN_SPEED)
        ~Health::new(RISEN_HEALTH)
        Mass(400.0)
        ~Poise::heavy(RISEN_FLINCH)
        ~{FightingStyle(&RISEN_SWORD)}
        ~{FacesTarget { within: TURN_DISTANCE }}
        ~{TakesTurns::new(RISEN_REST)}
        ~{CrowdSense::default()}
        Experience(20.0)
        ground_sight_ray()
        YSort::from_offset(CHARACTER_FEET_POS_OFFSET)
        MotionSources [
            {enemy_motion_sources()}
            --
            Idle
            --
            ~KeepDistance::new(RISEN_HOVER_RANGE)
        ]
    }
}
