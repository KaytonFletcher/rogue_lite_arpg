//! What feet and falling bodies stir up, in the color of the ground they are on.

use bevy::prelude::*;

use super::particles::{Burst, Particles};
use super::specks::Shape;
use super::stains::Stains;
use crate::interval::Interval;
use crate::prelude::*;

/// Height of a 3/4 character's soles over its center.
const SOLES: f32 = -27.0;
/// Ground covered from one footfall to the next.
const STRIDE: f32 = 24.0;
/// Half the distance between a walker's feet.
const HALF_STANCE: f32 = 3.0;
/// Slower than this, feet stir nothing up.
const STIRRING_SPEED: f32 = 40.0;
/// Turning on the spot at this speed skids.
const SKID_SPEED: f32 = 95.0;
/// Seconds within which a turn back is a skid rather than a stop and a new start.
const SKID_SECONDS: f32 = 0.12;
/// Farther than this in one frame is a jump to another place, not a step.
const LEAP: f32 = 24.0;

/// The dust of each ground, fresh to settled.
pub fn dust_colors(footing: Footing) -> &'static [Color] {
    const EARTH: &[Color] = &[
        Color::srgb_u32(0x7E_654F),
        Color::srgb_u32(0x64_4B3A),
        Color::srgb_u32(0x49_3326),
    ];
    const ASH: &[Color] = &[
        Color::srgb_u32(0x80_8790),
        Color::srgb_u32(0x80_8790),
        Color::srgb_u32(0x55_5B64),
    ];
    const SOD: &[Color] = &[
        Color::srgb_u32(0x64_4B3A),
        Color::srgb_u32(0x49_3326),
        Color::srgb_u32(0x3D_4A29),
    ];
    const MUD: &[Color] = &[
        Color::srgb_u32(0x49_3326),
        Color::srgb_u32(0x3B_3237),
        Color::srgb_u32(0x2F_1D14),
    ];
    match footing {
        Footing::Earth => EARTH,
        Footing::Ash | Footing::Hard => ASH,
        Footing::Grass => SOD,
        Footing::Mud => MUD,
    }
}

