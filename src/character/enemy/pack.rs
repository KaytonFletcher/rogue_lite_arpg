//! Melee enemies take turns: a pack circles its target while at most [`MAX_ATTACKERS`] of them go
//! in at a time.
//!
//! [`hand_out_turns`] gives an [`AttackTurn`] to one waiting enemy at a time. The brain reads it:
//! with a turn an enemy closes in and swings, without one it keeps its distance. A turn is good for
//! one swing, and runs out if the enemy never gets close.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::haul::Haul;
use crate::character::perception::KnownTargets;
use crate::interval::Interval;
use crate::prelude::*;
use crate::tuning::{
    ANSWER_DELAY, FLANK_BIAS, MAX_ATTACKERS, TURN_DISTANCE, TURN_GAP, TURN_GAP_KNEELING,
    TURN_TIMEOUT,
};

/// A melee enemy that waits for an [`AttackTurn`] before it swings.
#[derive(Component, Clone, Copy, Debug)]
pub(in crate::character) struct TakesTurns {
    /// Seconds it holds back after a turn.
    rest: Interval,
    /// Whether a blow cuts that rest down to [`ANSWER_DELAY`].
    answers_blows: bool,
    /// Game time from which it may be given the next turn.
    ready_at: f32,
}

impl TakesTurns {
    pub fn new(rest: Interval) -> Self {
        Self {
            rest,
            answers_blows: false,
            ready_at: 0.0,
        }
    }

    pub fn answering_blows(self) -> Self {
        Self {
            answers_blows: true,
            ..self
        }
    }
}

/// Leave to go in and start a swing at the target.
#[derive(Component, Clone, Copy, Debug)]
pub(in crate::character) struct AttackTurn {
    ends_at: f32,
}

/// An enemy that could go next.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    enemy: Entity,
    /// Where it stands, seen from the target.
    offset: Vec2,
    seconds_ready: f32,
}

/// How many world units of distance each second of waiting makes up for, so the closest enemy
/// doesn't take every turn.
const PATIENCE: f32 = 45.0;

/// The enemies fighting one target this frame.
#[derive(Default)]
struct Engagement {
    /// Where those going in stand, seen from the target.
    attackers: Vec<Vec2>,
    waiting: Vec<Waiting>,
}

impl Engagement {
    /// Who goes in next, if anyone may: the closest, with a bonus for having waited and for
    /// coming from another side than whoever is already going in.
    fn pick_next(&self, seconds_since_last: f32, is_kneeling: bool) -> Option<Entity> {
        // Someone on his knees has only one at a time to look out for.
        let (gap, most) = if is_kneeling {
            (TURN_GAP_KNEELING, 1)
        } else {
            (TURN_GAP, MAX_ATTACKERS)
        };
        let is_too_soon = !self.attackers.is_empty() && seconds_since_last < gap;
        if is_too_soon || self.attackers.len() >= most {
            return None;
        }
        let cost = |waiting: &Waiting| {
            let same_side: f32 = self
                .attackers
                .iter()
                .map(|attacker| {
                    attacker
                        .normalize_or_zero()
                        .dot(waiting.offset.normalize_or_zero())
                })
                .sum();
            waiting.offset.length() - waiting.seconds_ready * PATIENCE + same_side * FLANK_BIAS
        };
        self.waiting
            .iter()
            .filter(|waiting| waiting.offset.length() <= TURN_DISTANCE)
            .min_by(|first, second| cost(first).total_cmp(&cost(second)))
            .map(|waiting| waiting.enemy)
    }
}

