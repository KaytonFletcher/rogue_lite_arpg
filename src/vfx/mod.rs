//! What blows, steps, deaths, drops and spells look like beyond the drawn sprites.
//!
//! ```text
//! DamageDealt ─▶ blows.rs (sparks, threads) ┐
//! DamageDealt, Corpse ─▶ blood.rs ──────────┤   (where it lands: stains.rs)
//! Remains, Rising ─▶ remains.rs ────────────┤
//! steps, dodges, falls ─▶ dust.rs           ├─▶ Particles::throw ─▶ particles.rs ─┐
//! spells ─▶ spells.rs (trail, impact)       │                                     ├─▶ specks.rs
//! Emitter on any entity ────────────────────┘                                     │   (sprites)
//! water, ash, petals, smoke, critters (world/map) ─▶ Specks::draw ────────────────┘
//! DamageDealt, Healed ─▶ numbers.rs    drops ─▶ toss.rs
//! DamageDealt, Health ─▶ flesh.rs (wounds and recoil on the sprite), star.rs, red_edge.rs
//! Remains, Rising, Swing of a Risen ─▶ infection.rs ─▶ flesh.rs (glitches)
//! ```
//!
//! Nothing here changes what the rules do. Colors come from the 81 of `tools/art/palette.py`.

mod blood;
mod blows;
mod dust;
mod flesh;
mod infection;
mod numbers;
mod particles;
mod red_edge;
mod remains;
mod specks;
mod spells;
mod stains;
mod star;
mod toss;

use bevy::prelude::*;

use crate::prelude::*;

pub mod prelude {
    pub use super::dust::{Steps, Wake};
    pub use super::particles::{Burst, Emitter, Particles, about};
    pub use super::specks::{Shape, Specks};
    pub use super::spells::{Element, FLAMES, FROST, GLINT, RALLIED, RALLY_CRY};
    pub use super::toss::Toss;
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((flesh::plugin, stains::plugin))
        .init_resource::<Specks>()
        .init_resource::<Particles>()
        .init_resource::<numbers::WaitingNumbers>()
        .init_resource::<infection::Strays>()
        .add_systems(Startup, spells::make_glow)
        .add_systems(
            OnEnter(AppState::Playing),
            (particles::clear_particles, infection::clear_strays),
        )
        .add_systems(
            Update,
            (
                dust::kick_up_dust,
                dust::dodge_in_dust,
                dust::follow_steps,
                dust::skid_from_blows,
                blows::chop_the_ground,
                blood::spill_from_the_fallen,
                blood::drip,
                remains::stir,
                infection::shed,
                infection::move_strays,
                spells::dress_spells,
                particles::run_emitters,
                numbers::show_numbers,
                toss::toss_drops,
                particles::move_particles,
                stains::leave_stains,
                specks::show_specks,
            )
                .chain()
                .in_set(VfxSystems::Particles),
        )
        .add_systems(Update, specks::follow_camera.in_set(VfxSystems::Select))
        .add_systems(Startup, red_edge::spawn_edge)
        .add_systems(
            Update,
            (star::burn_out, red_edge::show_edge).in_set(VfxSystems::Tint),
        )
        .add_observer(blows::on_blow_landed)
        .add_observer(blood::on_hurt_spray)
        .add_observer(star::on_blow_landed)
        .add_observer(red_edge::on_player_hurt)
        .add_observer(remains::on_rising)
        .add_observer(numbers::on_damage_dealt)
        .add_observer(numbers::on_healed)
        .add_observer(spells::on_cast)
        .add_observer(spells::on_spell_gone)
        .add_observer(spells::on_healed);
}
