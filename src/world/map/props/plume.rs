use bevy::prelude::*;

use crate::prelude::*;
use crate::world::specks::Specks;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, draw_plumes.in_set(VfxSystems::Animate));
}

/// A column of square motes above a fire or a roof. Where each mote is follows from the time
/// alone, so none needs keeping.
#[derive(Component)]
pub(super) struct Plume {
    pub(super) kind: PlumeKind,
    /// Where it rises from, in the world.
    pub(super) origin: Vec2,
    pub(super) z: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PlumeKind {
    /// Embers and thin smoke over an open fire.
    Fire,
    /// Smoke from the hearth inside a house.
    Hearth,
    /// A tall dark column over what the war burnt.
    Smolder,
}

/// Highest any mote climbs above its plume's origin.
const TALLEST: f32 = 130.0;

fn draw_plumes(time: Res<Time>, plumes: Query<&Plume>, mut specks: ResMut<Specks>) {
    let seconds = time.elapsed_secs();
    for plume in &plumes {
        let seen = specks.seen();
        let column = Rect::from_corners(
            plume.origin - Vec2::new(20.0, 0.0),
            plume.origin + Vec2::new(70.0, TALLEST),
        );
        if seen.intersect(column).is_empty() {
            continue;
        }
        // Neighbouring plumes must not rise in step.
        let phase = plume.origin.x * 0.013;
        match plume.kind {
            PlumeKind::Fire => draw_fire(plume, seconds + phase * 4.5, &mut specks),
            PlumeKind::Hearth => {
                let gray = Color::srgb_u8(200, 204, 200);
                draw_smoke(
                    plume,
                    seconds * 0.1 + phase,
                    6,
                    gray,
                    0.34,
                    46.0,
                    &mut specks,
                );
            }
            PlumeKind::Smolder => {
                let gray = Color::srgb_u8(46, 48, 52);
                draw_smoke(
                    plume,
                    seconds * 0.07 + phase,
                    11,
                    gray,
                    0.42,
                    112.0,
                    &mut specks,
                );
            }
        }
    }
}

/// Smoke that swells, leans with the wind and thins out as it climbs `height` pixels.
fn draw_smoke(
    plume: &Plume,
    time: f32,
    motes: u8,
    color: Color,
    strength: f32,
    height: f32,
    specks: &mut Specks,
) {
    for index in 0..motes {
        let index = f32::from(index);
        let age = (time + index / f32::from(motes)).rem_euclid(1.0);
        let sway = (age * 8.0 + index).sin() * 3.0;
        let side = if age < 0.3 {
            2.0
        } else if age < 0.7 {
            3.0
        } else {
            4.0
        };
        let offset = Vec2::new(age * height * 0.48 + sway, age * height);
        specks.draw(
            plume.origin + offset,
            Vec2::splat(side),
            plume.z,
            color.with_alpha(strength * (1.0 - age)),
        );
    }
}

fn draw_fire(plume: &Plume, seconds: f32, specks: &mut Specks) {
    const MOTES: u8 = 9;
    for index in 0..MOTES {
        let age = (seconds * 0.22 + f32::from(index) / f32::from(MOTES)).rem_euclid(1.0);
        let sway = (age * 7.0 + f32::from(index) * 2.0).sin() * 5.0 * age;
        let place = plume.origin + Vec2::new(sway + age * 9.0, age * 62.0);
        if index % 3 == 1 {
            let side = if age < 0.4 { 2.0 } else { 3.0 };
            let smoke = Color::srgb_u8(200, 204, 200).with_alpha(0.30 * (1.0 - age));
            specks.draw(place, Vec2::splat(side), plume.z, smoke);
        } else if age < 0.6 {
            let ember = if age < 0.3 {
                Color::srgb_u8(255, 210, 122)
            } else {
                Color::srgb_u8(255, 138, 60)
            };
            specks.draw(place, Vec2::ONE, plume.z, ember);
        }
    }
}
