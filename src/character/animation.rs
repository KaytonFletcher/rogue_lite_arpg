//! Which frame every character's sprite shows.
//!
//! [`update_animation_state`] picks a state and a facing, and [`play_animations`] plays that clip.
//! An attack with a [`Swing`] has no clock of its own: it shows the swing's frame. A [`Dodge`] is
//! the same.

use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::corpse::{Corpse, Fall};
use super::perception::KnownTargets;
use crate::interval::Interval;
use crate::prelude::*;
use crate::tuning::{
    BAT_FALL, DODGE_FRAMES, KNIGHT_FALL, KNIGHT_STRIDE, LPC_FALL, RISEN_FALL, RISEN_STRIDE,
    WARRIOR_FALL, WARRIOR_STRIDE,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            sync_held_weapon,
            apply_weapon_sheet,
            update_animation_state,
            play_animations,
            show_swing_effects,
        )
            .chain()
            .in_set(VfxSystems::Select),
    )
    .add_observer(on_swing_added)
    .add_observer(on_swing_removed);
}

/// The [`WeaponFamily`] of the character's mainhand item, or `None` when the hand is empty or
/// holds something outside the families. Frozen once the character is dying, so dropping the
/// weapon on death doesn't swap sheets mid-fall.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Deref)]
pub(super) struct HeldWeapon(Option<WeaponFamily>);

/// One picture of a character with the layout and clips that read it.
#[derive(Clone, Debug)]
pub(in crate::character) struct CharacterSheet {
    pub image: Handle<Image>,
    pub layout: Handle<TextureAtlasLayout>,
    pub clips: AnimationSheet,
}

/// Sheets for a character whose art draws the weapon in hand: one per weapon family it can hold,
/// plus `unarmed` for an empty hand. While a family with a sheet is held, its sheet is shown and
/// the item's own sprite is hidden so the weapon isn't drawn twice. A family without a sheet
/// falls back to `unarmed` with the item sprite drawn on top.
#[derive(Component, Clone, Debug)]
pub(in crate::character) struct WeaponSheets {
    pub unarmed: CharacterSheet,
    pub sword: CharacterSheet,
    pub axe: Option<CharacterSheet>,
    pub staff: Option<CharacterSheet>,
}

impl WeaponSheets {
    /// Sheets for a character only ever drawn with its sword.
    pub fn sword_only(sheet: CharacterSheet) -> Self {
        Self {
            unarmed: sheet.clone(),
            sword: sheet,
            axe: None,
            staff: None,
        }
    }

    /// The sheet that draws `family` in hand, if there is one.
    fn drawing(&self, family: WeaponFamily) -> Option<&CharacterSheet> {
        match family {
            WeaponFamily::Sword => Some(&self.sword),
            WeaponFamily::Axe => self.axe.as_ref(),
            WeaponFamily::Staff => self.staff.as_ref(),
        }
    }
}

/// The look of a character drawn by `sheets`, who starts out with a sword in hand.
pub(in crate::character) fn drawn_with_weapons(sheets: WeaponSheets) -> impl Scene {
    let CharacterSheet {
        image,
        layout,
        clips,
    } = sheets.sword.clone();
    bsn! {
        @atlas_sprite(image, layout)
        ~{clips}
        template(move |_| Ok(sheets.clone()))
    }
}

fn sync_held_weapon(
    mut holders: Query<(&mut HeldWeapon, Option<&Mainhand>, &CharacterAnimationState)>,
    families: Query<&WeaponFamily>,
) {
    for (mut held, mainhand, state) in &mut holders {
        if *state == CharacterAnimationState::Dying {
            continue;
        }
        let family = mainhand.and_then(|hand| families.get(hand.get()).ok().copied());
        held.set_if_neq(HeldWeapon(family));
    }
}

