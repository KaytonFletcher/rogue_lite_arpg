//! What blows do to the picture of a fighter: it shudders while time stands still, bends away from
//! the blow, and carries its wounds, which open and run as its health goes.
//!
//! The shader does all of it on the sprite as it is, so no sheet needs a wounded version. The flash
//! of a hit is the sprite's own color, laid over the result. Fighters nobody has hurt share one
//! [`Flesh`]; a hurt one shows its own, made ahead of time since a new one can't be drawn at once.

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use super::blood::{Dripping, Filling, bleeding};
use super::rest::Moss;
use super::unreturned::{BLOOD, Condition, ShownLook, Symptoms};
use crate::prelude::*;
use crate::tuning::PLAYER_GORE;

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "flesh.wesl");
    app.add_plugins(SpriteMaterialPlugin::<Flesh>::default())
        .init_resource::<Unhurt>()
        .add_systems(Update, show_wounds.in_set(VfxSystems::Tint))
        .add_observer(on_fighter_added)
        .add_observer(on_blow_landed);
}

/// How the shader shows a body. Only whole [`Vec4`]s, which `WebGL2` needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
struct Look {
    /// Lean of the head, how far the body is pressed down, and its shudder, in pixels.
    bend: Vec4,
    /// How bad its wounds are, from 0 to 1, a number that decides where they are, and where in
    /// the picture the trunk of a body on the ground lies.
    wounds: Vec4,
    dark: Vec4,
    middle: Vec4,
    light: Vec4,
    /// Where each cut is in the picture, and how far blood runs down from it; zero for a sheet
    /// without a [`places_on`].
    cuts: [Vec4; CUTS],
    /// How far its head is pulled from its place, and its chest, in pixels.
    pull: Vec4,
    /// How high something has soaked into it, whether that runs up, a number that sets it apart
    /// from others, and seconds. All zero without any, so that nothing changes.
    soak: Vec4,
    /// The tones of it: dark, middle, light and its glint.
    soak_tones: [Vec4; 4],
    /// What the dark does with a Risen: rows of his chest that stand open, steps his arms are
    /// black, whether his wounds open onto nothing, and how far he has gone out.
    dark_side: Vec4,
}

/// Most cuts open at once.
const CUTS: usize = 7;
/// Places on a body that a cut can be, on every frame of a marked sheet.
const PLACES: usize = 10;
/// Bytes for each: x, y and the length of its run.
const PLACE_BYTES: usize = 3;

/// Where the places are on each frame of the sheet `image`, which `tools/sprites/mend/wounds.py`
/// worked out: always inside the outline, and on the same part of the body all through a move.
fn places_on(image: &Handle<Image>, sprites: &SpriteAssets) -> Option<&'static [u8]> {
    [
        (
            &sprites.knight_sword_sprite_sheet,
            &include_bytes!("wounds/knight.bin")[..],
        ),
        (
            &sprites.warrior_sprite_sheet,
            &include_bytes!("wounds/warrior.bin")[..],
        ),
        (
            &sprites.risen_sprite_sheet,
            &include_bytes!("wounds/risen.bin")[..],
        ),
    ]
    .into_iter()
    .find_map(|(sheet, places)| (sheet == image).then_some(places))
}