static LUNGE: Burst = Burst {
    count: 5,
    shapes: &[Shape::Puff3, Shape::Puff2, Shape::Wisp1, Shape::Wisp2],
    seconds: Interval::new(0.28, 0.48),
    speed: Interval::new(25.0, 115.0),
    spread: 48.0,
    rise: Interval::new(4.0, 14.0),
    scatter: 4.0,
    drag: 5.5,
    ..Burst::NONE
};
static SKID: Burst = Burst { count: 3, ..LUNGE };
/// A ring rolling out from under a body as it hits the ground.
pub static LANDING: Burst = Burst {
    count: 15,
    shapes: &[Shape::Puff3, Shape::Puff2, Shape::Wisp1, Shape::Wisp2],
    seconds: Interval::new(0.35, 0.6),
    speed: Interval::new(35.0, 75.0),
    rise: Interval::new(2.0, 8.0),
    start: 19.0,
    drag: 4.0,
    ..Burst::NONE
};
static FOOTFALL: Burst = Burst {
    count: 1,
    shapes: &[Shape::Clod, Shape::Puff3, Shape::Puff3, Shape::Wisp2],
    seconds: Interval::new(0.3, 0.42),
    speed: Interval::new(3.0, 10.0),
    rise: Interval::new(4.0, 9.0),
    drag: 3.0,
    ..Burst::NONE
};
/// Clods and blades of grass flicked up by a step.
static FLICKED: Burst = Burst {
    count: 2,
    shapes: &[Shape::Blade, Shape::Dot],
    colors: &[Color::srgb_u32(0x88_804F), Color::srgb_u32(0x63_6438)],
    seconds: Interval::new(0.25, 0.45),
    speed: Interval::new(8.0, 28.0),
    rise: Interval::new(30.0, 55.0),
    gravity: 260.0,
    ..Burst::NONE
};
static MUD_CLODS: Burst = Burst {
    shapes: &[Shape::Clod, Shape::Dot],
    colors: &[Color::srgb_u32(0x3B_3237), Color::srgb_u32(0x2F_1D14)],
    ..FLICKED
};
/// What the heels of someone knocked back plough up.
static PLOUGHED: Burst = Burst {
    count: 1,
    shapes: &[Shape::Puff2, Shape::Puff3, Shape::Wisp1, Shape::Wisp2],
    seconds: Interval::new(0.25, 0.45),
    speed: Interval::new(5.0, 35.0),
    spread: 50.0,
    rise: Interval::new(4.0, 16.0),
    scatter: 4.0,
    drag: 4.0,
    ..Burst::NONE
};
/// The cloud thrown back by the push into a dodge, and the lighter dust that flies ahead of it.
static PUSH_OFF: Burst = Burst {
    count: 6,
    shapes: &[
        Shape::Puff1,
        Shape::Cloud1,
        Shape::Cloud1,
        Shape::Cloud2,
        Shape::Cloud3,
        Shape::Wisp1,
    ],
    seconds: Interval::new(0.42, 0.72),
    speed: Interval::new(20.0, 150.0),
    spread: 34.0,
    rise: Interval::new(8.0, 26.0),
    scatter: 4.0,
    drag: 6.0,
    ..Burst::NONE
};
static SPRAY: Burst = Burst {
    count: 5,
    shapes: &[Shape::Puff3, Shape::Puff2, Shape::Puff3, Shape::Wisp2],
    seconds: Interval::new(0.3, 0.5),
    speed: Interval::new(60.0, 190.0),
    spread: 46.0,
    rise: Interval::new(4.0, 24.0),
    scatter: 4.0,
    drag: 6.0,
    ..Burst::NONE
};
/// Ploughed up ahead of the feet that stop a dodge.
static BRAKE: Burst = Burst {
    count: 3,
    speed: Interval::new(30.0, 110.0),
    spread: 40.0,
    start: 5.0,
    ..PUSH_OFF
};
/// Kicked to either side on the way.
static WAKE: Burst = Burst {
    count: 1,
    shapes: &[
        Shape::Puff3,
        Shape::Puff2,
        Shape::Cloud2,
        Shape::Puff2,
        Shape::Wisp1,
        Shape::Wisp2,
    ],
    seconds: Interval::new(0.3, 0.55),
    speed: Interval::new(14.0, 50.0),
    spread: 22.0,
    rise: Interval::new(5.0, 14.0),
    scatter: 2.0,
    drag: 5.0,
    ..Burst::NONE
};
/// Crumbs of the ground left lying along the way.
static CRUMBS: Burst = Burst {
    count: 2,
    shapes: &[Shape::Chip, Shape::Clod, Shape::Dot, Shape::Dot],
    seconds: Interval::new(0.45, 1.0),
    speed: Interval::new(4.0, 34.0),
    spread: 70.0,
    rise: Interval::new(8.0, 40.0),
    scatter: 3.0,
    gravity: 300.0,
    drag: 2.0,
    ..Burst::NONE
};
/// Lumps of the ground, or tufts of grass, that fly with the cloud of a push.
static CLODS: Burst = Burst {
    count: 6,
    shapes: &[Shape::Clod, Shape::Dot],
    seconds: Interval::new(0.3, 0.5),
    speed: Interval::new(40.0, 130.0),
    spread: 40.0,
    rise: Interval::new(50.0, 105.0),
    gravity: 380.0,
    ..Burst::NONE
};
static TORN_GRASS: Burst = Burst {
    count: 9,
    shapes: &[Shape::Blade, Shape::Dot],
    colors: &[Color::srgb_u32(0x88_804F), Color::srgb_u32(0x63_6438)],
    ..CLODS
};
/// Ground a dodge covers from one puff of its wake to the next.
const WAKE_SPACING: f32 = 7.0;

