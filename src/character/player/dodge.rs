//! The player's dodge: a short dash, low over the ground, that slips through a blow.
//!
//! ```text
//! DodgeInput ─▶ Footwork (keeps the press for a moment) ─▶ start_dodges ─▶ Dodge
//! Dodge ─┬▶ kinematics.rs moves him and ends it
//!        ├▶ damage.rs lets no blow land
//!        └▶ animation.rs, vfx/dust.rs show it
//! ```
//!
//! Like a [`Swing`], a [`Dodge`] is the only clock of its move: distance, safety, frame and dust
//! all come from it.

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use super::input::{BufferedAttack, end_swing_for_the_next};
use crate::character::BodyCollider;
use crate::character::kinematics::{slipping_layers, walking_layers};
use crate::prelude::*;
use crate::tuning::{
    DODGE_BUFFER_SECONDS, DODGE_DISTANCE, DODGE_FRAMES, DODGE_REST, DODGE_RISES, DODGE_SAFE_SECONDS,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        start_dodges
            .in_set(InGameSystems::PlayerInput)
            .before(end_swing_for_the_next),
    )
    .add_observer(on_dodge_input)
    .add_observer(on_dodge_started)
    .add_observer(on_dodge_over);
}

/// How sharply the dash starts and dies down; 1 would be an even speed.
const DASH_CURVE: f32 = 1.6;

/// A dodge in progress.
#[derive(Component, Clone, Debug)]
pub struct Dodge {
    direction: Vec2,
    elapsed: f32,
    has_evaded: bool,
}

impl Dodge {
    pub fn new(direction: Vec2) -> Self {
        Self {
            direction: direction.normalize_or_zero(),
            elapsed: 0.0,
            has_evaded: false,
        }
    }

    /// Notes that a blow has missed him, and returns whether it is the first.
    pub fn slips_past(&mut self) -> bool {
        !std::mem::replace(&mut self.has_evaded, true)
    }

    pub fn direction(&self) -> Vec2 {
        self.direction
    }

    /// The way he is drawn: from the side unless he goes almost straight up or down.
    pub fn facing(&self) -> FacingDirection {
        let steepness = Vec2::new(1.0, 0.5);
        FacingDirection::from_nearest_axis(self.direction * steepness)
    }

    fn start_of(frame: usize) -> f32 {
        DODGE_FRAMES[..frame].iter().sum()
    }

    /// The frame on screen, the last one once the dodge is over.
    pub fn frame(&self) -> usize {
        (1..DODGE_FRAMES.len())
            .rev()
            .find(|&frame| self.elapsed >= Self::start_of(frame))
            .unwrap_or(0)
    }

    pub fn is_over(&self) -> bool {
        self.elapsed >= Self::start_of(DODGE_FRAMES.len())
    }

    /// Whether every blow misses.
    pub fn is_untouchable(&self) -> bool {
        self.elapsed < DODGE_SAFE_SECONDS
    }

    /// Whether the dash is dying down.
    pub fn is_landing(&self) -> bool {
        self.frame() + 1 >= DODGE_RISES
    }

    /// Whether he is back on his feet, so walking or a swing may cut the rest short.
    pub fn may_be_cut_short(&self) -> bool {
        self.frame() >= DODGE_RISES
    }

    /// Ground covered so far.
    fn covered(&self) -> f32 {
        let left = 1.0 - (self.elapsed / Self::start_of(DODGE_RISES)).min(1.0);
        DODGE_DISTANCE * (1.0 - left.powf(DASH_CURVE))
    }

    /// Goes on by `delta_secs` and returns the velocity that keeps up with it.
    pub fn advance(&mut self, delta_secs: f32) -> Vec2 {
        let before = self.covered();
        self.elapsed += delta_secs;
        if delta_secs > 0.0 {
            self.direction * (self.covered() - before) / delta_secs
        } else {
            Vec2::ZERO
        }
    }
}

/// When the player last asked for a dodge, and when he can do the next. Both are game times.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Footwork {
    wanted_until: f32,
    ready_at: f32,
}

#[derive(InputAction)]
#[action_output(bool)]
pub(super) struct DodgeInput;

fn on_dodge_input(
    press: On<Start<DodgeInput>>,
    time: Res<Time<Virtual>>,
    mut players: Query<&mut Footwork>,
) {
    if let Ok(mut footwork) = players.get_mut(press.context) {
        footwork.wanted_until = time.elapsed_secs() + DODGE_BUFFER_SECONDS;
    }
}

