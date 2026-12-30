//! What the dead come back with. What was taken from them and never given back comes back into the
//! body, something pulls at it, and its shadow is up before it is.
//!
//! How that shows on the body is decided here, handed over by `flesh.rs` and drawn by `flesh.wesl`:
//! it soaks something up from the ground, and its head and chest are pulled about. The [`Shadow`]
//! is a sprite of its own.
//!
//! There are several [`Look`]s to choose from; L goes through them. All keep to the colors of the
//! world.

use bevy::prelude::*;

use super::blood::Filling;
use super::particles::{Burst, Particles};
use super::specks::Shape;
use crate::interval::Interval;
use crate::prelude::*;
use crate::tuning::RISEN_RISE;

/// One way for it to look.
#[derive(Debug)]
pub(super) struct Look {
    pub name: &'static str,
    /// What soaks into the body, from dark to its glint, and which way that runs.
    pub tones: [u32; 4],
    pub runs: Runs,
    /// How high it stands in one on his feet, in pixels, and how much of the body he keeps when he
    /// draws his sword back; none if nothing soaks into him.
    pub stands: f32,
    pub rises: f32,
    /// Whether the blood around it crawls back.
    pub calls_blood: bool,
    /// What wells up under it instead.
    pub wells_up: Option<Filling>,
    /// Whether its shadow is ahead of it, and whether its kit moves before it does.
    pub has_shadow: bool,
    pub rattles: bool,
    /// What it sheds, and how often a second.
    pub sheds: Option<(&'static Burst, f32)>,
}

/// Blood that comes back runs up a body; water runs off it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Runs {
    Up,
    Down,
}

const BLOOD: [u32; 4] = [0x27_0D0A, 0x4E_0009, 0x6C_000D, 0xA6_0011];
const WATER: [u32; 4] = [0x14_1720, 0x14_2933, 0x2D_4953, 0xB8_DACD];
const CINDERS: [u32; 4] = [0x20_1A21, 0x3B_3237, 0x72_6862, 0xE3_7845];

static DRIPS: Burst = Burst {
    count: 1,
    shapes: &[Shape::Dot],
    colors: &[
        Color::srgb_u32(0x69_908D),
        Color::srgb_u32(0x2D_4953),
        Color::srgb_u32(0x14_2933),
    ],
    seconds: Interval::new(0.3, 0.5),
    speed: Interval::new(0.0, 6.0),
    height: Interval::new(4.0, 30.0),
    scatter: 7.0,
    gravity: 300.0,
    ..Burst::NONE
};
static FLAKES: Burst = Burst {
    count: 1,
    shapes: &[Shape::Clod, Shape::Dot, Shape::Dot],
    colors: &[
        Color::srgb_u32(0x72_6862),
        Color::srgb_u32(0x57_4B4E),
        Color::srgb_u32(0x3B_3237),
    ],
    seconds: Interval::new(0.6, 1.3),
    speed: Interval::new(2.0, 12.0),
    rise: Interval::new(8.0, 26.0),
    height: Interval::new(2.0, 40.0),
    scatter: 9.0,
    gravity: -8.0,
    drag: 0.5,
    ..Burst::NONE
};

