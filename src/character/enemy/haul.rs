//! A Risen hauls his comrades up. While others have their turn he shambles to a body nobody has
//! tended, kneels over it as the knight does, and pulls it to its feet long before its time.
//!
//! ```text
//! choose_bodies ─▶ Haul ─▶ haul_bodies ─▶ Remains::hurry ─▶ remains.rs: it stands up
//! Haul ─┬▶ kinematics.rs walks him there and keeps him on his knees
//!       ├▶ animation.rs shows it
//!       └▶ a blow that breaks, or enough of any, ends it
//! ```

use bevy::prelude::*;

use super::pack::AttackTurn;
use super::remains::{Remains, Rising};
use super::spawn::EnemyKind;
use crate::prelude::*;
use crate::tuning::{
    CLASH_STAGGER, HAUL_BREAKS_AT, HAUL_COSTS, HAUL_GIVES_UP, HAUL_PULLS, HAUL_REACH, HAUL_REST,
    HAUL_WAITS, MOST_RISEN, RISEN_SPEED,
};

/// On his way to a body, or on his knees over it.
#[derive(Component, Clone, Debug)]
pub struct Haul {
    body: Entity,
    /// Where he kneels, his center, and which way he looks from there.
    place: Vec2,
    pub facing: FacingDirection,
    /// Seconds he has walked, and pulled.
    walked: f32,
    pulled: f32,
    hurt: f32,
}

/// When a Risen may do it again, in game time.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct HaulsAgain(f32);

/// Close enough to go down on his knees.
const THERE: f32 = 3.0;
/// How far beside the trunk he kneels.
const BESIDE: f32 = 17.0;
/// Seconds from one tug to the next, and of the quiet before the body stands.
const TUG_SECONDS: f32 = 0.45;
const QUIET_SECONDS: f32 = 0.26;

impl Haul {
    /// Whether he is there and pulls.
    pub fn is_pulling(&self) -> bool {
        self.pulled > 0.0
    }

    /// The velocity that takes him there, or keeps him there.
    pub fn velocity(&self, here: Vec2, delta_secs: f32) -> Vec2 {
        let way = self.place - here;
        if self.is_pulling() || delta_secs <= 0.0 {
            return Vec2::ZERO;
        }
        way.clamp_length_max(RISEN_SPEED * delta_secs) / delta_secs
    }

    /// The column of his getting up that shows it: on his knees, and half up with every tug.
    pub fn column(&self) -> usize {
        let is_quiet = self.pulled > HAUL_PULLS - QUIET_SECONDS;
        let tugs = (self.pulled / TUG_SECONDS).fract() > 0.68;
        if self.pulled < 0.14 {
            5
        } else if tugs && !is_quiet {
            4
        } else {
            3
        }
    }
}

/// Sends a Risen without a turn to the nearest body that has lain long enough.
pub(super) fn choose_bodies(
    time: Res<Time>,
    mut commands: Commands,
    risen: Query<
        (
            Entity,
            &EnemyKind,
            &Transform,
            Option<&HaulsAgain>,
            InterruptionState,
        ),
        (
            Without<Haul>,
            Without<AttackTurn>,
            Without<Swing>,
            Without<Corpse>,
        ),
    >,
    standing: Query<(&EnemyKind, &Health)>,
    hauls: Query<&Haul>,
    bodies: Query<(Entity, &Remains, &Corpse, &Transform)>,
) {
    let now = time.elapsed_secs();
    let up = standing
        .iter()
        .filter(|(kind, health)| **kind == EnemyKind::Risen && !health.is_dead())
        .count();
    if up >= MOST_RISEN || !hauls.is_empty() {
        return;
    }
    for (hauler, kind, transform, again, interruption) in &risen {
        let is_ready = again.is_none_or(|again| now >= again.0);
        if *kind != EnemyKind::Risen || !is_ready || interruption.is_interrupted() {
            continue;
        }
        let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
        let nearest = bodies
            .iter()
            .filter(|(_, remains, ..)| remains.age() > HAUL_WAITS && !remains.is_being_tended())
            .map(|(body, _, corpse, lies)| (body, lies.translation.xy() + corpse.trunk()))
            .filter(|(_, trunk)| trunk.distance(feet) < HAUL_REACH)
            .min_by(|(_, one), (_, other)| one.distance(feet).total_cmp(&other.distance(feet)));
        let Some((body, trunk)) = nearest else {
            continue;
        };
        let (side, facing) = if feet.x < trunk.x {
            (-BESIDE, FacingDirection::Right)
        } else {
            (BESIDE, FacingDirection::Left)
        };
        commands.entity(hauler).insert(Haul {
            body,
            place: trunk + Vec2::new(side, 4.0) - Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET),
            facing,
            walked: 0.0,
            pulled: 0.0,
            hurt: 0.0,
        });
        return;
    }
}

