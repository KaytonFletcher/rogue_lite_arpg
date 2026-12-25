//! Camps: enemies that spawned together notice together and give up together, so a fight starts per
//! clearing instead of the whole map converging.

use bevy::prelude::*;

use super::location_hint::{LocationHintOf, LocationHintSight, LocationHints, SubjectHintOf};
use super::{RecentHit, location_hint};
use crate::character::motion::Home;
use crate::prelude::*;
use crate::tuning::CAMP_LEASH;

/// The camp this enemy belongs to; members share the number.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[component(immutable)]
pub(in crate::character) struct Camp(pub u32);

/// Splits spawn positions into camps: two within `link_distance` share one, and so on along the
/// chain. Returns each position's camp, counted from 0.
pub(in crate::character) fn group_into_camps(positions: &[Vec2], link_distance: f32) -> Vec<u32> {
    let mut camps: Vec<Option<u32>> = vec![None; positions.len()];
    let mut camp_count = 0;
    for first in 0..positions.len() {
        if camps[first].is_some() {
            continue;
        }
        camps[first] = Some(camp_count);
        let mut to_visit = vec![first];
        while let Some(member) = to_visit.pop() {
            for (other, camp) in camps.iter_mut().enumerate() {
                if camp.is_none() && positions[member].distance(positions[other]) <= link_distance {
                    *camp = Some(camp_count);
                    to_visit.push(other);
                }
            }
        }
        camp_count += 1;
    }
    camps.into_iter().flatten().collect()
}

/// Marks a location hint that a camp member was told rather than noticed. It isn't passed on.
#[derive(Component)]
pub(super) struct Secondhand;

/// When one enemy notices someone, tells the rest of its camp where. They come to that spot, and
/// notice for themselves once they see.
pub(super) fn on_noticed_alert_camp(
    added: On<Add<LocationHintOf>>,
    mut commands: Commands,
    time: Res<Time<Virtual>>,
    location_hints: Query<(&LocationHintOf, &SubjectHintOf, &Transform), Without<Secondhand>>,
    camps: Query<(Entity, &Camp, &Health), Without<LocationHints>>,
    noticers: Query<&Camp>,
) {
    let Ok((hint_of, subject_hint_of, hint_transform)) = location_hints.get(added.entity) else {
        return;
    };
    let Ok(camp) = noticers.get(hint_of.character) else {
        return;
    };
    let (subject, position) = (subject_hint_of.subject, hint_transform.translation.xy());
    let now = time.elapsed_secs();
    for (member, members_camp, health) in &camps {
        if members_camp != camp || member == hint_of.character || health.is_dead() {
            continue;
        }
        // Two of the camp may notice in the same frame, so look once more whether this one knows.
        commands.queue(move |world: &mut World| {
            let is_unaware = world
                .get_entity(member)
                .is_ok_and(|member| !member.contains::<LocationHints>());
            if is_unaware && world.get_entity(subject).is_ok() {
                let unseen = LocationHintSight { in_sight: false };
                world.spawn((
                    location_hint(member, subject, position, now, unseen),
                    Secondhand,
                ));
            }
        });
    }
}

/// Whether `position` is close enough to an enemy's home to chase it there.
pub(super) fn is_within_leash(home: Vec2, position: Vec2) -> bool {
    home.distance(position) <= CAMP_LEASH
}

/// Has a camp member forget whoever got further from its home than the leash, unless it was just
/// hit from there.
pub(super) fn let_go_at_leash(
    mut commands: Commands,
    location_hints: Query<(Entity, &LocationHintOf, &Transform), Without<RecentHit>>,
    members: Query<&Home, With<Camp>>,
    homes: Query<&Transform>,
) {
    for (hint, hint_of, hint_transform) in &location_hints {
        let home = members
            .get(hint_of.character)
            .and_then(|home| homes.get(home.get()));
        if let Ok(home) = home
            && !is_within_leash(home.translation.xy(), hint_transform.translation.xy())
        {
            commands.entity(hint).try_despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enemies_near_each_other_share_a_camp_along_a_chain() {
        let clearing_a = [Vec2::ZERO, Vec2::new(150.0, 0.0), Vec2::new(300.0, 0.0)];
        let clearing_b = [Vec2::new(900.0, 0.0), Vec2::new(900.0, 100.0)];
        let positions = [
            clearing_a[0],
            clearing_b[0],
            clearing_a[2],
            clearing_b[1],
            clearing_a[1],
        ];
        assert_eq!(
            group_into_camps(&positions, 200.0),
            [0, 1, 0, 1, 0],
            "two clearings, two camps"
        );
        assert!(group_into_camps(&[], 200.0).is_empty(), "no enemies");
    }
}
