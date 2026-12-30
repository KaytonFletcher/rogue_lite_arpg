use std::time::Duration;

use avian2d::prelude::*;
use bevy::ecs::query::QueryData;
use bevy::prelude::*;

use super::corpse::BodyCollider;
use super::enemy::Haul;
use crate::prelude::*;

/// Fraction of its intended speed below which a character counts as blocked.
const BLOCKED_SPEED_FRACTION: f32 = 0.3;
/// Seconds a knockback shove lasts: a snap back that skids to a halt.
const KNOCKBACK_SECONDS: f32 = 0.24;

/// A shove from a hit, which also staggers the character for its first moments: a staggered
/// character can't walk and is interrupted; see [`InterruptionState`].
#[derive(Component, Clone, Debug)]
pub struct KnockedBack {
    initial_velocity: Vec2,
    timer: Timer,
    stagger: Timer,
}

impl KnockedBack {
    /// Shoves `distance` world units along `direction` over [`KNOCKBACK_SECONDS`], and staggers for
    /// `stagger` seconds.
    pub fn new(direction: Vec2, distance: f32, stagger: f32) -> Self {
        // Fading with the square of the time left covers a third of the starting speed times the
        // duration.
        let initial_speed = 3.0 * distance / KNOCKBACK_SECONDS;
        Self {
            initial_velocity: direction.normalize_or_zero() * initial_speed,
            timer: Timer::from_seconds(KNOCKBACK_SECONDS, TimerMode::Once),
            stagger: Timer::from_seconds(stagger.max(0.0), TimerMode::Once),
        }
    }

    /// See [`KnockedBack`].
    pub fn is_staggered(&self) -> bool {
        self.stagger.elapsed() < self.stagger.duration()
    }

    /// Advances the shove by `delta` and returns its velocity, or `None` once it has faded and the
    /// stagger is over.
    fn tick_and_compute_velocity(&mut self, delta: Duration) -> Option<Vec2> {
        self.timer.tick(delta);
        self.stagger.tick(delta);
        if self.timer.is_finished() && !self.is_staggered() {
            return None;
        }
        Some(self.velocity())
    }

    /// How fast the shove still goes, and where to.
    pub fn velocity(&self) -> Vec2 {
        self.initial_velocity * self.timer.fraction_remaining().powi(2)
    }
}

/// Whether a character is interrupted: staggered by a hit, stunned, defeated, still [`Rising`],
/// busy with a [`Haul`] or [`Grounded`].
/// An interrupted character can't start using an item or ability, and loses any use or finite
/// motion in progress.
#[derive(QueryData)]
pub struct InterruptionState {
    health: &'static Health,
    stat_multipliers: &'static StatMultipliers,
    knocked_back: Option<&'static KnockedBack>,
    is_rising: Has<Rising>,
    is_hauling: Has<Haul>,
    is_grounded: Has<Grounded>,
}

impl InterruptionStateItem<'_, '_> {
    /// See [`InterruptionState`].
    pub fn is_interrupted(&self) -> bool {
        self.knocked_back.is_some_and(KnockedBack::is_staggered)
            || self.health.is_dead()
            || self.stat_multipliers.is_stunned()
            || self.is_rising
            || self.is_hauling
            || self.is_grounded
    }
}

/// Whether a character is blocked: its physics velocity is well below the velocity its
/// [`Kinematics`] intend. Never true while it stands still, is stunned or gets
/// up.
#[derive(QueryData)]
pub(super) struct BlockedState {
    kinematics: &'static Kinematics,
    stat_multipliers: &'static StatMultipliers,
    linear_velocity: &'static LinearVelocity,
    is_rising: Has<Rising>,
}

impl BlockedStateItem<'_, '_> {
    /// See [`BlockedState`].
    pub fn is_blocked(&self) -> bool {
        let intended_velocity = self.kinematics.velocity(self.stat_multipliers.speed);
        let intended_speed_squared = intended_velocity.length_squared();
        !self.is_rising
            && intended_speed_squared > 1.0
            && self.linear_velocity.dot(intended_velocity)
                < BLOCKED_SPEED_FRACTION * intended_speed_squared
    }
}