/// Slower than this, a shove leaves no trace; faster, one puff for every so many units.
const PLOUGHING_SPEED: f32 = 45.0;
const PLOUGH_SPACING: f32 = 5.0;

/// Half the way between the ruts of two heels, and how long a bit of one is.
const HEELS: f32 = 2.5;
const RUT: f32 = 7.0;

/// Trails dust from the feet of everyone a blow sends skidding, whose heels plough up the ground.
pub(super) fn skid_from_blows(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut stains: ResMut<Stains>,
    ground: Ground,
    shoved: Query<(&KnockedBack, &Transform, Option<&EnemyKind>, Has<Grounded>)>,
) {
    for (shove, transform, kind, is_grounded) in &shoved {
        // Those who fly touch the ground only when they have come down.
        if kind == Some(&EnemyKind::Bat) && !is_grounded {
            continue;
        }
        let velocity = shove.velocity();
        let share = velocity.length() * time.delta_secs() / PLOUGH_SPACING;
        if velocity.length() > PLOUGHING_SPEED && rand::random::<f32>() < share {
            let feet = transform.translation.xy() + Vec2::new(0.0, SOLES);
            let colors = dust_colors(ground.at(feet));
            particles.throw_colored(&PLOUGHED, colors, feet, 0.0, velocity);
            if velocity.length() > 2.0 * PLOUGHING_SPEED && ground.takes_stains(feet) {
                let now = time.elapsed_secs_wrapped();
                let aside = velocity.normalize().perp() * HEELS;
                for heel in [feet + aside, feet - aside] {
                    stains.cut_into(heel, velocity, RUT, 1.0, now);
                }
            }
        }
    }
}

/// Kicks up dust behind a fighter as it pushes off into a lunge.
pub(super) fn kick_up_dust(
    mut particles: ResMut<Particles>,
    ground: Ground,
    fighters: Query<(&Swing, &Transform)>,
) {
    for (swing, transform) in &fighters {
        if swing.starts_lunge() {
            let feet = transform.translation.xy() + Vec2::new(0.0, SOLES);
            let colors = dust_colors(ground.at(feet));
            particles.throw_colored(&LUNGE, colors, feet, 0.0, -swing.step_direction());
        }
    }
}

/// Throws a cloud of the ground behind a dodge as it pushes off, kicks dust to either side on its
/// way, and ploughs up a last cloud ahead of the feet that stop it.
pub(super) fn dodge_in_dust(
    mut particles: ResMut<Particles>,
    ground: Ground,
    mut dodgers: Query<(&Dodge, &mut Wake, &Transform)>,
) {
    for (dodge, mut wake, transform) in &mut dodgers {
        let feet = transform.translation.xy() + Vec2::new(0.0, SOLES);
        let way = dodge.direction();
        let footing = ground.at(feet);
        // A hard push digs deeper than a step, to where the earth is dry.
        let colors = match footing {
            Footing::Grass | Footing::Earth => dug_up(),
            _ => dust_colors(footing),
        };
        let mut kick = |cloud: &'static Burst, toward: Vec2| {
            // Stone and planks have only the dust that lies on them.
            if footing != Footing::Hard {
                particles.throw_colored(cloud, colors, feet, 0.0, toward);
            }
            particles.throw_colored(&SPRAY, colors, feet, 0.0, toward);
            match footing {
                Footing::Grass => particles.throw(&TORN_GRASS, feet, 0.0, toward),
                Footing::Earth | Footing::Mud => {
                    particles.throw_colored(&CLODS, colors, feet, 0.0, toward);
                }
                Footing::Ash | Footing::Hard => {}
            }
        };
        if wake.last.is_none() {
            kick(&PUSH_OFF, -way);
        }
        if dodge.is_landing() && !wake.has_braked {
            wake.has_braked = true;
            kick(&BRAKE, way);
        }
        let last = wake.last.replace(feet).unwrap_or(feet);
        wake.covered += feet.distance(last);
        while wake.covered >= WAKE_SPACING {
            wake.covered -= WAKE_SPACING;
            wake.on_left_foot = !wake.on_left_foot;
            let place = feet - way * wake.covered;
            let side = if wake.on_left_foot { 0.8 } else { -0.8 };
            let aside = way.perp() * side - way * 0.7;
            particles.throw_colored(&WAKE, colors, place, 0.0, aside);
            if footing != Footing::Hard {
                particles.throw_colored(&CRUMBS, &colors[1..], place, 0.0, -way);
            }
        }
    }
}

