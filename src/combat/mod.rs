mod damage;
#[cfg(feature = "dev_tools")]
mod diagnostics;
mod health;
mod hitbox;
mod impact;
mod poise;
mod projectile;
mod status_effects;
mod swing;

use bevy::prelude::*;
use bevy::time::TimeSystems;

use crate::prelude::*;

pub mod prelude {
    #[cfg(feature = "dev_tools")]
    pub use super::damage::DevMode;
    pub use super::damage::{
        AttemptDamage, CombatSide, CreditedAttackOf, Damage, DamageDealt, Defeated, Evaded,
    };
    pub use super::health::{AttemptHeal, Healed, Health, IFrames, Mana, ManaCost, ManaDrainRate};
    pub use super::hitbox::{HitBox, LifeSteal, hurtbox, hurtbox_at};
    pub use super::impact::HitStop;
    pub use super::poise::Poise;
    pub use super::projectile::{
        CutInTwo, FIREBALL_SPEED, FireProjectiles, Projectile, ProjectileReflection, Projectiles,
        SpellCut, bat_spit, fireball, fireball_with_speed, icebolt, pull_back_from_walls,
    };
    #[cfg(feature = "dev_tools")]
    pub use super::status_effects::StatusOf;
    pub use super::status_effects::{
        ApplyEffects, Effects, Frozen, Rallied, Stat, StatMultipliers, stat_modifier,
    };
    pub use super::swing::{
        Clash, Combo, FightingStyle, HitMark, Impact, Lunge, Swing, SwingSpec, ThrownOpen,
    };
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((projectile::plugin, status_effects::plugin));
    app.init_resource::<impact::HitStop>().add_systems(
        First,
        (impact::tick_hit_stop, impact::slow_time)
            .chain()
            .after(TimeSystems),
    );
    #[cfg(feature = "dev_tools")]
    app.add_plugins(diagnostics::plugin);

    app.add_systems(
        Update,
        (
            (
                (
                    health::regenerate_mana,
                    health::drain_mana_for_actions_in_progress,
                )
                    .chain(),
                projectile::reflect_projectiles,
            )
                .in_set(SimulationSystems::Upkeep),
            // A flash ending resets the color to opaque white, so the flicker runs after it.
            (
                damage::tick_and_remove_damage_flash,
                health::tick_invulnerability,
            )
                .chain()
                .in_set(VfxSystems::Tint),
            (swing::advance_swings, swing::close_again).in_set(SimulationSystems::Upkeep),
            (hitbox::damage_hitbox_contacts, swing::strike_with_swings)
                .in_set(InGameSystems::Collision),
        ),
    )
    .add_observer(health::on_attempt_heal)
    .add_observer(damage::on_attempt_damage)
    .add_observer(damage::on_evaded_slow_down)
    .add_observer(damage::on_damage_dealt_flash)
    .add_observer(poise::on_damage_dealt_knockback)
    .add_observer(swing::on_clash)
    .add_observer(swing::on_blow_landed_give_weight)
    .add_observer(hitbox::on_damage_dealt_life_steal);
}
