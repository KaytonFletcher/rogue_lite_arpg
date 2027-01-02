//! Damage and healing as short numbers over a head: they pop up, hold and are gone.

use bevy::prelude::*;
use bevy::sprite::{Anchor, Text2dShadow};

use crate::prelude::*;

/// Seconds a number shows, and the last part of them in which it fades.
const SHOWN: f32 = 0.62;
const FADES: f32 = 0.16;
/// Height of a number's resting place over its owner's center.
const OVER_HEAD: f32 = 32.0;
/// Size of one digit of the font at its own size, with the gap after it.
const DIGIT: Vec2 = Vec2::new(6.0, 12.0);
/// Room one number takes up, so that its neighbor stays readable.
const ROOM: Vec2 = Vec2::new(15.0, 11.0);
/// Places a number may take around the first, nearest first: beside each other, then above.
const FAN: [Vec2; 9] = [
    Vec2::ZERO,
    Vec2::new(-15.0, 0.0),
    Vec2::new(15.0, 0.0),
    Vec2::new(-8.0, 11.0),
    Vec2::new(8.0, 11.0),
    Vec2::new(-23.0, 11.0),
    Vec2::new(23.0, 11.0),
    Vec2::new(0.0, 22.0),
    Vec2::new(-15.0, 22.0),
];

/// Numbers asked for since they were last shown, with the place they'd like.
#[derive(Resource, Default)]
pub(super) struct WaitingNumbers(Vec<(Vec2, String, Color)>);

#[derive(Component, Clone, Copy, Debug)]
pub(super) struct FloatingNumber {
    rest: Vec2,
    /// Its top left corner, seen from there.
    corner: Vec2,
    age: f32,
}

impl FloatingNumber {
    /// Height over its resting place: up with a hop, then a slow drift.
    fn rise(&self) -> f32 {
        let hop = (self.age / 0.12).min(1.0);
        let overshoot = (hop * std::f32::consts::PI).sin() * 3.0;
        (hop * 6.0 - 6.0 + overshoot + (self.age - 0.12).max(0.0) * 6.0).round()
    }

    /// The middle of it, where it is now.
    pub(super) fn middle(&self) -> Vec2 {
        self.rest + Vec2::new(0.0, self.rise())
    }

    /// In a few flat steps, like everything else.
    fn opacity(&self) -> f32 {
        (((SHOWN - self.age) / FADES).clamp(0.0, 1.0) * 3.0).ceil() / 3.0
    }
}

/// Hit points as a whole number. Whatever was dealt, it was at least one.
fn whole(amount: f32) -> u32 {
    amount.round().max(1.0) as u32
}

pub(super) fn on_damage_dealt(
    hit: On<DamageDealt>,
    mut waiting: ResMut<WaitingNumbers>,
    targets: Query<(&Transform, Has<Player>)>,
) {
    if let Ok((transform, is_player)) = targets.get(hit.entity) {
        let color = if is_player { DAMAGE_COLOR } else { BONE_COLOR };
        waiting.0.push((
            transform.translation.xy(),
            whole(hit.damage).to_string(),
            color,
        ));
    }
}

pub(super) fn on_healed(
    healed: On<Healed>,
    mut waiting: ResMut<WaitingNumbers>,
    targets: Query<&Transform>,
) {
    if let Ok(transform) = targets.get(healed.entity) {
        waiting.0.push((
            transform.translation.xy(),
            format!("+{}", whole(healed.amount)),
            HEALING_COLOR,
        ));
    }
}

/// The free place nearest to `wanted`.
fn free_place(wanted: Vec2, taken: &[Vec2]) -> Vec2 {
    FAN.into_iter()
        .map(|offset| (wanted + offset).round())
        .find(|place| {
            taken
                .iter()
                .all(|other| (other - place).abs().cmpge(ROOM).any())
        })
        .unwrap_or(wanted.round())
}

pub(super) fn show_numbers(
    time: Res<Time<Real>>,
    mut commands: Commands,
    mut waiting: ResMut<WaitingNumbers>,
    mut numbers: Query<(
        Entity,
        &mut FloatingNumber,
        &mut Transform,
        &mut TextColor,
        &mut Text2dShadow,
    )>,
) {
    let mut taken = Vec::new();
    for (entity, mut number, mut transform, mut color, mut shadow) in &mut numbers {
        number.age += time.delta_secs();
        if number.age >= SHOWN {
            commands.entity(entity).despawn();
            continue;
        }
        taken.push(number.rest);
        transform.translation = place(&number);
        let opacity = number.opacity();
        if color.alpha() > opacity {
            color.set_alpha(opacity);
            shadow.color.set_alpha(opacity);
        }
    }
    for (center, text, color) in waiting.0.drain(..) {
        let rest = free_place(center + Vec2::new(0.0, OVER_HEAD), &taken);
        // Hung from its top left corner, so that every pixel of the font meets one of the screen.
        let corner = Vec2::new(-(DIGIT.x * text.len() as f32 / 2.0).round(), DIGIT.y / 2.0);
        taken.push(rest);
        let number = FloatingNumber {
            rest,
            corner,
            age: 0.0,
        };
        let transform = Transform::from_translation(place(&number));
        commands.spawn_scene(bsn! {
            Name::new("Floating number")
            @world_text(text, 1.0, color)
            ~{number}
            ~{Anchor::TOP_LEFT}
            ~{transform}
            ~{DespawnOnExit(AppState::Playing)}
        });
    }
}

fn place(number: &FloatingNumber) -> Vec3 {
    (number.rest + number.corner + Vec2::new(0.0, number.rise())).extend(ZLayer::InAir.z())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_fan_out_instead_of_overlapping() {
        let mut taken = Vec::new();
        for _ in 0..FAN.len() {
            taken.push(free_place(Vec2::new(3.4, 80.0), &taken));
        }
        for (index, one) in taken.iter().enumerate() {
            for other in &taken[index + 1..] {
                assert!(
                    (other - one).abs().cmpge(ROOM).any(),
                    "{one} overlaps {other}"
                );
            }
        }
    }

    #[test]
    fn numbers_are_whole() {
        assert_eq!(whole(7.5), 8, "rounded");
        assert_eq!(whole(0.2), 1, "a scratch still counts");
    }

    #[test]
    fn a_number_settles_where_it_belongs_and_fades_at_the_end() {
        let at = |age: f32| FloatingNumber {
            rest: Vec2::ZERO,
            corner: Vec2::ZERO,
            age,
        };
        assert!(at(0.0).rise() < at(0.07).rise(), "pops up");
        assert!(at(0.12).rise().abs() < 0.5, "settles");
        assert!(at(0.4).opacity() > 0.99, "solid while it is read");
        assert!(at(0.6).opacity() < 0.5, "then goes");
    }
}
