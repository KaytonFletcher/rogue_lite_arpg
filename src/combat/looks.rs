//! An experiment: the same sword blow shown in five ways, to compare while playing. L shows the
//! next one, K the one before.
//!
//! A [`SwordLook`] is picked up by a [`Swing`] as it starts and stays with it. It decides the
//! frames of the body and of the smear (`tools/sprites/looks`), the timing here, and what a landed
//! blow throws up (`vfx/blows.rs`, `vfx/star.rs`). Damage, stagger and the number of blows it
//! takes are the same in all of them. Once one is chosen, the others go with this file.

use bevy::prelude::*;

use super::swing::{Impact, Lunge, SwingSpec};
use crate::prelude::*;
use crate::tuning::{KNIGHT_SWORD, WARRIOR_SWORD};

/// How sword blows look.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwordLook {
    /// White crescents and a small white slash: the way it was before the others.
    #[default]
    Crescent,
    /// After Hyper Light Drifter: a flat crescent in the color of whose blow it is, there at once
    /// and then in shards. No sword in it and no mark of the hit, only a white flash and pixels.
    Drifter,
    /// After Blasphemous: the sword is always seen, with a razor's edge at its tip, and leaves a
    /// long thin cut that stands while time does.
    Penitent,
    /// The sword is gone in mid-swing and its smear takes its place: a horn of steel out of the
    /// fist. Hits burst.
    Ribbon,
    /// A chop straight down that ends dead ahead: narrow, slow to rise, with a glint before it
    /// falls.
    Headsman,
}

impl SwordLook {
    const ALL: [Self; 5] = [
        Self::Crescent,
        Self::Drifter,
        Self::Penitent,
        Self::Ribbon,
        Self::Headsman,
    ];

    /// Its place among the looks that have sheets of their own.
    pub fn sheet(self) -> Option<usize> {
        (self as usize).checked_sub(1)
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Crescent => "Crescent (now)",
            Self::Drifter => "Drifter",
            Self::Penitent => "Penitent",
            Self::Ribbon => "Ribbon",
            Self::Headsman => "Headsman",
        }
    }

    /// Whether every other blow in a row goes back the way the last one came.
    pub fn swings_back(self) -> bool {
        matches!(self, Self::Drifter | Self::Penitent | Self::Ribbon)
    }

    /// This look and its timing for a swing of `spec`; the plain look for one it isn't drawn for.
    pub fn of(self, spec: &'static SwingSpec) -> (Self, &'static SwingSpec) {
        let is = |other: &'static SwingSpec| std::ptr::eq(spec, other);
        let own = if is(&KNIGHT_SWORD) {
            self.knight()
        } else if is(&WARRIOR_SWORD) {
            self.warrior()
        } else {
            None
        };
        own.map_or((Self::Crescent, spec), |own| (self, own))
    }

    fn knight(self) -> Option<&'static SwingSpec> {
        match self {
            Self::Crescent => None,
            Self::Drifter => Some(&KNIGHT_DRIFTER),
            Self::Penitent => Some(&KNIGHT_PENITENT),
            Self::Ribbon => Some(&KNIGHT_RIBBON),
            Self::Headsman => Some(&KNIGHT_HEADSMAN),
        }
    }

    fn warrior(self) -> Option<&'static SwingSpec> {
        match self {
            Self::Crescent => None,
            Self::Drifter => Some(&WARRIOR_DRIFTER),
            Self::Penitent => Some(&WARRIOR_PENITENT),
            Self::Ribbon => Some(&WARRIOR_RIBBON),
            Self::Headsman => Some(&WARRIOR_HEADSMAN),
        }
    }
}

// Every one of the knight's lets him swing again after 0.39 s, as his sword does now, but for the
// chop. A warrior's blade takes as long to come down as now, 0.38 s, and the chop longer.

static KNIGHT_DRIFTER: SwingSpec = SwingSpec {
    frames: &[0.055, 0.055, 0.03, 0.055, 0.05, 0.06, 0.085, 0.11],
    impact: Impact {
        hit_stop: 0.08,
        ..KNIGHT_SWORD.impact
    },
    ..KNIGHT_SWORD
};

static KNIGHT_PENITENT: SwingSpec = SwingSpec {
    frames: &[0.05, 0.055, 0.035, 0.05, 0.055, 0.06, 0.085, 0.11],
    impact: Impact {
        hit_stop: 0.11,
        shake: 1.0,
        ..KNIGHT_SWORD.impact
    },
    ..KNIGHT_SWORD
};

static KNIGHT_RIBBON: SwingSpec = SwingSpec {
    frames: &[0.055, 0.055, 0.03, 0.05, 0.05, 0.055, 0.095, 0.11],
    impact: Impact {
        hit_stop: 0.09,
        shake: 3.0,
        ..KNIGHT_SWORD.impact
    },
    ..KNIGHT_SWORD
};

static KNIGHT_HEADSMAN: SwingSpec = SwingSpec {
    frames: &[0.05, 0.06, 0.07, 0.045, 0.08, 0.09, 0.06, 0.11],
    reach: 48.0,
    half_angle: 46.0,
    impact: Impact {
        knockback: 24.0,
        hit_stop: 0.12,
        shake: 4.0,
        ..KNIGHT_SWORD.impact
    },
    ..KNIGHT_SWORD
};