pub(super) fn hand_out_turns(
    time: Res<Time<Virtual>>,
    mut commands: Commands,
    known_targets: KnownTargets,
    mut fighters: Query<(
        Entity,
        &Transform,
        &mut TakesTurns,
        Option<&AttackTurn>,
        Has<Swing>,
        InterruptionState,
        Has<Haul>,
    )>,
    kneeling: Query<(), With<Tending>>,
    mut last_turn_at: Local<HashMap<Entity, f32>>,
) {
    let now = time.elapsed_secs();
    let mut engagements: HashMap<Entity, Engagement> = HashMap::default();
    for (enemy, transform, mut takes_turns, turn, is_swinging, interruption, is_hauling) in
        &mut fighters
    {
        if is_hauling {
            continue;
        }
        let Some(target) = known_targets.target(enemy) else {
            if turn.is_some() {
                commands.entity(enemy).try_remove::<AttackTurn>();
            }
            continue;
        };
        let engagement = engagements.entry(target.subject()).or_default();
        let offset = transform.translation.xy() - target.believed_position();
        match turn {
            _ if is_swinging => engagement.attackers.push(offset),
            Some(turn) if now < turn.ends_at => engagement.attackers.push(offset),
            Some(_) => {
                commands.entity(enemy).try_remove::<AttackTurn>();
                takes_turns.ready_at = now + TURN_GAP;
            }
            None if now >= takes_turns.ready_at && !interruption.is_interrupted() => {
                engagement.waiting.push(Waiting {
                    enemy,
                    offset,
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
        if let Some(enemy) = engagement.pick_next(since_last, kneeling.contains(target)) {
            last_turn_at.insert(target, now);
            commands.entity(enemy).insert(AttackTurn {
                ends_at: now + TURN_TIMEOUT,
            });
        }
    }
}

/// The blows a melee enemy chooses from when it gets a turn.
#[derive(Component, Clone, Copy, Debug)]
pub(in crate::character) struct Choices {
    /// How often it goes for each, in the order of its [`FightingStyle`].
    pub chances: &'static [f32],
    /// The blow its first one may go on into, and how often it does.
    pub goes_on: Option<(usize, f32)>,
}

/// Which of `chances` a `roll` from 0 to 1 falls on.
fn choose(chances: &[f32], roll: f32) -> usize {
    let mut left = roll * chances.iter().sum::<f32>();
    for (blow, chance) in chances.iter().enumerate() {
        left -= chance;
        if left < 0.0 {
            return blow;
        }
    }
    0
}

/// Decides on a blow as soon as it is an enemy's turn, so that it comes as close as that one needs.
pub(super) fn on_turn_choose_blow(
    turn: On<Add<AttackTurn>>,
    time: Res<Time<Virtual>>,
    mut commands: Commands,
    mut fighters: Query<(&Choices, &FightingStyle, &mut Combo, Option<&Mainhand>)>,
) {
    let Ok((choices, style, mut combo, mainhand)) = fighters.get_mut(turn.entity) else {
        return;
    };
    let blow = choose(choices.chances, rand::random());
    combo.call(blow, time.elapsed_secs() + TURN_TIMEOUT + TURN_GAP);
    if let Some(mainhand) = mainhand {
        commands
            .entity(mainhand.get())
            .try_insert(Reach(style.0[blow].engage_distance));
    }
}

/// Soldiers who see a comrade fall this near hesitate that long: a moment to breathe after each
/// kill.
const SEES_WITHIN: f32 = 120.0;
const HESITATES: f32 = 0.7;

pub(super) fn on_comrade_fell(
    defeated: On<Defeated>,
    time: Res<Time<Virtual>>,
    fallen: Query<(&Transform, &EnemyKind)>,
    mut fighters: Query<(&Transform, &EnemyKind, &mut TakesTurns), Without<Swing>>,
) {
    let Ok((place, EnemyKind::Warrior)) = fallen.get(defeated.entity) else {
        return;
    };
    let until = time.elapsed_secs() + HESITATES;
    for (transform, kind, mut takes_turns) in &mut fighters {
        let away = transform.translation.distance(place.translation);
        if *kind == EnemyKind::Warrior && away < SEES_WITHIN {
            takes_turns.ready_at = takes_turns.ready_at.max(until);
        }
    }
}

/// Uses up an enemy's turn when it swings. At the end of the swing would be too late: the brain
/// decides what comes next in the same moment.
pub(super) fn on_swing_started_use_turn(started: On<Add<Swing>>, mut commands: Commands) {
    commands.entity(started.entity).try_remove::<AttackTurn>();
}

/// Has some first blows go on into another, more often from the badly hurt.
pub(super) fn on_swing_started_go_on(
    started: On<Add<Swing>>,
    mut commands: Commands,
    fighters: Query<(&Swing, &Choices, &FightingStyle, &Health)>,
) {
    let Ok((swing, choices, style, health)) = fighters.get(started.entity) else {
        return;
    };
    let Some((blow, chance)) = choices.goes_on.filter(|_| swing.blow == 0) else {
        return;
    };
    let spec = &style.0[blow];
    let is_badly_hurt = health.fraction().is_some_and(|left| left < 0.5);
    let chance = if is_badly_hurt { 2.0 * chance } else { chance };
    if rand::random::<f32>() < chance {
        let entity = started.entity;
        commands.queue(move |world: &mut World| {
            if let Some(mut swing) = world.get_mut::<Swing>(entity) {
                swing.go_on_into(spec, blow);
            }
        });
    }
}

/// Has an enemy hold back a while after its swing. One knocked out of it answers the blow.
pub(super) fn on_swing_finished_rest(
    finished: On<ActionFinished>,
    time: Res<Time<Virtual>>,
    attacks: Query<(), With<Attack>>,
    mut fighters: Query<(&mut TakesTurns, InterruptionState)>,
) {
    if !attacks.contains(finished.source) {
        return;
    }
    let Ok((mut takes_turns, interruption)) = fighters.get_mut(finished.holder) else {
        return;
    };
    let rest = if takes_turns.answers_blows && interruption.is_interrupted() {
        ANSWER_DELAY
    } else {
        takes_turns.rest.pick_random_value()
    };
    takes_turns.ready_at = time.elapsed_secs() + rest;
}

/// Lets an enemy that is hurt while it holds back answer soon.
pub(super) fn on_hurt_cut_rest_short(
    hurt: On<DamageDealt>,
    time: Res<Time<Virtual>>,
    mut fighters: Query<&mut TakesTurns>,
) {
    if let Ok(mut takes_turns) = fighters.get_mut(hurt.entity)
        && takes_turns.answers_blows
    {
        let answers_at = time.elapsed_secs() + ANSWER_DELAY;
        takes_turns.ready_at = takes_turns.ready_at.min(answers_at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting(index: u32, offset: Vec2, seconds_ready: f32) -> Waiting {
        Waiting {
            enemy: Entity::from_raw_u32(index).expect("small indices are valid"),
            offset,
            seconds_ready,
        }
    }

    /// Who goes in next, long after the last one, with `attackers` going in from the right.
    fn next(attackers: usize, waiting: &[Waiting]) -> Option<Entity> {
        next_after(9.0, attackers, waiting)
    }

    fn next_after(seconds: f32, attackers: usize, waiting: &[Waiting]) -> Option<Entity> {
        let engagement = Engagement {
            attackers: vec![Vec2::X * 40.0; attackers],
            waiting: waiting.to_vec(),
        };
        engagement.pick_next(seconds, false)
    }

    #[test]
    fn a_roll_falls_on_each_choice_as_often_as_it_should() {
        let chances = [0.6, 0.4, 0.0];
        assert_eq!(choose(&chances, 0.0), 0);
        assert_eq!(choose(&chances, 0.59), 0);
        assert_eq!(choose(&chances, 0.61), 1);
        assert_eq!(choose(&chances, 0.999), 1, "never the third");
    }

    #[test]
    fn at_most_two_attack_at_once() {
        let pack = [waiting(1, Vec2::X * 60.0, 0.0)];
        assert!(next(0, &pack).is_some(), "nobody is attacking");
        assert!(next(1, &pack).is_some(), "one may join another");
        assert!(next(2, &pack).is_none(), "two is a full turn");
    }

    #[test]
    fn turns_are_spaced_so_blades_do_not_fall_together() {
        let pack = [waiting(1, Vec2::X * 60.0, 0.0)];
        assert!(next_after(TURN_GAP * 0.5, 1, &pack).is_none(), "too soon");
        assert!(next_after(TURN_GAP * 1.1, 1, &pack).is_some(), "spaced out");
        assert!(next_after(0.0, 0, &pack).is_some(), "nobody to wait for");
    }

    #[test]
    fn the_closest_goes_first_until_another_has_waited_longer() {
        let (near, far) = (Vec2::X * 60.0, Vec2::X * 100.0);
        let pack = [waiting(2, far, 0.0), waiting(1, near, 0.0)];
        assert_eq!(next(0, &pack), Some(pack[1].enemy), "closest");
        let pack = [waiting(2, far, 1.0), waiting(1, near, 0.0)];
        assert_eq!(
            next(0, &pack),
            Some(pack[0].enemy),
            "a second beats 40 units"
        );
    }

    #[test]
    fn the_second_attacker_comes_from_the_other_side() {
        let pack = [
            waiting(1, Vec2::X * 70.0, 0.0),
            waiting(2, Vec2::NEG_X * 90.0, 0.0),
        ];
        assert_eq!(next(0, &pack), Some(pack[0].enemy), "closest");
        assert_eq!(next(1, &pack), Some(pack[1].enemy), "from behind");
    }

    #[test]
    fn an_enemy_across_the_clearing_gets_no_turn() {
        let far = [waiting(1, Vec2::X * (TURN_DISTANCE + 1.0), 60.0)];
        assert!(next(0, &far).is_none(), "nobody is close enough");
    }
}
