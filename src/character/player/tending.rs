//! Tending: the player kneels by someone fallen and gives back what holds him, so that he stays
//! down.
//!
//! ```text
//! interact held ─▶ WantsToTend ─▶ kneel_down ─▶ Tending ─▶ tend ─┬▶ Remains::breathe
//!                                                                 └▶ (the last breath) GivenRest
//! Tending ─┬▶ kinematics.rs takes him to the body's side and keeps him there
//!          ├▶ animation.rs shows it
//!          └▶ a blow, a dodge, a swing or letting go ends it
//! ```
//!
//! It goes breath by breath. Whole ones count for good, on [`Remains`]; the one that is interrupted
//! is lost, so there is always a good moment to stop.

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use super::input::BufferedAttack;
use super::interact::PlayerInteractionInput;
use crate::character::enemy::GivenRest;
use crate::character::perception::KnownTargets;
use crate::prelude::*;
use crate::tuning::{
    BREATH_SECONDS, FIGHT_RANGE, KNEEL_SECONDS, KNEELS_AGAIN, RELEASE_CALMS, RELEASE_RANGE,
    RELEASE_SHOVE, RELEASE_STAGGER, REST_FOR_ALL, RISING, TEND_BREATHS, TEND_HEALTH, TEND_MANA,
    TEND_REACH, TEND_SIDE,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            kneel_down.in_set(InGameSystems::PlayerInput),
            tend.in_set(SimulationSystems::Upkeep),
        ),
    )
    .add_observer(on_interact_pressed)
    .add_observer(on_interact_released)
    .add_observer(on_hurt_lose_the_breath)
    .add_observer(on_dodge_get_up)
    .add_observer(on_swing_get_up);
}

/// Interact is held.
#[derive(Component, Clone, Copy, Debug)]
struct WantsToTend;

/// When he last came up off his knees with a blow, in game time.
#[derive(Component, Clone, Copy, Debug)]
struct CameUpSwinging(f32);

/// On his knees by a body.
#[derive(Component, Clone, Debug)]
pub struct Tending {
    pub body: Entity,
    /// Where he kneels, and which way he looks from there.
    place: Vec2,
    pub facing: FacingDirection,
    elapsed: f32,
    /// How much of the running breath is over, in seconds.
    breath: f32,
    /// Seconds he has stayed there once it was done.
    stays: Option<f32>,
}

/// Seconds he stays on his knees after the last breath, with nothing moving.
const QUIET_SECONDS: f32 = 0.45;

impl Tending {
    /// Kneels on the side of the trunk that `from` is on.
    fn new(body: Entity, trunk: Vec2, from: Vec2) -> Self {
        let (side, facing) = if from.x < trunk.x {
            (-1.0, FacingDirection::Right)
        } else {
            (1.0, FacingDirection::Left)
        };
        // A little farther up the map than the body, which lies in front of his knees.
        let feet = trunk + Vec2::new(side * TEND_SIDE, 4.0);
        Self {
            body,
            place: feet - Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET),
            facing,
            elapsed: 0.0,
            breath: 0.0,
            stays: None,
        }
    }

    /// The velocity that takes him from `here` to the body's side as he goes down.
    pub fn velocity(&self, here: Vec2, delta_secs: f32) -> Vec2 {
        let left = (KNEEL_SECONDS - self.elapsed).max(delta_secs);
        (self.place - here) / left
    }

    /// The frame on screen: going down, hands on him, and pressing as each breath begins.
    pub fn frame(&self) -> usize {
        if self.elapsed < KNEEL_SECONDS {
            0
        } else if self.stays.is_none() && self.breath < BREATH_SECONDS * 0.45 {
            2
        } else {
            1
        }
    }

    /// Goes on by `delta_secs`; whether a breath is over with that.
    fn breathe(&mut self, delta_secs: f32) -> bool {
        self.elapsed += delta_secs;
        if self.elapsed < KNEEL_SECONDS {
            return false;
        }
        self.breath += delta_secs;
        let is_over = self.breath >= BREATH_SECONDS;
        if is_over {
            self.breath -= BREATH_SECONDS;
        }
        is_over
    }

    /// Whether the last breath is given.
    pub fn is_done(&self) -> bool {
        self.stays.is_some()
    }

    /// The share of the running breath that is over.
    pub fn breath(&self) -> f32 {
        (self.breath / BREATH_SECONDS).min(1.0)
    }
}