/// The blow falls on the frame that shows the smear straight ahead, in every direction.
static WARRIOR_DRIFTER: SwingSpec = SwingSpec {
    frames: &[0.15, 0.18, 0.045, 0.06, 0.06, 0.08, 0.10, 0.09, 0.09, 0.26],
    strike: [(3, 3); 4],
    impact: Impact {
        hit_stop: 0.07,
        ..WARRIOR_SWORD.impact
    },
    ..WARRIOR_SWORD
};

static WARRIOR_PENITENT: SwingSpec = SwingSpec {
    frames: &[
        0.15, 0.185, 0.04, 0.06, 0.065, 0.08, 0.10, 0.09, 0.09, 0.255,
    ],
    impact: Impact {
        hit_stop: 0.1,
        ..WARRIOR_SWORD.impact
    },
    ..WARRIOR_DRIFTER
};

static WARRIOR_RIBBON: SwingSpec = SwingSpec {
    impact: Impact {
        hit_stop: 0.08,
        shake: 4.0,
        ..WARRIOR_SWORD.impact
    },
    ..WARRIOR_DRIFTER
};

static WARRIOR_HEADSMAN: SwingSpec = SwingSpec {
    frames: &[0.13, 0.16, 0.1, 0.04, 0.055, 0.12, 0.12, 0.09, 0.09, 0.24],
    strike: [(4, 4); 4],
    reach: 40.0,
    half_angle: 46.0,
    lunge: Lunge {
        frames: (4, 6),
        ..WARRIOR_SWORD.lunge
    },
    impact: Impact {
        knockback: 22.0,
        hit_stop: 0.1,
        shake: 4.0,
        ..WARRIOR_SWORD.impact
    },
    ..WARRIOR_SWORD
};

/// Seconds the name of a look stays on screen.
const LABEL_SECONDS: f32 = 2.5;

/// The name of the look on screen.
#[derive(Component, Default, Clone)]
pub(super) struct LookLabel;

/// Goes through the looks with L and K and names the one in use, also when play starts.
pub(super) fn choose_look(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut look: ResMut<SwordLook>,
    time: Res<Time<Real>>,
    labels: Query<Entity, With<LookLabel>>,
    mut left: Local<f32>,
) {
    let count = SwordLook::ALL.len();
    let step = if keys.just_pressed(KeyCode::KeyL) {
        1
    } else if keys.just_pressed(KeyCode::KeyK) {
        count - 1
    } else {
        0
    };
    if step > 0 {
        *look = SwordLook::ALL[(*look as usize + step) % count];
    }
    if look.is_changed() {
        for label in &labels {
            commands.entity(label).despawn();
        }
        let message = format!("Sword look: {}  [L] next", look.label());
        commands.spawn_scene(bsn! {
            LookLabel
            @text(message, BODY_FONT_SIZE)
            Node {
                position_type: PositionType::Absolute,
                bottom: px(16),
                left: px(24),
            }
        });
        *left = LABEL_SECONDS;
    } else if *left > 0.0 {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            for label in &labels {
                commands.entity(label).despawn();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::{KNIGHT_AXE, RISEN_SWORD};

    fn specs() -> impl Iterator<Item = (&'static SwingSpec, &'static SwingSpec)> {
        SwordLook::ALL.into_iter().skip(1).flat_map(|look| {
            [&KNIGHT_SWORD, &WARRIOR_SWORD].map(|plain| {
                let (own_look, own) = look.of(plain);
                assert_eq!(own_look, look, "drawn for both");
                (plain, own)
            })
        })
    }

    #[test]
    fn a_look_changes_no_damage_and_keeps_the_order_of_a_swing() {
        for (plain, own) in specs() {
            assert_eq!(own.frames.len(), plain.frames.len(), "one time per frame");
            assert_eq!(
                own.impact.stagger.to_bits(),
                plain.impact.stagger.to_bits(),
                "same stagger"
            );
            for (first, last) in own.strike {
                assert!(first <= last && last < own.chain, "blow before chaining");
                assert!(last < own.move_cancel, "walking can't skip the blow");
                assert!(
                    own.start_of(first) >= plain.start_of(plain.strike[0].0) - 0.01,
                    "never less time to see it coming"
                );
            }
        }
    }

    #[test]
    fn other_weapons_keep_the_plain_look() {
        for spec in [&KNIGHT_AXE, &RISEN_SWORD] {
            let (look, own) = SwordLook::Ribbon.of(spec);
            assert_eq!(look, SwordLook::Crescent, "not drawn for it");
            assert!(std::ptr::eq(own, spec), "its own timing");
        }
    }

    #[test]
    fn a_target_he_aims_at_is_inside_even_the_narrow_arcs() {
        for (_, own) in specs() {
            for degrees in 0..360 {
                let aim = Vec2::from_angle((degrees as f32).to_radians());
                let facing = FacingDirection::from_nearest_axis(aim);
                let target = Rect::from_center_size(aim * 34.0, Vec2::splat(20.0));
                assert!(
                    own.covers(Vec2::ZERO, facing.to_vec2(), target),
                    "missed a target it aimed at, {degrees} degrees"
                );
            }
        }
    }
}
