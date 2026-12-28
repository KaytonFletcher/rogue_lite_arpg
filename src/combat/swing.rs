//! Melee swings: their timing and shape, and the systems that play them out.
//!
//! A melee weapon's action use starts a [`Swing`] on its fighter, the only clock of the attack.
//! The sprite shows its frame, the blade hurts only on its strike frames, and moving or attacking
//! again waits for its cancel frames, so what the player sees and what the rules do cannot drift
//! apart. The swing ends the use, and an interrupted use ends the swing.

use bevy::prelude::*;

use super::hitbox::HurtBox;
use super::looks::{self, SwordLook};
use crate::prelude::*;
use crate::tuning::{
    FIGHT_RANGE, HEAVY_EVERY, HEAVY_HIT_STOP, HEAVY_JOLT, HEAVY_SHOVE, HIT_SHAKE_SECONDS,
    HURT_JOLT, KICK, KICK_PER_DAMAGE, KICK_SECONDS, KILL_HIT_STOP, KILL_JOLT, MOST_KICK,
};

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
}

impl Impact {
    /// The same blow as the last of a row.
    fn heavier(self) -> Self {
        Self {
            knockback: self.knockback * HEAVY_SHOVE,
            hit_stop: self.hit_stop.max(HEAVY_HIT_STOP),
            is_heavy: true,
            ..self
        }
    }
}

/// Counts swings in a row, for a fighter whose every [`HEAVY_EVERY`]th lands harder.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Combo {
    swings: u32,
    /// Game time until which another swing is still in the row.
    open_until: f32,
}

impl Combo {
    /// Counts a swing of `spec` starting at `now`; true if it is a heavy one. The next counts as in
    /// a row with it for `gap` seconds after it may start.
    pub fn next_is_heavy(&mut self, spec: &SwingSpec, now: f32, gap: f32) -> bool {
        if now > self.open_until {
            self.swings = 0;
        }
        self.swings += 1;
        self.open_until = now + spec.cooldown() + gap;
        self.swings.is_multiple_of(HEAVY_EVERY)
    }