fn on_interact_pressed(press: On<Start<PlayerInteractionInput>>, mut commands: Commands) {
    commands.entity(press.context).try_insert(WantsToTend);
}

fn on_interact_released(release: On<Complete<PlayerInteractionInput>>, mut commands: Commands) {
    commands
        .entity(release.context)
        .try_remove::<(WantsToTend, Tending)>();
}

/// Bodies that can still be given rest.
pub(super) type Fallen<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static Corpse,
        &'static Remains,
    ),
>;

/// The nearest body to `feet` that is close enough to tend, and where its trunk is.
pub(super) fn body_near(feet: Vec2, fallen: &Fallen) -> Option<(Entity, Vec2)> {
    fallen
        .iter()
        .filter(|(_, _, corpse, _)| corpse.has_landed())
        .map(|(body, transform, corpse, _)| (body, transform.translation.xy() + corpse.trunk()))
        .filter(|(_, trunk)| trunk.distance(feet) <= TEND_REACH)
        .min_by(|(_, one), (_, other)| one.distance(feet).total_cmp(&other.distance(feet)))
}

/// Kneels as soon as he can while interact is held: also straight out of a dodge, and by the next
/// body once one is at rest.
fn kneel_down(
    time: Res<Time>,
    mut commands: Commands,
    fallen: Fallen,
    players: Query<
        (
            Entity,
            &Transform,
            InterruptionState,
            Option<&CameUpSwinging>,
        ),
        (
            With<WantsToTend>,
            Without<Tending>,
            Without<Dodge>,
            Without<Swing>,
            Without<BufferedAttack>,
        ),
    >,
) {
    let now = time.elapsed_secs();
    for (player, transform, interruption, up_since) in &players {
        let is_just_up = up_since.is_some_and(|since| now < since.0 + KNEELS_AGAIN);
        if interruption.is_interrupted() || is_just_up {
            continue;
        }
        let here = transform.translation.xy();
        let feet = here + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
        if let Some((body, trunk)) = body_near(feet, &fallen) {
            commands
                .entity(player)
                .insert(Tending::new(body, trunk, feet));
        }
    }
}

