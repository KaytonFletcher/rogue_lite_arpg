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
/// `swing` when used.
fn melee_weapon(
    image: Handle<Image>,
    value: u32,
    family: WeaponFamily,
    swing: &'static SwingSpec,
) -> impl Scene {
    bsn! {
        family
        ~{MeleeWeapon(swing)}
        ~Equippable::new(EquipmentSlot::Mainhand, &MELEE_EQUIPMENT_POSES)
        ~Cooldown::new(swing.cooldown())
        ~{Reach(swing.engage_distance)}
        ~{ActionUseStyle::Timed { seconds: SWING_USE_LIMIT_SECONDS }}
        Attack
        ~Item::new(value, ItemKind::Melee)
        Sprite { image }
        on(on_melee_took_effect)
        on(on_melee_finished)
    }
}

/// A melee weapon and the swing it makes in hands without a [`FightingStyle`] of their own. Those
/// that have one are enemies, who wait for their turn rather than for the weapon's [`Cooldown`].
#[derive(Component, Clone, Copy, Debug)]
struct MeleeWeapon(&'static SwingSpec);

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
    time: Res<Time>,
    look: Res<SwordLook>,
) -> Result {
    let weapon = weapons.get(took_effect.source)?;
    let Ok((vision, mut facing, stat_multipliers, style, combo)) =
        holders.get_mut(took_effect.holder)
    else {
        return Ok(());
    };

    let spec = style.map_or(weapon.0, |style| style.0);
    let look = look.for_swing(spec);
    if vision.aim_direction != Vec2::ZERO {
        facing.set_if_neq(FacingDirection::from_nearest_axis(vision.aim_direction));
    }
    let (is_heavy, is_second) = combo.map_or((false, false), |mut combo| {
        let plain = look.timing(spec, false);
        let gap = look.combo_gap(plain);
        let is_heavy = combo.next_is_heavy(plain, time.elapsed_secs(), gap);
        (is_heavy, combo.is_second())
    });
    let swing = Swing::new(
        look.timing(spec, is_heavy),
        took_effect.source,
        *facing,
        vision.aim_direction,
        stat_multipliers.damage,
    )
    .heavy(is_heavy)
    .shown_as(look, is_second && look != SwordLook::Before);
    commands.entity(took_effect.holder).insert(swing);
    Ok(())
}

/// Stops the swing with its use, whether it ran out, was cut short or was interrupted.
fn on_melee_finished(finished: On<ActionFinished>, mut commands: Commands) {
    commands.entity(finished.holder).try_remove::<Swing>();
}
