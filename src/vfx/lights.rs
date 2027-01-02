//! What shines in a fight, for the dark: blades, spells, the reticle, numbers, and a little
//! around the knight, whose eyes get used to it. By day none of it shows, except tending.
//!
//! Like [`Specks`](super::specks::Specks), lights are drawn anew every frame: whoever shines says
//! so, and [`show_lights`] hands the lights of the last frame out again.

use bevy::prelude::*;
use bevy_firefly::prelude::{Falloff, LightCore, PointLight2d};

use super::numbers::FloatingNumber;
use crate::prelude::*;

/// How fast every one of them falls off.
const FALLOFF: f32 = 1.5;
/// Where those wait that nobody needs, out of every view.
const AWAY: Vec3 = Vec3::new(1.0e6, 1.0e6, 0.0);

/// The radius of a light that is to be seen as far as `reach`, where the sky gives `share` of what
/// it has in its middle. Of light from two sides only the stronger counts, so by day the outer part
/// of a light is lost.
pub(super) fn radius_to_show(reach: f32, share: f32) -> f32 {
    // Where (1 - x²)² / (1 + FALLOFF x²), by which it falls off, comes down to the share.
    let half = 1.0 + FALLOFF * share / 2.0;
    let squared = half - (half * half - (1.0 - share)).max(0.0).sqrt();
    reach / squared.sqrt().max(0.1)
}

/// The lights of this frame.
#[derive(Resource, Default)]
pub(super) struct Lights(Vec<(Vec2, LinearRgba, f32)>);

impl Lights {
    /// Lights up what is within `radius` of `place`. In its middle a picture keeps as much of its
    /// own color as `color` says.
    pub(super) fn shine(&mut self, place: Vec2, color: LinearRgba, radius: f32) {
        self.0.push((place, color, radius));
    }
}

/// What the knight sees of the night right around him.
const EYES: (LinearRgba, f32) = (LinearRgba::rgb(0.27, 0.31, 0.41), 132.0);
/// The reticle, and a number over a head, at its full.
const RETICLE: (LinearRgba, f32) = (LinearRgba::rgb(0.7, 0.7, 0.7), 12.0);
const NUMBER: (f32, f32) = (1.0, 17.0);
/// A blade as it cuts, how far ahead of its fighter; and one that is raised, by how far it is.
const CUT: (LinearRgba, f32) = (LinearRgba::rgb(0.62, 0.66, 0.74), 86.0);
const CUTS_AHEAD: f32 = 30.0;
const RAISED: (LinearRgba, f32) = (LinearRgba::rgb(0.36, 0.4, 0.5), 62.0);
/// A spell on its way.
const SPELL: (f32, f32) = (0.95, 92.0);

pub(super) fn shine_in_fights(
    mut lights: ResMut<Lights>,
    player: Single<&Transform, With<Player>>,
    // Gone once he is dying.
    reticle: Option<Single<(&Transform, &Sprite), With<PlayerAim>>>,
    fighters: Query<(&Swing, &Transform)>,
    spells: Query<(&Element, &Transform)>,
    shown: Query<(&FloatingNumber, &TextColor)>,
) {
    let player = player.translation.xy();
    lights.shine(player, EYES.0, EYES.1);
    if let Some((aim, sprite)) = reticle.map(Single::into_inner)
        && sprite.color.alpha() > 0.0
    {
        lights.shine(player + aim.translation.xy(), RETICLE.0, RETICLE.1);
    }
    for (swing, transform) in &fighters {
        let place = transform.translation.xy();
        if swing.is_cutting() {
            let ahead = swing.facing.to_vec2() * CUTS_AHEAD;
            lights.shine(place + ahead, CUT.0, CUT.1);
        } else if swing.wound_up() < 1.0 {
            let up = Vec2::new(0.0, 14.0);
            lights.shine(place + up, RAISED.0 * swing.wound_up(), RAISED.1);
        }
    }
    for (element, transform) in &spells {
        let color = element.glow().to_linear().with_alpha(1.0) * SPELL.0;
        lights.shine(transform.translation.xy(), color, SPELL.1);
    }
    for (number, color) in &shown {
        let color = color.0.to_linear();
        lights.shine(number.middle(), color * (NUMBER.0 * color.alpha), NUMBER.1);
    }
}

/// One of those that are handed out.
#[derive(Component)]
pub(super) struct Shown;

pub(super) fn show_lights(
    mut commands: Commands,
    mut lights: ResMut<Lights>,
    mut shown: Query<(&mut Transform, &mut PointLight2d), With<Shown>>,
) {
    let mut wanted = lights.0.drain(..);
    for (mut transform, mut light) in &mut shown {
        if let Some((place, color, radius)) = wanted.next() {
            transform.translation = place.extend(0.0);
            light.color = Color::LinearRgba(color);
            light.radius = radius;
        } else if transform.translation != AWAY {
            transform.translation = AWAY;
        }
    }
    for (place, color, radius) in wanted {
        commands.spawn((
            Name::new("Light"),
            Shown,
            PointLight2d {
                color: Color::LinearRgba(color),
                radius,
                falloff: Falloff::InverseSquare { intensity: FALLOFF },
                core: LightCore::NONE,
                cast_shadows: false,
                ..default()
            },
            Transform::from_translation(place.extend(0.0)),
            DespawnOnExit(AppState::Playing),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_shows_as_far_as_it_should() {
        for share in [0.1, 0.5, 0.65, 0.9] {
            let radius = radius_to_show(50.0, share);
            let squared = (50.0 / radius).powi(2);
            let left = (1.0 - squared).powi(2) / (1.0 + FALLOFF * squared);
            assert!((left - share).abs() < 0.01, "{share}: {left}");
        }
        assert!(radius_to_show(50.0, 1.0).is_finite());
    }
}