/// The cuts on frame `index`. Which places they take, and in what order they open, is up to `seed`.
fn cuts_on(places: &[u8], index: usize, seed: f32) -> [Vec4; CUTS] {
    let start = index * PLACES * PLACE_BYTES;
    let Some(frame) = places.get(start..start + PLACES * PLACE_BYTES) else {
        return default();
    };
    std::array::from_fn(|cut| {
        // Three steps on each time comes by all ten.
        let place = (seed as usize + cut * 3) % PLACES * PLACE_BYTES;
        let [x, y, run] = [0, 1, 2].map(|byte| f32::from(frame[place + byte]));
        Vec4::new(x, y, run, 0.0)
    })
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
struct Flesh {
    #[uniform(20)]
    look: Look,
}

impl MaterialExtension2d for Flesh {
    fn fragment_shader() -> Option<ShaderRef> {
        Some("embedded://baba_yaga/vfx/flesh.wesl".into())
    }
}

/// The [`Flesh`] of everyone unharmed.
#[derive(Resource)]
struct Unhurt(Handle<Flesh>);

impl FromWorld for Unhurt {
    fn from_world(world: &mut World) -> Self {
        Self(world.resource_mut::<Assets<Flesh>>().add(Flesh::default()))
    }
}

/// The [`Flesh`] a fighter shows from its first wound on. It exists from the start: a body whose
/// material was made in the frame of the blow would be missing from that frame.
#[derive(Component)]
struct OwnFlesh(Handle<Flesh>);

/// The state of a fighter's body on screen.
#[derive(Component, Clone, Copy, Debug)]
struct Wounds {
    /// How bad they look; runs after what its health says, so that blood runs down.
    shown: f32,
    seed: f32,
    recoil: Option<Recoil>,
    look: Look,
}

/// A blow being felt.
#[derive(Clone, Copy, Debug)]
struct Recoil {
    direction: Vec2,
    is_hard: bool,
    /// Real seconds since the blow, and those of them since time went on.
    age: f32,
    loose: f32,
}

/// How far a body bends and is pressed down after a blow, frame by frame of [`BEND_SECONDS`].
const LEAN: [f32; 6] = [3.0, 4.0, 3.0, 2.0, 1.0, 0.0];
const PRESS: [f32; 6] = [2.0, 3.0, 2.0, 1.0, 0.0, 0.0];
const BEND_SECONDS: f32 = 0.034;
/// Seconds for one shudder to one side.
const SHUDDER_SECONDS: f32 = 0.032;
/// How fast a wound opens to what the health says, per second.
const OPENS: f32 = 0.55;
const OPENS_DYING: f32 = 4.0;
/// Steps in which it does.
const STEPS: f32 = 40.0;
/// How often a second a body with something in it is drawn anew.
const SOAK_FPS: f32 = 30.0;

impl Recoil {
    /// Lean, press and shudder in whole pixels; `None` once it is over.
    fn bend(&self) -> Option<Vec4> {
        let step = (self.loose / BEND_SECONDS) as usize;
        let (lean, press) = (LEAN.get(step)?, PRESS.get(step)?);
        let shudder = if self.loose > 0.0 {
            Vec2::ZERO
        } else {
            let is_back = !((self.age / SHUDDER_SECONDS) as u32).is_multiple_of(2);
            let throw = if self.is_hard { 2.0 } else { 1.0 };
            (self.direction * if is_back { -throw } else { throw }).round()
        };
        let lean = (lean * self.direction.x).round();
        let press = if self.is_hard { *press } else { press - 1.0 };
        // The picture's y goes down.
        Some(Vec4::new(lean, press.max(0.0), shudder.x, -shudder.y))
    }
}

fn on_fighter_added(
    added: On<Add<Health>>,
    mut commands: Commands,
    unhurt: Res<Unhurt>,
    mut materials: ResMut<Assets<Flesh>>,
) {
    commands.entity(added.entity).insert((
        SpriteMaterial(unhurt.0.clone()),
        OwnFlesh(materials.add(Flesh::default())),
        Dripping::default(),
        Wounds {
            shown: 0.0,
            seed: rand::random_range(0.0f32..100.0).floor(),
            recoil: None,
            look: Look::default(),
        },
    ));
}

fn on_blow_landed(hit: On<DamageDealt>, mut fighters: Query<(&mut Wounds, &Health)>) {
    if let (Some(impact), Some(direction), Ok((mut wounds, health))) =
        (hit.impact, hit.direction, fighters.get_mut(hit.entity))
    {
        wounds.recoil = Some(Recoil {
            direction,
            is_hard: impact.is_heavy || health.is_dead(),
            age: 0.0,
            loose: 0.0,
        });
    }
}

fn show_wounds(
    real_time: Res<Time<Real>>,
    time: Res<Time>,
    hit_stop: Res<HitStop>,
    mut materials: ResMut<Assets<Flesh>>,
    mut fighters: Query<(
        &mut Wounds,
        &mut SpriteMaterial<Flesh>,
        &OwnFlesh,
        Option<&Health>,
        Option<&EnemyKind>,
        Option<&Corpse>,
        (
            Option<&Remains>,
            Option<&Swing>,
            Option<&Rising>,
            Option<&AtRest>,
            &StatMultipliers,
        ),
        &Sprite,
    )>,
    layouts: Res<Assets<TextureAtlasLayout>>,
    sprites: Res<SpriteAssets>,
    shown_look: Res<ShownLook>,
) {
    let clock = (time.elapsed_secs_wrapped() * SOAK_FPS).floor() / SOAK_FPS;
    for (mut wounds, mut material, own, health, kind, corpse, doing, sprite) in &mut fighters {
        // The dying keep the wounds they have; the player's health is gone by then.
        let worst = if kind.is_some() { 1.0 } else { PLAYER_GORE };
        let fraction = health.map_or(0.0, |health| health.fraction().unwrap_or(1.0));
        let wanted = bleeding(fraction) * worst;
        // All its wounds are open when a body hits the ground, and nothing changes after.
        let pace = if corpse.is_some() { OPENS_DYING } else { OPENS };
        let step = pace * time.delta_secs();
        let trunk = corpse
            .filter(|corpse| corpse.has_landed())
            .and_then(|corpse| {
                let cell = sprite
                    .texture_atlas
                    .as_ref()?
                    .texture_rect(&layouts)?
                    .size();
                let trunk = corpse.trunk();
                Some(cell.as_vec2() / 2.0 + Vec2::new(trunk.x, -trunk.y))
            });
        let mut next = *wounds;
        next.shown = wanted.clamp(next.shown - step, next.shown + step);
        let bend = next.recoil.as_mut().and_then(|recoil| {
            recoil.age += real_time.delta_secs();
            if !hit_stop.is_active() {
                recoil.loose += real_time.delta_secs();
            }
            recoil.bend()
        });
        if bend.is_none() {
            next.recoil = None;
        }
        next.look = Look::new(
            bend.unwrap_or_default(),
            &next,
            trunk.unwrap_or_default(),
            Filling::of(kind),
        );
        if next.look.wounds.x > 0.0
            && let Some(atlas) = &sprite.texture_atlas
            && let Some(places) = places_on(&sprite.image, &sprites)
        {
            next.look.cuts = cuts_on(places, atlas.index, wounds.seed);
        }
        let (remains, swing, rising, at_rest, multipliers) = doing;
        let condition = Condition {
            kind,
            corpse,
            remains,
            swing,
            rising,
        };
        let symptoms = Symptoms::of(condition, shown_look.get());
        next.look.pull = Vec4::new(0.0, 0.0, 0.0, symptoms.arch);
        next.look.dark_side = Vec4::new(
            symptoms.opened,
            symptoms.arms,
            f32::from(u8::from(symptoms.is_torn)),
            (symptoms.gone * STEPS).round() / STEPS,
        );
        if symptoms.soaked > 0.0 {
            next.look.soak = Vec4::new(symptoms.soaked, 1.0, wounds.seed, clock);
            next.look.soak_tones = BLOOD.map(tone);
        } else if let Some(at_rest) = at_rest {
            let moss = Moss::after(at_rest.age);
            next.look.soak = Vec4::new(moss.height, 1.0, wounds.seed, 0.0);
            next.look.soak_tones = Moss::TONES.map(tone);
        } else if let Some((height, tones)) = taken_by(kind, corpse, *multipliers) {
            next.look.soak = Vec4::new(height, 1.0, wounds.seed, 0.0);
            next.look.soak_tones = tones.map(tone);
        }
        // The shader needs to know that it lies.
        if let Some(trunk) = trunk {
            next.look.wounds.z = trunk.x;
            next.look.wounds.w = trunk.y;
        }
        let has_changed = next.look != wounds.look;
        if next.shown.to_bits() != wounds.shown.to_bits() || next.recoil.is_some() || has_changed {
            *wounds = next;
        }
        if !has_changed {
            continue;
        }
        if material.0 != own.0 {
            material.0 = own.0.clone();
        }
        if let Some(mut flesh) = materials.get_mut(&own.0) {
            flesh.look = next.look;
        }
    }
}

impl Look {
    fn new(bend: Vec4, wounds: &Wounds, trunk: Vec2, filling: Filling) -> Self {
        let shown = (wounds.shown * STEPS).ceil() / STEPS;
        if shown <= 0.0 && bend == Vec4::ZERO {
            return Self::default();
        }
        let [dark, middle, light] = match filling {
            Filling::Blood => [0x32_0006, 0x6C_000D, 0xA6_0011],
            Filling::Bat => [0x27_0D0A, 0x32_0006, 0x6C_000D],
            Filling::Scar | Filling::Withered => [0x16_0A05, 0x2F_1D14, 0x49_3326],
        }
        .map(tone);
        Self {
            bend,
            wounds: Vec4::new(shown, wounds.seed, trunk.x, trunk.y),
            dark,
            middle,
            light,
            ..default()
        }
    }
}

const ICE: [u32; 4] = [0x48_6C6E, 0x8F_B5AC, 0xB8_DACD, 0xDF_E5EB];
const CHAR: [u32; 4] = [0x20_1A21, 0x3B_3237, 0x57_4B4E, 0xE3_7845];
/// How high ice stands on someone frozen, and all of a body, in pixels.
const FROZEN_TO: f32 = 26.0;
const ALL_OVER: f32 = 70.0;
/// Seconds in which a mage's own fire, or his own frost, takes him once he is dead.
const TAKES_HIM: f32 = 0.6;

/// How high ice or fire has climbed on a body, and its tones: on the frozen, and on a mage who
/// falls to what he made.
fn taken_by(
    kind: Option<&EnemyKind>,
    corpse: Option<&Corpse>,
    multipliers: StatMultipliers,
) -> Option<(f32, [u32; 4])> {
    let Some(corpse) = corpse else {
        return multipliers.is_stunned().then_some((FROZEN_TO, ICE));
    };
    let share = (corpse.age() / TAKES_HIM).min(1.0);
    let height = (share * ALL_OVER).round();
    match kind {
        Some(EnemyKind::FireMage) => Some((height, CHAR)),
        Some(EnemyKind::IceMage) => Some((height, ICE)),
        _ => None,
    }
}

/// A color as the shader takes it.
fn tone(color: u32) -> Vec4 {
    Color::srgb_u32(color).to_linear().to_vec4()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_open_in_different_places_on_the_body() {
        let sheets: [&[u8]; 3] = [
            include_bytes!("wounds/knight.bin"),
            include_bytes!("wounds/warrior.bin"),
            include_bytes!("wounds/risen.bin"),
        ];
        for places in sheets {
            // The first frame of standing, walking and attacking, looking down.
            for index in [0, 40, 90] {
                let cuts = cuts_on(places, index, 57.0);
                for (nth, cut) in cuts.iter().enumerate() {
                    assert!((30.0..66.0).contains(&cut.x), "near the middle, {cut}");
                    assert!((24.0..78.0).contains(&cut.y), "head to boots, {cut}");
                    assert!(!cuts[..nth].contains(cut), "each its own place");
                }
            }
        }
        assert_eq!(
            cuts_on(&[], 3, 1.0),
            [Vec4::ZERO; CUTS],
            "an unmarked sheet"
        );
    }

    #[test]
    fn a_body_shudders_in_place_then_bends_back_up() {
        let mut recoil = Recoil {
            direction: Vec2::X,
            is_hard: false,
            age: 0.0,
            loose: 0.0,
        };
        let there = recoil.bend().expect("just hit");
        recoil.age = SHUDDER_SECONDS * 1.5;
        let back = recoil.bend().expect("still frozen");
        assert!((there.z + back.z).abs() < 0.1, "to and fro");
        assert!(there.z.abs() > 0.5, "by a pixel or more");
        recoil.loose = 1.0;
        assert_eq!(recoil.bend(), None, "stands again");
    }
}
