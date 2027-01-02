//! Fire and frost: what trails a spell, what it does where it ends, and what clings to whoever it
//! hit. Healing and the war cry are here too.

use bevy::ecs::entity_disabling::Disabled;
use bevy::prelude::*;

use super::particles::{Burst, Emitter, Particles, about};
use super::specks::Shape;
use crate::interval::Interval;
use crate::prelude::*;
use crate::tuning::{FIRE_BOLT, ICE_BOLT, SPIT};

/// What a projectile is made of. It decides everything about how the spell looks but the
/// projectile's own picture.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Element {
    #[default]
    Fire,
    Frost,
    /// Of a bat.
    Spit,
}

const FIRE: &[Color] = &[
    Color::srgb_u32(0xFF_ECBA),
    Color::srgb_u32(0xF8_B872),
    Color::srgb_u32(0xE3_7845),
    Color::srgb_u32(0xB9_4324),
    Color::srgb_u32(0x86_1309),
];
const ICE: &[Color] = &[
    Color::srgb_u32(0xDF_E5EB),
    Color::srgb_u32(0xB8_DACD),
    Color::srgb_u32(0x8F_B5AC),
    Color::srgb_u32(0x69_908D),
];

const BILE: &[Color] = &[
    Color::srgb_u32(0x79_5E7F),
    Color::srgb_u32(0x57_3D5D),
    Color::srgb_u32(0x33_223E),
];

/// Thick enough at its head to be all there is to see of it.
static SPIT_TRAIL: Burst = Burst {
    count: 1,
    shapes: &[Shape::Puff2, Shape::Puff3, Shape::Clod, Shape::Dot],
    colors: BILE,
    seconds: Interval::new(0.1, 0.24),
    speed: Interval::new(0.0, 8.0),
    rise: Interval::new(-6.0, 6.0),
    scatter: 1.5,
    gravity: 60.0,
    ..Burst::NONE
};
static SPLASH: Burst = Burst {
    count: 9,
    shapes: &[Shape::Clod, Shape::Clod, Shape::Dot],
    colors: BILE,
    seconds: Interval::new(0.3, 0.6),
    speed: Interval::new(20.0, 85.0),
    rise: Interval::new(10.0, 70.0),
    gravity: 320.0,
    ..Burst::NONE
};
static EMBER_TRAIL: Burst = Burst {
    count: 1,
    shapes: &[Shape::Flame3, Shape::Clod, Shape::Dot, Shape::Dot],
    colors: FIRE,
    seconds: Interval::new(0.16, 0.42),
    speed: Interval::new(2.0, 22.0),
    rise: Interval::new(4.0, 26.0),
    scatter: 3.5,
    gravity: -30.0,
    drag: 2.0,
    ..Burst::NONE
};
static FROST_TRAIL: Burst = Burst {
    count: 1,
    shapes: &[Shape::Glint2, Shape::Dot, Shape::Dot],
    colors: ICE,
    seconds: Interval::new(0.25, 0.6),
    speed: Interval::new(2.0, 14.0),
    rise: Interval::new(-6.0, 6.0),
    scatter: 5.0,
    gravity: 30.0,
    drag: 2.0,
    ..Burst::NONE
};

