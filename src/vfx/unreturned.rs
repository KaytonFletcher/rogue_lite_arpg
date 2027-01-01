//! What the dead come back with. Blood that was lost crawls back into them, and what was never
//! given back is missing from them: under the helmet, behind the ribs, in a wound, there is
//! nothing.
//!
//! How that shows on the body is decided here, handed over by `flesh.rs` and drawn by `flesh.wesl`.
//! Which pixels are ribs, and which are arms, is marked in his sheet (`tools/sprites/hollow.py`).
//!
//! There are several [`Look`]s to choose from; L goes through them. All keep to the colors of the
//! world.

use bevy::prelude::*;

use super::specks::Specks;
use crate::prelude::*;
use crate::tuning::RISEN_RISE;

/// One way for it to look.
#[derive(Debug)]
pub(super) struct Look {
    pub name: &'static str,
    /// Rows of his chest that stand open onto his ribs while he walks, and once he has drawn back
    /// for a blow.
    pub opens: (f32, f32),
    /// How far up his arms are black, from the hands, at the same times.
    pub arms: (f32, f32),
    /// Whether a wound opens onto nothing instead of bleeding.
    pub is_torn: bool,
    /// Whether he goes out when he falls, and leaves only his steel.
    pub goes_out: bool,
    /// Whether motes drift into the dark under his helmet.
    pub draws_in: bool,
}

/// What soaks into a body, from dark to its glint.
pub(super) const BLOOD: [u32; 4] = [0x27_0D0A, 0x4E_0009, 0x6C_000D, 0xA6_0011];
/// How high it stands in one on his feet, in pixels, and how much farther it climbs as he draws his
/// sword back.
const STANDS: f32 = 12.0;
const CLIMBS: f32 = 15.0;

/// All of his chest, and his arms up to the shoulder.
const ALL_OF_IT: f32 = 12.0;

/// In the order L goes through them. The first is how the game starts.
static LOOKS: [Look; 5] = [
    Look {
        name: "Hollow",
        opens: (ALL_OF_IT, ALL_OF_IT),
        arms: (3.0, ALL_OF_IT),
        is_torn: true,
        goes_out: true,
        draws_in: true,
    },
    Look {
        name: "Opens up",
        opens: (0.0, ALL_OF_IT),
        goes_out: true,
        draws_in: true,
        ..ONLY_BLOOD
    },
    Look {
        name: "Black arms",
        arms: (ALL_OF_IT, ALL_OF_IT),
        goes_out: true,
        ..ONLY_BLOOD
    },
    Look {
        name: "Torn open",
        is_torn: true,
        goes_out: true,
        ..ONLY_BLOOD
    },
    ONLY_BLOOD,
];
const ONLY_BLOOD: Look = Look {
    name: "Only blood",
    opens: (0.0, 0.0),
    arms: (0.0, 0.0),
    is_torn: false,
    goes_out: false,
    draws_in: false,
};

/// Which of the [`LOOKS`] is on.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub(super) struct ShownLook(usize);

impl ShownLook {
    pub fn get(self) -> &'static Look {
        &LOOKS[self.0]
    }
}

pub(super) fn go_through_looks(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut shown: ResMut<ShownLook>,
    player: Single<Entity, With<Player>>,
) {
    if !keys.just_pressed(KeyCode::KeyL) {
        return;
    }
    shown.0 = (shown.0 + 1) % LOOKS.len();
    let name = shown.get().name;
    let player = *player;
    commands.spawn_scene(bsn! {
        @world_text(name, 1.0, Color::WHITE)
        Transform::from_xyz(0.0, 46.0, {ZLayer::SpriteForeground.z()})
        Lifespan::new(1.2)
        ChildOf(player)
    });
}

/// How it shows on a body.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Symptoms {
    /// How far the back of one on the ground is arched, in whole pixels, y down.
    pub arch: f32,
    /// How high the blood it takes back has soaked, in pixels.
    pub soaked: f32,
    /// Rows of his chest that stand open, and steps his arms are black.
    pub opened: f32,
    pub arms: f32,
    /// Whether his wounds open onto nothing.
    pub is_torn: bool,
    /// How far he has gone out: black at 1, and gone but for his steel at 2.
    pub gone: f32,
}

/// What a body is doing, as far as it matters here.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Condition<'a> {
    pub kind: Option<&'a EnemyKind>,
    pub corpse: Option<&'a Corpse>,
    pub remains: Option<&'a Remains>,
    pub swing: Option<&'a Swing>,
    pub rising: Option<&'a Rising>,
}

/// How high it soaks into a body on the ground.
const LYING: f32 = 13.0;
/// How far the back of one is arched by a jerk, and how much farther by every next, in pixels.
const ARCH: (f32, f32) = (2.6, 0.55);
const MOST_ARCH: f32 = 9.0;
/// Seconds after his last fall in which the blood has run out of a Risen; and from which, and in
/// which, he goes out.
const RUNS_OUT: f32 = 0.8;
const GOES_OUT: (f32, f32) = (0.5, 1.1);
/// The dark moves in steps of so many rows, and stands still with him just before the blow.
const STEP: f32 = 2.0;

