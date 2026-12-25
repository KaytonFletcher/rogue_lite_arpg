//! What blows, steps, deaths, drops and spells look like beyond the drawn sprites.
//!
//! ```text
//! DamageDealt ─▶ blows.rs (sparks, flecks) ─┐
//! steps, lunges, falls ─▶ dust.rs           ├─▶ Particles::throw ─▶ particles.rs draws the ring
//! spells ─▶ spells.rs (trail, impact)       │
//! Emitter on any entity ────────────────────┘
//! DamageDealt, Healed ─▶ numbers.rs    drops ─▶ toss.rs
//! ```
//!
//! Nothing here changes what the rules do. Colors come from the 81 of `tools/art/palette.py`.

mod blows;
mod dust;
mod numbers;
mod particles;
mod spells;
mod toss;

use bevy::prelude::*;

use crate::prelude::*;

pub mod prelude {
    pub use super::dust::{LANDING, Steps, dust_colors};
    pub use super::particles::{Burst, Emitter, Particles, Shape, about};
    pub use super::spells::{Element, FLAMES, FROST, GLINT, RALLIED, RALLY_CRY};
    pub use super::toss::Toss;
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<particles::Particles>()
        .init_resource::<numbers::WaitingNumbers>()
        .add_systems(Startup, (particles::make_grains, spells::make_glow))
        .add_systems(OnEnter(AppState::Playing), particles::clear_particles)
        .add_systems(
            Update,
            (
                dust::kick_up_dust,
                dust::follow_steps,
                spells::dress_spells,
                particles::run_emitters,
                numbers::show_numbers,
                toss::toss_drops,
                particles::move_particles,
            )
                .chain()
                .in_set(VfxSystems::Particles)
                // The river's glints have sprites of their own.
                .ambiguous_with(InGameSystems::Vfx),
        )
        .add_observer(blows::on_blow_landed)
        .add_observer(numbers::on_damage_dealt)
        .add_observer(numbers::on_healed)
        .add_observer(spells::on_cast)
        .add_observer(spells::on_spell_gone)
        .add_observer(spells::on_healed);
}