pub(super) fn haul_bodies(
    time: Res<Time>,
    mut commands: Commands,
    mut haulers: Query<
        (Entity, &mut Haul, &Transform, &mut Health, &StatMultipliers),
        Without<Corpse>,
    >,
    mut bodies: Query<&mut Remains>,
    others: Query<(&EnemyKind, &Health), Without<Haul>>,
) {
    let delta_secs = time.delta_secs();
    let others_up = others
        .iter()
        .filter(|(kind, health)| **kind == EnemyKind::Risen && !health.is_dead())
        .count();
    for (hauler, mut haul, transform, mut health, stat_multipliers) in &mut haulers {
        if stat_multipliers.is_stunned() {
            continue;
        }
        let mut end = || {
            commands
                .entity(hauler)
                .try_remove::<Haul>()
                .try_insert(HaulsAgain(time.elapsed_secs() + HAUL_REST));
        };
        let Ok(mut remains) = bodies.get_mut(haul.body) else {
            end();
            continue;
        };
        // Another may have stood up meanwhile.
        let is_crowded = others_up + 1 >= MOST_RISEN;
        if remains.is_being_tended() || haul.walked > HAUL_GIVES_UP || is_crowded {
            end();
            continue;
        }
        if !haul.is_pulling() && haul.place.distance(transform.translation.xy()) > THERE {
            haul.walked += delta_secs;
            continue;
        }
        haul.pulled += delta_secs;
        remains.is_hauled(haul.pulled / HAUL_PULLS);
        if haul.pulled >= HAUL_PULLS {
            // What the other one stands up with comes out of him.
            health.hp = (health.hp - HAUL_COSTS).max(1.0);
            end();
        }
    }
}

/// A hard blow throws him off it, and so do enough of any.
pub(super) fn on_hurt_let_go(
    hurt: On<DamageDealt>,
    time: Res<Time>,
    mut commands: Commands,
    mut haulers: Query<&mut Haul>,
    mut bodies: Query<&mut Remains>,
) {
    let Ok(mut haul) = haulers.get_mut(hurt.entity) else {
        return;
    };
    haul.hurt += hurt.damage;
    let breaks = hurt.impact.is_some_and(|impact| impact.breaks);
    if haul.hurt < HAUL_BREAKS_AT && !breaks {
        return;
    }
    if let Ok(mut remains) = bodies.get_mut(haul.body) {
        remains.set_back(2.0);
    }
    commands
        .entity(hurt.entity)
        .try_remove::<Haul>()
        .try_insert((
            HaulsAgain(time.elapsed_secs() + HAUL_REST),
            KnockedBack::new(hurt.direction.unwrap_or_default(), 14.0, CLASH_STAGGER),
        ));
}

/// Whoever stands up or falls has nothing more to haul.
pub(super) fn on_defeated_let_go(defeated: On<Defeated>, mut commands: Commands) {
    commands
        .entity(defeated.entity)
        .try_remove::<(Haul, Rising)>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_walks_there_and_then_stays_on_his_knees() {
        let step = 1.0 / 64.0;
        let mut haul = Haul {
            body: Entity::PLACEHOLDER,
            place: Vec2::new(40.0, 0.0),
            facing: FacingDirection::Right,
            walked: 0.0,
            pulled: 0.0,
            hurt: 0.0,
        };
        let mut here = Vec2::ZERO;
        for _ in 0..64 {
            here += haul.velocity(here, step) * step;
        }
        assert!(here.distance(haul.place) < 0.1, "there, {here}");
        haul.pulled = 0.5;
        assert_eq!(haul.velocity(Vec2::ZERO, step), Vec2::ZERO);
        haul.pulled = HAUL_PULLS - 0.1;
        assert_eq!(haul.column(), 3, "dead still at the end");
    }
}
