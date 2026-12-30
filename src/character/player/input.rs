use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowFocused};
use bevy_enhanced_input::prelude::*;

use super::dodge::DodgeInput;
use super::interact::PlayerInteractionInput;
use super::tending::Tending;
use crate::prelude::*;
use crate::tuning::{
    ATTACK_BUFFER_SECONDS, HOLD_SECONDS, LONGEST_HOLD, RISING, SCYTHE, THRUST, THRUST_WITHIN,
};

pub(super) fn plugin(app: &mut App) {
    app.add_input_context::<Player>()
        .add_input_context::<CombatControls>();

    // Use Equipment Logic
    app.add_observer(on_use_mainhand_input)
        .add_observer(on_use_mainhand_complete)
        .add_observer(on_use_offhand_input)
        .add_observer(on_use_offhand_complete);

    // Pause Logic
    app.add_systems(
        OnEnter(PauseState::Paused),
        set_controls(ContextActivity::<Player>::INACTIVE),
    )
    .add_systems(
        Update,
        (
            match_player_controls_to_play,
            (hold_attack, end_swing_for_the_next, release_buffered_attack).chain(),
        )
            .in_set(InGameSystems::PlayerInput),
    );

    app.add_observer(on_player_aim).add_systems(
        Update,
        hide_reticle_on_player.in_set(InGameSystems::HudOverlay),
    );

    app.add_systems(OnEnter(AppState::Playing), grab_cursor)
        .add_systems(OnExit(PauseState::Paused), grab_cursor)
        .add_systems(
            Update,
            grab_cursor_when_focused.in_set(InGameSystems::PlayerInput),
        );

    app.add_observer(on_player_stopped)
        .add_observer(on_player_movement);
}

const MOUSE_SENSITIVITY: f32 = 0.5;
const CONTROLLER_AIM_SENSITIVITY: f32 = 8.0;

/// The player's gameplay controls, added to the player.
pub(super) fn player_actions() -> impl Scene {
    bsn! {
        Actions<Player> [
            Action::<PlayerInteractionInput>::new()
            Bindings [
                Binding(KeyCode::KeyE)
                --
                Binding(GamepadButton::South)
            ]
            --
            Action::<DodgeInput>::new()
            Bindings [
                Binding(KeyCode::Space)
                --
                Binding(GamepadButton::East)
            ]
            --
            Action::<PlayerMovement>::new()
            DeadZone
            Bindings [
                {preset::cardinal::wasd_keys()}
                --
                {preset::axial::left_stick()}
            ]
        ]
        CombatControls
        Actions<CombatControls> [
            Action::<AimInput>::new()
            Bindings [
                Binding::mouse_motion()
                ~Negate::y()
                ~Scale::splat(MOUSE_SENSITIVITY)
                --
                {preset::axial::new(
                    (
                        GamepadAxis::RightStickX,
                        DeadZone { upper_threshold: 0.8, ..default() },
                        Scale::splat(CONTROLLER_AIM_SENSITIVITY),
                    ),
                    (
                        GamepadAxis::RightStickY,
                        DeadZone { upper_threshold: 0.8, ..default() },
                        Scale::splat(CONTROLLER_AIM_SENSITIVITY),
                    ),
                )}
            ]
            --
            Action::<UseMainhand>::new()
            Bindings [
                Binding(MouseButton::Left)
                --
                Binding(GamepadButton::RightTrigger)
                --
                Binding(GamepadButton::RightTrigger2)
            ]
            --
            Action::<UseOffhand>::new()
            Bindings [
                Binding(MouseButton::Right)
                --
                Binding(GamepadButton::LeftTrigger)
                --
                Binding(GamepadButton::LeftTrigger2)
            ]
        ]
    }
}

fn set_controls(
    activity: ContextActivity<Player>,
) -> impl Fn(Commands, Single<Entity, With<Player>>) {
    move |mut commands, player| {
        let combat_activity = ContextActivity::<CombatControls>::new(*activity);
        commands.entity(*player).insert((activity, combat_activity));
    }
}

/// Turns the player's controls on while the player is alive and dev tools don't pause the game,
/// and off otherwise. The pause menu stops this system, so opening it turns the controls off
/// itself.
fn match_player_controls_to_play(
    mut commands: Commands,
    playing_state: Res<State<PlayingState>>,
    dev_pause_state: Res<DevPauseState>,
    players: Query<(Entity, &ContextActivity<Player>)>,
) {
    let is_active =
        *playing_state.get() == PlayingState::Playing && *dev_pause_state == DevPauseState::Running;
    for (player, activity) in &players {
        if **activity != is_active {
            commands.entity(player).insert((
                ContextActivity::<Player>::new(is_active),
                ContextActivity::<CombatControls>::new(is_active),
            ));
        }
    }
}