static FIRE_IMPACT: Burst = Burst {
    count: 7,
    shapes: &[
        Shape::Flame1,
        Shape::Flame1,
        Shape::Flame2,
        Shape::Flame3,
        Shape::Dot,
    ],
    colors: FIRE,
    seconds: Interval::new(0.2, 0.42),
    speed: Interval::new(15.0, 75.0),
    rise: Interval::new(5.0, 40.0),
    scatter: 4.0,
    gravity: -40.0,
    drag: 6.0,
    ..Burst::NONE
};
static FIRE_SPARKS: Burst = Burst {
    count: 9,
    shapes: &[Shape::Streak, Shape::Dot, Shape::Dot],
    colors: FIRE,
    seconds: Interval::new(0.25, 0.7),
    speed: Interval::new(40.0, 130.0),
    rise: Interval::new(20.0, 100.0),
    gravity: 240.0,
    drag: 2.0,
    bounce: 0.3,
    ..Burst::NONE
};
static SOOT: Burst = Burst {
    count: 3,
    shapes: &[Shape::Puff2, Shape::Puff1, Shape::Wisp1, Shape::Wisp2],
    colors: &[Color::srgb_u32(0x57_4B4E), Color::srgb_u32(0x3B_3237)],
    seconds: Interval::new(0.5, 0.85),
    speed: Interval::new(4.0, 16.0),
    rise: Interval::new(14.0, 26.0),
    scatter: 5.0,
    drag: 1.0,
    ..Burst::NONE
};
static FROST_IMPACT: Burst = Burst {
    count: 3,
    shapes: &[Shape::Puff2, Shape::Puff1, Shape::Wisp1, Shape::Wisp2],
    colors: &[
        Color::srgb_u32(0xB8_DACD),
        Color::srgb_u32(0x8F_B5AC),
        Color::srgb_u32(0x69_908D),
    ],
    seconds: Interval::new(0.25, 0.45),
    speed: Interval::new(10.0, 40.0),
    rise: Interval::new(0.0, 10.0),
    scatter: 3.0,
    drag: 5.0,
    ..Burst::NONE
};
static ICE_SHARDS: Burst = Burst {
    count: 10,
    shapes: &[Shape::Chip, Shape::Clod, Shape::Clod, Shape::Dot],
    colors: ICE,
    seconds: Interval::new(0.5, 1.1),
    speed: Interval::new(30.0, 110.0),
    rise: Interval::new(20.0, 90.0),
    gravity: 330.0,
    drag: 1.5,
    bounce: 0.4,
    ..Burst::NONE
};
/// Drawn in from all around while a spell is made.
static GATHERED_FIRE: Burst = Burst {
    count: 1,
    shapes: &[Shape::Dot, Shape::Clod, Shape::Flame3],
    colors: &[
        Color::srgb_u32(0xB9_4324),
        Color::srgb_u32(0xE3_7845),
        Color::srgb_u32(0xF8_B872),
    ],
    seconds: Interval::new(0.2, 0.26),
    speed: Interval::new(-92.0, -72.0),
    rise: Interval::new(-8.0, 8.0),
    start: 21.0,
    ..Burst::NONE
};
static GATHERED_FROST: Burst = Burst {
    shapes: &[Shape::Dot, Shape::Dot, Shape::Glint2],
    colors: &[
        Color::srgb_u32(0x69_908D),
        Color::srgb_u32(0x8F_B5AC),
        Color::srgb_u32(0xDF_E5EB),
    ],
    ..GATHERED_FIRE
};
static GATHERED_BILE: Burst = Burst {
    shapes: &[Shape::Dot, Shape::Clod],
    colors: &[Color::srgb_u32(0x57_3D5D), Color::srgb_u32(0x79_5E7F)],
    start: 12.0,
    speed: Interval::new(-55.0, -42.0),
    ..GATHERED_FIRE
};
static DROPPED_EMBERS: Burst = Burst {
    count: 7,
    shapes: &[Shape::Clod, Shape::Dot],
    colors: FIRE,
    seconds: Interval::new(0.5, 1.1),
    speed: Interval::new(5.0, 40.0),
    rise: Interval::new(-10.0, 30.0),
    gravity: 300.0,
    bounce: 0.35,
    ..Burst::NONE
};
/// Seconds between two bits that are drawn in.
const GATHERS_EVERY: f32 = 0.02;

/// Leaves the staff with the spell.
static CAST_FIRE: Burst = Burst {
    count: 6,
    spread: 38.0,
    ..FIRE_SPARKS
};
static CAST_FROST: Burst = Burst {
    count: 6,
    shapes: &[Shape::Glint2, Shape::Dot],
    spread: 38.0,
    gravity: 60.0,
    ..ICE_SHARDS
};

