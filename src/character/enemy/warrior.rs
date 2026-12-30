use avian2d::prelude::Mass;
use bevy::prelude::*;

use super::pack::{Choices, TakesTurns};
use super::{
    Experience, HAS_TURN, WAITING_FOR_TURN, enemy_children, enemy_motion_sources, ground_sight_ray,
    spawn_enemy_with_equipment,
};
use crate::character::ability::heal;
use crate::character::animation::{AnimationSheet, drawn_with_weapons};
use crate::character::brain::{
    ATTACK_FINISHED, Action, Behavior, BrainDefinition, CommitPolicy, Consideration,
    ConsiderationInput, Curve, HAS_TARGET, IN_MAINHAND_REACH, MAINHAND, NO_TARGET, RETURN_TO_HOME,
    SEEK_LOST_TARGET, WANDER, consideration, distance_threshold, flag, motion_held_for,
    reach_fraction_threshold, target_within_distance,
};
use crate::character::motion::{CrowdSense, Flee, Idle, MotionKey, MotionSources, Orbit, kite};
use crate::character::{CharacterSheet, FacesTarget, WeaponSheets};
use crate::interval::Interval;
use crate::prelude::*;
use crate::tuning::{
    CIRCLE_PACE, CIRCLE_RING, CIRCLE_RING_SPREAD, STEP_BACK_RANGE, TURN_DISTANCE, WARRIOR_CHOICES,
    WARRIOR_GOES_ON, WARRIOR_GOES_ON_INTO, WARRIOR_HEALTH, WARRIOR_REST, WARRIOR_SPEED,
    WARRIOR_SWORD,
};

const HEAL_KEY: ActionKey = ActionKey::Ability(Ability::Heal);
const HEAL: Action = Action::Use(HEAL_KEY);

/// Seconds a warrior must stand in melee reach before it swings. Short, since the drawn wind-up is
/// the warning; it only keeps the swing from starting mid-stride.
const WARRIOR_SWING_DELAY: f32 = 0.05;
/// Distance from the target at which a wounded warrior may drink its potion. Still on screen, so
/// the player sees the glow and can run it down.
const HEAL_SAFE_DISTANCE: f32 = 140.0;

/// Zero above half health, one just below it.
const BADLY_HURT: Consideration = consideration(
    "badly hurt",
    ConsiderationInput::MissingHealth,
    Interval::new(0.45, 0.55),
    Curve::Linear,
);
/// Potion need: none above 58% health, full at 18%. One potion and no
/// regeneration, so it is saved for a real wound.
const NEEDS_POTION: Consideration = consideration(
    "needs potion",
    ConsiderationInput::MissingHealth,
    Interval::new(0.42, 0.82),
    Curve::Linear,
);
const STOOD_STILL_IN_REACH: Consideration =
    motion_held_for("stood still in reach", MotionKey::Idle, WARRIOR_SWING_DELAY);
const FLEEING: Consideration = flag("fleeing", ConsiderationInput::MotionHeld(MotionKey::Flee));
const FAR_FROM_TARGET: Consideration =
    target_within_distance("near target", HEAL_SAFE_DISTANCE).inverted("far from target");
const HAS_POTION: Consideration = flag("has potion", ConsiderationInput::ActionUsable(HEAL_KEY));
const CORNERED: Consideration = flag("cornered", ConsiderationInput::MovementBlocked);

// Reach fractions, so a longer weapon stands the warrior farther back. Both
// enter at `MELEE_ENTER_FRACTION` so one always applies; the wider exits let a
// chase close a little deeper and standing still last until out of reach.
const MELEE_ENTER_FRACTION: f32 = 0.97;

const OUTSIDE_MELEE_REACH: Consideration = reach_fraction_threshold(
    "outside melee reach",
    ConsiderationInput::ActionReachFraction(ActionKey::MAINHAND),
    MELEE_ENTER_FRACTION,
    0.94,
);
const INSIDE_MELEE_REACH: Consideration = reach_fraction_threshold(
    "inside melee reach",
    ConsiderationInput::ActionReachFraction(ActionKey::MAINHAND),
    MELEE_ENTER_FRACTION,
    1.0,
);

/// Distance from the target at which a warrior without a turn starts to circle.
const RING_EDGE: f32 = CIRCLE_RING.max() + CIRCLE_RING_SPREAD;
/// Extra distance a circling warrior may drift out before it closes in again.
const RING_SLACK: f32 = 24.0;

