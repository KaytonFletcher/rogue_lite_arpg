use bevy::prelude::*;

use super::equipment::{DirectionalPoses, EquipmentPose};
use crate::prelude::*;
use crate::tuning::{KNIGHT_AXE, KNIGHT_SWORD};

/// Longest a swing's action use may run, a safety net: its [`Swing`] ends it well before.
const SWING_USE_LIMIT_SECONDS: f32 = 2.0;

static MELEE_EQUIPMENT_POSES: DirectionalPoses = DirectionalPoses {
    up: EquipmentPose::above(0.0, -8.0, 30.0),
    down: EquipmentPose::behind(0.0, 8.0, -30.0),
    left: EquipmentPose::behind(-8.0, -15.0, 90.0),
    right: EquipmentPose::above(8.0, -15.0, -90.0),
};

pub fn sword(sprites: &SpriteAssets) -> impl Scene {
    bsn! {
        @melee_weapon(sprites.sword.clone(), 120, WeaponFamily::Sword, &KNIGHT_SWORD)
        Name::new("Sword")
    }
}

pub fn axe(sprites: &SpriteAssets) -> impl Scene {
    bsn! {
        @melee_weapon(sprites.axe.clone(), 220, WeaponFamily::Axe, &KNIGHT_AXE)
        Name::new("Axe")
    }
}

pub fn freeze_axe(sprites: &SpriteAssets) -> impl Scene {
    bsn! {
        @melee_weapon(sprites.axe.clone(), 220, WeaponFamily::Axe, &KNIGHT_AXE)
        Name::new("Freeze Axe")
        Effects [
            Frozen
            Lifespan::new(2.0)
            --
            @stat_modifier(Stat::Speed, -1.0)
            Lifespan::new(2.0)
        ]
    }
}

/// What every melee weapon shares: a mainhand item worth `value`, drawn with `image`, that makes
/// `blows` when used.
fn melee_weapon(
    image: Handle<Image>,
    value: u32,
    family: WeaponFamily,
    blows: &'static [SwingSpec],
) -> impl Scene {
    bsn! {
        family
        ~{MeleeWeapon(blows)}
        ~Equippable::new(EquipmentSlot::Mainhand, &MELEE_EQUIPMENT_POSES)
        ~Cooldown::new(blows[0].cooldown())
        ~{Reach(blows[0].engage_distance)}
        ~{ActionUseStyle::Timed { seconds: SWING_USE_LIMIT_SECONDS }}
        Attack
        ~Item::new(value, ItemKind::Melee)
        Sprite { image }
        on(on_melee_took_effect)
        on(on_melee_finished)
    }
}

/// A melee weapon and the blows it makes in hands without a [`FightingStyle`] of their own. Those
/// that have one are enemies, who wait for their turn rather than for the weapon's [`Cooldown`].
#[derive(Component, Clone, Copy, Debug)]
struct MeleeWeapon(&'static [SwingSpec]);

/// Starts the holder's [`Swing`]. Its direction and damage are fixed from the holder's aim and
/// stats at this moment.
fn on_melee_took_effect(
    took_effect: On<ActionTookEffect>,
    mut commands: Commands,
    weapons: Query<&MeleeWeapon>,
    mut holders: Query<(
        &Vision,
        &mut FacingDirection,
        &StatMultipliers,
        Option<&FightingStyle>,
        Option<&mut Combo>,
    )>,
    mut cooldowns: Query<&mut Cooldown>,
    time: Res<Time>,
) -> Result {
    let weapon = weapons.get(took_effect.source)?;
    let Ok((vision, mut facing, stat_multipliers, style, combo)) =
        holders.get_mut(took_effect.holder)
    else {
        return Ok(());
    };

    let blows = style.map_or(weapon.0, |style| style.0);
    if vision.aim_direction != Vec2::ZERO {
        facing.set_if_neq(FacingDirection::from_nearest_axis(vision.aim_direction));
    }
    let blow = combo.map_or(0, |mut combo| combo.count(blows, time.elapsed_secs()));
    // Each blow has its own time until the next.
    if style.is_none()
        && let Ok(mut cooldown) = cooldowns.get_mut(took_effect.source)
    {
        cooldown.wait_instead(blows[blow].cooldown(), time.elapsed_secs());
    }
    let swing = Swing::new(
        &blows[blow],
        blow,
        took_effect.source,
        *facing,
        vision.aim_direction,
        stat_multipliers.damage,
    );
    commands.entity(took_effect.holder).insert(swing);
    Ok(())
}

/// Stops the swing with its use, whether it ran out, was cut short or was interrupted.
fn on_melee_finished(finished: On<ActionFinished>, mut commands: Commands) {
    commands.entity(finished.holder).try_remove::<Swing>();
}