/// Licks up around someone burning.
pub static FLAMES: Burst = Burst {
    count: 1,
    shapes: &[
        Shape::Flame3,
        Shape::Flame1,
        Shape::Flame1,
        Shape::Flame2,
        Shape::Flame3,
        Shape::Dot,
    ],
    colors: FIRE,
    seconds: Interval::new(0.2, 0.38),
    speed: Interval::new(0.0, 6.0),
    rise: Interval::new(24.0, 48.0),
    height: Interval::new(0.0, 26.0),
    scatter: 9.0,
    ..Burst::NONE
};
/// Sinks off someone frozen.
pub static FROST: Burst = Burst {
    count: 1,
    shapes: &[Shape::Dot, Shape::Glint2, Shape::Dot],
    colors: ICE,
    seconds: Interval::new(0.4, 0.8),
    speed: Interval::new(0.0, 6.0),
    rise: Interval::new(-12.0, -4.0),
    height: Interval::new(8.0, 40.0),
    scatter: 11.0,
    ..Burst::NONE
};
/// Rises off someone healed.
static HEALING: Burst = Burst {
    count: 14,
    shapes: &[Shape::Dot, Shape::Glint2, Shape::Glint2, Shape::Dot],
    colors: &[
        Color::srgb_u32(0xDE_CEBC),
        Color::srgb_u32(0xAF_9D6C),
        Color::srgb_u32(0x88_804F),
    ],
    seconds: Interval::new(0.5, 1.0),
    speed: Interval::new(0.0, 8.0),
    rise: Interval::new(14.0, 42.0),
    height: Interval::new(0.0, 22.0),
    scatter: 13.0,
    ..Burst::NONE
};
/// Embers off someone a war cry has stirred.
pub static RALLIED: Burst = Burst {
    count: 1,
    shapes: &[Shape::Clod, Shape::Dot, Shape::Dot],
    colors: &[
        Color::srgb_u32(0xF8_B872),
        Color::srgb_u32(0xE3_7845),
        Color::srgb_u32(0xB9_4324),
    ],
    seconds: Interval::new(0.4, 0.8),
    speed: Interval::new(0.0, 5.0),
    rise: Interval::new(24.0, 52.0),
    scatter: 11.0,
    ..Burst::NONE
};
/// Races out along the ground from whoever gives the war cry, about as far as it is heard.
pub static RALLY_CRY: Burst = Burst {
    count: 44,
    shapes: &[Shape::Puff3, Shape::Puff2, Shape::Wisp1, Shape::Dot],
    colors: &[
        Color::srgb_u32(0xE3_7845),
        Color::srgb_u32(0xB9_4324),
        Color::srgb_u32(0x72_6862),
        Color::srgb_u32(0x57_4B4E),
    ],
    seconds: Interval::new(0.42, 0.5),
    speed: Interval::new(560.0, 600.0),
    rise: Interval::new(2.0, 10.0),
    drag: 2.6,
    ..Burst::NONE
};

/// Height over the ground a spell flies at.
const FLIGHT: f32 = 18.0;

impl Element {
    fn trail(self) -> Emitter {
        match self {
            Self::Fire => Emitter::new(&EMBER_TRAIL, 0.018, FLIGHT),
            Self::Frost => Emitter::new(&FROST_TRAIL, 0.02, FLIGHT),
            Self::Spit => Emitter::new(&SPIT_TRAIL, 0.02, FLIGHT),
        }
    }

    fn cast(self) -> &'static Burst {
        match self {
            Self::Fire => &CAST_FIRE,
            Self::Frost => &CAST_FROST,
            Self::Spit => &SPLASH,
        }
    }

    fn impact(self) -> &'static [&'static Burst] {
        const BLAZE: &[&Burst] = &[&SOOT, &FIRE_IMPACT, &FIRE_SPARKS];
        const SHATTER: &[&Burst] = &[&FROST_IMPACT, &ICE_SHARDS];
        const SPLASHES: &[&Burst] = &[&SPLASH];
        match self {
            Self::Fire => BLAZE,
            Self::Frost => SHATTER,
            Self::Spit => SPLASHES,
        }
    }

    pub(super) fn glow(self) -> Color {
        match self {
            Self::Fire => Color::srgb_u32(0xE3_7845),
            Self::Frost => Color::srgb_u32(0x8F_B5AC),
            Self::Spit => Color::srgb_u32(0x57_3D5D),
        }
    }

    /// The weight of it on whoever it hits.
    pub fn impact_on_hit(self) -> Impact {
        match self {
            Self::Fire => FIRE_BOLT,
            Self::Frost => ICE_BOLT,
            Self::Spit => SPIT,
        }
    }

    /// What is drawn in to where a spell is made.
    fn gathers(self) -> &'static Burst {
        match self {
            Self::Fire => &GATHERED_FIRE,
            Self::Frost => &GATHERED_FROST,
            Self::Spit => &GATHERED_BILE,
        }
    }

    /// What is left of one that is broken off.
    fn fizzles(self) -> &'static [&'static Burst] {
        const COUGH: &[&Burst] = &[&SOOT, &DROPPED_EMBERS];
        const DROPPED: &[&Burst] = &[&ICE_SHARDS];
        const SPILLED: &[&Burst] = &[&SPLASH];
        match self {
            Self::Fire => COUGH,
            Self::Frost => DROPPED,
            Self::Spit => SPILLED,
        }
    }
}

