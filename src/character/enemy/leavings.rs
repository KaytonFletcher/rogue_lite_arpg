//! The Leavings: game that was shot and left to rot, pulled together by the blood that soaked into
//! the ground there. It lies in a heap until someone comes near (`Rising::waiting`), and falls into
//! one again, which pulls itself together anew unless it is tended.
//!
//! It fights with the mind of a Risen: it waits for its turn, and then either rakes or charges.

use avian2d::prelude::Mass;
use bevy::prelude::*;

use super::pack::{Choices, TakesTurns};
use super::{Experience, enemy_motion_sources, ground_sight_ray, spawn_enemy_with_equipment};
use crate::character::animation::{AnimationSheet, drawn_with_weapons};
use crate::character::motion::{CrowdSense, Idle, KeepDistance, MotionSources};
use crate::character::{CharacterSheet, FacesTarget, WeaponSheets, physical_collider};
use crate::prelude::*;
use crate::tuning::{
    LEAVINGS_ANTLERS, LEAVINGS_CHOICES, LEAVINGS_FLINCH, LEAVINGS_HEALTH, LEAVINGS_HOVER_RANGE,
    LEAVINGS_REST, LEAVINGS_SPEED, TURN_DISTANCE,
};

/// Spawns one on top of the shared enemy `base` scene.
pub(super) fn spawn_leavings(
    commands: &mut Commands,
    base: impl Scene,
    sprites: &SpriteAssets,
    sprite_layouts: &SpriteSheetLayouts,
    shadows: &Shadows,
) -> Entity {
    spawn_enemy_with_equipment(
        commands,
        bsn! {
            @leavings(sprites, sprite_layouts)
            @{base}
            Children [
                @shadow(shadows, CHARACTER_FEET_POS_OFFSET - 4.0)
                --
                @physical_collider()
                --
                @hurtbox(Vec2::new(46.0, 40.0), GameCollisionLayer::EnemyHurtBox)
            ]
        },
        // Its antlers, which are drawn with it. `on_enemy_defeated` lets nobody have them.
        sword(sprites),
    )
}

fn leavings(sprites: &SpriteAssets, sprite_layouts: &SpriteSheetLayouts) -> impl Scene {
    let sheets = WeaponSheets::sword_only(CharacterSheet {
        image: sprites.leavings_sprite_sheet.clone(),
        layout: sprite_layouts.leavings.clone(),
        clips: AnimationSheet::leavings(),
    });
    bsn! {
        @drawn_with_weapons(sheets)
        ~Kinematics::new(LEAVINGS_SPEED)
        ~Health::new(LEAVINGS_HEALTH)
        Mass(700.0)
        ~Poise::heavy(LEAVINGS_FLINCH)
        ~{FightingStyle(&LEAVINGS_ANTLERS)}
        ~{Choices { chances: &LEAVINGS_CHOICES, goes_on: None }}
        ~{Combo::default()}
        ~{FacesTarget { within: TURN_DISTANCE }}
        ~{TakesTurns::new(LEAVINGS_REST)}
        ~{CrowdSense::default()}
        Experience(40.0)
        ground_sight_ray()
        YSort::from_offset(CHARACTER_FEET_POS_OFFSET)
        MotionSources [
            {enemy_motion_sources()}
            --
            Idle
            --
            ~KeepDistance::new(LEAVINGS_HOVER_RANGE)
        ]
    }
}
