//! Blood: it sprays from a blow, the more the worse the wound; drips behind the wounded; stains the
//! ground where it lands; and runs out from under the dead.
//!
//! In the air it is [`Particles`]. On the ground it is a sprite of its own that stays as it is, so
//! it costs next to nothing: a ring of [`MOST_STAINS`] stains, and one pool under each body.

use bevy::prelude::*;
use rand::seq::IndexedRandom;
use rand::{Rng, RngExt};

use super::blows::CHEST;
use super::dust::{LANDING, dust_colors};
use super::particles::{Burst, Landed, Particles, Throw};
use super::specks::Shape;
use crate::interval::Interval;
use crate::prelude::*;
use crate::tuning::{BLEEDS_BELOW, DRIP_SPACING, MOST_STAINS, PLAYER_GORE};

/// What a body is full of. In the order of the rows in the sheets `tools/sprites/draw_blood.py`
/// draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filling {
    #[default]
    Blood,
    /// Grave water and ash, in those that died before.
    Ichor,
    Bat,
}

impl Filling {
    /// What an enemy, or with no kind the player, is full of.
    pub(super) fn of(kind: Option<&EnemyKind>) -> Self {
        match kind {
            Some(EnemyKind::Risen) => Self::Ichor,
            Some(EnemyKind::Bat) => Self::Bat,
            Some(EnemyKind::Warrior | EnemyKind::IceMage | EnemyKind::FireMage) | None => {
                Self::Blood
            }
        }
    }

    /// Its color in the air.
    pub(super) fn colors(self) -> &'static [Color] {
        const BLOOD: &[Color] = &[
            Color::srgb_u32(0xA6_0011),
            Color::srgb_u32(0x6C_000D),
            Color::srgb_u32(0x6C_000D),
        ];
        const ICHOR: &[Color] = &[
            Color::srgb_u32(0x57_4B4E),
            Color::srgb_u32(0x20_1A21),
            Color::srgb_u32(0x20_1A21),
        ];
        const BAT: &[Color] = &[Color::srgb_u32(0x57_3D5D), Color::srgb_u32(0x33_223E)];
        match self {
            Self::Blood => BLOOD,
            Self::Ichor => ICHOR,
            Self::Bat => BAT,
        }
    }
}

/// What a particle leaves where it lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A drop, or a smear if it came in fast and low.
    Drop,
    Splat,
    /// A bit of a body.
    Flesh,
    Cloth,
}

const FLYING: Burst = Burst {
    count: 1,
    shapes: &[Shape::Clod, Shape::Dot],
    seconds: Interval::new(1.5, 1.6),
    speed: Interval::new(15.0, 135.0),
    spread: 30.0,
    rise: Interval::new(15.0, 105.0),
    gravity: 430.0,
    ..Burst::NONE
};
/// The fine spray of a blow, gone when it lands.
static SPRAY: Burst = Burst {
    shapes: &[Shape::Streak, Shape::Dot],
    seconds: Interval::new(0.18, 0.4),
    speed: Interval::new(60.0, 210.0),
    ..FLYING
};
static DROPS: Burst = Burst {
    leaves: Some(Mark::Drop),
    ..FLYING
};
static GOBS: Burst = Burst {
    shapes: &[Shape::Chip, Shape::Clod],
    speed: Interval::new(10.0, 90.0),
    leaves: Some(Mark::Splat),
    ..FLYING
};
static FLESH: Burst = Burst {
    shapes: &[Shape::Chip],
    speed: Interval::new(35.0, 125.0),
    spread: 50.0,
    rise: Interval::new(60.0, 140.0),
    bounce: 0.3,
    leaves: Some(Mark::Flesh),
    ..FLYING
};
static CLOTH: Burst = Burst {
    leaves: Some(Mark::Cloth),
    gravity: 260.0,
    ..FLESH
};
/// What falls from a wound.
static DRIP: Burst = Burst {
    speed: Interval::new(0.0, 14.0),
    rise: Interval::new(0.0, 10.0),
    ..DROPS
};

/// What one blow lets out.
#[derive(Clone, Copy, Debug)]
struct Wound {
    spray: f32,
    drops: f32,
    gobs: f32,
    force: f32,
}

impl Wound {
    /// A blow that took `share` of all the health there was and left all but `missing` of it.
    fn new(missing: f32, share: f32) -> Self {
        let severity = missing.clamp(0.0, 1.0).powf(1.4);
        if missing >= 1.0 {
            return Self {
                spray: 34.0,
                drops: 20.0,
                gobs: 6.0,
                force: 1.35,
            };
        }
        Self {
            spray: 3.0 + 18.0 * severity + 10.0 * share,
            drops: 1.0 + 8.0 * severity + 5.0 * share,
            gobs: 3.0 * severity,
            force: 0.75 + 0.45 * severity,
        }
    }
}

