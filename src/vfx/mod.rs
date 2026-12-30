//! What blows, steps, deaths, drops and spells look like beyond the drawn sprites.
//!
//! ```text
//! DamageDealt ─▶ blows.rs (sparks, threads) ┐
//! DamageDealt, Corpse ─▶ blood.rs ──────────┤   (where it lands: stains.rs)
//! Remains, Rising ─▶ remains.rs ────────────┤
//! Tending, AtRest ─▶ rest.rs ───────────────┤
//! steps, dodges, falls ─▶ dust.rs           ├─▶ Particles::throw ─▶ particles.rs ─┐
//! spells ─▶ spells.rs (making, trail, end) ─┤
//! bites, dives ─▶ bats.rs ──────────────────┤                                     ├─▶ specks.rs
//! Emitter on any entity ────────────────────┘                                     │   (sprites)
//! water, ash, petals, smoke, critters (world/map) ─▶ Specks::draw ────────────────┘
//! DamageDealt, Healed ─▶ numbers.rs    drops ─▶ toss.rs
//! DamageDealt, Health ─▶ flesh.rs (wounds and recoil on the sprite), star.rs, red_edge.rs
//! Remains, Rising, Swing of a Risen ─▶ unreturned.rs ─▶ flesh.rs (what soaks into him, jerks)
//!                                                    └▶ his shadow
//! ```
//!
//! Nothing here changes what the rules do. Colors come from the 81 of `tools/art/palette.py`.

mod bats;
mod blood;
mod blows;
mod dust;
mod flesh;
mod numbers;
mod particles;
mod red_edge;
mod remains;
mod rest;
mod specks;
mod spells;
mod stains;
mod star;
mod toss;
mod unreturned;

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
        .init_resource::<remains::Threads>()
        .init_resource::<bats::Bites>()
        .init_resource::<unreturned::ShownLook>()
        .add_systems(Startup, spells::make_glow)
        .add_systems(
            OnEnter(AppState::Playing),
            (particles::clear_particles, remains::clear_threads),
        )
        .add_systems(
            Update,
            (
                dust::kick_up_dust,
                dust::dodge_in_dust,
                (dust::follow_steps, dust::drag_swords).chain(),
                dust::skid_from_blows,
                blows::chop_the_ground,
                blood::spill_from_the_fallen,
                blood::drip,
                (
                    remains::call_back,
                    remains::crawl,
                    unreturned::shed,
                    rest::lift_off,
                    rest::grow_reeds,
                    rest::walk_away,
                    bats::show_bites,
                    bats::trail_dives,
                    (spells::gather, spells::burn_the_dead).chain(),
                )
                    .chain(),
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
        .add_systems(
            Update,
            (
                unreturned::go_through_looks.in_set(InGameSystems::PlayerInput),
                unreturned::hold_the_wind.in_set(VfxSystems::Particles),
                (unreturned::cast_shadows, unreturned::move_shadows)
                    .chain()
                    .in_set(VfxSystems::Tint),
            ),
        )
        .add_systems(Startup, red_edge::spawn_edge)
        .add_systems(
            Update,
            (star::burn_out, red_edge::show_edge).in_set(VfxSystems::Tint),
        )
        .add_observer(blows::on_blow_landed)
        .add_observer(blood::on_hurt_spray)
        .add_observer(star::on_blow_landed)
        .add_observer(red_edge::on_player_hurt)
        .add_observer(blows::on_clash)
        .add_observer(remains::on_rising)
        .add_observer(rest::on_breath)
        .add_observer(rest::on_at_rest)
        .add_observer(numbers::on_damage_dealt)
        .add_observer(numbers::on_healed)
        .add_observer(spells::on_cast)
        .add_observer(spells::on_cast_broken)
        .add_observer(bats::on_bite)
        .add_observer(blows::on_evaded)
        .add_observer(spells::on_spell_gone)
        .add_observer(spells::on_spell_cut)
        .add_observer(spells::on_healed);
}