/// In the order L goes through them. The first is how the game starts.
static LOOKS: [Look; 6] = [
    Look {
        name: "Blood, shadow and kit",
        has_shadow: true,
        rattles: true,
        ..BLOOD_RECALL
    },
    BLOOD_RECALL,
    Look {
        name: "Long shadow",
        stands: 0.0,
        rises: 0.0,
        calls_blood: false,
        has_shadow: true,
        ..BLOOD_RECALL
    },
    Look {
        name: "Black welling",
        tones: WATER,
        runs: Runs::Down,
        stands: 20.0,
        rises: 34.0,
        calls_blood: false,
        wells_up: Some(Filling::Ichor),
        sheds: Some((&DRIPS, 14.0)),
        ..BLOOD_RECALL
    },
    Look {
        name: "Rattling kit",
        stands: 0.0,
        rises: 0.0,
        calls_blood: false,
        rattles: true,
        ..BLOOD_RECALL
    },
    Look {
        name: "Cold ash",
        tones: CINDERS,
        stands: 60.0,
        rises: 0.0,
        calls_blood: false,
        sheds: Some((&FLAKES, 14.0)),
        ..BLOOD_RECALL
    },
];
const BLOOD_RECALL: Look = Look {
    name: "Blood recall",
    tones: BLOOD,
    runs: Runs::Up,
    stands: 12.0,
    rises: 15.0,
    calls_blood: true,
    wells_up: None,
    has_shadow: false,
    rattles: false,
    sheds: None,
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
    /// How far its head and its chest are pulled, in whole pixels, y down.
    pub head: Vec2,
    pub chest: Vec2,
    /// How high what it takes in has soaked, in pixels.
    pub soaked: f32,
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
/// Seconds after his last fall in which it has run out of a Risen.
const RUNS_OUT: f32 = 0.8;
/// Every so many seconds the head of one standing may be tilted, and how often it is.
const TILT_SECONDS: f32 = 0.3;
const TILT_CHANCE: f32 = 0.32;
/// Seconds from one jolt to the next as he draws his sword back.
const JOLT_SECONDS: f32 = 0.07;

/// The same number from 0 to 1 for the same `step` of the same body.
fn roll(step: f32, salt: f32) -> f32 {
    ((step * 12.9898 + salt * 78.233).sin().abs() * 437.585).fract()
}

impl Symptoms {
    /// Those of a body in `condition` at `clock` seconds. `seed` sets one apart from the next.
    pub fn of(condition: Condition<'_>, look: &Look, clock: f32, seed: f32) -> Self {
        if let Some(remains) = condition.remains {
            return Self::lying(remains, look);
        }
        if condition.kind != Some(&EnemyKind::Risen) {
            return Self::default();
        }
        if let Some(corpse) = condition.corpse {
            let left = 1.0 - (corpse.age() / RUNS_OUT).min(1.0);
            return Self {
                soaked: look.stands * left,
                ..default()
            };
        }
        if let Some(rising) = condition.rising {
            return Self::getting_up(rising, look);
        }
        if let Some(swing) = condition.swing {
            return Self::swinging(swing, look, clock, seed);
        }
        let step = (clock / TILT_SECONDS).floor();
        let is_tilted = look.rattles && roll(step, seed) < TILT_CHANCE;
        let side = if roll(step, seed + 1.0) < 0.5 {
            -2.0
        } else {
            2.0
        };
        Self {
            head: if is_tilted {
                Vec2::new(side, 0.0)
            } else {
                Vec2::ZERO
            },
            chest: Vec2::ZERO,
            soaked: look.stands,
        }
    }

    fn lying(remains: &Remains, look: &Look) -> Self {
        let mut symptoms = Self {
            soaked: if look.stands > 0.0 {
                LYING * remains.called_back()
            } else {
                0.0
            },
            ..default()
        };
        let Some(jerk) = remains.jerk() else {
            return symptoms;
        };
        let nth = jerk.nth as f32;
        let arch =
            (ARCH.0 + ARCH.1 * nth).min(MOST_ARCH) * (jerk.share * std::f32::consts::PI).sin();
        if look.rattles {
            // Helmet and body take turns, a short tick each.
            let ticks = if jerk.share < 0.5 { 1.0 } else { 0.0 };
            if jerk.nth.is_multiple_of(2) {
                symptoms.head = Vec2::new(-ticks, -ticks * (1.0 + (nth / 6.0).floor()).min(3.0));
                symptoms.chest.y = -(arch * 0.4).round();
            } else {
                symptoms.chest.y = -arch.round();
            }
        } else {
            symptoms.chest.y = -arch.round();
        }
        symptoms
    }

    /// His helmet is up first on every frame, and he hangs in his kit and catches up.
    fn getting_up(rising: &Rising, look: &Look) -> Self {
        let mut symptoms = Self {
            soaked: look.stands * (2.0 - rising.age() / RISEN_RISE.iter().sum::<f32>()).max(1.0),
            ..default()
        };
        if look.rattles {
            let (frame, since) = rising.frame();
            let left = 1.0 - (since / 0.09).min(1.0);
            let side = if frame.is_multiple_of(2) { -3.0 } else { 3.0 };
            symptoms.head = Vec2::new(side * left, -3.0 * left).round();
            symptoms.chest = Vec2::new(0.0, -4.0 * left).round();
        }
        symptoms
    }

    fn swinging(swing: &Swing, look: &Look, clock: f32, seed: f32) -> Self {
        let mut symptoms = Self {
            soaked: look.stands,
            ..default()
        };
        // It climbs up him as he draws back, and stands still with him just before the blow.
        let still_from = swing.still_from();
        let wound_up = swing.wound_up();
        if wound_up < 1.0 {
            symptoms.soaked += look.rises * (wound_up / still_from).min(1.0);
        }
        if look.rattles && wound_up < still_from {
            let step = (clock / JOLT_SECONDS).floor();
            symptoms.head = Vec2::new(
                (roll(step, seed) * 6.0 - 3.0).round(),
                -(roll(step, seed + 2.0) * 3.0).round(),
            );
            symptoms.chest.x = (roll(step, seed + 3.0) * 2.0 - 1.0).round();
        }
        symptoms
    }
}

/// What falls or rises off him.
pub(super) fn shed(
    time: Res<Time>,
    look: Res<ShownLook>,
    mut particles: ResMut<Particles>,
    bodies: Query<(&EnemyKind, &Transform), Without<Corpse>>,
) {
    let Some((burst, rate)) = look.get().sheds else {
        return;
    };
    for (kind, transform) in &bodies {
        if *kind == EnemyKind::Risen && rand::random::<f32>() < rate * time.delta_secs() {
            let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
            particles.throw(burst, feet, 0.0, Vec2::ZERO);
        }
    }
}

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

/// The shadow of a Risen, or of a body about to be one. It does everything he does a little before
/// him.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct Shadow {
    owner: Entity,
}