/// The input context for the player's aim and hand uses.
#[derive(Component, Clone, Default)]
pub struct CombatControls;

#[derive(InputAction)]
#[action_output(bool)]
pub struct UseMainhand;

#[derive(InputAction)]
#[action_output(bool)]
pub struct UseOffhand;

/// A mainhand press that came a moment too early, waiting for the current attack or stagger to let
/// go, or for a [`Dodge`] to land.
#[derive(Component, Debug, Deref, DerefMut)]
pub(super) struct BufferedAttack(Timer);

impl Default for BufferedAttack {
    fn default() -> Self {
        Self(Timer::from_seconds(ATTACK_BUFFER_SECONDS, TimerMode::Once))
    }
}

/// Whether waiting a moment would let the press through. No mana or no weapon fails it at once.
fn is_worth_waiting_for(failure: ActionFailure) -> bool {
    match failure {
        ActionFailure::HolderInterrupted
        | ActionFailure::InProgress
        | ActionFailure::OnCooldown => true,
        ActionFailure::NoSource | ActionFailure::MissingRequiredItem | ActionFailure::OutOfMana => {
            false
        }
    }
}

/// The attack button is down, for so many seconds of game time.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct HeldAttack(f32);

fn on_use_mainhand_input(
    use_mainhand: On<Start<UseMainhand>>,
    time: Res<Time>,
    mut commands: Commands,
    mut actions: ActionCommands,
    status: ActionStatus,
    dodges: Query<&Dodge>,
    // The input crate has a combo of its own.
    mut kneeling: Query<&mut crate::prelude::Combo, With<Tending>>,
) {
    let player = use_mainhand.context;
    commands.entity(player).insert(HeldAttack::default());
    // Up off his knees, swinging.
    if let Ok(mut combo) = kneeling.get_mut(player) {
        combo.call(RISING, time.elapsed_secs() + ATTACK_BUFFER_SECONDS);
        commands.entity(player).remove::<Tending>();
    }
    let result = status.can_start(player, ActionKey::MAINHAND);
    if dodges.contains(player) || result.is_err_and(is_worth_waiting_for) {
        commands.entity(player).insert(BufferedAttack::default());
    } else {
        actions.start(player, ActionKey::MAINHAND);
    }
}

fn on_use_mainhand_complete(use_mainhand: On<Complete<UseMainhand>>, mut commands: Commands) {
    commands
        .entity(use_mainhand.context)
        .try_remove::<HeldAttack>();
}

/// Holding the button after a blow draws the sword back for the big one, which waits until it is
/// let go. A click is a plain blow, and never waits for this to tell the two apart.
fn hold_attack(
    time: Res<Time>,
    mut commands: Commands,
    mut players: Query<
        (
            Entity,
            Option<&mut HeldAttack>,
            &mut Swing,
            &mut crate::prelude::Combo,
        ),
        Without<Dodge>,
    >,
    weapons: Query<&WeaponFamily>,
) {
    for (player, held, mut swing, mut combo) in &mut players {
        let Some(mut held) = held else {
            swing.is_held = false;
            continue;
        };
        held.0 += time.delta_secs();
        if swing.blow == SCYTHE && !swing.may_chain() {
            swing.is_held = held.0 < LONGEST_HOLD;
            continue;
        }
        let is_sword = weapons.get(swing.item) == Ok(&WeaponFamily::Sword);
        if is_sword && swing.may_chain() && held.0 >= HOLD_SECONDS {
            combo.call(SCYTHE, time.elapsed_secs() + ATTACK_BUFFER_SECONDS);
            commands.entity(player).insert(BufferedAttack::default());
            *held = HeldAttack::default();
        }
    }
}

/// Cuts the last of a swing short for a [`BufferedAttack`], which [`release_buffered_attack`] then
/// lets through on the same frame. A frame later the player would be seen standing in between, his
/// sword at his side for a blink.
pub(super) fn end_swing_for_the_next(
    time: Res<Time<Virtual>>,
    mut commands: Commands,
    players: Query<&Swing, (With<BufferedAttack>, Without<Dodge>)>,
    // The input crate has a cooldown of its own.
    weapons: Query<&crate::prelude::Cooldown>,
) {
    let now = time.elapsed_secs();
    for swing in &players {
        let is_rested = weapons
            .get(swing.item)
            .is_ok_and(|cooldown| cooldown.is_ready(now));
        if swing.may_chain() && is_rested {
            commands.trigger(StopAction { source: swing.item });
        }
    }
}