/// A round pool of light in three flat steps, white, to be tinted. A sprite rather than a light,
/// because it has to show by day.
#[derive(Resource)]
pub(super) struct GlowPicture(Handle<Image>);

pub(super) fn make_glow(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    const SIDE: u32 = 40;
    /// Opacity from the rim in.
    const STEPS: [u8; 3] = [12, 24, 44];
    let middle = SIDE as f32 / 2.0;
    let pixels = (0..SIDE * SIDE)
        .flat_map(|index| {
            let pixel = UVec2::new(index % SIDE, index / SIDE).as_vec2() + 0.5;
            let inward = 1.0 - (pixel - middle).length() / middle;
            let opacity = if inward <= 0.0 {
                0
            } else {
                STEPS[((inward * 3.6) as usize).min(2)]
            };
            [255, 255, 255, opacity]
        })
        .collect();
    let image = images.add(pixel_image(UVec2::splat(SIDE), pixels));
    commands.insert_resource(GlowPicture(image));
}

/// Gives each spell that takes flight its trail and its glow. The templates in a staff are
/// disabled, so this never sees them.
pub(super) fn dress_spells(
    mut commands: Commands,
    glow: Res<GlowPicture>,
    spells: Query<(Entity, &Element), Added<Element>>,
) {
    for (spell, element) in &spells {
        commands.entity(spell).insert(element.trail()).with_child((
            Name::new("Glow"),
            Sprite {
                image: glow.0.clone(),
                color: element.glow(),
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, ZLayer::BehindSprite.z()),
        ));
    }
}

/// Where a spell leaves from, seen from the middle of whoever casts it: this far along its aim,
/// this high.
const CAST_REACH: f32 = 14.0;
const CAST_HEIGHT: f32 = 8.0;

/// Draws in what a spell is made of for as long as it takes.
pub(super) fn gather(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    casters: Query<(&Transform, &Vision, &Casting)>,
) {
    for (transform, vision, casting) in &casters {
        if rand::random::<f32>() < time.delta_secs() / GATHERS_EVERY {
            let hand = hand_of(transform, vision.aim_direction);
            particles.throw(casting.0.gathers(), hand, FLIGHT, Vec2::ZERO);
        }
    }
}

/// Where a spell is made and leaves from, on the ground under it.
fn hand_of(caster: &Transform, aim: Vec2) -> Vec2 {
    let ahead = aim.normalize_or_zero() * CAST_REACH;
    caster.translation.xy() + ahead + Vec2::new(0.0, CAST_HEIGHT - FLIGHT)
}

/// One that is broken off goes out in his hand.
pub(super) fn on_cast_broken(
    broken: On<CastBroken>,
    mut particles: ResMut<Particles>,
    casters: Query<(&Transform, &Vision)>,
) {
    if let Ok((transform, vision)) = casters.get(broken.entity) {
        let hand = hand_of(transform, vision.aim_direction);
        for burst in broken.element.fizzles() {
            particles.throw(burst, hand, FLIGHT, Vec2::ZERO);
        }
    }
}

/// Sparks at the staff or mouth a spell leaves from.
pub(super) fn on_cast(
    cast: On<FireProjectiles>,
    mut particles: ResMut<Particles>,
    sources: Query<&Projectiles>,
    templates: Query<&Element, Allow<Disabled>>,
    casters: Query<&Transform>,
) {
    if let Ok(projectiles) = sources.get(cast.source)
        && let Ok(caster) = casters.get(cast.holder)
        && let Some(element) = templates.iter_many(projectiles.iter()).find_map(Result::ok)
    {
        let hand = caster.translation.xy()
            + cast.aim_direction.normalize_or_zero() * CAST_REACH
            + Vec2::new(0.0, CAST_HEIGHT);
        let below = hand - Vec2::new(0.0, FLIGHT);
        particles.throw(element.cast(), below, FLIGHT, cast.aim_direction);
    }
}

