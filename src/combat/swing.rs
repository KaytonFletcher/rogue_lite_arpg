//! Melee swings: their timing and shape, and the systems that play them out.
//!
//! A melee weapon's action use starts a [`Swing`] on its fighter, the only clock of the attack.
//! The sprite shows its frame, the blade hurts only on its strike frames, and moving or attacking
//! again waits for its cancel frames, so what the player sees and what the rules do cannot drift
//! apart. The swing ends the use, and an interrupted use ends the swing.

use bevy::prelude::*;

use super::hitbox::HurtBox;
use crate::prelude::*;
use crate::tuning::{
    ATTACK_BUFFER_SECONDS, CLASH_ANSWER_SECONDS, CLASH_HIT_STOP, CLASH_SECONDS, CLASH_SHAKE,
    CLASH_SHOVE, CLASH_STAGGER, FIGHT_RANGE, GIVEN_BACK, HEAVY_JOLT, HIT_SHAKE_SECONDS, HURT_JOLT,
    KICK, KICK_PER_DAMAGE, KICK_SECONDS, KILL_HIT_STOP, KILL_JOLT, MOST_KICK, THROWN_OPEN_FRAMES,
};

/// What shows where a blow lands (`vfx/blows.rs`, `vfx/star.rs`), apart from blood.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HitMark {
    /// A small white slash and a few pale sparks.
    #[default]
    Slash,
    /// Nothing but the flash: teeth and spells show their own.
    Bare,
    /// No mark: all of the victim goes white, and square bits of light shoot off. For
    /// weapons with smears.
    WhiteOut,
}

/// What a landed blow does besides damage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Impact {
    /// Distance the target is pushed.
    pub knockback: f32,
    /// Seconds the target can't act.
    pub stagger: f32,
    /// Seconds game time freezes when the player deals or takes the blow.
    pub hit_stop: f32,
    /// Peak camera shake in art pixels, with the freeze.
    pub shake: f32,
    /// The last of a row of blows, or as hard as one.
    pub is_heavy: bool,
    /// Stops even a swing its fighter is committed to.
    pub breaks: bool,
    pub mark: HitMark,
}

/// Goes through the blows of a weapon in order, for a fighter who makes more than its first.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Combo {
    next: usize,
    /// Game time until which another swing is still in the row.
    open_until: f32,
    /// A blow out of the row that comes next, and the game time until which it does.
    called: Option<(usize, f32)>,
}

impl Combo {
    /// Counts a swing that starts at `now` and returns which of `blows` it is: the one that was
    /// called for, or else the next in the row.
    pub fn count(&mut self, blows: &[SwingSpec], now: f32) -> usize {
        let called = self
            .called
            .take()
            .filter(|&(blow, until)| blow < blows.len() && now <= until)
            .map(|(blow, _)| blow);
        let row = blows.iter().take_while(|blow| blow.in_a_row).count();
        let blow = called.unwrap_or(if now > self.open_until {
            0
        } else {
            self.next % row.max(1)
        });
        let spec = &blows[blow];
        self.next = if spec.in_a_row {
            blow + 1
        } else {
            spec.leads_to
        };
        self.open_until = now + spec.cooldown() + spec.row_grace;
        blow
    }

    /// Has the next swing be `blow`, if it starts by `until`. The answer to a clash is not given up
    /// for another.
    pub fn call(&mut self, blow: usize, until: f32) {
        let now = until - ATTACK_BUFFER_SECONDS;
        let has_answer = self
            .called
            .is_some_and(|(called, ends)| called == GIVEN_BACK && now < ends);
        if !has_answer {
            self.called = Some((blow, until));
        }
    }
}

/// The step a fighter takes into a swing.
#[derive(Clone, Copy, Debug)]
pub struct Lunge {
    /// Distance by facing direction ([`FacingDirection::index`]).
    pub distance: [f32; 4],
    /// First and last frame of the step.
    pub frames: (usize, usize),
    /// Steps where the fighter aims rather than along its facing.
    pub along_aim: bool,
    /// For art that already draws the step: the sprite stays back by the distance moved until
    /// the lunge's last frame, then catches up with the body by the end of this frame.
    pub held_back_until: Option<usize>,
}

impl Lunge {
    pub const NONE: Self = Self {
        distance: [0.0; 4],
        frames: (0, 0),
        along_aim: false,
        held_back_until: None,
    };
}