/// Lets a [`BufferedAttack`] through as soon as the player can attack again, and drops it once it
/// is too old.
pub(super) fn release_buffered_attack(
    time: Res<Time>,
    mut commands: Commands,
    mut actions: ActionCommands,
    status: ActionStatus,
    mut players: Query<(
        Entity,
        &mut BufferedAttack,
        Option<&Dodge>,
        &Vision,
        &mut crate::prelude::Combo,
    )>,
) {
    for (player, mut buffered_attack, dodge, vision, mut combo) in &mut players {
        if let Some(dodge) = dodge {
            // The press keeps until he lands, and then the swing comes straight out of the dash: a
            // thrust, if that is where he was going.
            if dodge.may_be_cut_short() {
                let aside = dodge.direction().angle_to(vision.aim_direction).abs();
                if vision.aim_direction != Vec2::ZERO && aside < THRUST_WITHIN.to_radians() {
                    combo.call(THRUST, time.elapsed_secs() + ATTACK_BUFFER_SECONDS);
                }
                commands.entity(player).remove::<Dodge>();
            }
        } else if status.can_start(player, ActionKey::MAINHAND).is_ok() {
            actions.start(player, ActionKey::MAINHAND);
            commands.entity(player).remove::<BufferedAttack>();
        } else if buffered_attack.tick(time.delta()).is_finished() {
            commands.entity(player).remove::<BufferedAttack>();
        }
    }
}

fn on_use_offhand_input(
    use_offhand: On<Start<UseOffhand>>,
    mut actions: ActionCommands,
    busy: Query<(), Or<(With<Dodge>, With<Tending>)>>,
) {
    if !busy.contains(use_offhand.context) {
        actions.start(use_offhand.context, ActionKey::OFFHAND);
    }
}

fn on_use_offhand_complete(use_offhand: On<Complete<UseOffhand>>, mut actions: ActionCommands) {
    actions.stop(use_offhand.context, ActionKey::OFFHAND);
}

#[derive(Component, Default, Clone)]
pub struct PlayerAim;

/// The reticle the player aims with, offset from the player.
pub(super) fn player_aim() -> impl Scene {
    bsn! {
        PlayerAim
        Sprite { image: "ui/reticle.png" }
        Transform::from_xyz(0.0, 0.0, RETICLE_Z)
    }
}

/// Above everything else in the world.
const RETICLE_Z: f32 = 50.0;

#[derive(InputAction)]
#[action_output(Vec2)]
struct AimInput;

const AIM_DISTANCE: f32 = 120.0;

fn on_player_aim(
    aim_input: On<Fire<AimInput>>,
    mut player_vision: Single<&mut Vision, With<Player>>,
    mut player_aim: Single<&mut Transform, With<PlayerAim>>,
    player_transform: Single<&Transform, (With<Player>, Without<PlayerAim>)>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    if window.focused {
        // Convert player-relative aim to screen-relative world position
        let world_aim_position = player_transform.translation.xy() + player_aim.translation.xy();

        // Apply screen-relative input
        let new_world_aim_position = world_aim_position + aim_input.value;

        let offset = new_world_aim_position - player_transform.translation.xy();
        place_player_aim(offset, &mut player_vision, &mut player_aim);
    }
}

/// Nearer than this the reticle would cover the player's face, so it doesn't show.
const RETICLE_CLEARANCE: f32 = 28.0;

fn hide_reticle_on_player(
    mut reticle: Single<(&Transform, &mut Sprite), (With<PlayerAim>, Changed<Transform>)>,
) {
    let is_clear = reticle.0.translation.xy().length() > RETICLE_CLEARANCE;
    let color = Color::WHITE.with_alpha(if is_clear { 1.0 } else { 0.0 });
    reticle.1.color = color;
}

/// Moves the reticle to `offset` from the player, at most [`AIM_DISTANCE`] away, and points the
/// player's vision at it.
pub fn place_player_aim(offset: Vec2, vision: &mut Vision, aim_transform: &mut Transform) {
    let offset = offset.clamp_length_max(AIM_DISTANCE);

    aim_transform.translation = offset.extend(RETICLE_Z);
    vision.aim_distance = offset.length();
    vision.aim_direction = offset.normalize_or_zero();
}

fn grab_cursor(mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>) {
    cursor.visible = false;
    cursor.grab_mode = CursorGrabMode::Locked;
}

fn grab_cursor_when_focused(
    mut window_focused_events: MessageReader<WindowFocused>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    for window_focus in window_focused_events.read() {
        if window_focus.focused {
            cursor.visible = false;
            cursor.grab_mode = CursorGrabMode::Locked;
        }
    }
}

#[derive(InputAction)]
#[action_output(Vec2)]
pub struct PlayerMovement;

fn on_player_movement(
    movement: On<Fire<PlayerMovement>>,
    mut player_kinematics: Single<&mut Kinematics, With<Player>>,
) {
    player_kinematics.move_in_direction(movement.value, 1.0);
}

fn on_player_stopped(
    _: On<Complete<PlayerMovement>>,
    mut player_kinematics: Single<&mut Kinematics, (With<Player>, Without<Enemy>, Without<Npc>)>,
) {
    player_kinematics.stop_moving();
}