impl Symptoms {
    /// Those of a body in `condition`.
    pub fn of(condition: Condition<'_>, look: &Look) -> Self {
        if let Some(remains) = condition.remains {
            return Self::lying(remains);
        }
        if condition.kind != Some(&EnemyKind::Risen) {
            return Self::default();
        }
        let (mut soaked, mut wound_up, mut gone) = (STANDS, 0.0, 0.0);
        if let Some(corpse) = condition.corpse {
            soaked *= 1.0 - (corpse.age() / RUNS_OUT).min(1.0);
            if look.goes_out {
                gone = ((corpse.age() - GOES_OUT.0) / GOES_OUT.1).clamp(0.0, 1.0) * 2.0;
            }
        } else if let Some(rising) = condition.rising {
            let all = RISEN_RISE.iter().sum::<f32>();
            soaked *= (2.0 - rising.age() / all).max(1.0);
        } else if let Some(swing) = condition.swing
            && swing.wound_up() < 1.0
        {
            // It climbs as he draws back.
            wound_up = (swing.wound_up() / swing.still_from()).min(1.0);
            soaked += CLIMBS * wound_up;
        }
        let climb = |(from, to): (f32, f32)| (from.lerp(to, wound_up) / STEP).ceil() * STEP;
        Self {
            arch: 0.0,
            soaked,
            opened: climb(look.opens),
            arms: climb(look.arms),
            is_torn: look.is_torn,
            gone,
        }
    }

    fn lying(remains: &Remains) -> Self {
        let arch = remains.jerk().map_or(0.0, |jerk| {
            let arch = (ARCH.0 + ARCH.1 * jerk.nth as f32).min(MOST_ARCH);
            -(arch * (jerk.share * std::f32::consts::PI).sin()).round()
        });
        Self {
            arch,
            soaked: LYING * remains.called_back(),
            ..default()
        }
    }
}

/// How many motes are on their way into him, while he walks and as he draws back; how far off they
/// start, in pixels; and seconds each takes.
const MOTES: (usize, usize) = (3, 11);
const FROM: f32 = 24.0;
const SECONDS: f32 = 0.9;
/// Where the dark under his helmet is, from his middle.
const FACE: Vec2 = Vec2::new(0.0, 3.0);

/// Bits of ash and grass drift into the dark under his helmet, more of them as he draws back for a
/// blow, and none once he stands still.
pub(super) fn draw_in(
    time: Res<Time>,
    map: Res<TileToWorld>,
    look: Res<ShownLook>,
    mut specks: ResMut<Specks>,
    bodies: Query<
        (Entity, &EnemyKind, &Transform, Option<&Swing>),
        (Without<Corpse>, Without<Rising>),
    >,
) {
    if !look.get().draws_in {
        return;
    }
    let clock = time.elapsed_secs_wrapped() / SECONDS;
    for (body, kind, transform, swing) in &bodies {
        let wound_up = swing.map_or(0.0, Swing::wound_up);
        let is_still = swing.is_some_and(|swing| wound_up >= swing.still_from());
        if *kind != EnemyKind::Risen || is_still {
            continue;
        }
        let here = transform.translation.xy();
        let face = here + FACE;
        let depth = ZLayer::OnGround.z()
            - YSort::sort_depth(here.y + CHARACTER_FEET_POS_OFFSET - 1.0, map.world_size().y);
        let count = if wound_up > 0.0 { MOTES.1 } else { MOTES.0 };
        for nth in 0..count {
            let own = body.index_u32() as f32 * 0.37 + nth as f32 * 0.618;
            let (round, share) = ((clock + own).floor(), (clock + own).fract());
            let angle = (round * 2.4 + nth as f32 * 1.9 + own).rem_euclid(std::f32::consts::TAU);
            // Slow at first, and then it falls in.
            let away = FROM * (1.0 - share * share);
            let swirl = Vec2::from_angle(angle + share * 1.1);
            let place = (face + Vec2::new(swirl.x, swirl.y * 0.7) * away).round();
            let size = if share > 0.55 || nth % 3 > 0 {
                1.0
            } else {
                2.0
            };
            specks.draw(place, Vec2::splat(size), depth, MOTE);
        }
    }
}

const MOTE: Color = Color::srgb_u32(0x0C_0A0E);

/// The wind stops around whoever is about to strike, to stand up or to give the alarm, and is let
/// go when he does.
pub(super) fn hold_the_wind(
    time: Res<Time<Virtual>>,
    mut hush: ResMut<Hush>,
    swinging: Query<(&EnemyKind, &Swing, &Transform)>,
    lying: Query<(&Remains, &Transform)>,
    waking: Query<(&Alerted, &Transform)>,
) {
    let now = time.elapsed_secs();
    for (alerted, transform) in &waking {
        if alerted.holds_breath(now) {
            hush.hold(transform.translation.xy());
        }
    }
    for (kind, swing, transform) in &swinging {
        let wound_up = swing.wound_up();
        if *kind == EnemyKind::Risen && wound_up < 1.0 && wound_up >= swing.still_from() {
            hush.hold(transform.translation.xy());
        }
    }
    for (remains, transform) in &lying {
        if remains.is_held() {
            hush.hold(transform.translation.xy());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::RISEN_SWORD;

    #[test]
    fn only_the_dead_show_it() {
        for look in &LOOKS {
            for kind in EnemyKind::ALL {
                let condition = Condition {
                    kind: Some(kind),
                    ..default()
                };
                let shows = Symptoms::of(condition, look) != Symptoms::default();
                assert_eq!(shows, *kind == EnemyKind::Risen, "{kind}, {}", look.name);
            }
            assert_eq!(
                Symptoms::of(Condition::default(), look),
                Symptoms::default(),
                "nor is the player"
            );
        }
    }

    #[test]
    fn he_goes_still_before_every_blow() {
        for (index, blow) in RISEN_SWORD.iter().enumerate() {
            let facing = FacingDirection::Down;
            let swing = Swing::new(
                blow,
                index,
                Entity::PLACEHOLDER,
                facing,
                facing.to_vec2(),
                1.0,
            );
            let still = (1.0 - swing.still_from()) * blow.start_of(blow.strike[0].0);
            assert!(still > 0.2, "long enough to see, {still} s");
        }
    }
}