/// How one kind of swing plays out. Frames count from 0 and match the drawn attack.
#[derive(Debug)]
pub struct SwingSpec {
    /// Seconds each frame shows.
    pub frames: &'static [f32],
    /// First frame from which a blow no longer stops the swing; the frame count for never.
    pub commit: usize,
    /// First and last damaging frame, by facing direction ([`FacingDirection::index`]).
    pub strike: [(usize, usize); 4],
    /// First frame movement may cut the swing short from; the frame count for never.
    pub move_cancel: usize,
    /// First frame the next swing may start from.
    pub chain: usize,
    /// Seconds from then on in which the next still counts as in a row with it. Where its drawing
    /// starts in the pose this one ends in, no longer than he holds that.
    pub row_grace: f32,
    /// How far the blade reaches from the fighter's chest to the edge of a hurtbox.
    pub reach: f32,
    /// Half the arc the blade covers around the facing direction, in degrees.
    pub half_angle: f32,
    /// Distance between fighters at which an AI starts this swing.
    pub engage_distance: f32,
    /// Fraction of movement speed kept until movement may cancel.
    pub move_scale: f32,
    pub lunge: Lunge,
    pub damage: Damage,
    pub impact: Impact,
    /// Comes straight down and throws up the ground ahead, whether it hits anyone or not.
    pub ends_in_ground: bool,
    /// Whether it comes in its turn as the fighter keeps on swinging. Others have to be called for
    /// ([`Combo::call`]), and stand after those.
    pub in_a_row: bool,
    /// Goes where the fighter aims rather than the way he faces: a thrust, too narrow to be off.
    pub along_aim: bool,
    /// First frame from which he no longer follows his target with it.
    pub aims_until: usize,
    /// The frame he stays in for as long as the button is held.
    pub holds: Option<usize>,
    /// Which one of the row comes after one that is not in it.
    pub leads_to: usize,
}

impl SwingSpec {
    /// Seconds from the start until `frame` begins.
    pub fn start_of(&self, frame: usize) -> f32 {
        self.frames.iter().take(frame).sum()
    }

    pub fn seconds(&self) -> f32 {
        self.frames.iter().sum()
    }

    /// Seconds from one swing starting to the earliest next one.
    pub fn cooldown(&self) -> f32 {
        self.start_of(self.chain)
    }

    /// Whether the blade covers a hurtbox: some part of the box is within reach and inside the
    /// arc drawn toward `facing`.
    pub fn covers(&self, chest: Vec2, facing: Vec2, target: Rect) -> bool {
        let nearest = chest.clamp(target.min, target.max) - chest;
        if nearest.length() > self.reach {
            return false;
        }
        let inside_arc =
            |offset: Vec2| offset.angle_to(facing).abs() <= self.half_angle.to_radians();
        let middle = target.center() - chest;
        // Someone pressed against the fighter's back touches its chest, but the blade goes the
        // other way.
        let stands_inside = middle.length() < STANDS_INSIDE;
        let is_touching = nearest.length_squared() < 1.0;
        stands_inside || inside_arc(middle) || (!is_touching && inside_arc(nearest))
    }
}

/// Closer than this, two fighters stand in the same place and neither is behind the other.
const STANDS_INSIDE: f32 = 8.0;