/// Dry earth, lighter than what a step stirs up.
fn dug_up() -> &'static [Color] {
    const DRY: &[Color] = &[
        Color::srgb_u32(0x98_8166),
        Color::srgb_u32(0x7E_654F),
        Color::srgb_u32(0x64_4B3A),
    ];
    DRY
}

/// How far the dust of a [`Dodge`] has come.
#[derive(Component, Clone, Debug, Default)]
pub struct Wake {
    last: Option<Vec2>,
    covered: f32,
    has_braked: bool,
    on_left_foot: bool,
}

/// How far a character on foot has come since its last footfall.
#[derive(Component, Debug, Default)]
pub struct Steps {
    last: Option<Vec2>,
    walked: f32,
    /// Its velocity when it last ran, and how long ago that was.
    run: Vec2,
    since_run: f32,
    on_left_foot: bool,
    /// How many more of them leave a print.
    bloody: u8,
    /// Where the point of a sword that drags behind was last.
    drags_from: Option<Vec2>,
}

/// What a frame of walking stirs up.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stir {
    Nothing,
    Footfall,
    /// Turning back at speed, away from the given direction.
    Skid(Vec2),
}

impl Steps {
    /// Which way he goes, or down the screen for one who has never run.
    fn run_or_down(&self) -> Vec2 {
        self.run.try_normalize().unwrap_or(Vec2::NEG_Y)
    }

    /// Follows the walker to `feet`, `delta_secs` after the last time.
    fn follow(&mut self, feet: Vec2, delta_secs: f32) -> Stir {
        let Some(last) = self.last.replace(feet) else {
            return Stir::Nothing;
        };
        let moved = feet - last;
        if delta_secs <= 0.0 || moved.length() > LEAP {
            return Stir::Nothing;
        }
        let velocity = moved / delta_secs;
        let speed = velocity.length();
        self.since_run += delta_secs;
        if speed > SKID_SPEED {
            let before = std::mem::replace(&mut self.run, velocity);
            let since = std::mem::take(&mut self.since_run);
            if since < SKID_SECONDS && before.dot(velocity) < 0.0 {
                self.walked = 0.0;
                return Stir::Skid(before);
            }
        }
        if speed < STIRRING_SPEED {
            return Stir::Nothing;
        }
        self.walked += moved.length();
        if self.walked < STRIDE {
            return Stir::Nothing;
        }
        self.walked -= STRIDE;
        self.on_left_foot = !self.on_left_foot;
        Stir::Footfall
    }
}

/// Steps on which boots that stood in blood still leave prints.
const BLOODY_STEPS: u8 = 8;
/// Where the point of a Risen's sword is as he walks, from his soles, looking down, right, up and
/// left; and how far he goes from one bit of the groove it leaves to the next.
const DRAGS: [Vec2; 4] = [
    Vec2::new(-15.0, 1.0),
    Vec2::new(18.0, 0.0),
    Vec2::new(16.0, 2.0),
    Vec2::new(-20.0, 0.0),
];
const DRAG_SPACING: f32 = 5.0;