/// Breathes, and gives rest with the last breath. That also throws back every enemy near, and
/// quiets the other fallen for a while; with nobody left to fight, it gives rest to all of them.
fn tend(
    time: Res<Time>,
    mut commands: Commands,
    mut players: Query<(Entity, &mut Tending, &Transform, &mut Mana)>,
    mut fallen: Query<(Entity, &Transform, &Corpse, &mut Remains)>,
    enemies: Query<(Entity, &Transform, &Health), With<Enemy>>,
    known_targets: KnownTargets,
    mut shake: ResMut<CameraShake>,
) {
    for (player, mut tending, transform, mut mana) in &mut players {
        if let Some(stays) = &mut tending.stays {
            *stays += time.delta_secs();
            if *stays > QUIET_SECONDS {
                commands.entity(player).try_remove::<Tending>();
            }
            continue;
        }
        let Ok((body, body_transform, corpse, mut remains)) = fallen.get_mut(tending.body) else {
            commands.entity(player).try_remove::<Tending>();
            continue;
        };
        remains.calm();
        if !tending.breathe(time.delta_secs()) {
            continue;
        }
        let breaths = remains.breathe();
        commands.trigger(Breathed {
            entity: body,
            breaths,
        });
        if breaths < TEND_BREATHS {
            continue;
        }
        let trunk = body_transform.translation.xy() + corpse.trunk();
        mana.give(TEND_MANA);
        commands.trigger(AttemptHeal {
            entity: player,
            amount: TEND_HEALTH,
        });
        tending.stays = Some(0.0);
        commands.trigger(GivenRest { entity: body });
        shake.start(2.0, 0.2);

        let here = transform.translation.xy();
        let mut is_fighting = false;
        for (enemy, enemy_transform, health) in &enemies {
            let away = enemy_transform.translation.xy() - here;
            if health.is_dead() {
                continue;
            }
            // Others farther off who haven't noticed him don't count.
            is_fighting |= away.length() < FIGHT_RANGE && known_targets.target(enemy).is_some();
            if away.length() <= RELEASE_RANGE {
                let shove = KnockedBack::new(away, RELEASE_SHOVE, RELEASE_STAGGER);
                commands.entity(enemy).try_insert(shove);
            }
        }
        for (other, other_transform, other_corpse, mut other_remains) in &mut fallen {
            let away = trunk.distance(other_transform.translation.xy() + other_corpse.trunk());
            if other == body {
                continue;
            }
            if !is_fighting && away <= REST_FOR_ALL {
                commands.trigger(GivenRest { entity: other });
            } else if away <= RELEASE_RANGE {
                other_remains.set_back(RELEASE_CALMS);
            }
        }
    }
}

/// A whole breath given to a body, and how many it has had.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct Breathed {
    pub entity: Entity,
    pub breaths: usize,
}

fn on_hurt_lose_the_breath(hurt: On<DamageDealt>, mut commands: Commands) {
    // Not from what only burns or drains.
    if hurt.impact.is_some() {
        commands.entity(hurt.entity).try_remove::<Tending>();
    }
}

/// A blow brings him to his feet, whatever it is.
fn on_swing_get_up(
    swing: On<Add<Swing>>,
    time: Res<Time>,
    mut commands: Commands,
    kneeling: Query<(), With<Tending>>,
    swings: Query<&Swing>,
) {
    let is_rising = swings
        .get(swing.entity)
        .is_ok_and(|swing| swing.blow == RISING);
    if kneeling.contains(swing.entity) || is_rising {
        commands
            .entity(swing.entity)
            .try_remove::<Tending>()
            .try_insert(CameUpSwinging(time.elapsed_secs()));
    }
}

fn on_dodge_get_up(dodge: On<Add<Dodge>>, mut commands: Commands) {
    commands.entity(dodge.entity).try_remove::<Tending>();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kneeling() -> Tending {
        Tending::new(Entity::PLACEHOLDER, Vec2::new(20.0, 0.0), Vec2::ZERO)
    }

    #[test]
    fn he_kneels_on_the_side_he_came_from_and_looks_at_the_body() {
        let tending = kneeling();
        assert_eq!(tending.facing, FacingDirection::Right);
        let step = 1.0 / 64.0;
        let mut here = Vec2::new(0.0, -CHARACTER_FEET_POS_OFFSET);
        let mut tending = tending;
        for _ in 0..12 {
            here += tending.velocity(here, step) * step;
            tending.breathe(step);
        }
        assert!((here - tending.place).length() < 0.5, "at its side, {here}");
    }

    #[test]
    fn it_takes_as_long_as_its_breaths() {
        let mut tending = kneeling();
        let (mut breaths, mut seconds) = (0, 0.0);
        while breaths < TEND_BREATHS {
            seconds += 0.01;
            breaths += usize::from(tending.breathe(0.01));
        }
        let expected = KNEEL_SECONDS + TEND_BREATHS as f32 * BREATH_SECONDS;
        assert!((seconds - expected).abs() < 0.05, "{seconds} s");
        assert!(expected < 1.6, "short enough for a fight");
    }
}