pub(super) fn on_hurt_spray(
    hit: On<DamageDealt>,
    mut particles: ResMut<Particles>,
    targets: Query<(&Transform, &Health, Option<&EnemyKind>)>,
) {
    let (Some(direction), Ok((transform, health, kind))) = (hit.direction, targets.get(hit.entity))
    else {
        return;
    };
    let missing = 1.0 - health.fraction().unwrap_or(1.0);
    let wound = Wound::new(missing, hit.damage / health.max_hp);
    let filling = Filling::of(kind);
    let throw = |amount: f32, force: f32| Throw {
        at: transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET),
        height: CHEST,
        toward: direction,
        amount,
        force,
    };
    particles.spill(&SPRAY, filling, throw(wound.spray, wound.force));
    particles.spill(&DROPS, filling, throw(wound.drops, wound.force));
    particles.spill(&GOBS, filling, throw(wound.gobs, wound.force));
    if health.is_dead() {
        particles.spill(&FLESH, filling, throw(4.0, 1.0));
        particles.spill(&CLOTH, filling, throw(2.0, 1.0));
    }
}

/// Seconds after the last blow at which a body falling lets out a second gout, and a third.
const GOUTS: [(f32, f32); 2] = [(0.2, 11.0), (0.36, 7.0)];

/// A dying character bleeds on as it goes down, and splashes when it lands on what it lost.
pub(super) fn spill_from_the_fallen(
    mut commands: Commands,
    mut particles: ResMut<Particles>,
    ground: Ground,
    sprites: Res<SpriteAssets>,
    sprite_layouts: Res<SpriteSheetLayouts>,
    fallen: Query<(&Corpse, &Transform, &Sprite, Option<&EnemyKind>)>,
) {
    for (corpse, transform, sprite, kind) in &fallen {
        let filling = Filling::of(kind);
        let center = transform.translation.xy();
        // It falls away from where it was hit.
        let fall = Vec2::new(if sprite.flip_x { 1.0 } else { -1.0 }, 0.2);
        for (seconds, amount) in GOUTS {
            if corpse.passes(seconds) {
                let throw = Throw {
                    at: center + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET),
                    height: 14.0,
                    toward: fall,
                    amount,
                    force: 0.8,
                };
                particles.spill(&SPRAY, filling, throw);
                particles.spill(&DROPS, filling, throw);
            }
        }
        if corpse.lands() {
            let trunk = center + corpse.trunk();
            particles.throw_colored(
                &LANDING,
                dust_colors(ground.at(trunk)),
                trunk,
                0.0,
                Vec2::ZERO,
            );
            let throw = Throw {
                at: trunk,
                height: 3.0,
                toward: Vec2::ZERO,
                amount: 9.0,
                force: 0.7,
            };
            particles.spill(&DROPS, filling, throw);
            commands.spawn(pool(filling, trunk, &ground, &sprites, &sprite_layouts));
        }
    }
}

/// Drops falling from the wounded, on everyone who can bleed.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct Dripping {
    last: Vec2,
    /// Ground left to cover until the next drop.
    left: f32,
}

/// Standing still drips like walking at this speed.
const STANDING_DRIP_SPEED: f32 = 12.0;

/// How badly someone with this fraction of health left bleeds: 0 to 1.
pub(super) fn bleeding(health_fraction: f32) -> f32 {
    ((BLEEDS_BELOW - health_fraction) / BLEEDS_BELOW).clamp(0.0, 1.0)
}

/// Lays a trail of drops behind everyone badly hurt.
pub(super) fn drip(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut wounded: Query<(
        &mut Dripping,
        &Transform,
        &Health,
        Option<&EnemyKind>,
        Has<Player>,
    )>,
) {
    for (mut dripping, transform, health, kind, is_player) in &mut wounded {
        let center = transform.translation.xy();
        let moved = center.distance(std::mem::replace(&mut dripping.last, center));
        let bleeds = bleeding(health.fraction().unwrap_or(1.0));
        if bleeds <= 0.0 || health.is_dead() {
            continue;
        }
        dripping.left -= moved.min(DRIP_SPACING.0) + STANDING_DRIP_SPEED * time.delta_secs();
        if dripping.left > 0.0 {
            continue;
        }
        let gore = if is_player { PLAYER_GORE } else { 1.0 };
        dripping.left = DRIP_SPACING.0.lerp(DRIP_SPACING.1, bleeds) / gore;
        let throw = Throw {
            at: center + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET - 2.0),
            height: 12.0,
            toward: Vec2::ZERO,
            amount: 1.0,
            force: 1.0,
        };
        particles.spill(&DRIP, Filling::of(kind), throw);
    }
}