    /// Whether the swing just counted is the one between the first and the heavy one.
    pub fn is_second(self) -> bool {
        self.swings % HEAVY_EVERY == 2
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

/// Uses this swing whatever melee weapon is in hand, for enemies whose art has its own timing.
#[derive(Component, Clone, Copy, Debug)]
#[component(immutable)]
pub struct FightingStyle(pub &'static SwingSpec);

/// A swing in progress, on the fighter.
#[derive(Component, Debug)]
pub struct Swing {
    pub spec: &'static SwingSpec,
    /// The weapon being swung, the source of the action use this swing plays out.
    pub item: Entity,
    /// Locked when the swing starts; the sprite and the blade both follow it.
    pub facing: FacingDirection,
    /// See [`Combo`].
    pub is_heavy: bool,
    pub look: SwordLook,
    /// Goes from low on the left to high on the right, back the way a forehand came.
    pub is_backhand: bool,
    /// The attacker's damage multiplier when the swing started.
    damage_scale: f32,
    /// Hurtboxes already hit; one swing hurts each once.
    damaged: Vec<Entity>,
    aim: Vec2,
    elapsed: f32,
    previous: f32,
    stepped: f32,
}

impl Swing {
    pub fn new(
        spec: &'static SwingSpec,
        item: Entity,
        facing: FacingDirection,
        aim: Vec2,
        damage_scale: f32,
    ) -> Self {
        Self {
            spec,
            item,
            facing,
            is_heavy: false,
            look: SwordLook::default(),
            is_backhand: false,
            damage_scale,
            damaged: Vec::new(),
            aim: aim.normalize_or(facing.to_vec2()),
            elapsed: 0.0,
            previous: 0.0,
            stepped: 0.0,
        }
    }

    pub fn heavy(self, is_heavy: bool) -> Self {
        Self { is_heavy, ..self }
    }

    pub fn shown_as(self, look: SwordLook, is_backhand: bool) -> Self {
        Self {
            look,
            is_backhand,
            ..self
        }
    }

    /// Whether it comes straight down and ends in the ground.
    pub fn is_chop(&self) -> bool {
        looks::is_chop(self.spec)
    }

    /// Whether the blade starts to hurt this frame.
    pub fn starts_striking(&self) -> bool {
        let start = self.spec.start_of(self.spec.strike[self.facing.index()].0);
        self.previous < start && start <= self.elapsed
    }

    fn tick(&mut self, delta_secs: f32) {
        self.previous = self.elapsed;
        self.elapsed += delta_secs;
    }

    /// The frame on screen, the last one once the swing is over.
    pub fn frame(&self) -> usize {
        let mut end = 0.0;
        for (index, seconds) in self.spec.frames.iter().enumerate() {
            end += seconds;
            if self.elapsed < end {
                return index;
            }
        }
        self.spec.frames.len() - 1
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

/// Height of a fighter's chest over its center, where the blade is swung from. Hurtboxes are
/// centered at the same height.
const CHEST_OFFSET: Vec2 = Vec2::new(0.0, -8.0);

/// Advances every swing, and ends its use when it is over or when its fighter walks out of the
/// recovery.
pub(super) fn advance_swings(
    time: Res<Time>,
    mut commands: Commands,
    mut fighters: Query<(&mut Swing, &Kinematics)>,
) {
    for (mut swing, kinematics) in &mut fighters {
        swing.tick(time.delta_secs());
        let walks_off = swing.movement_may_cancel() && !kinematics.is_idle();
        if swing.is_over() || walks_off {
            commands.trigger(StopAction { source: swing.item });
        }
    }
}

/// Hurts every opponent the blade covers, once per swing, while a damaging frame shows.
pub(super) fn strike_with_swings(
    mut commands: Commands,
    mut fighters: Query<(Entity, &mut Swing, &Transform, &CombatSide)>,
    hurtboxes: Query<(Entity, &HurtBox, &GlobalTransform, &ChildOf)>,
    sides: Query<&CombatSide>,
) {
    for (attacker, mut swing, transform, side) in &mut fighters {
        if !swing.is_striking() {
            continue;
        }
        // The blade swings from the body on screen, which a lunge draws behind the real one.
        let chest = transform.translation.xy() + CHEST_OFFSET + swing.sprite_offset();
        let facing = swing.facing.to_vec2();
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
            let impact = swing.spec.impact;
            commands.trigger(AttemptDamage {
                entity: hurtbox,
                damage: swing.spec.damage.scaled(swing.damage_scale),
                source_item: Some(swing.item),
                attacker: Some(attacker),
                direction: Some((center - chest).normalize_or(facing)),
                impact: Some(if swing.is_heavy {
                    impact.heavier()
                } else {
                    impact
                }),
                ..default()
            });
        }
    }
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
    use crate::tuning::{COMBO_GAP, KNIGHT_AXE, KNIGHT_SWORD, RISEN_SWORD, WARRIOR_SWORD};

    fn swing(spec: &'static SwingSpec, facing: FacingDirection) -> Swing {
        Swing::new(spec, Entity::PLACEHOLDER, facing, facing.to_vec2(), 1.0)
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
    fn warrior_hits_on_the_frames_the_art_draws() {
        for (facing, start, end) in [
            (FacingDirection::Down, 0.375, 0.435),
            (FacingDirection::Up, 0.375, 0.435),
            (FacingDirection::Right, 0.435, 0.555),
            (FacingDirection::Left, 0.435, 0.555),
        ] {
            let window = strike_window(&WARRIOR_SWORD, facing);
            assert_near(window.0, start, "strike start");
            assert_near(window.1, end, "strike end");
        }
        assert_near(WARRIOR_SWORD.seconds(), 1.115, "attack length");
        assert_near(
            WARRIOR_SWORD.start_of(WARRIOR_SWORD.move_cancel),
            0.795,
            "cancel",
        );
    }

    #[test]
    fn risen_has_a_long_tell_one_damaging_slot_and_a_punish_window() {
        let window = strike_window(&RISEN_SWORD, FacingDirection::Down);
        assert_near(window.0, 0.44, "tell");
        assert_near(window.1 - window.0, 0.11, "damaging slot");
        assert_near(RISEN_SWORD.seconds() - window.1, 0.33, "punish window");
        let mut swing = swing(&RISEN_SWORD, FacingDirection::Down);
        while !swing.is_over() {
            assert!(!swing.movement_may_cancel(), "a Risen drags its swing out");
            swing.tick(0.01);
        }
    }

    #[test]
    fn a_long_frame_cannot_skip_the_blow() {
        let mut swing = swing(&WARRIOR_SWORD, FacingDirection::Down);
        swing.tick(0.3);
        assert!(!swing.is_striking(), "still winding up");
        swing.tick(0.2);
        assert!(swing.is_striking(), "the frame jumped over the blow");
        swing.tick(0.1);
        assert!(!swing.is_striking(), "the blow counts once");
    }

    #[test]
    fn the_player_answers_faster_than_enemies_and_can_swing_again_first() {
        let tell = |spec: &'static SwingSpec| strike_window(spec, FacingDirection::Down).0;
        assert!(tell(&KNIGHT_SWORD) < 0.15, "the sword comes out promptly");
        assert!(tell(&KNIGHT_SWORD) < tell(&KNIGHT_AXE), "axes are slower");
        assert!(
            tell(&KNIGHT_AXE) < tell(&WARRIOR_SWORD),
            "enemies show more"
        );
        assert!(tell(&WARRIOR_SWORD) < tell(&RISEN_SWORD), "Risen show most");
        assert!(KNIGHT_SWORD.cooldown() < KNIGHT_SWORD.seconds(), "chains");
    }

    #[test]
    fn strike_frames_exist_in_every_swing() {
        for spec in [&KNIGHT_SWORD, &KNIGHT_AXE, &WARRIOR_SWORD, &RISEN_SWORD] {
            for (first, last) in spec.strike {
                assert!(first <= last && last < spec.chain, "blow before chaining");
                assert!(last < spec.move_cancel, "walking can't skip the blow");
            }
            assert!(spec.chain <= spec.frames.len(), "chain frame exists");
        }
    }

    #[test]
    fn every_third_swing_in_a_row_is_heavy() {
        let mut combo = Combo::default();
        let blows: Vec<_> = (0..6)
            .map(|swing| combo.next_is_heavy(&KNIGHT_SWORD, swing as f32 * 0.45, COMBO_GAP))
            .collect();
        assert_eq!(blows, [false, false, true, false, false, true], "in a row");
        assert!(
            !combo.next_is_heavy(&KNIGHT_SWORD, 9.0, COMBO_GAP),
            "a pause breaks it"
        );
        assert!(
            !combo.next_is_heavy(&KNIGHT_SWORD, 9.4, COMBO_GAP),
            "second again"
        );
    }

    #[test]
    fn blade_covers_only_the_drawn_side() {
        let body = |x: f32, y: f32| Rect::from_center_size(Vec2::new(x, y), Vec2::new(26.0, 42.0));
        let right = Vec2::X;
        assert!(
            WARRIOR_SWORD.covers(Vec2::ZERO, right, body(45.0, 0.0)),
            "in front"
        );
        assert!(
            !WARRIOR_SWORD.covers(Vec2::ZERO, right, body(60.0, 0.0)),
            "too far"
        );
        assert!(
            !WARRIOR_SWORD.covers(Vec2::ZERO, right, body(-30.0, 0.0)),
            "behind"
        );
        assert!(
            !WARRIOR_SWORD.covers(Vec2::ZERO, right, body(-12.0, 3.0)),
            "pressed against its back"
        );
        assert!(
            WARRIOR_SWORD.covers(Vec2::ZERO, right, body(12.0, 3.0)),
            "pressed against its front"
        );
        assert!(
            !WARRIOR_SWORD.covers(Vec2::ZERO, right, body(0.0, 50.0)),
            "above"
        );
        assert!(
            WARRIOR_SWORD.covers(Vec2::ZERO, right, body(4.0, 0.0)),
            "overlapping"
        );
    }

    #[test]
    fn a_diagonal_target_is_always_inside_the_arc_of_the_nearest_facing() {
        for spec in [&KNIGHT_SWORD, &KNIGHT_AXE, &WARRIOR_SWORD, &RISEN_SWORD] {
            for degrees in 0..360 {
                let aim = Vec2::from_angle((degrees as f32).to_radians());
                let facing = FacingDirection::from_nearest_axis(aim);
                let target = Rect::from_center_size(aim * 34.0, Vec2::splat(20.0));
                assert!(
                    spec.covers(Vec2::ZERO, facing.to_vec2(), target),
                    "missed a target it aimed at, {degrees} degrees"
                );
            }
        }
    }

    #[test]
    fn lunge_moves_the_body_and_the_sprite_catches_up_without_going_back() {
        let mut swing = swing(&WARRIOR_SWORD, FacingDirection::Right);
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