/// On a body that has one.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct HasShadow;

/// Seconds it is ahead.
const AHEAD: f32 = 0.3;
/// The shares of a body's stirring at which its shadow is in the next pose, and which frame of his
/// getting up that is: it doesn't drift but snaps from one to the next, up on an elbow, sitting, on
/// its knees, on its feet.
const POSES: [(f32, usize); 4] = [(0.12, 1), (0.45, 3), (0.72, 4), (0.9, 6)];
/// Which way it falls, to the lower right, how long it is, and how it lies over the ground.
const FALLS: f32 = -1.97;
const LONG: f32 = 0.95;
const DARK: Color = Color::srgba(0.03, 0.05, 0.03, 0.82);
/// Over blood, under everyone.
const SHADOW_Z: f32 = 2.6;
/// The soles in a cell of 96 pixels, from its middle.
const SOLES: f32 = -31.0;
/// Rows of his sheet with him standing up and with his first blow, and its columns.
const RISE_ROW: usize = 25;
const BLOWS_ROW: usize = 9;
const COLUMNS: usize = 10;

pub(super) fn cast_shadows(
    mut commands: Commands,
    look: Res<ShownLook>,
    sprites: Res<SpriteAssets>,
    layouts: Res<SpriteSheetLayouts>,
    bodies: Query<
        (Entity, Option<&EnemyKind>, Option<&Remains>, Has<Corpse>),
        (With<Enemy>, Without<HasShadow>),
    >,
) {
    if !look.get().has_shadow {
        return;
    }
    for (owner, kind, remains, is_dead) in &bodies {
        let stands = kind == Some(&EnemyKind::Risen) && !is_dead;
        if !stands && remains.is_none() {
            continue;
        }
        commands.spawn((
            Name::new("Long shadow"),
            Shadow { owner },
            Sprite {
                color: DARK,
                ..Sprite::from_atlas_image(
                    sprites.risen_sprite_sheet.clone(),
                    TextureAtlas {
                        layout: layouts.risen.clone(),
                        index: 0,
                    },
                )
            },
            bevy::sprite::Anchor(Vec2::new(0.0, SOLES / 96.0)),
            Transform::from_xyz(0.0, 0.0, SHADOW_Z)
                .with_rotation(Quat::from_rotation_z(FALLS))
                .with_scale(Vec3::new(1.0, LONG, 1.0)),
            Visibility::Hidden,
            DespawnOnExit(AppState::Playing),
        ));
        commands.entity(owner).insert(HasShadow);
    }
}

pub(super) fn move_shadows(
    mut commands: Commands,
    look: Res<ShownLook>,
    mut shadows: Query<(
        Entity,
        &Shadow,
        &mut Sprite,
        &mut Transform,
        &mut Visibility,
    )>,
    owners: Query<
        (
            &Transform,
            &Sprite,
            &FacingDirection,
            Option<&Remains>,
            Option<&Rising>,
            Option<&Swing>,
            Has<Corpse>,
        ),
        Without<Shadow>,
    >,
) {
    for (shadow, &Shadow { owner }, mut sprite, mut transform, mut visibility) in &mut shadows {
        let body = owners.get(owner).ok();
        let Some((place, body, facing, remains, rising, swing, is_dead)) =
            body.filter(|body| look.get().has_shadow && (!body.6 || body.3.is_some()))
        else {
            commands.entity(shadow).despawn();
            commands.entity(owner).try_remove::<HasShadow>();
            continue;
        };
        let lies_right = body.flip_x;
        let rise_row = RISE_ROW + usize::from(lies_right || *facing == FacingDirection::Left);
        let index = if let Some(remains) = remains {
            let share = remains.restlessness();
            POSES
                .iter()
                .rfind(|(from, _)| share >= *from)
                .map(|(_, frame)| rise_row * COLUMNS + frame)
        } else if is_dead {
            None
        } else if rising.is_some() {
            Some(rise_row * COLUMNS + RISEN_RISE.len())
        } else if let Some(swing) = swing {
            let row = BLOWS_ROW + swing.blow * 4 + swing.facing.index();
            Some(row * COLUMNS + swing.frame_in(AHEAD))
        } else {
            body.texture_atlas.as_ref().map(|atlas| atlas.index)
        };
        let Some(index) = index else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = index;
        }
        let feet = place.translation.xy() + Vec2::new(0.0, SOLES + 3.0);
        transform.translation = feet.round().extend(SHADOW_Z);
        visibility.set_if_neq(Visibility::Inherited);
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
                let shows = (0..40).any(|step| {
                    Symptoms::of(condition, look, step as f32 * 0.3, 5.0) != Symptoms::default()
                });
                let expected = *kind == EnemyKind::Risen && (look.stands > 0.0 || look.rattles);
                assert_eq!(shows, expected, "{kind}, {}", look.name);
            }
            assert_eq!(
                Symptoms::of(Condition::default(), look, 2.0, 5.0),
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