const OUTSIDE_RING: Consideration =
    distance_threshold("outside the ring", RING_EDGE + 0.1, RING_EDGE);
const INSIDE_RING: Consideration =
    distance_threshold("inside the ring", RING_EDGE, RING_EDGE + RING_SLACK);

/// Breaks away to drink. A warrior with no potion left stays and fights.
const FLEE: Behavior = Behavior::new(
    "flee",
    Some(MotionKey::Flee),
    None,
    CommitPolicy::ContinuouslyScored,
    7.0,
    &[HAS_TARGET, BADLY_HURT, HAS_POTION],
);
const CHASE_MELEE: Behavior = Behavior::new(
    "chase to melee reach",
    Some(MotionKey::Chase),
    None,
    CommitPolicy::ContinuouslyScored,
    4.0,
    &[HAS_TURN, OUTSIDE_MELEE_REACH],
);

/// Comes close enough to circle.
const CHASE_TO_RING: Behavior = Behavior::new(
    "chase to the ring",
    Some(MotionKey::Chase),
    None,
    CommitPolicy::ContinuouslyScored,
    4.0,
    &[WAITING_FOR_TURN, OUTSIDE_RING],
);

/// Circles just out of the target's reach while others have their turn.
const CIRCLE: Behavior = Behavior::new(
    "circle",
    Some(MotionKey::Orbit),
    None,
    CommitPolicy::ContinuouslyScored,
    4.0,
    &[WAITING_FOR_TURN, INSIDE_RING],
);

/// Stands still in melee reach, about to swing.
const STAND_STILL_IN_MELEE_REACH: Behavior = Behavior::new(
    "stand still in melee reach",
    Some(MotionKey::Idle),
    None,
    CommitPolicy::ContinuouslyScored,
    5.0,
    &[HAS_TURN, INSIDE_MELEE_REACH],
);

/// Swings once it has stood still in reach for [`WARRIOR_SWING_DELAY`], standing still
/// throughout.
const WARRIOR_SWING: Behavior = Behavior::new(
    "swing",
    Some(MotionKey::Idle),
    Some(MAINHAND),
    CommitPolicy::UntilFinished { interrupt_tier: 1 },
    6.5,
    &[HAS_TURN, IN_MAINHAND_REACH, STOOD_STILL_IN_REACH],
);

/// Steps back out after some swings, instead of drifting out to the ring.
const WARRIOR_KITE: Behavior = Behavior::new(
    "kite",
    Some(MotionKey::Kite),
    None,
    CommitPolicy::UntilFinished { interrupt_tier: 1 },
    10.0,
    &[ATTACK_FINISHED, HAS_TARGET],
)
.with_start_chance(0.5, 0.0);

/// Doing nothing on the action slot: the bar a heal must clear to fire.
const WARRIOR_BASELINE_IDLE: Behavior = Behavior::new(
    "idle action",
    None,
    Some(Action::Idle),
    CommitPolicy::ContinuouslyScored,
    0.5,
    &[],
);