// --- on the ground ---------------------------------------------------------------------------

/// Over everything flat on the ground, under every shadow; pools over stains.
const STAIN_Z: f32 = 2.2;
const POOL_Z: f32 = 2.4;
/// Columns of the stain sheet, by [`Mark`].
const DROP_COLUMNS: [usize; 5] = [0, 1, 2, 3, 4];
const SPLAT_COLUMNS: [usize; 4] = [4, 5, 6, 7];
const SMEAR_COLUMN: usize = 8;
const FLESH_COLUMNS: [usize; 2] = [12, 13];
const CLOTH_COLUMNS: [usize; 2] = [14, 15];
const STAIN_COLUMNS: usize = 16;
/// Rows for each [`Filling`]: fresh, settled and dry.
const STAIN_STATES: usize = 3;
/// A drop landing faster than this smears.
const SMEAR_SPEED: f32 = 80.0;

/// The stains on the ground, a ring in which the oldest make room.
#[derive(Resource, Default)]
pub(super) struct Stains {
    ring: Vec<Entity>,
    next: usize,
}

/// Something wet that still changes: at each time the sprite goes one picture further.
#[derive(Component, Clone, Debug)]
pub(super) struct Wet {
    age: f32,
    /// Seconds at which it changes, and how far to go on in the sheet.
    steps: &'static [f32],
    stride: usize,
    done: usize,
}

/// Which column of the stain sheet `landed` looks like.
fn stain_column(landed: &Landed, rng: &mut impl Rng) -> usize {
    let pick = |columns: &[usize], rng: &mut _| columns.choose(rng).copied().unwrap_or(0);
    match landed.mark {
        Mark::Drop if landed.drift.length() > SMEAR_SPEED && rng.random_bool(0.7) => {
            // Eighths of a turn; a smear looks the same from both ends.
            let turn = landed.drift.to_angle() * 4.0 / std::f32::consts::PI;
            SMEAR_COLUMN + (turn.round() as i32 & 3) as usize
        }
        Mark::Drop => pick(&DROP_COLUMNS, rng),
        Mark::Splat => pick(&SPLAT_COLUMNS, rng),
        Mark::Flesh => pick(&FLESH_COLUMNS, rng),
        Mark::Cloth => pick(&CLOTH_COLUMNS, rng),
    }
}

pub(super) fn leave_stains(
    mut commands: Commands,
    mut particles: ResMut<Particles>,
    mut stains: ResMut<Stains>,
    ground: Ground,
    sprites: Res<SpriteAssets>,
    sprite_layouts: Res<SpriteSheetLayouts>,
) {
    /// Times of settling and drying, spread out so that a splash doesn't turn dark all at once.
    static DRIES: [[f32; 2]; 4] = [[1.2, 9.0], [1.8, 12.0], [2.3, 15.0], [2.9, 19.0]];
    let mut rng = rand::rng();
    for landed in particles.landed.drain(..) {
        if !ground.takes_stains(landed.place) {
            continue;
        }
        let slot = stains.next;
        stains.next = (slot + 1) % MOST_STAINS;
        let column = stain_column(&landed, &mut rng);
        let index = (landed.filling as usize * STAIN_STATES) * STAIN_COLUMNS + column;
        // Like stains lie next to each other in depth, so they are drawn in one go.
        let z = STAIN_Z + column as f32 * 0.005 + slot as f32 * 2e-6;
        let stain = (
            Name::new("Stain"),
            Sprite::from_atlas_image(
                sprites.stains.clone(),
                TextureAtlas {
                    layout: sprite_layouts.stains.clone(),
                    index,
                },
            ),
            Transform::from_translation(landed.place.round().extend(z)),
            Wet {
                age: 0.0,
                steps: &DRIES[rng.random_range(0..DRIES.len())],
                stride: STAIN_COLUMNS,
                done: 0,
            },
            DespawnOnExit(AppState::Playing),
        );
        if let Some(&oldest) = stains.ring.get(slot) {
            commands.entity(oldest).try_insert(stain);
        } else {
            let entity = commands.spawn(stain).id();
            stains.ring.push(entity);
        }
    }
}