/// A character's intended movement: a heading and a multiple of `max_speed`, with no
/// acceleration. Player input and AI steering write it; [`kinematics_to_velocity`] scales it by
/// the character's [`StatMultipliers`] speed and passes it to physics.
#[derive(Component, Clone)]
#[require(FacingDirection, StatMultipliers)]
pub struct Kinematics {
    pub direction: Vec2,
    pub max_speed: f32,
    speed_multiplier: f32,
}

impl Kinematics {
    pub fn new(max_speed: f32) -> Self {
        Self {
            max_speed,
            speed_multiplier: 0.0,
            direction: Vec2::ZERO,
        }
    }

    /// Moves along `direction` at `speed_multiplier` times max speed: below
    /// `1.0` for unhurried movement like wandering, above it for bursts.
    pub fn move_in_direction(&mut self, direction: Vec2, speed_multiplier: f32) {
        self.direction = direction;
        self.speed_multiplier = speed_multiplier.max(0.0);
    }

    /// Stops in place. `direction` keeps the last heading, which steering
    /// reads to continue the way the character was going.
    pub fn stop_moving(&mut self) {
        self.speed_multiplier = 0.0;
    }

    /// Already fully stopped: lets per-frame drivers skip a no-op write that
    /// would mark `Changed<Kinematics>` and defeat downstream filters.
    pub fn is_idle(&self) -> bool {
        self.speed_multiplier == 0.0
    }

    /// Velocity at `stat_speed` times this movement, so a stunned character reports zero. An
    /// over-long `direction` counts as unit length.
    pub fn velocity(&self, stat_speed: f32) -> Vec2 {
        self.direction.clamp_length_max(1.0) * self.max_speed * self.speed_multiplier * stat_speed
    }
}

impl Default for Kinematics {
    fn default() -> Self {
        Self::new(10.0)
    }
}

/// Converts [`Kinematics`] into avian's `LinearVelocity`, along with what a fight adds: no walking
/// while staggered, [`Rising`] or [`Tending`], slow footwork and a step forward during a [`Swing`],
/// the dash of a [`Dodge`], and any [`KnockedBack`] shove. A dodge ends here too.
pub(super) fn kinematics_to_velocity(
    time: Res<Time>,
    mut commands: Commands,
    mut query: Query<(
        Entity,
        &Kinematics,
        &StatMultipliers,
        &mut LinearVelocity,
        Option<&mut KnockedBack>,
        Option<&mut Swing>,
        Option<&mut Dodge>,
        Has<Rising>,
        &Transform,
        (Option<&Tending>, Option<&Haul>),
    )>,
) {
    let delta_secs = time.delta_secs();
    for (
        entity,
        kinematics,
        stat_multipliers,
        mut velocity,
        knocked_back,
        swing,
        dodge,
        is_rising,
        transform,
        (tending, haul),
    ) in &mut query
    {
        let mut walking_velocity = if is_rising {
            Vec2::ZERO
        } else if let Some(tending) = tending {
            tending.velocity(transform.translation.xy(), delta_secs)
        } else if stat_multipliers.is_stunned() {
            Vec2::ZERO
        } else if let Some(haul) = haul {
            haul.velocity(transform.translation.xy(), delta_secs)
        } else {
            kinematics.velocity(stat_multipliers.speed)
        };
        let mut step_velocity = Vec2::ZERO;
        if let Some(mut swing) = swing {
            if !swing.movement_may_cancel() {
                walking_velocity *= swing.spec.move_scale;
            }
            if delta_secs > 0.0 {
                step_velocity = swing.take_step() / delta_secs;
            }
        }
        if let Some(mut dodge) = dodge {
            let is_landing = dodge.is_landing();
            let dash_velocity = dodge.advance(delta_secs);
            // He comes out of the landing at a walk rather than from a standstill.
            if !is_landing || dash_velocity.length() > walking_velocity.length() {
                walking_velocity = dash_velocity;
            }
            let walks_off = dodge.may_be_cut_short() && !kinematics.is_idle();
            let is_staggered = knocked_back
                .as_deref()
                .is_some_and(KnockedBack::is_staggered);
            if dodge.is_over() || walks_off || is_staggered {
                commands.entity(entity).try_remove::<Dodge>();
            }
        }
        let mut shove_velocity = Vec2::ZERO;
        if let Some(mut knocked_back) = knocked_back {
            if knocked_back.is_staggered() {
                walking_velocity = Vec2::ZERO;
            }
            match knocked_back.tick_and_compute_velocity(time.delta()) {
                Some(velocity) => shove_velocity = velocity,
                None => {
                    commands.entity(entity).try_remove::<KnockedBack>();
                }
            }
        }
        velocity.0 = walking_velocity + step_velocity + shove_velocity;
    }
}