/// Dodges the way the player walks, or faces if he stands. It cuts short whatever his hands do,
/// except the moment his blade cuts; a press then, in a stagger or before he has caught his breath
/// waits a little.
fn start_dodges(
    time: Res<Time<Virtual>>,
    mut commands: Commands,
    mut players: Query<
        (
            Entity,
            &mut Footwork,
            &Kinematics,
            &FacingDirection,
            InterruptionState,
            Option<&Swing>,
            Option<&Mainhand>,
            Option<&Offhand>,
        ),
        Without<Dodge>,
    >,
) {
    let now = time.elapsed_secs();
    for (player, mut footwork, kinematics, facing, interruption, swing, mainhand, offhand) in
        &mut players
    {
        if now > footwork.wanted_until
            || now < footwork.ready_at
            || interruption.is_interrupted()
            || swing.is_some_and(Swing::is_cutting)
        {
            continue;
        }
        let direction = if kinematics.is_idle() {
            facing.to_vec2()
        } else {
            kinematics.direction.normalize_or(facing.to_vec2())
        };
        footwork.wanted_until = 0.0;
        footwork.ready_at = now + DODGE_FRAMES.iter().sum::<f32>() + DODGE_REST;
        let hands = [mainhand.map(Mainhand::get), offhand.map(Offhand::get)];
        for source in hands.into_iter().flatten() {
            commands.trigger(StopAction { source });
        }
        commands
            .entity(player)
            .remove::<BufferedAttack>()
            .insert((Dodge::new(direction), Wake::default()));
    }
}

/// He slips past other fighters, but walls and water still stop him.
fn on_dodge_started(
    added: On<Add<Dodge>>,
    mut commands: Commands,
    dodgers: Query<&Children>,
    bodies: Query<(), With<BodyCollider>>,
) {
    let Ok(children) = dodgers.get(added.entity) else {
        return;
    };
    for child in children.iter().filter(|child| bodies.contains(*child)) {
        commands.entity(child).try_insert(slipping_layers());
    }
}

fn on_dodge_over(
    removed: On<Remove<Dodge>>,
    mut commands: Commands,
    dodgers: Query<&Children, Without<Corpse>>,
    bodies: Query<(), With<BodyCollider>>,
) {
    let Ok(children) = dodgers.get(removed.entity) else {
        return;
    };
    for child in children.iter().filter(|child| bodies.contains(*child)) {
        commands.entity(child).try_insert(walking_layers());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::{KNIGHT_SPEED, WARRIOR_SWORD};

    const STEP: f32 = 1.0 / 64.0;

    #[test]
    fn a_dodge_covers_its_distance_and_slows_to_a_stop() {
        let mut dodge = Dodge::new(Vec2::new(3.0, 4.0));
        let mut speeds = Vec::new();
        let mut place = Vec2::ZERO;
        while !dodge.is_over() {
            let velocity = dodge.advance(STEP);
            place += velocity * STEP;
            speeds.push(velocity.length());
        }
        assert!((place.length() - DODGE_DISTANCE).abs() < 0.1, "{place}");
        assert!(
            speeds.windows(2).all(|pair| pair[1] <= pair[0] + 0.01),
            "it only slows down"
        );
        assert!(speeds[0] > 2.5 * KNIGHT_SPEED, "a burst");
    }

    #[test]
    fn a_slanted_dodge_shows_his_side() {
        let facing = |x, y| Dodge::new(Vec2::new(x, y)).facing();
        assert_eq!(facing(1.0, 1.0), FacingDirection::Right);
        assert_eq!(facing(-1.0, -1.0), FacingDirection::Left);
        assert_eq!(facing(0.2, 1.0), FacingDirection::Up);
    }

    #[test]
    fn a_dodge_outlasts_a_warriors_cut() {
        let chop = &WARRIOR_SWORD[0];
        let cut = chop
            .strike
            .map(|(first, last)| chop.start_of(last + 1) - chop.start_of(first));
        assert!(
            cut.iter()
                .all(|&seconds| DODGE_SAFE_SECONDS > seconds + 0.05),
            "there is room for a press that is a little early or late"
        );
        assert!(
            DODGE_SAFE_SECONDS < Dodge::start_of(DODGE_RISES),
            "a late landing can be punished"
        );
    }
}