/// The last map's stains went with it.
pub(super) fn forget_stains(mut stains: ResMut<Stains>) {
    *stains = Stains::default();
}

/// Seconds after a body lands at which its pool grows, and then dries.
static POOL_STEPS: [f32; 6] = [0.3, 0.8, 1.6, 2.8, 16.0, 26.0];
const POOL_COLUMNS: usize = 7;
const POOL_SHAPES: usize = 4;
/// Half the size of a pool; near water it stays smaller than that.
const POOL_REACH: Vec2 = Vec2::new(34.0, 17.0);
const POOL_ASIDE: Vec2 = Vec2::new(9.0, -5.0);

/// What runs out from under a body whose trunk lies at `trunk`.
fn pool(
    filling: Filling,
    trunk: Vec2,
    ground: &Ground,
    sprites: &SpriteAssets,
    sprite_layouts: &SpriteSheetLayouts,
) -> impl Bundle {
    let mut rng = rand::rng();
    let has_room = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
        .into_iter()
        .all(|side| ground.takes_stains(trunk + side * POOL_REACH));
    // A bat holds little.
    let steps = if has_room && filling != Filling::Bat {
        &POOL_STEPS[..]
    } else {
        &POOL_STEPS[..1]
    };
    let shape = rng.random_range(0..POOL_SHAPES);
    // It runs out to one side, where it shows.
    let aside = if rng.random() { 1.0 } else { -1.0 };
    let mut sprite = Sprite::from_atlas_image(
        sprites.pools.clone(),
        TextureAtlas {
            layout: sprite_layouts.pools.clone(),
            index: (filling as usize * POOL_SHAPES + shape) * POOL_COLUMNS,
        },
    );
    sprite.flip_x = rng.random();
    (
        Name::new("Pool"),
        sprite,
        Transform::from_translation(
            (trunk + POOL_ASIDE * Vec2::new(aside, 1.0))
                .round()
                .extend(POOL_Z),
        ),
        Wet {
            age: 0.0,
            steps,
            stride: 1,
            done: 0,
        },
        DespawnOnExit(AppState::Playing),
    )
}

/// Lets pools run out and everything wet dry.
pub(super) fn spread_and_dry(
    time: Res<Time>,
    mut commands: Commands,
    mut puddles: Query<(Entity, &mut Wet, &mut Sprite)>,
) {
    for (entity, mut wet, mut sprite) in &mut puddles {
        wet.age += time.delta_secs();
        while wet.steps.get(wet.done).is_some_and(|at| wet.age >= *at) {
            wet.done += 1;
            if let Some(atlas) = &mut sprite.texture_atlas {
                atlas.index += wet.stride;
            }
        }
        if wet.done == wet.steps.len() {
            commands.entity(entity).try_remove::<Wet>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worse_wound_bleeds_more_and_the_last_one_most() {
        let drops: Vec<f32> = [0.18, 0.36, 0.54, 0.72, 0.9, 1.0]
            .map(|missing| {
                let wound = Wound::new(missing, 0.18);
                wound.spray + wound.drops + wound.gobs
            })
            .to_vec();
        assert!(drops.is_sorted(), "more with every blow, {drops:?}");
        assert!(drops[0] < 12.0, "a first blow lets out little");
        assert!(drops[5] > drops[4] * 1.5, "the last one bursts");
    }

    #[test]
    fn only_the_badly_hurt_bleed_on() {
        assert!(bleeding(0.8) <= 0.0, "a scratch closes");
        assert!(bleeding(0.4) > 0.0, "a wound doesn't");
        assert!(bleeding(0.1) > bleeding(0.4), "worse near death");
    }

    #[test]
    fn a_fast_drop_smears_along_its_flight() {
        let landed = |drift: Vec2| Landed {
            place: Vec2::ZERO,
            drift,
            mark: Mark::Drop,
            filling: Filling::Blood,
        };
        let columns = |drift: Vec2| -> Vec<usize> {
            (0..60)
                .map(|_| stain_column(&landed(drift), &mut rand::rng()))
                .collect()
        };
        assert!(columns(Vec2::X * 120.0).contains(&SMEAR_COLUMN), "level");
        assert!(
            columns(Vec2::new(-90.0, -90.0)).contains(&(SMEAR_COLUMN + 1)),
            "rising to the right looks like falling to the left"
        );
        assert!(
            columns(Vec2::X * 20.0).iter().all(|c| *c < SMEAR_COLUMN),
            "a slow one just drops"
        );
    }
}