/// Makes these blows whatever melee weapon is in hand, for enemies whose art has its own timing.
#[derive(Component, Clone, Copy, Debug)]
#[component(immutable)]
pub struct FightingStyle(pub &'static [SwingSpec]);

/// A swing in progress, on the fighter.
#[derive(Component, Debug)]
pub struct Swing {
    pub spec: &'static SwingSpec,
    /// The weapon being swung, the source of the action use this swing plays out.
    pub item: Entity,
    /// Locked when the swing starts; the sprite and the blade both follow it.
    pub facing: FacingDirection,
    /// Which of the weapon's blows it is. Each has its own rows in the sheets.
    pub blow: usize,
    /// The attacker's damage multiplier when the swing started.
    damage_scale: f32,
    /// Hurtboxes already hit; one swing hurts each once.
    damaged: Vec<Entity>,
    aim: Vec2,
    elapsed: f32,
    previous: f32,
    stepped: f32,
    /// Whether the button is still held, for a blow that waits for that ([`SwingSpec::holds`]).
    pub is_held: bool,
    /// Whether it has cut a spell: one swing cuts one.
    pub(super) has_cut_spell: bool,
    /// The blow of the same weapon this one goes on into, if it does.
    goes_on: Option<(&'static SwingSpec, usize)>,
}

/// How far a blow along the aim may be off the way its fighter faces, in degrees.
const MOST_ASIDE: f32 = 50.0;

impl Swing {
    pub fn new(
        spec: &'static SwingSpec,
        blow: usize,
        item: Entity,
        facing: FacingDirection,
        aim: Vec2,
        damage_scale: f32,
    ) -> Self {
        Self {
            spec,
            item,
            facing,
            blow,
            damage_scale,
            damaged: Vec::new(),
            aim: near(facing, aim),
            elapsed: 0.0,
            previous: 0.0,
            stepped: 0.0,
            is_held: false,
            has_cut_spell: false,
            goes_on: None,
        }
    }

    /// Has it go on into `blow` of the same weapon instead of ending.
    pub fn go_on_into(&mut self, spec: &'static SwingSpec, blow: usize) {
        self.goes_on = Some((spec, blow));
    }

    /// The next one, once this has nothing left to do before it.
    fn gone_on(&self) -> Option<Self> {
        let (spec, blow) = self.goes_on?;
        let is_due = self.elapsed >= self.spec.start_of(self.spec.move_cancel);
        is_due.then(|| {
            Self::new(
                spec,
                blow,
                self.item,
                self.facing,
                self.aim,
                self.damage_scale,
            )
        })
    }

    /// Follows the target with a blow along the aim, until its fighter has made up his mind.
    fn aim_at(&mut self, aim: Vec2) {
        if self.spec.along_aim && self.frame() < self.spec.aims_until && aim != Vec2::ZERO {
            self.aim = near(self.facing, aim);
        }
    }

    /// Which way the blade goes.
    pub fn blade_direction(&self) -> Vec2 {
        if self.spec.along_aim {
            self.aim
        } else {
            self.facing.to_vec2()
        }
    }

    /// How far a blow along the aim is turned from the way it is drawn, once it cuts.
    pub fn turned(&self) -> f32 {
        let (first, _) = self.spec.strike[self.facing.index()];
        if self.spec.along_aim && self.frame() >= first {
            self.facing.to_vec2().angle_to(self.aim)
        } else {
            0.0
        }
    }

    /// Whether another blade that meets this one now stops it: in the moment before it cuts.
    fn invites_clash(&self) -> bool {
        let until = self.spec.start_of(self.spec.strike[self.facing.index()].0) - self.elapsed;
        (0.0..=CLASH_SECONDS).contains(&until)
    }

    /// Whether he keeps it drawn back for as long as the button is held.
    pub fn is_holding(&self) -> bool {
        self.is_held && self.spec.holds == Some(self.frame())
    }

    /// Whether the blade starts to hurt this frame.
    pub fn starts_striking(&self) -> bool {
        let start = self.spec.start_of(self.spec.strike[self.facing.index()].0);
        self.previous < start && start <= self.elapsed
    }

    fn tick(&mut self, delta_secs: f32) {
        self.previous = self.elapsed;
        self.elapsed += delta_secs;
        if let Some(frame) = self.spec.holds.filter(|_| self.is_held) {
            let end = self.spec.start_of(frame + 1) - 0.001;
            if self.previous <= end {
                self.elapsed = self.elapsed.min(end);
            }
        }
    }

    /// The frame on screen, the last one once the swing is over.
    pub fn frame(&self) -> usize {
        self.frame_in(0.0)
    }

    /// The one that will be in so many seconds.
    pub fn frame_in(&self, seconds: f32) -> usize {
        let mut end = 0.0;
        for (index, lasts) in self.spec.frames.iter().enumerate() {
            end += lasts;
            if self.elapsed + seconds < end {
                return index;
            }
        }
        self.spec.frames.len() - 1
    }

    /// The share of the wind-up from which he keeps still: its last frame.
    pub fn still_from(&self) -> f32 {
        let (hits, _) = self.spec.strike[self.facing.index()];
        self.spec.start_of(hits.saturating_sub(1)) / self.spec.start_of(hits)
    }

    fn is_over(&self) -> bool {
        self.elapsed >= self.spec.seconds()
    }

    /// Whether the blade hurts right now. A slow frame that jumps past the damaging frames still
    /// counts once.
    fn is_striking(&self) -> bool {
        let (first, last) = self.spec.strike[self.facing.index()];
        self.elapsed >= self.spec.start_of(first) && self.previous < self.spec.start_of(last + 1)
    }

    /// Whether the fighter swings on through a blow.
    pub fn is_committed(&self) -> bool {
        self.elapsed >= self.spec.start_of(self.spec.commit)
    }

    /// Whether the fighter may cut this swing short with the next one.
    pub fn may_chain(&self) -> bool {
        self.elapsed >= self.spec.start_of(self.spec.chain)
    }

    /// Whether the blade is in the middle of its cut, whichever way it goes.
    pub fn is_cutting(&self) -> bool {
        let (first, last) = self.spec.strike[self.facing.index()];
        (self.spec.start_of(first)..self.spec.start_of(last + 1)).contains(&self.elapsed)
    }

    /// The share of the wind-up that is over; 1 from the first frame that hurts on.
    pub fn wound_up(&self) -> f32 {
        let start = self.spec.start_of(self.spec.strike[self.facing.index()].0);
        (self.elapsed / start).min(1.0)
    }

    pub fn movement_may_cancel(&self) -> bool {
        self.elapsed >= self.spec.start_of(self.spec.move_cancel)
    }

    /// Whether the step into the swing starts this frame.
    pub fn starts_lunge(&self) -> bool {
        let lunge = &self.spec.lunge;
        let start = self.spec.start_of(lunge.frames.0);
        lunge.distance[self.facing.index()] > 0.0 && self.previous < start && start <= self.elapsed
    }

    /// Which way the step goes.
    pub fn step_direction(&self) -> Vec2 {
        if self.spec.lunge.along_aim {
            self.aim
        } else {
            self.facing.to_vec2()
        }
    }

    fn step_so_far(&self) -> f32 {
        let lunge = &self.spec.lunge;
        let start = self.spec.start_of(lunge.frames.0);
        let end = self.spec.start_of(lunge.frames.1 + 1);
        let progress = ((self.elapsed - start) / (end - start)).clamp(0.0, 1.0);
        lunge.distance[self.facing.index()] * progress
    }

    /// Distance to move this physics step for the lunge to keep up with the animation.
    pub fn take_step(&mut self) -> Vec2 {
        let target = self.step_so_far();
        let step = target - self.stepped;
        self.stepped = target;
        self.step_direction() * step
    }

    /// How far the sprite is drawn from the body while the art draws the step itself.
    pub fn sprite_offset(&self) -> Vec2 {
        let Some(last) = self.spec.lunge.held_back_until else {
            return Vec2::ZERO;
        };
        let release = self.spec.start_of(self.spec.lunge.frames.1);
        let caught_up = self.spec.start_of(last + 1);
        let held = 1.0 - ((self.elapsed - release) / (caught_up - release)).clamp(0.0, 1.0);
        // Whole art pixels, or the sprite shimmers.
        (-self.step_direction() * self.stepped * held).round()
    }
}

/// `aim` as far as a fighter who faces `facing` can turn a blow toward it.
fn near(facing: FacingDirection, aim: Vec2) -> Vec2 {
    let ahead = facing.to_vec2();
    let Some(aim) = aim.try_normalize() else {
        return ahead;
    };
    let most = MOST_ASIDE.to_radians();
    Vec2::from_angle(ahead.angle_to(aim).clamp(-most, most)).rotate(ahead)
}

/// Height of a fighter's chest over its center, where the blade is swung from. Hurtboxes are
/// centered at the same height.
const CHEST_OFFSET: Vec2 = Vec2::new(0.0, -8.0);

impl Swing {
    /// Whether its blade meets a spell over `target`, made by a fighter standing at `place`.
    pub(super) fn meets(&self, place: Vec2, target: Rect) -> bool {
        let chest = place + CHEST_OFFSET + self.sprite_offset();
        self.is_striking()
            && !self.has_cut_spell
            && self.spec.covers(chest, self.blade_direction(), target)
    }
}

/// Advances every swing, and ends its use when it is over or when its fighter walks out of the
/// recovery. One that goes on into another becomes that one instead.
pub(super) fn advance_swings(
    time: Res<Time>,
    mut commands: Commands,
    mut fighters: Query<(&mut Swing, &Kinematics, &Vision)>,
) {
    for (mut swing, kinematics, vision) in &mut fighters {
        swing.aim_at(vision.aim_direction);
        swing.tick(time.delta_secs());
        if let Some(next) = swing.gone_on() {
            *swing = next;
            continue;
        }
        let walks_off = swing.movement_may_cancel() && !kinematics.is_idle();
        if swing.is_over() || walks_off {
            commands.trigger(StopAction { source: swing.item });
        }
    }
}

/// Blades have met: that of `entity`, about to cut, and that of `by`, which stopped it.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct Clash {
    pub entity: Entity,
    pub by: Entity,
    pub direction: Vec2,
}

/// Hurts every opponent the blade covers, once per swing, while a damaging frame shows. The
/// player's blade stops one that is about to cut instead.
pub(super) fn strike_with_swings(
    mut commands: Commands,
    mut fighters: Query<(Entity, &mut Swing, &Transform, &CombatSide)>,
    hurtboxes: Query<(Entity, &HurtBox, &GlobalTransform, &ChildOf)>,
    sides: Query<&CombatSide>,
) {
    let about_to_cut: Vec<Entity> = fighters
        .iter()
        .filter(|(_, swing, _, side)| **side == CombatSide::Enemy && swing.invites_clash())
        .map(|(fighter, ..)| fighter)
        .collect();
    for (attacker, mut swing, transform, side) in &mut fighters {
        if !swing.is_striking() {
            continue;
        }
        // The blade swings from the body on screen, which a lunge draws behind the real one.
        let chest = transform.translation.xy() + CHEST_OFFSET + swing.sprite_offset();
        let facing = swing.blade_direction();
        for (hurtbox, shape, hurtbox_transform, child_of) in &hurtboxes {
            let is_opponent = sides
                .get(child_of.parent())
                .is_ok_and(|other_side| *other_side == side.opposite());
            if !is_opponent || swing.damaged.contains(&hurtbox) {
                continue;
            }
            let center = hurtbox_transform.translation().xy();
            let target = Rect::from_center_size(center, shape.size);
            if !swing.spec.covers(chest, facing, target) {
                continue;
            }
            swing.damaged.push(hurtbox);
            let direction = (center - chest).normalize_or(facing);
            if *side == CombatSide::Ally && about_to_cut.contains(&child_of.parent()) {
                commands.trigger(Clash {
                    entity: child_of.parent(),
                    by: attacker,
                    direction,
                });
                continue;
            }
            commands.trigger(AttemptDamage {
                entity: hurtbox,
                damage: swing.spec.damage.scaled(swing.damage_scale),
                source_item: Some(swing.item),
                attacker: Some(attacker),
                direction: Some(direction),
                impact: Some(swing.spec.impact),
                ..default()
            });
        }
    }
}

/// On one whose blow was stopped, until he has caught himself: his sword arm is flung wide and he
/// reels.
#[derive(Component, Clone, Copy, Debug)]
pub struct ThrownOpen {
    age: f32,
    seconds: f32,
}

impl ThrownOpen {
    pub fn new(seconds: f32) -> Self {
        Self { age: 0.0, seconds }
    }

    /// The frame of it that shows. The last one holds.
    pub fn frame(&self) -> usize {
        let mut left = self.age;
        THROWN_OPEN_FRAMES
            .iter()
            .take_while(|seconds| {
                left -= **seconds;
                left >= 0.0
            })
            .count()
    }
}

pub(super) fn close_again(
    time: Res<Time>,
    mut commands: Commands,
    mut open: Query<(Entity, &mut ThrownOpen)>,
) {
    for (fighter, mut open) in &mut open {
        open.age += time.delta_secs();
        if open.age >= open.seconds {
            commands.entity(fighter).try_remove::<ThrownOpen>();
        }
    }
}

/// The one whose blade was stopped is thrown open, and the other may give his blow back.
pub(super) fn on_clash(
    clash: On<Clash>,
    mut commands: Commands,
    time: Res<Time>,
    swings: Query<&Swing>,
    kinds: Query<&EnemyKind>,
    mut combos: Query<&mut Combo>,
    mut hit_stop: ResMut<HitStop>,
    mut shake: ResMut<CameraShake>,
) {
    if let Ok(swing) = swings.get(clash.entity) {
        commands.trigger(StopAction { source: swing.item });
    }
    // A Risen is heavier, and open for less long.
    let is_heavy = kinds.get(clash.entity) == Ok(&EnemyKind::Risen);
    let part = if is_heavy { 0.7 } else { 1.0 };
    commands.entity(clash.entity).try_insert((
        KnockedBack::new(clash.direction, CLASH_SHOVE * part, CLASH_STAGGER * part),
        ThrownOpen::new(CLASH_STAGGER * part),
    ));
    if let Ok(mut combo) = combos.get_mut(clash.by) {
        combo.call(GIVEN_BACK, time.elapsed_secs() + CLASH_ANSWER_SECONDS);
    }
    hit_stop.request(CLASH_HIT_STOP);
    shake.start(CLASH_SHAKE, HIT_SHAKE_SECONDS);
    shake.kick(clash.direction * KICK, KICK_SECONDS);
}

/// A landed blow the player deals or takes gets weight: a brief hit-stop, a jolt of the camera and
/// a kick along the blow, all sized by weapon and wound, and more for a kill. The last kill of a
/// fight also slows time for a moment. Fights the player only watches stay plain.
pub(super) fn on_blow_landed_give_weight(
    hit: On<DamageDealt>,
    players: Query<&Transform, With<Player>>,
    fighters: Query<(&Health, &Transform, &CombatSide)>,
    mut hit_stop: ResMut<HitStop>,
    mut shake: ResMut<CameraShake>,
) {
    let Some(impact) = hit.impact else {
        return;
    };
    let hurt_player = players.get(hit.entity).ok();
    let striking_player = hit.attacker.and_then(|attacker| players.get(attacker).ok());
    let Some(player) = hurt_player.or(striking_player) else {
        return;
    };

    let kills = fighters
        .get(hit.entity)
        .is_ok_and(|(health, ..)| health.is_dead());
    let jolt = if hurt_player.is_some() {
        HURT_JOLT
    } else if kills {
        KILL_JOLT
    } else if impact.is_heavy {
        HEAVY_JOLT
    } else {
        1.0
    };
    let kick = ((KICK + hit.damage * KICK_PER_DAMAGE) * jolt).min(MOST_KICK);
    shake.start(impact.shake * jolt, HIT_SHAKE_SECONDS);
    shake.kick(hit.direction.unwrap_or_default() * kick, KICK_SECONDS);
    hit_stop.request(if kills {
        KILL_HIT_STOP
    } else {
        impact.hit_stop
    });

    let fight_goes_on = fighters.iter().any(|(health, transform, side)| {
        *side == CombatSide::Enemy
            && !health.is_dead()
            && transform.translation.xy().distance(player.translation.xy()) < FIGHT_RANGE
    });
    if kills && !fight_goes_on {
        hit_stop.slow_down_after();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::{KNIGHT_AXE, KNIGHT_SWORD, RISEN_SWORD, SCYTHE, THRUST, WARRIOR_SWORD};

    /// Every blow there is.
    fn all_blows() -> impl Iterator<Item = &'static SwingSpec> {
        KNIGHT_SWORD
            .iter()
            .chain(&KNIGHT_AXE)
            .chain(&WARRIOR_SWORD)
            .chain(&RISEN_SWORD)
    }

    fn swing(spec: &'static SwingSpec, facing: FacingDirection) -> Swing {
        Swing::new(spec, 0, Entity::PLACEHOLDER, facing, facing.to_vec2(), 1.0)
    }

    /// Seconds at which the swing first and last hurts, stepping at 1 ms.
    fn strike_window(spec: &'static SwingSpec, facing: FacingDirection) -> (f32, f32) {
        let mut swing = swing(spec, facing);
        let mut window: Option<(f32, f32)> = None;
        while !swing.is_over() {
            swing.tick(0.001);
            if swing.is_striking() {
                window = Some((window.map_or(swing.elapsed, |w| w.0), swing.elapsed));
            }
        }
        window.expect("every swing has damaging frames")
    }

    fn assert_near(left: f32, right: f32, what: &str) {
        assert!((left - right).abs() < 0.003, "{what}: {left} vs {right}");
    }

    #[test]
    fn warrior_hits_on_the_frame_the_art_draws() {
        let chop = &WARRIOR_SWORD[0];
        for facing in [
            FacingDirection::Down,
            FacingDirection::Up,
            FacingDirection::Right,
            FacingDirection::Left,
        ] {
            let window = strike_window(chop, facing);
            assert_near(window.0, 0.44, "strike start");
            assert_near(window.1, 0.49, "strike end");
        }
        assert_near(chop.seconds(), 1.14, "attack length");
        assert_near(chop.start_of(chop.move_cancel), 0.82, "cancel");
    }

    #[test]
    fn risen_has_a_long_tell_one_damaging_slot_and_a_punish_window() {
        let window = strike_window(&RISEN_SWORD[0], FacingDirection::Down);
        assert_near(window.0, 0.95, "tell");
        assert_near(window.1 - window.0, 0.07, "damaging slot");
        assert_near(RISEN_SWORD[0].seconds() - window.1, 0.51, "punish window");
        let mut swing = swing(&RISEN_SWORD[0], FacingDirection::Down);
        while !swing.is_over() {
            assert!(!swing.movement_may_cancel(), "a Risen drags its swing out");
            swing.tick(0.01);
        }
    }

    #[test]
    fn a_long_frame_cannot_skip_the_blow() {
        let mut swing = swing(&WARRIOR_SWORD[0], FacingDirection::Down);
        swing.tick(0.3);
        assert!(!swing.is_striking(), "still winding up");
        swing.tick(0.2);
        assert!(swing.is_striking(), "the frame jumped over the blow");
        swing.tick(0.1);
        assert!(!swing.is_striking(), "the blow counts once");
    }

    #[test]
    fn the_player_answers_faster_than_enemies_and_can_swing_again_first() {
        let tell = |blows: &'static [SwingSpec]| strike_window(&blows[0], FacingDirection::Down).0;
        assert!(tell(&KNIGHT_SWORD) < 0.15, "the sword comes out promptly");
        assert!(tell(&KNIGHT_SWORD) < tell(&KNIGHT_AXE), "axes are slower");
        assert!(
            tell(&KNIGHT_AXE) < tell(&WARRIOR_SWORD),
            "enemies show more"
        );
        for blow in &KNIGHT_SWORD {
            assert!(blow.cooldown() < blow.seconds(), "chains");
        }
    }

    #[test]
    fn strike_frames_exist_in_every_swing() {
        for spec in all_blows() {
            for (first, last) in spec.strike {
                assert!(first <= last && last < spec.chain, "blow before chaining");
                assert!(last < spec.move_cancel, "walking can't skip the blow");
            }
            assert!(spec.chain <= spec.frames.len(), "chain frame exists");
        }
    }

    #[test]
    fn swinging_on_goes_through_the_blows_and_a_pause_starts_over() {
        let mut combo = Combo::default();
        let mut now = 0.0;
        let mut count = |pause: f32| {
            let blow = combo.count(&KNIGHT_SWORD, now + pause);
            now += pause + KNIGHT_SWORD[blow].cooldown();
            blow
        };
        let row: Vec<_> = (0..6).map(|_| count(0.02)).collect();
        assert_eq!(row, [0, 1, 2, 0, 1, 2], "in a row");
        assert_eq!(count(0.02), 0, "first again");
        assert_eq!(count(0.3), 0, "he has put the sword down by then");
        assert_eq!(count(0.2), 1, "he still holds the end of the last one");
    }

    #[test]
    fn a_blow_that_is_called_for_comes_next_and_leads_back_into_the_row() {
        let mut combo = Combo::default();
        combo.call(THRUST, 1.0);
        assert_eq!(combo.count(&KNIGHT_SWORD, 0.5), THRUST, "as called");
        assert_eq!(combo.count(&KNIGHT_SWORD, 0.8), 1, "then the swipe back");
        combo.call(THRUST, 1.0);
        assert_eq!(combo.count(&KNIGHT_SWORD, 5.0), 0, "too late");
        combo.call(SCYTHE, 9.0);
        assert_eq!(combo.count(&KNIGHT_AXE, 8.0), 0, "an axe has none");
    }

    #[test]
    fn a_held_blow_waits_and_then_goes_on() {
        let mut swing = swing(&KNIGHT_SWORD[SCYTHE], FacingDirection::Down);
        swing.is_held = true;
        for _ in 0..200 {
            swing.tick(0.01);
        }
        assert_eq!(swing.frame(), 2, "drawn back");
        assert!(!swing.is_striking());
        swing.is_held = false;
        swing.tick(0.01);
        assert_eq!(swing.frame(), 3, "let go");
        assert!(swing.is_striking());
    }

    #[test]
    fn a_blade_can_be_stopped_only_just_before_it_cuts() {
        let mut swing = swing(&WARRIOR_SWORD[0], FacingDirection::Down);
        let mut open = Vec::new();
        while !swing.is_over() {
            swing.tick(0.001);
            if swing.invites_clash() {
                open.push(swing.elapsed);
            }
        }
        assert_near(open[0], 0.44 - CLASH_SECONDS, "from");
        assert!(*open.last().expect("some") <= 0.45, "until it cuts");
    }

    #[test]
    fn a_thrust_goes_where_it_is_aimed_until_he_has_made_up_his_mind() {
        let mut swing = swing(&WARRIOR_SWORD[1], FacingDirection::Right);
        let aside = Vec2::from_angle(0.4);
        swing.aim_at(aside);
        assert!((swing.blade_direction() - aside).length() < 0.01);
        while swing.frame() < 2 {
            swing.tick(0.01);
        }
        swing.aim_at(Vec2::X);
        assert!(
            (swing.blade_direction() - aside).length() < 0.01,
            "dead still, he no longer follows"
        );
    }

    #[test]
    fn blade_covers_only_the_drawn_side() {
        let body = |x: f32, y: f32| Rect::from_center_size(Vec2::new(x, y), Vec2::new(26.0, 42.0));
        let right = Vec2::X;
        assert!(
            WARRIOR_SWORD[0].covers(Vec2::ZERO, right, body(45.0, 0.0)),
            "in front"
        );
        assert!(
            !WARRIOR_SWORD[0].covers(Vec2::ZERO, right, body(60.0, 0.0)),
            "too far"
        );
        assert!(
            !WARRIOR_SWORD[0].covers(Vec2::ZERO, right, body(-30.0, 0.0)),
            "behind"
        );
        assert!(
            !WARRIOR_SWORD[0].covers(Vec2::ZERO, right, body(-12.0, 3.0)),
            "pressed against its back"
        );
        assert!(
            WARRIOR_SWORD[0].covers(Vec2::ZERO, right, body(12.0, 3.0)),
            "pressed against its front"
        );
        assert!(
            !WARRIOR_SWORD[0].covers(Vec2::ZERO, right, body(0.0, 50.0)),
            "above"
        );
        assert!(
            WARRIOR_SWORD[0].covers(Vec2::ZERO, right, body(4.0, 0.0)),
            "overlapping"
        );
    }

    #[test]
    fn a_diagonal_target_is_always_inside_the_arc_of_the_nearest_facing() {
        for spec in all_blows() {
            for degrees in 0..360 {
                let aim = Vec2::from_angle((degrees as f32).to_radians());
                let facing = FacingDirection::from_nearest_axis(aim);
                let target = Rect::from_center_size(aim * 34.0, Vec2::splat(20.0));
                let blade = if spec.along_aim {
                    aim
                } else {
                    facing.to_vec2()
                };
                assert!(
                    spec.covers(Vec2::ZERO, blade, target),
                    "missed a target it aimed at, {degrees} degrees"
                );
            }
        }
    }

    #[test]
    fn lunge_moves_the_body_and_the_sprite_catches_up_without_going_back() {
        let mut swing = swing(&WARRIOR_SWORD[0], FacingDirection::Right);
        let mut position = 0.0;
        let mut furthest_drawn: f32 = 0.0;
        while !swing.is_over() {
            swing.tick(1.0 / 60.0);
            position += swing.take_step().x;
            let drawn = position + swing.sprite_offset().x;
            assert!(drawn >= furthest_drawn - 1.0, "the sprite slid back");
            furthest_drawn = furthest_drawn.max(drawn);
            if swing.frame() < 5 {
                assert!(drawn.abs() <= 1.0, "the art draws the lunge until then");
            }
        }
        assert_near(position, 12.0, "lunge distance");
        assert!((furthest_drawn - 12.0).abs() < 0.6, "ends on the body");
    }
}