fn apply_weapon_sheet(
    mut holders: Query<(
        &HeldWeapon,
        &WeaponSheets,
        &mut Sprite,
        &mut AnimationSheet,
        Option<&Mainhand>,
    )>,
    mut items: Query<&mut Visibility, With<Equipped>>,
) {
    for (held, sheets, mut sprite, mut clips, mainhand) in &mut holders {
        let drawn = held.0.and_then(|family| sheets.drawing(family));
        let sheet = drawn.unwrap_or(&sheets.unarmed);
        if sprite.image != sheet.image {
            sprite.image = sheet.image.clone();
            sprite.texture_atlas = Some(TextureAtlas {
                layout: sheet.layout.clone(),
                index: 0,
            });
            *clips = sheet.clips.clone();
        }
        // Equipping makes the item visible, so this runs every frame rather than on change.
        if drawn.is_some()
            && let Some(mainhand) = mainhand
            && let Ok(mut visibility) = items.get_mut(mainhand.get())
        {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[require(FacingDirection, Kinematics)]
pub(super) enum CharacterAnimationState {
    #[default]
    Idle,
    Moving,
    Attacking,
    Dying,
    Dodging,
}

impl CharacterAnimationState {
    /// Row group index in [`AnimationSheet::clips`].
    const fn index(self) -> usize {
        match self {
            Self::Idle => 0,
            Self::Moving => 1,
            Self::Attacking => 2,
            Self::Dying => 3,
            Self::Dodging => 4,
        }
    }

    /// Attacks, dodges and dying play once and hold their last frame. A looping death would flash
    /// the character back to standing just as the despawn or game-over timer ends.
    const fn plays_once(self) -> bool {
        matches!(self, Self::Attacking | Self::Dying | Self::Dodging)
    }
}

/// One animation in a sheet: a run of frames along a row.
#[derive(Clone, Copy, Debug)]
struct Clip {
    row: usize,
    first_column: usize,
    frame_count: usize,
    frame_seconds: f32,
    /// Seconds rolled on top of the first frame every time the clip starts over, so a group
    /// never moves in step.
    opening_hold: Option<Interval>,
    /// Seconds of each frame, for a clip whose frames don't all take `frame_seconds`. The last one
    /// holds.
    pace: &'static [f32],
    /// Plays its columns from the last to the first.
    backwards: bool,
    /// Walking speed the frames are drawn for. A faster or slower walk plays to match, so the
    /// feet don't slide.
    stride: Option<f32>,
}

/// How far a walk may be slowed down or sped up to match the ground.
const STRIDE_RATE: (f32, f32) = (0.6, 2.0);

impl Clip {
    const fn new(frame_count: usize, frame_seconds: f32) -> Self {
        Self {
            row: 0,
            first_column: 0,
            frame_count,
            frame_seconds,
            opening_hold: None,
            pace: &[],
            backwards: false,
            stride: None,
        }
    }

    /// A clip of one frame for each time in `pace` and a last one that holds.
    const fn paced(pace: &'static [f32]) -> Self {
        Self {
            pace,
            ..Self::new(pace.len() + 1, 0.1)
        }
    }

    const fn backwards(self) -> Self {
        Self {
            backwards: true,
            ..self
        }
    }

    const fn starting_at(self, first_column: usize) -> Self {
        Self {
            first_column,
            ..self
        }
    }

    const fn with_stride(self, speed: f32) -> Self {
        Self {
            stride: Some(speed),
            ..self
        }
    }

    const fn with_opening_hold(self, seconds: Interval) -> Self {
        Self {
            opening_hold: Some(seconds),
            ..self
        }
    }

    /// The same clip in the four rows for down, right, up and left.
    fn in_rows(self, rows: [usize; 4]) -> [Self; 4] {
        rows.map(|row| Self { row, ..self })
    }

    fn seconds_of(&self, frame: usize) -> f32 {
        self.pace.get(frame).copied().unwrap_or(self.frame_seconds)
    }

    /// The sheet column of `frame`.
    fn column(&self, frame: usize) -> usize {
        let step = if self.backwards {
            self.frame_count - 1 - frame
        } else {
            frame
        };
        self.first_column + step
    }

    /// Playback speed for a character walking at `speed`.
    fn rate(&self, speed: f32) -> f32 {
        self.stride.map_or(1.0, |stride| {
            (speed / stride).clamp(STRIDE_RATE.0, STRIDE_RATE.1)
        })
    }
}

/// The smear the blade leaves in mid-swing, drawn over or behind the body.
#[derive(Clone, Copy, Debug)]
struct SwingEffect {
    /// Attack frame its first column shows on; the rest follow frame by frame.
    first_frame: usize,
    /// First of its four rows, one per direction, in the effect sheet.
    first_row: usize,
    /// The same for a heavy blow.
    heavy_row: usize,
    /// Where it is in the sheets of the other looks, if it has them.
    looks: Option<LookRows>,
}

/// Where a fighter's attacks in the other [`SwordLook`]s are.
#[derive(Clone, Copy, Debug)]
struct LookRows {
    /// First row in his own sheet, and how many there are for each look.
    first_body_row: usize,
    body_rows: usize,
    /// First row in the sheet of smears of a look.
    first_row: usize,
}

/// Depth behind the swinger that is also behind anyone in his reach: they sort by their height on
/// the map, all of which is one deep.
const BEHIND_THE_STRUCK: f32 = -0.07;

/// Columns of a look's sheet of smears: one for every frame of the attack.
const LOOK_COLUMNS: usize = 10;

impl LookRows {
    /// The row of his body for `swing`, or `None` for the plain look.
    fn body(self, swing: &Swing) -> Option<usize> {
        let back = if swing.is_backhand { 4 } else { 0 };
        let look = swing.look.sheet()?;
        Some(self.first_body_row + look * self.body_rows + back + swing.facing.index())
    }

    /// The cell of the smear for `swing` as it is now.
    fn picture(self, swing: &Swing) -> usize {
        let kind = match (swing.is_heavy, swing.is_backhand) {
            (true, _) if self.first_row == 0 => 2,
            (false, true) => 1,
            _ => 0,
        };
        (self.first_row + kind * 4 + swing.facing.index()) * LOOK_COLUMNS + swing.frame()
    }
}

/// Columns of the swing effect sheet.
const SWING_EFFECT_COLUMNS: usize = 4;

impl SwingEffect {
    /// The effect sheet column to show on attack `frame`.
    fn column(self, frame: usize) -> Option<usize> {
        let column = frame.checked_sub(self.first_frame)?;
        (column < SWING_EFFECT_COLUMNS).then_some(column)
    }
}

/// Sheet layout: columns plus one clip per state and facing direction (down, right, up, left).
#[derive(Component, Clone, Debug)]
pub(in crate::character) struct AnimationSheet {
    columns: usize,
    /// Width and height of a cell.
    cell: f32,
    clips: [[Clip; 4]; 5],
    /// Where the trunk lies on the last frame of the death, from the middle of the cell.
    trunk: Vec2,
    /// How far a flier drops as it dies.
    drop: f32,
    preserve_phase: bool,
    swing_effect: Option<SwingEffect>,
}

impl Default for AnimationSheet {
    fn default() -> Self {
        Self {
            columns: 13,
            cell: 64.0,
            clips: [
                Clip::new(3, 0.5).in_rows([14, 15, 12, 13]),
                // Column 0 of a walk row is the standing pose; the loop is columns 1-8.
                // Including it puts a stand-still hitch in every stride.
                Clip::new(8, 0.1).starting_at(1).in_rows([10, 11, 8, 9]),
                Clip::new(9, 0.1).in_rows([18, 19, 16, 17]),
                Clip::paced(&LPC_FALL).in_rows([20; 4]),
                // The longest stride of the walk.
                Clip::new(1, 0.1).starting_at(2).in_rows([10, 11, 8, 9]),
            ],
            trunk: Vec2::new(2.0, -14.0),
            drop: 0.0,
            preserve_phase: false,
            swing_effect: None,
        }
    }
}

impl AnimationSheet {
    /// The knight's unarmed, axe and staff sheets (`tools/sprites/lpc_sheet.py` builds them): the
    /// LPC layout with a 4-frame breathing idle and a 7-frame death.
    pub(super) fn knight() -> Self {
        let mut sheet = Self::default();
        sheet.clips[CharacterAnimationState::Idle.index()] =
            Clip::new(4, 0.3).in_rows([14, 15, 12, 13]);
        sheet.clips[CharacterAnimationState::Dying.index()] =
            Clip::paced(&KNIGHT_FALL).in_rows([20; 4]);
        sheet
    }

    /// Flapping flier layout sharing one wingbeat loop.
    pub(super) fn bat() -> Self {
        let flap = Clip::new(4, 0.12).in_rows([0, 1, 2, 3]);
        Self {
            columns: 4,
            cell: 32.0,
            clips: [
                flap,
                flap,
                flap,
                Clip::paced(&BAT_FALL).backwards().in_rows([0, 1, 2, 3]),
                flap,
            ],
            trunk: Vec2::new(0.0, -16.0),
            drop: 7.0,
            preserve_phase: true,
            swing_effect: None,
        }
    }

    /// The 3/4 sheets `tools/sprites/sheet34.py` packs: 96px cells, 10 columns, rows for idle,
    /// walk and attack (down, right, up, left each), then one death. An attack takes its frame
    /// from its [`Swing`].
    fn three_quarter(
        idle: Clip,
        walk: Clip,
        attack_frames: usize,
        pace: &'static [f32],
        trunk: Vec2,
    ) -> Self {
        Self {
            columns: 10,
            cell: 96.0,
            clips: [
                idle.in_rows([0, 1, 2, 3]),
                walk.in_rows([4, 5, 6, 7]),
                Clip::new(attack_frames, 0.1).in_rows([8, 9, 10, 11]),
                Clip::paced(pace).in_rows([12; 4]),
                Clip::new(1, 0.1).in_rows([4, 5, 6, 7]),
            ],
            trunk,
            drop: 0.0,
            preserve_phase: false,
            swing_effect: None,
        }
    }

    /// The knight with his sword. Four more rows hold his dodge, which takes its frame from its
    /// [`Dodge`].
    pub(super) fn knight_sword() -> Self {
        let mut sheet = Self::three_quarter(
            Clip::new(4, 0.3),
            Clip::new(8, 0.1).with_stride(KNIGHT_STRIDE),
            8,
            &KNIGHT_FALL,
            Vec2::new(-5.0, -24.0),
        );
        sheet.clips[CharacterAnimationState::Dodging.index()] =
            Clip::new(DODGE_FRAMES.len(), 0.1).in_rows([13, 14, 15, 16]);
        sheet.swing_effect = Some(SwingEffect {
            first_frame: 3,
            first_row: 0,
            heavy_row: 12,
            looks: Some(LookRows {
                first_body_row: 17,
                body_rows: 8,
                first_row: 0,
            }),
        });
        sheet
    }

    /// The Kingdom warrior (Game Bible, Art pipeline 8).
    pub(super) fn warrior() -> Self {
        let walk = Clip::new(8, 0.1).with_stride(WARRIOR_STRIDE);
        let mut sheet = Self::three_quarter(
            Clip::new(4, 0.3),
            walk,
            10,
            &WARRIOR_FALL,
            Vec2::new(-6.0, -24.0),
        );
        sheet.swing_effect = Some(SwingEffect {
            first_frame: 2,
            first_row: 4,
            heavy_row: 4,
            looks: Some(LookRows {
                first_body_row: 13,
                body_rows: 4,
                first_row: 12,
            }),
        });
        sheet
    }

    /// The Risen (Game Bible, Art experiments 8.4).
    pub(super) fn risen() -> Self {
        let idle = Clip::new(8, 0.15).with_opening_hold(Interval::new(0.3, 1.5));
        let walk = Clip::new(8, 0.15).with_stride(RISEN_STRIDE);
        let mut sheet = Self::three_quarter(idle, walk, 8, &RISEN_FALL, Vec2::new(12.0, -23.0));
        sheet.swing_effect = Some(SwingEffect {
            first_frame: 4,
            first_row: 8,
            heavy_row: 8,
            looks: None,
        });
        sheet
    }

    /// How its death is drawn, for [`Corpse`].
    pub(super) fn fall(&self) -> Fall {
        Fall {
            lands: self.clips[CharacterAnimationState::Dying.index()][0]
                .pace
                .iter()
                .sum(),
            trunk: self.trunk,
            drop: self.drop,
        }
    }

    fn get(&self, state: CharacterAnimationState, direction: FacingDirection) -> &Clip {
        &self.clips[state.index()][direction.index()]
    }
}

/// Turns to face a target this close instead of the way it walks, so an enemy circling or
/// backing off keeps its eyes, and its next blow, on the target.
#[derive(Component, Clone, Copy, Debug)]
#[component(immutable)]
pub(in crate::character) struct FacesTarget {
    pub within: f32,
}

fn update_animation_state(
    mut characters: Query<(
        Entity,
        &Transform,
        &Kinematics,
        &StatMultipliers,
        Option<&KnockedBack>,
        Option<&Dodge>,
        &Vision,
        Option<&Health>,
        Option<&FacesTarget>,
        &mut CharacterAnimationState,
        &mut FacingDirection,
    )>,
    actions: ActionStatus,
    known_targets: KnownTargets,
) {
    for (
        character,
        transform,
        kinematics,
        stat_multipliers,
        knocked_back,
        dodge,
        vision,
        health,
        faces_target,
        mut state,
        mut facing,
    ) in &mut characters
    {
        if health.is_none_or(|h| h.hp <= 0.0) {
            state.set_if_neq(CharacterAnimationState::Dying);
            continue;
        }

        if let Some(dodge) = dodge {
            state.set_if_neq(CharacterAnimationState::Dodging);
            facing.set_if_neq(dodge.facing());
            continue;
        }

        // Attacking takes priority over walking and idle. It turns the character to its aim once
        // and keeps that facing, so what it does goes where it looks.
        if actions.is_attacking(character) {
            if state.set_if_neq(CharacterAnimationState::Attacking)
                && vision.aim_direction != Vec2::ZERO
            {
                facing.set_if_neq(FacingDirection::from_nearest_axis(vision.aim_direction));
            }
            continue;
        }

        let is_walking = !kinematics.is_idle()
            && !stat_multipliers.is_stunned()
            && !knocked_back.is_some_and(KnockedBack::is_staggered);
        let to_target = faces_target.and_then(|faces| {
            let target = known_targets.target(character)?;
            let offset = target.believed_position() - transform.translation.xy();
            (target.distance() <= faces.within).then_some(offset)
        });
        if let Some(offset) = to_target.filter(|offset| *offset != Vec2::ZERO) {
            facing.set_if_neq(facing.settled_toward(offset));
        } else if is_walking {
            facing.set_if_neq(facing.settled_toward(kinematics.direction));
        }

        state.set_if_neq(if is_walking {
            CharacterAnimationState::Moving
        } else {
            CharacterAnimationState::Idle
        });
    }
}

/// Where a character is in its current clip.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct FrameCursor {
    clip: Option<(CharacterAnimationState, FacingDirection)>,
    frame: usize,
    /// Seconds the frame has shown.
    shown: f32,
    /// The clip's rolled [`Clip::opening_hold`].
    hold: f32,
}

impl FrameCursor {
    /// Follows the character to its current clip. Turning mid-walk or mid-idle keeps the step
    /// it was on; a new state starts its clip over.
    fn select(
        &mut self,
        state: CharacterAnimationState,
        facing: FacingDirection,
        clip: &Clip,
        preserve_phase: bool,
        roll: impl FnOnce(Interval) -> f32,
    ) {
        if self.clip == Some((state, facing)) {
            return;
        }
        let same_state = self.clip.is_some_and(|(previous, _)| previous == state);
        self.clip = Some((state, facing));
        if preserve_phase || (same_state && !state.plays_once()) {
            self.frame %= clip.frame_count;
        } else {
            self.start_over(clip, roll);
        }
    }

    fn start_over(&mut self, clip: &Clip, roll: impl FnOnce(Interval) -> f32) {
        self.frame = 0;
        self.shown = 0.0;
        self.hold = clip.opening_hold.map_or(0.0, roll);
    }

    /// Plays `delta_secs` of the clip.
    fn advance(
        &mut self,
        delta_secs: f32,
        clip: &Clip,
        plays_once: bool,
        mut roll: impl FnMut(Interval) -> f32,
    ) {
        self.shown += delta_secs;
        loop {
            let hold = if self.frame == 0 { self.hold } else { 0.0 };
            let due = clip.seconds_of(self.frame) + hold;
            if self.shown < due || due <= 0.0 {
                return;
            }
            let left_over = self.shown - due;
            if self.frame + 1 < clip.frame_count {
                self.frame += 1;
            } else if plays_once {
                return;
            } else {
                self.start_over(clip, &mut roll);
            }
            self.shown = left_over;
        }
    }
}

fn play_animations(
    time: Res<Time>,
    mut characters: Query<(
        &CharacterAnimationState,
        &FacingDirection,
        &AnimationSheet,
        &Kinematics,
        &StatMultipliers,
        Option<&Swing>,
        Option<&Dodge>,
        Option<&Corpse>,
        &mut FrameCursor,
        &mut Sprite,
        &mut Anchor,
    )>,
) {
    let roll = |range: Interval| range.pick_random_value();
    for (
        state,
        facing,
        sheet,
        kinematics,
        stat_multipliers,
        swing,
        dodge,
        corpse,
        mut cursor,
        mut sprite,
        mut anchor,
    ) in &mut characters
    {
        let mut clip = *sheet.get(*state, *facing);
        let is_attacking = *state == CharacterAnimationState::Attacking;
        if is_attacking {
            // Only casts play by this clock, so the motion on screen ends with the cast.
            clip.frame_seconds = STAFF_CAST_SECONDS / clip.frame_count as f32;
        }

        cursor.select(*state, *facing, &clip, sheet.preserve_phase, roll);
        let mut sprite_offset = corpse.map_or(Vec2::ZERO, Corpse::sprite_offset);
        if is_attacking && let Some(swing) = swing {
            cursor.frame = swing.frame().min(clip.frame_count - 1);
            let looks = sheet.swing_effect.and_then(|effect| effect.looks);
            if let Some(row) = looks.and_then(|looks| looks.body(swing)) {
                clip.row = row;
            }
            sprite_offset = swing.sprite_offset();
        } else if *state == CharacterAnimationState::Dodging
            && let Some(dodge) = dodge
        {
            cursor.frame = dodge.frame().min(clip.frame_count - 1);
        } else {
            let speed = kinematics.velocity(stat_multipliers.speed).length();
            cursor.advance(
                time.delta_secs() * clip.rate(speed),
                &clip,
                state.plays_once(),
                roll,
            );
        }

        let index = clip.row * sheet.columns + clip.column(cursor.frame);
        let shown_index = sprite.texture_atlas.as_ref().map(|atlas| atlas.index);
        if shown_index != Some(index)
            && let Some(atlas) = &mut sprite.texture_atlas
        {
            atlas.index = index;
        }
        // The anchor is the point of the picture that sits on the character.
        anchor.set_if_neq(Anchor(-sprite_offset / sheet.cell));
    }
}

/// Makes this sprite the swing effect of `fighter`. It is the fighter's child, so it sorts by
/// height with it: someone standing lower on screen is drawn over the effect.
#[derive(Component, Clone, Copy, Debug)]
struct SwingEffectOf {
    fighter: Entity,
}

/// The effect sprite of a fighter in mid-swing.
#[derive(Component, Clone, Copy, Debug)]
struct HasSwingEffect {
    effect: Entity,
}

fn on_swing_added(
    added: On<Add<Swing>>,
    mut commands: Commands,
    fighters: Query<(&AnimationSheet, &Swing)>,
    sprites: Res<SpriteAssets>,
    sprite_layouts: Res<SpriteSheetLayouts>,
) {
    let fighter = added.entity;
    let Ok((sheet, swing)) = fighters.get(fighter) else {
        return;
    };
    if sheet.swing_effect.is_none() {
        return;
    }
    let look_image = swing
        .look
        .sheet()
        .and_then(|look| sprites.look_swings.get(look));
    let (image, layout) = look_image.map_or(
        (&sprites.sword_swing, &sprite_layouts.sword_swing),
        |image| (image, &sprite_layouts.look_swing),
    );
    let effect = commands
        .spawn((
            Name::new("Swing effect"),
            SwingEffectOf { fighter },
            Sprite::from_atlas_image(
                image.clone(),
                TextureAtlas {
                    layout: layout.clone(),
                    index: 0,
                },
            ),
            Visibility::Hidden,
            ChildOf(fighter),
        ))
        .id();
    commands.entity(fighter).insert(HasSwingEffect { effect });
}

fn on_swing_removed(
    removed: On<Remove<Swing>>,
    mut commands: Commands,
    fighters: Query<&HasSwingEffect>,
) {
    if let Ok(&HasSwingEffect { effect }) = fighters.get(removed.entity) {
        commands.entity(effect).try_despawn();
        commands
            .entity(removed.entity)
            .try_remove::<HasSwingEffect>();
    }
}

/// Plays each effect on the body's frame: in front of a fighter facing us or sideways, behind
/// one facing away.
fn show_swing_effects(
    fighters: Query<(&Swing, &AnimationSheet)>,
    mut effects: Query<(&SwingEffectOf, &mut Sprite, &mut Visibility, &mut Transform)>,
) {
    for (&SwingEffectOf { fighter }, mut sprite, mut visibility, mut transform) in &mut effects {
        let Ok((swing, sheet)) = fighters.get(fighter) else {
            continue;
        };
        let picture = sheet.swing_effect.and_then(|effect| {
            if swing.look != SwordLook::Crescent {
                return Some(effect.looks?.picture(swing));
            }
            let first_row = if swing.is_heavy {
                effect.heavy_row
            } else {
                effect.first_row
            };
            let row = first_row + swing.facing.index();
            Some(row * SWING_EFFECT_COLUMNS + effect.column(swing.frame())?)
        });
        let Some(picture) = picture else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = picture;
        }
        let layer = match swing.facing {
            FacingDirection::Up => ZLayer::BehindSprite,
            FacingDirection::Down | FacingDirection::Left | FacingDirection::Right => {
                ZLayer::AboveSprite
            }
        };
        // In the other looks whoever is struck shows in front of the smear. Facing down he does
        // anyway.
        let depth = match (swing.look, swing.facing) {
            (SwordLook::Crescent, _) | (_, FacingDirection::Down) => layer.z(),
            _ => BEHIND_THE_STRUCK,
        };
        transform.translation = swing.sprite_offset().extend(depth);
        visibility.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::{KNIGHT_SWORD, RISEN_SWORD, WARRIOR_SWORD};

    const DOWN: FacingDirection = FacingDirection::Down;
    const IDLE: CharacterAnimationState = CharacterAnimationState::Idle;

    fn least(range: Interval) -> f32 {
        range.min()
    }

    #[test]
    fn a_loop_shows_each_frame_for_its_time() {
        let clip = Clip::new(3, 0.2);
        let mut cursor = FrameCursor::default();
        cursor.select(IDLE, DOWN, &clip, false, least);
        let mut frames = Vec::new();
        for _ in 0..7 {
            frames.push(cursor.frame);
            cursor.advance(0.101, &clip, false, least);
        }
        assert_eq!(frames, [0, 0, 1, 1, 2, 2, 0], "0.6 s loop in 0.1 s steps");
    }

    #[test]
    fn a_death_holds_its_last_frame() {
        let clip = Clip::new(3, 0.1);
        let mut cursor = FrameCursor::default();
        cursor.select(CharacterAnimationState::Dying, DOWN, &clip, false, least);
        for _ in 0..50 {
            cursor.advance(0.1, &clip, true, least);
        }
        assert_eq!(cursor.frame, 2, "holds the fall");
    }

    #[test]
    fn a_risen_hangs_on_its_first_idle_frame_for_a_rolled_time() {
        let sheet = AnimationSheet::risen();
        let clip = sheet.get(IDLE, DOWN);
        assert_eq!(
            clip.opening_hold,
            Some(Interval::new(0.3, 1.5)),
            "the Bible's range"
        );
        let mut cursor = FrameCursor::default();
        cursor.select(IDLE, DOWN, clip, false, |_| 1.0);
        cursor.advance(1.1, clip, false, |_| 1.0);
        assert_eq!(cursor.frame, 0, "still hanging");
        cursor.advance(0.1, clip, false, |_| 1.0);
        assert_eq!(cursor.frame, 1, "0.15 s after the hold");
    }

    #[test]
    fn turning_keeps_the_step_and_a_new_state_starts_over() {
        let walk = Clip::new(8, 0.1);
        let mut cursor = FrameCursor::default();
        let moving = CharacterAnimationState::Moving;
        cursor.select(moving, DOWN, &walk, false, least);
        cursor.advance(0.35, &walk, false, least);
        cursor.select(moving, FacingDirection::Left, &walk, false, least);
        assert_eq!(cursor.frame, 3, "same step after a turn");
        cursor.select(IDLE, FacingDirection::Left, &walk, false, least);
        assert_eq!(cursor.frame, 0, "standing starts over");
    }

    #[test]
    fn attack_clips_have_a_frame_for_every_swing_frame() {
        for (sheet, spec) in [
            (AnimationSheet::warrior(), &WARRIOR_SWORD),
            (AnimationSheet::risen(), &RISEN_SWORD),
            (AnimationSheet::knight_sword(), &KNIGHT_SWORD),
        ] {
            let clip = sheet.get(CharacterAnimationState::Attacking, DOWN);
            assert_eq!(
                clip.frame_count,
                spec.frames.len(),
                "drawn and timed frames"
            );
        }
    }

    #[test]
    fn the_swing_effect_covers_the_blow_but_not_the_wind_up() {
        for (sheet, spec) in [
            (AnimationSheet::warrior(), &WARRIOR_SWORD),
            (AnimationSheet::risen(), &RISEN_SWORD),
            (AnimationSheet::knight_sword(), &KNIGHT_SWORD),
        ] {
            let effect = sheet.swing_effect.expect("sword sheets have an effect");
            assert_eq!(effect.column(0), None, "the wind-up shows the blade");
            for (first, _) in spec.strike {
                assert!(effect.column(first).is_some(), "drawn on the blow");
            }
        }
    }
}