/// The direction a character faces and aims are not tied to each other in this game.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FacingDirection {
    Up,
    #[default]
    Down,
    Left,
    Right,
}

impl FacingDirection {
    /// Position in per-direction tables and sheet rows: down, right, up, left.
    pub const fn index(self) -> usize {
        match self {
            Self::Down => 0,
            Self::Right => 1,
            Self::Up => 2,
            Self::Left => 3,
        }
    }

    /// Which way someone looking this way looks after turning toward `direction`: on as before
    /// until it is clearly nearer another side. Going slantwise is nearest to two sides at once,
    /// and the character would turn to and fro between them.
    pub fn settled_toward(self, direction: Vec2) -> Self {
        /// The cosine of 55 degrees, ten more than halfway to the next side.
        const HOLDS: f32 = 0.574;
        match direction.try_normalize() {
            Some(way) if way.dot(self.to_vec2()) < HOLDS => Self::from_nearest_axis(way),
            _ => self,
        }
    }

    /// The direction whose quarter of the circle `direction` falls in; [`Self::Down`] for zero.
    pub fn from_nearest_axis(direction: Vec2) -> Self {
        if direction.x.abs() > direction.y.abs() {
            if direction.x > 0.0 {
                Self::Right
            } else {
                Self::Left
            }
        } else if direction.y > 0.0 {
            Self::Up
        } else {
            Self::Down
        }
    }

    pub fn to_vec2(self) -> Vec2 {
        match self {
            Self::Up => Vec2::new(0.0, 1.0),
            Self::Down => Vec2::new(0.0, -1.0),
            Self::Left => Vec2::new(-1.0, 0.0),
            Self::Right => Vec2::new(1.0, 0.0),
        }
    }
}

/// Where an entity aims: a direction and how far along it (the cursor for the player, the target
/// for AI). This is decoupled from movement-facing direction.
#[derive(Component)]
pub struct Vision {
    pub aim_direction: Vec2,
    pub aim_distance: f32,
}

impl Default for Vision {
    fn default() -> Self {
        Self {
            aim_direction: Vec2::ZERO,
            // A holder that never aims still fires a sane distance away from itself.
            aim_distance: 100.0,
        }
    }
}

/// Circle collider at the character's feet that collides with the ground and obstacles.
pub(super) fn physical_collider() -> impl Scene {
    bsn! {
        BodyCollider
        Transform::from_xyz(0.0, CHARACTER_FEET_POS_OFFSET, 0.0)
        ~Collider::circle(10.0)
        ~{walking_layers()}
    }
}

/// What stops a character on its feet: other characters and anything solid.
pub(super) fn walking_layers() -> CollisionLayers {
    CollisionLayers::new(
        [GameCollisionLayer::Grounded],
        [
            GameCollisionLayer::Grounded,
            GameCollisionLayer::HighObstacle,
            GameCollisionLayer::LowObstacle,
        ],
    )
}

/// What stops a character slipping past others: only what is solid.
pub(super) fn slipping_layers() -> CollisionLayers {
    CollisionLayers::new(
        [GameCollisionLayer::Grounded],
        [
            GameCollisionLayer::HighObstacle,
            GameCollisionLayer::LowObstacle,
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn going_slantwise_doesnt_turn_to_and_fro() {
        let mut facing = FacingDirection::Right;
        for degrees in [44.0f32, 46.0, 43.0, 50.0, 47.0] {
            facing = facing.settled_toward(Vec2::from_angle(degrees.to_radians()));
            assert_eq!(facing, FacingDirection::Right, "at {degrees}");
        }
        facing = facing.settled_toward(Vec2::from_angle(1.2));
        assert_eq!(facing, FacingDirection::Up, "clearly up");
        assert_eq!(facing.settled_toward(Vec2::ZERO), facing, "nowhere to turn");
        assert_eq!(
            FacingDirection::Left.settled_toward(Vec2::ONE),
            FacingDirection::Up,
            "behind it, either side will do"
        );
    }
}
