use avian2d::prelude::*;
use bevy::prelude::*;

use super::input::{player_actions, player_aim};
use super::interact::PlayerInteractionRadius;
use super::{Player, action_bar};
use crate::character::animation::AnimationSheet;
use crate::character::{CharacterSheet, WeaponSheets, physical_collider};
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        finish_death_animation
            .in_set(VfxSystems::Animate)
            .run_if(in_state(PlayingState::Death)),
    );
}

pub(super) fn spawn_player(
    mut commands: Commands,
    sprites: Res<SpriteAssets>,
    sprite_layouts: Res<SpriteSheetLayouts>,
    game_progress: Res<GameProgress>,
    shadows: Res<Shadows>,
) {
    // He starts with the sword in hand, as in the mock world.
    let sword = commands.spawn_scene(sword(&sprites)).id();

    let attributes = game_progress.base_attributes;
    // The knight's sheets draw his weapon in hand. Only the sword has the 3/4 art so far; the
    // others are the older LPC sheets.
    let lpc_sheet = |image: &Handle<Image>| CharacterSheet {
        image: image.clone(),
        layout: sprite_layouts.player.clone(),
        clips: AnimationSheet::knight(),
    };
    let sheets = WeaponSheets {
        unarmed: lpc_sheet(&sprites.knight_unarmed_sprite_sheet),
        sword: Some(CharacterSheet {
            image: sprites.knight_sword_sprite_sheet.clone(),
            layout: sprite_layouts.three_quarter.clone(),
            clips: AnimationSheet::knight_sword(),
        }),
        axe: Some(lpc_sheet(&sprites.knight_axe_sprite_sheet)),
        staff: Some(lpc_sheet(&sprites.knight_staff_sprite_sheet)),
    };

    let player = commands
        .spawn_scene(bsn! {
            #Player
            Player
            @pause_actions()
            @player_actions()
            ~Mana::new(100.0, 10.0)
            attributes
            @atlas_sprite(
                sprites.knight_sword_sprite_sheet.clone(),
                sprite_layouts.three_quarter.clone(),
            )
            template(move |_| Ok(sheets.clone()))
            ~AnimationSheet::knight_sword()
            on(on_player_defeated)
            on(action_bar::on_action_failed)
            Items [
                @fire_staff(&sprites, &sprite_layouts)
                --
                @ice_staff(&sprites, &sprite_layouts)
                --
                @axe(&sprites)
                --
                @freeze_axe(&sprites)
                --
                @magic_shield(&sprites, &sprite_layouts)
                --
                @knight_shield(&sprites, &sprite_layouts)
                --
                @health_potion(&sprites)
                --
                @tome_of_healing(&sprites)
            ]
            Children [
                @player_aim()
                --
                @shadow(&shadows, CHARACTER_FEET_POS_OFFSET - 4.0)
                --
                @physical_collider()
                --
                @hurtbox(Vec2::new(24.0, 40.0), GameCollisionLayer::AllyHurtBox)
                --
                Lantern
                @point_light(Color::WHITE, 0.4, 100.0, 5.0)
                Transform::from_xyz(0.0, CHARACTER_FEET_POS_OFFSET, 0.0)
                --
                PlayerInteractionRadius
                Transform::from_xyz(0.0, CHARACTER_FEET_POS_OFFSET, 0.0)
                ~CollisionLayers::new(
                    [GameCollisionLayer::PlayerInteractionRadius],
                    [GameCollisionLayer::Interaction],
                )
            ]
        })
        .id();

    commands.trigger(Equip {
        item: sword,
        holder: player,
    });
}

pub(super) fn transition_to_create_hub(mut next_map: NextMap) -> Result {
    next_map.set(MapRequest::Hub)
}

#[derive(Component, Deref, DerefMut)]
struct GameOverTimer(Timer);

fn on_player_defeated(
    _: On<Defeated>,
    player: Single<Entity, With<Player>>,
    mut commands: Commands,
    mut next_playing_state: ResMut<NextState<PlayingState>>,
) {
    commands
        .entity(*player)
        .insert(GameOverTimer(Timer::from_seconds(2.0, TimerMode::Once)))
        // The colliders go with the children, and a dynamic body without them has no inertia.
        .remove::<(Health, RigidBody)>()
        .despawn_related::<Children>();
    next_playing_state.set(PlayingState::Death);
}

fn finish_death_animation(
    time: Res<Time>,
    player_death_timer_single: Single<&mut GameOverTimer, With<Player>>,
    mut next_app_state: ResMut<NextState<AppState>>,
) {
    let mut death_timer = player_death_timer_single.into_inner();
    death_timer.tick(time.delta());
    if death_timer.is_finished() {
        next_app_state.set(AppState::GameOver);
    }
}
