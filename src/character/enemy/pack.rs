//! Melee enemies take turns: a pack circles its target while at most [`MAX_ATTACKERS`] of them go
//! in at a time.
//!
//! [`hand_out_turns`] gives an [`AttackTurn`] to one waiting enemy at a time. The brain reads it:
//! with a turn an enemy closes in and swings, without one it keeps its distance. The turn ends with
//! the swing, or runs out if the enemy never gets close.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::character::perception::KnownTargets;
use crate::prelude::*;
use crate::tuning::{
    LONE_TURN_REST, MAX_ATTACKERS, TURN_DISTANCE, TURN_GAP, TURN_REST, TURN_TIMEOUT,
};

/// A melee enemy that waits for an [`AttackTurn`] before it swings.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(in crate::character) struct TakesTurns {
    /// Game time from which it may be given the next turn.
    ready_at: f32,
}

/// Leave to go in and swing at the target.
#[derive(Component, Clone, Copy, Debug)]
pub(in crate::character) struct AttackTurn {
    ends_at: f32,
}

/// An enemy that could go next.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    enemy: Entity,
    distance: f32,
    seconds_ready: f32,
}

/// How many world units of distance each second of waiting makes up for, so the closest enemy
/// doesn't take every turn.
const PATIENCE: f32 = 45.0;

/// Who goes in next on one target, if anyone may: the closest, with a bonus for having waited.
fn pick_next(attackers: usize, seconds_since_last: f32, waiting: &[Waiting]) -> Option<Entity> {
    if attackers >= MAX_ATTACKERS || seconds_since_last < TURN_GAP {
        return None;
    }
    let cost = |waiting: &Waiting| waiting.distance - waiting.seconds_ready * PATIENCE;
    waiting
        .iter()
        .filter(|waiting| waiting.distance <= TURN_DISTANCE)
        .min_by(|first, second| cost(first).total_cmp(&cost(second)))
        .map(|waiting| waiting.enemy)
}

/// The enemies fighting one target this frame.
#[derive(Default)]
struct Engagement {
    enemies: usize,
    attackers: usize,
    waiting: Vec<Waiting>,
}

pub(super) fn hand_out_turns(
    time: Res<Time<Virtual>>,
    mut commands: Commands,
    known_targets: KnownTargets,
    mut fighters: Query<(
        Entity,
        &mut TakesTurns,
        Option<&AttackTurn>,
        Has<Swing>,
        InterruptionState,
    )>,
    mut last_turn_at: Local<HashMap<Entity, f32>>,
) {
    let now = time.elapsed_secs();
    let mut engagements: HashMap<Entity, Engagement> = HashMap::default();
    for (enemy, mut takes_turns, turn, is_swinging, interruption) in &mut fighters {
        let Some(target) = known_targets.target(enemy) else {
            if turn.is_some() {
                commands.entity(enemy).try_remove::<AttackTurn>();
            }
            continue;
        };
        let engagement = engagements.entry(target.subject()).or_default();
        engagement.enemies += 1;
        match turn {
            Some(turn) if is_swinging || now < turn.ends_at => engagement.attackers += 1,
            Some(_) => {
                commands.entity(enemy).try_remove::<AttackTurn>();
                takes_turns.ready_at = now + TURN_GAP;
            }
            None if now >= takes_turns.ready_at && !interruption.is_interrupted() => {
                engagement.waiting.push(Waiting {
                    enemy,
                    distance: target.distance(),
                    seconds_ready: now - takes_turns.ready_at,
                });
            }
            None => {}
        }
    }

    last_turn_at.retain(|target, _| engagements.contains_key(target));
    for (target, engagement) in engagements {
        let since_last = last_turn_at
            .get(&target)
            .map_or(f32::INFINITY, |last| now - last);
        if let Some(enemy) = pick_next(engagement.attackers, since_last, &engagement.waiting) {
            last_turn_at.insert(target, now);
            commands.entity(enemy).insert(AttackTurn {
                ends_at: now + TURN_TIMEOUT,
            });
        }
    }
}

/// Ends an enemy's turn with its swing, however that ended, and has it hold back a while: longer
/// in a pack, where others go next.
pub(super) fn on_swing_finished_end_turn(
    finished: On<ActionFinished>,
    time: Res<Time<Virtual>>,
    mut commands: Commands,
    attacks: Query<(), With<Attack>>,
    mut fighters: Query<(&mut TakesTurns, Has<AttackTurn>)>,
    turn_takers: Query<Entity, With<TakesTurns>>,
    known_targets: KnownTargets,
) {
    let enemy = finished.holder;
    if !attacks.contains(finished.source) {
        return;
    }
    let Ok((mut takes_turns, true)) = fighters.get_mut(enemy) else {
        return;
    };
    let is_alone = known_targets.target(enemy).is_none_or(|target| {
        !turn_takers.iter().any(|other| {
            other != enemy
                && known_targets
                    .target(other)
                    .is_some_and(|others_target| others_target.subject() == target.subject())
        })
    });
    let rest = if is_alone { LONE_TURN_REST } else { TURN_REST };
    takes_turns.ready_at = time.elapsed_secs() + rest.pick_random_value();
    commands.entity(enemy).try_remove::<AttackTurn>();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting(index: u32, distance: f32, seconds_ready: f32) -> Waiting {
        Waiting {
            enemy: Entity::from_raw_u32(index).expect("small indices are valid"),
            distance,
            seconds_ready,
        }
    }

    #[test]
    fn at_most_two_attack_at_once() {
        let pack = [waiting(1, 60.0, 0.0), waiting(2, 80.0, 0.0)];
        assert!(pick_next(0, 9.0, &pack).is_some(), "nobody is attacking");
        assert!(pick_next(1, 9.0, &pack).is_some(), "one may join another");
        assert!(pick_next(2, 9.0, &pack).is_none(), "two is a full turn");
    }

    #[test]
    fn turns_are_spaced_so_blades_do_not_fall_together() {
        let pack = [waiting(1, 60.0, 0.0)];
        assert!(pick_next(1, TURN_GAP * 0.5, &pack).is_none(), "too soon");
        assert!(pick_next(1, TURN_GAP * 1.1, &pack).is_some(), "spaced out");
    }

    #[test]
    fn the_closest_goes_first_until_another_has_waited_longer() {
        let (near, far) = (waiting(1, 60.0, 0.0), waiting(2, 100.0, 0.0));
        assert_eq!(pick_next(0, 9.0, &[far, near]), Some(near.enemy), "closest");
        let patient = waiting(2, 100.0, 1.0);
        assert_eq!(
            pick_next(0, 9.0, &[patient, near]),
            Some(patient.enemy),
            "a second of waiting beats 40 units"
        );
    }

    #[test]
    fn an_enemy_across_the_clearing_gets_no_turn() {
        let far = [waiting(1, TURN_DISTANCE + 1.0, 60.0)];
        assert!(pick_next(0, 9.0, &far).is_none(), "nobody is close enough");
    }
}