// Motion priority: kite (10), flee (7), seek (7), swing (6.5), return (6),
// stand still in melee reach (5), chase and circle (4), wander (1).
// - Standing, swinging and chasing to melee reach need an attack turn; circling and chasing to the
//   ring are what a warrior does without one. See `pack.rs`.
// - Kite beats a running flee (7 x 1.25 = 8.75).
// - Seek beats a running stand still (6.25), so a warrior walks onto the spot it last saw its
//   target instead of stopping a sword's length short of it.
// - The swing beats the running stand still (6.25) it waits in, taking the action slot with it. It
//   needs that idle motion, so a chasing, dashing or fleeing warrior never swings.
//
// Action priority: swing (6.5, see above), heal (5, scaled by need), idle (0.5).
// Each beats the next even while that one holds the slot. The swing and heals never compete,
// since every heal needs distance, no target, or a flee.
// - Heal pairs `NEEDS_POTION` with a yes/no input, so its score is the square root of the need. It
//   beats idle from about 43% missing health, before the warrior starts fleeing at about 52%
//   (health never recovers during a flee).
// - The cornered heal has two yes/no inputs, so it scores the cube root of the need, which beats
//   idle at any need a fleeing warrior has.
// - Every heal is committed, so the action slot holds the drink until it ends.
static WARRIOR_BEHAVIORS: &[Behavior] = &[
    WANDER,
    WARRIOR_BASELINE_IDLE,
    RETURN_TO_HOME,
    FLEE,
    SEEK_LOST_TARGET,
    CHASE_MELEE,
    CHASE_TO_RING,
    CIRCLE,
    STAND_STILL_IN_MELEE_REACH,
    WARRIOR_KITE,
    WARRIOR_SWING,
    // The three heals: drink at a safe distance, with no target, or when a flee hits a wall.
    Behavior::new(
        "heal far from target",
        None,
        Some(HEAL),
        CommitPolicy::UntilFinished { interrupt_tier: 1 },
        5.0,
        &[NEEDS_POTION, FAR_FROM_TARGET],
    ),
    Behavior::new(
        "heal with no target",
        None,
        Some(HEAL),
        CommitPolicy::UntilFinished { interrupt_tier: 1 },
        5.0,
        &[NEEDS_POTION, NO_TARGET],
    ),
    Behavior::new(
        "heal while cornered",
        None,
        Some(HEAL),
        CommitPolicy::UntilFinished { interrupt_tier: 1 },
        5.0,
        &[NEEDS_POTION, FLEEING, CORNERED],
    ),
];

/// Circles its target until its turn comes, closes in, plants to swing, often steps back out,
/// flees to drink its potion when badly hurt, and walks home once disengaged.
pub(super) static WARRIOR: BrainDefinition = BrainDefinition {
    behaviors: WARRIOR_BEHAVIORS,
};

/// Seconds between potions, so a hurt warrior drinks one at a time.
const HEAL_COOLDOWN: f32 = 1.0;
/// Seconds a drink takes before the potion heals.
const HEAL_WINDUP_SECONDS: f32 = 0.6;
const HEAL_GLOW_COLOR: Color = Color::srgb_u32(0x88_804F);

/// Spawns a sword-carrying warrior on top of the shared enemy `base` scene.
pub(super) fn spawn_warrior(
    commands: &mut Commands,
    base: impl Scene,
    sprites: &SpriteAssets,
    sprite_layouts: &SpriteSheetLayouts,
    shadows: &Shadows,
) -> Entity {
    spawn_enemy_with_equipment(
        commands,
        bsn! {
            @warrior(sprites, sprite_layouts)
            @{base}
            @enemy_children(shadows)
        },
        sword(sprites),
    )
}

fn warrior(sprites: &SpriteAssets, sprite_layouts: &SpriteSheetLayouts) -> impl Scene {
    let sheets = WeaponSheets::sword_only(CharacterSheet {
        image: sprites.warrior_sprite_sheet.clone(),
        layout: sprite_layouts.three_quarter.clone(),
        clips: AnimationSheet::warrior(),
    });
    bsn! {
        @drawn_with_weapons(sheets)
        ~Kinematics::new(WARRIOR_SPEED)
        ~Health::new(WARRIOR_HEALTH)
        Mass(250.0)
        ~{FightingStyle(&WARRIOR_SWORD)}
        ~{Choices { chances: &WARRIOR_CHOICES, goes_on: Some((WARRIOR_GOES_ON_INTO, WARRIOR_GOES_ON)) }}
        ~{Combo::default()}
        ~{FacesTarget { within: TURN_DISTANCE }}
        ~{TakesTurns::new(WARRIOR_REST).answering_blows()}
        ~{CrowdSense::default()}
        Experience(20.0)
        ground_sight_ray()
        YSort::from_offset(CHARACTER_FEET_POS_OFFSET)
        Abilities [
            @heal()
            ~Cooldown::new(HEAL_COOLDOWN)
            ActionWindup { seconds: HEAL_WINDUP_SECONDS }
            ActionGlow(HEAL_GLOW_COLOR)
        ]
        MotionSources [
            {enemy_motion_sources()}
            --
            Idle
            --
            Flee
            --
            ~Orbit::new(CIRCLE_RING)
                .with_distance_offset_spread(CIRCLE_RING_SPREAD)
                .with_pace(CIRCLE_PACE)
            --
            @kite(STEP_BACK_RANGE)
        ]
        Items [
            @health_potion(sprites)
        ]
    }
}