/// A spell goes out with a burst, whether it hit something or ran out.
pub(super) fn on_spell_gone(
    gone: On<Remove<Element>>,
    mut particles: ResMut<Particles>,
    spells: Query<(&Element, &Transform), Without<CutInTwo>>,
) {
    if let Ok((element, transform)) = spells.get(gone.entity) {
        let below = transform.translation.xy() - Vec2::new(0.0, FLIGHT);
        for burst in element.impact() {
            particles.throw(burst, below, FLIGHT, Vec2::ZERO);
        }
    }
}

/// Half of a spell cut in two: a sheaf of streaks that goes past his shoulder.
static HALF_A_FIRE: Burst = Burst {
    count: 9,
    shapes: &[Shape::Streak, Shape::Flame2, Shape::Flame3, Shape::Dot],
    colors: FIRE,
    seconds: Interval::new(0.2, 0.42),
    speed: Interval::new(110.0, 300.0),
    spread: 9.0,
    rise: Interval::new(-6.0, 14.0),
    scatter: 2.0,
    drag: 2.0,
    ..Burst::NONE
};
static HALF_A_FROST: Burst = Burst {
    shapes: &[Shape::Chip, Shape::Streak, Shape::Clod, Shape::Dot],
    colors: ICE,
    gravity: 120.0,
    ..HALF_A_FIRE
};
static HALF_A_SPIT: Burst = Burst {
    count: 5,
    shapes: &[Shape::Clod, Shape::Dot],
    colors: BILE,
    gravity: 200.0,
    ..HALF_A_FIRE
};
/// How far each half is turned aside, in radians.
const PARTS_BY: f32 = 0.62;

/// It parts on the blade.
pub(super) fn on_spell_cut(cut: On<SpellCut>, mut particles: ResMut<Particles>) {
    let half = match cut.element {
        Element::Fire => &HALF_A_FIRE,
        Element::Frost => &HALF_A_FROST,
        Element::Spit => &HALF_A_SPIT,
    };
    let below = cut.place - Vec2::new(0.0, FLIGHT);
    for turn in [-PARTS_BY, PARTS_BY] {
        let way = Vec2::from_angle(turn).rotate(cut.way);
        particles.throw(half, below + way.perp() * turn * 6.0, FLIGHT, way);
    }
}

/// Off a body that burns.
static PYRE: Burst = Burst {
    height: Interval::new(0.0, 8.0),
    scatter: 14.0,
    ..FLAMES
};
/// Seconds from one lick to the next.
const LICKS_EVERY: f32 = 0.035;

/// Bodies that fire has got to.
pub(super) fn burn_the_dead(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    bodies: Query<(&Remains, &Corpse, &Transform)>,
) {
    for (remains, corpse, transform) in &bodies {
        if remains.is_burning() && rand::random::<f32>() < time.delta_secs() / LICKS_EVERY {
            let trunk = transform.translation.xy() + corpse.trunk();
            particles.throw(&PYRE, trunk, 0.0, Vec2::ZERO);
        }
    }
}

pub(super) fn on_healed(
    healed: On<Healed>,
    mut particles: ResMut<Particles>,
    // Tending has a light of its own, and a quiet one.
    characters: Query<&Transform, Without<Tending>>,
) {
    if let Ok(transform) = characters.get(healed.entity) {
        let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
        particles.throw(&HEALING, feet, 0.0, Vec2::ZERO);
    }
}

/// Light catching something that lies on the ground.
pub static GLINT: Burst = Burst {
    count: 1,
    shapes: &[
        Shape::Dot,
        Shape::Glint2,
        Shape::Glint1,
        Shape::Glint2,
        Shape::Dot,
    ],
    colors: &[Color::srgb_u32(0xFF_F4CD), Color::srgb_u32(0xDE_CEBC)],
    seconds: about(0.42),
    ..Burst::NONE
};