/// The groove a walking Risen's sword leaves behind.
pub(super) fn drag_swords(
    time: Res<Time>,
    mut stains: ResMut<Stains>,
    ground: Ground,
    mut walkers: Query<
        (&mut Steps, &Transform, &EnemyKind, &FacingDirection),
        (Without<Swing>, Without<Corpse>, Without<Rising>),
    >,
) {
    for (mut steps, transform, kind, facing) in &mut walkers {
        if *kind != EnemyKind::Risen {
            continue;
        }
        let point = transform.translation.xy() + Vec2::new(0.0, SOLES) + DRAGS[facing.index()];
        let last = *steps.drags_from.get_or_insert(point);
        let way = point - last;
        if way.length() < DRAG_SPACING {
            continue;
        }
        steps.drags_from = Some(point);
        // A turn swings it round through the air.
        if way.length() < 2.5 * DRAG_SPACING && ground.takes_stains(point) {
            let middle = last + way / 2.0;
            let now = time.elapsed_secs_wrapped();
            stains.cut_into(middle, way, way.length() + 2.0, 0.9, now);
        }
    }
}

/// Leaves a faint trace of every step, and prints of boots that stood in blood.
pub(super) fn follow_steps(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut stains: ResMut<Stains>,
    ground: Ground,
    mut walkers: Query<(&mut Steps, &Transform, Option<&EnemyKind>, Has<Dodge>), Without<Corpse>>,
) {
    let now = time.elapsed_secs_wrapped();
    for (mut steps, transform, kind, is_dodging) in &mut walkers {
        if kind == Some(&EnemyKind::Bat) || is_dodging {
            continue;
        }
        let feet = transform.translation.xy() + Vec2::new(0.0, SOLES);
        match steps.follow(feet, time.delta_secs()) {
            Stir::Nothing => {}
            Stir::Skid(before) => {
                let colors = dust_colors(ground.at(feet));
                particles.throw_colored(&SKID, colors, feet, 0.0, before);
            }
            Stir::Footfall => {
                let side = if steps.on_left_foot { -1.0 } else { 1.0 };
                let foot = feet + Vec2::new(side * HALF_STANCE, 0.0);
                let footing = ground.at(foot);
                if stains.is_wet(foot, now) {
                    steps.bloody = BLOODY_STEPS;
                } else if steps.bloody > 0 {
                    let faint = f32::from(steps.bloody) / f32::from(BLOODY_STEPS);
                    steps.bloody -= 1;
                    if ground.takes_stains(foot) {
                        stains.print(foot, steps.run_or_down(), 0.45 + 0.55 * faint, now);
                    }
                }
                match footing {
                    Footing::Earth | Footing::Ash => {
                        let colors = dust_colors(footing);
                        particles.throw_colored(&FOOTFALL, colors, foot, 0.0, Vec2::ZERO);
                    }
                    Footing::Grass => particles.throw(&FLICKED, foot, 0.0, Vec2::ZERO),
                    Footing::Mud => particles.throw(&MUD_CLODS, foot, 0.0, Vec2::ZERO),
                    Footing::Hard => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    /// Walks at `speed` for a second and counts footfalls.
    fn footfalls(speed: f32) -> usize {
        let mut steps = Steps::default();
        (0..60)
            .filter(|&frame| {
                let feet = Vec2::X * speed * frame as f32 * FRAME;
                steps.follow(feet, FRAME) == Stir::Footfall
            })
            .count()
    }

    #[test]
    fn steps_come_with_the_ground_covered() {
        assert_eq!(footfalls(20.0), 0, "creeping stirs nothing up");
        assert_eq!(footfalls(126.0), 5, "one step per stride");
    }

    #[test]
    fn turning_back_at_speed_skids_and_a_jump_does_not() {
        let mut steps = Steps::default();
        steps.follow(Vec2::ZERO, FRAME);
        steps.follow(Vec2::new(2.0, 0.0), FRAME);
        // The turn itself takes a frame in which it hardly moves.
        steps.follow(Vec2::new(2.0, 0.0), FRAME);
        assert_eq!(
            steps.follow(Vec2::ZERO, FRAME),
            Stir::Skid(Vec2::new(2.0 / FRAME, 0.0)),
            "the dust goes on the old way"
        );
        assert_eq!(
            steps.follow(Vec2::new(500.0, 0.0), FRAME),
            Stir::Nothing,
            "taken somewhere else"
        );
    }
}
