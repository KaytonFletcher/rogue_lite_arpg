//! Every number that decides how a fight feels, in one place.
//!
//! Distances are world units (one art pixel each), times are seconds and damage is hit points.
//! Frames count from 0 here; the Game Bible (Art pipeline 8, Art experiments 8.4 and 8.8) counts
//! from 1. A swing's frame times come from the art, so its wind-up, damaging frame and recovery
//! on screen are the ones the rules use.
//!
//! With average blows a warrior falls to 6 of the sword or 3 of the axe, a Risen to 9 or 5.
//!
//! What a fight should cost of the knight's 100 health. A masher walks at the nearest enemy and
//! swings without a pause; a careful player steps or dodges out of reach when a blade goes up and
//! comes back while it is being drawn back.
//!
//! | sword against | mashing | careful |
//! |---|---|---|
//! | 1 warrior | 10-15, trading blows | 0-10 |
//! | 2 warriors | 20-40 | 5-25 |
//! | 4 warriors | 60-100, often dead, 12 s | 25-50, 25-40 s |
//! | 1 Risen | 30-40 | 0-10 |
//! | 3 warriors and a Risen | 80-110 | 25-60 |

use crate::interval::Interval;
use crate::prelude::*;

/// The knight's run. A warrior giving chase is a little slower, so he can break away, but not far.
pub const KNIGHT_SPEED: f32 = 115.0;
/// Speed the knight's walk frames are drawn for.
pub const KNIGHT_STRIDE: f32 = 62.0;

// The knight's dodge. A warrior's chop comes 0.44 s after its blade starts to rise and lasts 0.05
// s: time to see it, press, and be past it or out of reach.
/// Seconds of each frame: he pushes off, flies for two, lands and rises.
pub static DODGE_FRAMES: [f32; 5] = [0.03, 0.06, 0.06, 0.07, 0.06];
/// Frame he rises in. The dash is over, and walking or a swing may cut the rest short.
pub const DODGE_RISES: usize = 4;
/// Ground covered: from within a warrior's reach to well out of it, or just past the warrior.
pub const DODGE_DISTANCE: f32 = 68.0;
/// Seconds from the start in which every blow misses.
pub const DODGE_SAFE_SECONDS: f32 = 0.19;
/// Seconds after a dodge before the next.
pub const DODGE_REST: f32 = 0.45;
/// How long a dodge pressed too early waits for a stagger, a cut or that rest to end.
pub const DODGE_BUFFER_SECONDS: f32 = 0.2;

// What a weapon does is a list of blows, made one after another while the fighter keeps on swinging
// (`Combo`; those without one repeat the first). Each has its own drawing. The frames, the first
// that hurts and the order must agree with `tools/sprites/blows/fighters`: `check.py` there
// compares them.

/// The knight's sword: there, back, and a chop straight down. The others are called for by what he
/// does: a click out of a dodge, the button held, a click after blades met.
pub static KNIGHT_SWORD: [SwingSpec; 6] = [
    KNIGHT_SWIPE,
    KNIGHT_SWIPE,
    KNIGHT_CHOP,
    KNIGHT_THRUST,
    KNIGHT_SCYTHE,
    KNIGHT_GIVEN_BACK,
];
/// Where those are in the list. A weapon without them makes its usual next blow instead.
pub const THRUST: usize = 3;
pub const SCYTHE: usize = 4;
pub const GIVEN_BACK: usize = 5;

/// Out fast, a short step in, free to walk or swing again early. He holds the end of it a while,
/// and that is the pose the next goes on from.
const KNIGHT_SWIPE: SwingSpec = SwingSpec {
    frames: &[0.05, 0.06, 0.035, 0.05, 0.045, 0.05, 0.10, 0.24],
    commit: 8,
    strike: [(3, 4); 4],
    move_cancel: 6,
    chain: 7,
    row_grace: 0.24,
    reach: 44.0,
    half_angle: 70.0,
    engage_distance: 44.0,
    move_scale: 0.4,
    lunge: Lunge {
        distance: [12.0; 4],
        frames: (1, 3),
        along_aim: true,
        held_back_until: None,
    },
    damage: Damage::Range {
        amount: Interval::new(7.0, 11.0),
    },
    impact: Impact {
        knockback: 18.0,
        stagger: 0.22,
        hit_stop: 0.08,
        shake: 2.0,
        is_heavy: false,
        breaks: false,
        mark: HitMark::WhiteOut,
    },
    ends_in_ground: false,
    in_a_row: true,
    along_aim: false,
    aims_until: 0,
    holds: None,
    leads_to: 0,
};

/// Longer in the air, and the sword stays where it struck. It hurts no more than a swipe but lands
/// harder: whoever is drawing back for a blow loses it.
const KNIGHT_CHOP: SwingSpec = SwingSpec {
    frames: &[0.055, 0.07, 0.08, 0.05, 0.05, 0.10, 0.08, 0.13],
    row_grace: 0.0,
    reach: 48.0,
    impact: Impact {
        knockback: 28.8,
        stagger: 0.34,
        hit_stop: 0.11,
        shake: 3.5,
        is_heavy: true,
        breaks: true,
        ..KNIGHT_SWIPE.impact
    },
    ends_in_ground: true,
    ..KNIGHT_SWIPE
};

/// Out of a dodge toward the reticle: all of him behind the point. It reaches far and pierces one
/// after another, and misses whoever stands beside it.
const KNIGHT_THRUST: SwingSpec = SwingSpec {
    frames: &[0.045, 0.055, 0.05, 0.05, 0.1, 0.16],
    commit: 6,
    strike: [(2, 3); 4],
    move_cancel: 4,
    chain: 5,
    row_grace: 0.24,
    reach: 62.0,
    half_angle: 17.0,
    move_scale: 0.2,
    lunge: Lunge {
        distance: [22.0; 4],
        frames: (1, 3),
        along_aim: true,
        held_back_until: None,
    },
    damage: Damage::Range {
        amount: Interval::new(12.0, 16.0),
    },
    impact: Impact {
        knockback: 34.0,
        stagger: 0.3,
        hit_stop: 0.1,
        shake: 2.5,
        is_heavy: true,
        breaks: true,
        ..KNIGHT_SWIPE.impact
    },
    in_a_row: false,
    along_aim: true,
    leads_to: 1,
    ..KNIGHT_SWIPE
};

/// The button held: he draws the sword low behind him and keeps it there, and mows once he lets go.
const KNIGHT_SCYTHE: SwingSpec = SwingSpec {
    frames: &[0.09, 0.12, 0.17, 0.05, 0.05, 0.05, 0.12, 0.2],
    commit: 8,
    strike: [(3, 4); 4],
    move_cancel: 6,
    chain: 7,
    row_grace: 0.24,
    reach: 56.0,
    half_angle: 105.0,
    move_scale: 0.45,
    lunge: Lunge {
        distance: [16.0; 4],
        frames: (2, 3),
        along_aim: true,
        held_back_until: None,
    },
    damage: Damage::Range {
        amount: Interval::new(16.0, 20.0),
    },
    impact: Impact {
        knockback: 42.0,
        stagger: 0.45,
        hit_stop: 0.13,
        shake: 4.0,
        is_heavy: true,
        breaks: true,
        ..KNIGHT_SWIPE.impact
    },
    in_a_row: false,
    holds: Some(2),
    leads_to: 2,
    ..KNIGHT_SWIPE
};

/// After blades have met: the other one's own blow, given back to him.
const KNIGHT_GIVEN_BACK: SwingSpec = SwingSpec {
    frames: &[0.04, 0.06, 0.05, 0.05, 0.12, 0.16],
    commit: 6,
    strike: [(2, 3); 4],
    move_cancel: 4,
    chain: 5,
    row_grace: 0.24,
    reach: 54.0,
    half_angle: 80.0,
    lunge: Lunge {
        distance: [18.0; 4],
        frames: (1, 2),
        along_aim: true,
        held_back_until: None,
    },
    damage: Damage::Range {
        amount: Interval::new(17.0, 21.0),
    },
    impact: Impact {
        knockback: 40.0,
        stagger: 0.5,
        hit_stop: 0.15,
        shake: 5.0,
        is_heavy: true,
        breaks: true,
        ..KNIGHT_SWIPE.impact
    },
    in_a_row: false,
    leads_to: 1,
    ..KNIGHT_SWIPE
};

/// A sword that comes down on another in the last moment before it would have cut stops it: seconds
/// before the cut from which it does.
pub const CLASH_SECONDS: f32 = 0.13;
/// How long that leaves the other one open, how far it throws him back, and how long time stands
/// still.
pub const CLASH_STAGGER: f32 = 0.75;
pub const CLASH_SHOVE: f32 = 16.0;
/// Seconds of each frame of someone whose blow is stopped, before the last, which holds: thrown
/// back, reeling, caught, and hanging over his sword.
pub static THROWN_OPEN_FRAMES: [f32; 4] = [0.07, 0.11, 0.13, 0.2];
pub const CLASH_HIT_STOP: f32 = 0.13;
pub const CLASH_SHAKE: f32 = 4.0;
/// Seconds in which the knight's next blow is the one that gives it back.
pub const CLASH_ANSWER_SECONDS: f32 = 0.7;
/// He may hold the scythe this long before it goes by itself.
pub const LONGEST_HOLD: f32 = 1.4;
/// How far off the way he dodges the reticle may be, in degrees, for a thrust.
pub const THRUST_WITHIN: f32 = 65.0;

/// The knight's axe: half again as slow, twice as heavy, and it opens up a crowd. The third in a
/// row throws them farther.
pub static KNIGHT_AXE: [SwingSpec; 3] = [
    AXE_BLOW,
    AXE_BLOW,
    SwingSpec {
        impact: Impact {
            knockback: 40.8,
            ..AXE_BLOW.impact
        },
        ..AXE_BLOW
    },
];

const AXE_BLOW: SwingSpec = SwingSpec {
    frames: &[0.04, 0.06, 0.07, 0.08, 0.05, 0.07, 0.08, 0.09, 0.09],
    commit: 9,
    strike: [(4, 5); 4],
    move_cancel: 7,
    chain: 9,
    row_grace: 0.35,
    reach: 46.0,
    half_angle: 85.0,
    engage_distance: 48.0,
    move_scale: 0.3,
    lunge: Lunge {
        distance: [16.0; 4],
        frames: (2, 4),
        along_aim: true,
        held_back_until: None,
    },
    damage: Damage::Range {
        amount: Interval::new(14.0, 20.0),
    },
    impact: Impact {
        knockback: 34.0,
        stagger: 0.4,
        hit_stop: 0.1,
        shake: 3.0,
        is_heavy: true,
        breaks: false,
        mark: HitMark::Slash,
    },
    ends_in_ground: false,
    in_a_row: true,
    along_aim: false,
    aims_until: 0,
    holds: None,
    leads_to: 0,
};

/// The Kingdom warrior's long sword: drawn back, up, held there with a glint, and down. Only a blow
/// in the first frame stops it.
/// Raised means step back; level at his hip means step aside.
pub static WARRIOR_SWORD: [SwingSpec; 3] = [WARRIOR_CHOP, WARRIOR_THRUST, WARRIOR_AGAIN];
/// How often he goes for each when it is his turn, and how often the chop goes on into the third:
/// that one is for after it. Badly hurt he does so twice as often.
pub const WARRIOR_CHOICES: [f32; 3] = [0.6, 0.4, 0.0];
pub const WARRIOR_GOES_ON: f32 = 0.3;
pub const WARRIOR_GOES_ON_INTO: usize = 2;

const WARRIOR_CHOP: SwingSpec = SwingSpec {
    frames: &[0.14, 0.14, 0.12, 0.04, 0.05, 0.05, 0.18, 0.1, 0.1, 0.22],
    commit: 1,
    strike: [(4, 4); 4],
    move_cancel: 8,
    chain: 8,
    row_grace: 0.0,
    reach: 40.0,
    half_angle: 46.0,
    engage_distance: 38.0,
    move_scale: 0.0,
    lunge: Lunge {
        distance: [0.0, 12.0, 0.0, 12.0],
        frames: (4, 6),
        along_aim: false,
        held_back_until: Some(7),
    },
    damage: Damage::Range {
        amount: Interval::new(9.0, 13.0),
    },
    impact: Impact {
        knockback: 22.0,
        stagger: 0.16,
        hit_stop: 0.1,
        shake: 4.0,
        is_heavy: false,
        breaks: false,
        mark: HitMark::WhiteOut,
    },
    ends_in_ground: true,
    in_a_row: true,
    along_aim: false,
    aims_until: 0,
    holds: None,
    leads_to: 0,
};

/// From farther off: the blade level at his hip, the free hand aiming, and once he is dead still he
/// has made up his mind where.
const WARRIOR_THRUST: SwingSpec = SwingSpec {
    frames: &[0.16, 0.1, 0.28, 0.05, 0.05, 0.24, 0.12, 0.18],
    commit: 2,
    strike: [(3, 4); 4],
    move_cancel: 7,
    chain: 7,
    reach: 58.0,
    half_angle: 11.0,
    engage_distance: 68.0,
    lunge: Lunge {
        distance: [34.0; 4],
        frames: (3, 4),
        along_aim: true,
        held_back_until: None,
    },
    impact: Impact {
        knockback: 30.0,
        ..WARRIOR_CHOP.impact
    },
    ends_in_ground: false,
    in_a_row: false,
    along_aim: true,
    aims_until: 2,
    ..WARRIOR_CHOP
};

/// On from the chop: he stays down there a moment and comes back up.
const WARRIOR_AGAIN: SwingSpec = SwingSpec {
    frames: &[0.1, 0.08, 0.2, 0.05, 0.05, 0.12, 0.14, 0.2],
    commit: 2,
    strike: [(3, 4); 4],
    move_cancel: 7,
    chain: 7,
    reach: 42.0,
    half_angle: 70.0,
    lunge: Lunge {
        distance: [12.0; 4],
        frames: (3, 4),
        along_aim: false,
        held_back_until: None,
    },
    ends_in_ground: false,
    in_a_row: false,
    ..WARRIOR_CHOP
};

/// The Risen's heavy swing. For 0.95 s he writhes and is flung about, his sword up from the second
/// frame on, and hangs there for the last of them; then all of him goes into one cut that carries
/// him forward, and for half a second he can only drag the blade back. Nothing stops it.
pub static RISEN_SWORD: [SwingSpec; 4] = [RISEN_BLOW, RISEN_ARM_FIRST, RISEN_DRILL, RISEN_FURROW];
/// How often he goes for each.
pub const RISEN_CHOICES: [f32; 4] = [0.25, 0.3, 0.25, 0.2];

const RISEN_BLOW: SwingSpec = SwingSpec {
    frames: &[0.16, 0.14, 0.13, 0.15, 0.11, 0.26, 0.07, 0.07, 0.2, 0.24],
    commit: 0,
    strike: [(6, 6); 4],
    move_cancel: 10,
    chain: 10,
    row_grace: 0.0,
    reach: 40.0,
    half_angle: 65.0,
    engage_distance: 44.0,
    move_scale: 0.0,
    lunge: Lunge {
        distance: [14.0; 4],
        frames: (6, 7),
        along_aim: false,
        held_back_until: None,
    },
    damage: Damage::Range {
        amount: Interval::new(16.0, 22.0),
    },
    impact: Impact {
        knockback: 28.0,
        stagger: 0.28,
        hit_stop: 0.09,
        shake: 4.0,
        is_heavy: true,
        breaks: false,
        mark: HitMark::WhiteOut,
    },
    ends_in_ground: false,
    in_a_row: true,
    along_aim: false,
    aims_until: 0,
    holds: None,
    leads_to: 0,
};

/// His arm points, keeps still, and strikes without him, much too long; then he is dragged after
/// it.
const RISEN_ARM_FIRST: SwingSpec = SwingSpec {
    frames: &[0.16, 0.16, 0.18, 0.32, 0.07, 0.1, 0.1, 0.2, 0.2, 0.2],
    strike: [(4, 5); 4],
    reach: 68.0,
    half_angle: 15.0,
    engage_distance: 70.0,
    lunge: Lunge {
        distance: [26.0; 4],
        frames: (6, 6),
        along_aim: true,
        held_back_until: None,
    },
    in_a_row: false,
    along_aim: true,
    aims_until: 3,
    ..RISEN_BLOW
};

/// The chop he was drilled in when he lived: begun, forgotten halfway, and then done after all.
const RISEN_DRILL: SwingSpec = SwingSpec {
    frames: &[0.14, 0.14, 0.2, 0.24, 0.1, 0.28, 0.06, 0.35, 0.25, 0.2],
    strike: [(6, 6); 4],
    reach: 48.0,
    half_angle: 50.0,
    engage_distance: 44.0,
    lunge: Lunge {
        distance: [10.0; 4],
        frames: (6, 7),
        along_aim: false,
        held_back_until: None,
    },
    ends_in_ground: true,
    in_a_row: false,
    ..RISEN_BLOW
};

/// He has dragged his sword behind him. It stops, and comes up through the earth.
const RISEN_FURROW: SwingSpec = SwingSpec {
    frames: &[0.16, 0.18, 0.32, 0.07, 0.07, 0.32, 0.26],
    strike: [(3, 4); 4],
    move_cancel: 7,
    chain: 7,
    reach: 50.0,
    half_angle: 80.0,
    engage_distance: 48.0,
    lunge: Lunge {
        distance: [18.0; 4],
        frames: (3, 4),
        along_aim: false,
        held_back_until: None,
    },
    ends_in_ground: true,
    in_a_row: false,
    ..RISEN_BLOW
};

/// How long time stands still for a spell cut in two.
pub const CUT_SPELL_HIT_STOP: f32 = 0.06;
/// A bat whose bite a dodge slips past ploughs into the ground: how far, and how long it flaps
/// there.
pub const BAT_PLOUGHS: f32 = 40.0;
pub const BAT_GROUNDED: f32 = 1.1;
/// How much sooner a body stands up that fire has got to, in seconds.
pub const FIRE_HURRIES: f32 = 3.0;
/// How long the button has to be down before the end of a blow for the scythe to come next.
pub const HOLD_SECONDS: f32 = 0.22;
/// How long the shake of a landed blow takes to fade.
pub const HIT_SHAKE_SECONDS: f32 = 0.16;
/// How far a blow throws the camera along with it, in art pixels: at least this, more for every
/// hit point it took, and never more than the last.
pub const KICK: f32 = 2.0;
pub const KICK_PER_DAMAGE: f32 = 0.2;
pub const MOST_KICK: f32 = 9.0;
/// Seconds until the camera has swung back.
pub const KICK_SECONDS: f32 = 0.22;
/// Shake and kick of a blow the player takes, against one he deals.
pub const HURT_JOLT: f32 = 1.4;

/// How long the edge of the view stays red after it, in seconds.
pub const HURT_EDGE_SECONDS: f32 = 0.25;
/// Shares of the player's health: a blow of at least the first, or one that leaves less than the
/// second, reddens the edge twice as deep.
pub const BIG_HURT: f32 = 0.18;
pub const NEAR_DEATH: f32 = 0.25;

/// Shake and kick of a heavy blow, such as the last of a row, against those of a plain one.
pub const HEAVY_JOLT: f32 = 1.5;

/// The same for the blow that kills, and its hit-stop. Its victim is thrown this much farther than
/// a living one.
pub const KILL_JOLT: f32 = 1.6;
pub const KILL_SHOVE: f32 = 1.7;
pub const KILL_HIT_STOP: f32 = 0.14;
/// After the last enemy of a fight falls, time runs this slow for this many real seconds.
pub const LAST_KILL_SPEED: f32 = 0.3;
pub const LAST_KILL_SECONDS: f32 = 0.15;
/// Distance from the player within which another enemy means that the fight goes on.
pub const FIGHT_RANGE: f32 = 340.0;

/// Health fraction below which wounds show and drip.
pub const BLEEDS_BELOW: f32 = 0.55;
/// Ground a bleeding fighter covers from one drop to the next, from its first drop to near death.
pub const DRIP_SPACING: (f32, f32) = (26.0, 9.0);
/// How badly the player shows his wounds and drips, against an enemy as hurt as he is.
pub const PLAYER_GORE: f32 = 0.75;
/// Most stains on the ground at once; the oldest make room.
pub const MOST_STAINS: usize = 250;
/// The same for the pools under the dead.
pub const MOST_POOLS: usize = 40;
/// Most grooves, ruts and patches of dead grass under that.
pub const MOST_SCARS: usize = 220;
/// Seconds a projectile staggers for.
pub const PROJECTILE_STAGGER_SECONDS: f32 = 0.12;
/// After a stagger ends, blows still hurt and push but can't stagger again for this long, so
/// neither side is held helpless by a fast weapon.
pub const STAGGER_IMMUNITY_SECONDS: f32 = 0.9;
/// Fraction of a blow's knockback felt by a fighter whose swing goes on through it.
pub const COMMITTED_SHOVE: f32 = 0.3;
/// Seconds the player can't be hurt again after a hit.
pub const PLAYER_INVULNERABLE_SECONDS: f32 = 0.5;
/// How long an attack pressed too early waits for the current one to let go.
pub const ATTACK_BUFFER_SECONDS: f32 = 0.22;

pub const WARRIOR_HEALTH: f32 = 50.0;
/// Chase speed. The walk cycle plays faster to keep up.
pub const WARRIOR_SPEED: f32 = 95.0;
/// Seconds a warrior holds back after its turn.
pub const WARRIOR_REST: Interval = Interval::new(0.5, 1.1);
/// Speed the warrior's walk frames are drawn for.
pub const WARRIOR_STRIDE: f32 = 50.0;

// How each death plays: seconds of every frame before the one it ends and stays on. Hold the blow,
// go down fast. The body lands with the last of them.
pub static WARRIOR_FALL: [f32; 6] = [0.14, 0.07, 0.07, 0.05, 0.13, 0.07];
pub static RISEN_FALL: [f32; 5] = [0.14, 0.09, 0.09, 0.08, 0.08];
pub static KNIGHT_FALL: [f32; 6] = [0.16, 0.09, 0.09, 0.08, 0.16, 0.09];
pub static LPC_FALL: [f32; 5] = [0.13, 0.08, 0.08, 0.08, 0.1];
pub static BAT_FALL: [f32; 2] = [0.1, 0.14];

/// Warrior health plus half (Game Bible, Mechanics 4.1).
pub const RISEN_HEALTH: f32 = WARRIOR_HEALTH * 1.5;
pub const RISEN_SPEED: f32 = 68.0;
/// Speed the limp is drawn for.
pub const RISEN_STRIDE: f32 = 44.0;
/// Seconds a fallen warrior lies there before he stands up as a Risen.
pub const REMAINS_RISE_SECONDS: f32 = 8.0;
/// Seconds of each frame of that, before the one he stands on (`tools/sprites/rise.py`): flat on
/// his back, bolt upright, a shiver, slumped forward, and up.
pub static RISEN_RISE: [f32; 7] = [0.14, 0.16, 0.12, 0.2, 0.18, 0.14, 0.16];
/// The fallen can be tended before that, so that they stay down: kneel by one and hold interact. It
/// takes this many breaths, and only a whole one counts, for good. On his way down and up he can't
/// fight.
pub const TEND_BREATHS: usize = 3;
pub const BREATH_SECONDS: f32 = 0.42;
pub const KNEEL_SECONDS: f32 = 0.12;
/// How far from the trunk of the fallen he can start, and where he then kneels, seen from it.
pub const TEND_REACH: f32 = 46.0;
pub const TEND_SIDE: f32 = 22.0;
/// While he kneels, only one goes for him at a time, and turns start this far apart.
pub const TURN_GAP_KNEELING: f32 = 0.9;
/// What the last breath does to every enemy near: how near, how far it throws them, and seconds
/// they need to find their feet. Other fallen near get that many seconds more.
pub const RELEASE_RANGE: f32 = 78.0;
pub const RELEASE_SHOVE: f32 = 34.0;
pub const RELEASE_STAGGER: f32 = 0.5;
pub const RELEASE_CALMS: f32 = 2.0;
/// Once no enemy is near, one tended gives rest to all within this distance.
pub const REST_FOR_ALL: f32 = 130.0;
/// What the knight gets back: Breath (mana), and health.
pub const TEND_MANA: f32 = 10.0;
pub const TEND_HEALTH: f32 = 8.0;
/// Share of a Risen's health that every breath the body had takes from him.
pub const BREATH_WEAKENS: f32 = 0.2;
/// Bodies stand up at least this long after one another, and only while fewer Risen than this are
/// up.
pub const RISES_APART: f32 = 3.0;
pub const MOST_RISEN: usize = 2;

/// The Leavings: a beast of game that was shot and left to rot. It lies in a heap until someone
/// comes this near, or strikes it.
pub const LEAVINGS_WAKES: f32 = 104.0;
pub const LEAVINGS_HEALTH: f32 = 120.0;
/// What is left of that every time it pulls itself together again.
pub const LEAVINGS_COMES_BACK_WITH: f32 = 70.0;
pub const LEAVINGS_SPEED: f32 = 62.0;
/// Speed its walk is drawn for.
pub const LEAVINGS_STRIDE: f32 = 40.0;
pub const LEAVINGS_FLINCH: f32 = 0.25;
pub const LEAVINGS_REST: Interval = Interval::new(1.1, 1.8);
pub const LEAVINGS_HOVER_RANGE: Interval = Interval::new(70.0, 110.0);
/// Seconds of each frame as it pulls itself together, before the one it stands on: the heap, blood
/// that drags the bones in, legs, spine, ribs, nothing that fills them, and the skull.
pub static LEAVINGS_RISE: [f32; 8] = [0.3, 0.28, 0.24, 0.24, 0.26, 0.22, 0.2, 0.34];
/// And as it falls apart.
pub static LEAVINGS_FALL: [f32; 5] = [0.1, 0.09, 0.08, 0.08, 0.1];

/// It rakes with its antlers, or it charges: that is for someone farther off.
pub static LEAVINGS_ANTLERS: [SwingSpec; 2] = [LEAVINGS_RAKE, LEAVINGS_CHARGE];
pub const LEAVINGS_CHOICES: [f32; 2] = [0.5, 0.5];

/// Its head goes down and far to one side, keeps still, and mows across.
const LEAVINGS_RAKE: SwingSpec = SwingSpec {
    frames: &[0.18, 0.16, 0.18, 0.32, 0.06, 0.08, 0.3, 0.34],
    commit: 0,
    strike: [(4, 5); 4],
    move_cancel: 8,
    chain: 8,
    reach: 54.0,
    half_angle: 78.0,
    engage_distance: 54.0,
    lunge: Lunge {
        distance: [14.0; 4],
        frames: (4, 4),
        along_aim: false,
        held_back_until: None,
    },
    damage: Damage::Range {
        amount: Interval::new(13.0, 18.0),
    },
    impact: Impact {
        knockback: 38.0,
        stagger: 0.32,
        ..RISEN_BLOW.impact
    },
    ..RISEN_BLOW
};

/// It rears with its ribs wide open and hangs there. Then it comes, straight on, and whoever steps
/// aside has it with its antlers in the ground.
const LEAVINGS_CHARGE: SwingSpec = SwingSpec {
    frames: &[0.2, 0.2, 0.24, 0.38, 0.09, 0.09, 0.09, 0.09, 0.55, 0.75],
    commit: 0,
    strike: [(4, 7); 4],
    move_cancel: 10,
    chain: 10,
    reach: 36.0,
    half_angle: 42.0,
    engage_distance: 128.0,
    lunge: Lunge {
        distance: [156.0; 4],
        frames: (4, 7),
        along_aim: true,
        held_back_until: None,
    },
    damage: Damage::Range {
        amount: Interval::new(18.0, 24.0),
    },
    impact: Impact {
        knockback: 52.0,
        stagger: 0.45,
        ..RISEN_BLOW.impact
    },
    in_a_row: false,
    along_aim: true,
    aims_until: 2,
    ..RISEN_BLOW
};

/// Fraction of a blow's knockback and stagger the Risen feels.
pub const RISEN_FLINCH: f32 = 0.4;
/// Seconds a Risen drags its blade before the next swing. Blows don't hurry it.
pub const RISEN_REST: Interval = Interval::new(1.0, 1.6);
/// Distance a Risen keeps while others have their turn.
pub const RISEN_HOVER_RANGE: Interval = Interval::new(58.0, 84.0);

/// Most melee enemies that may be going for the same target at once.
pub const MAX_ATTACKERS: usize = 2;
/// Seconds between two turns starting, so two blades don't come down together.
pub const TURN_GAP: f32 = 0.45;
/// Seconds a turn lasts before an enemy that never got close gives it up.
pub const TURN_TIMEOUT: f32 = 2.5;
/// Seconds until a warrior that was just hurt may answer, however long it meant to rest.
pub const ANSWER_DELAY: f32 = 0.2;
/// World units by which an enemy opposite the one already going in is preferred as the second.
pub const FLANK_BIAS: f32 = 40.0;
/// Only enemies this close to the target can be given a turn.
pub const TURN_DISTANCE: f32 = 170.0;

/// Ring the enemies waiting for a turn circle in: distance from the target.
pub const CIRCLE_RING: Interval = Interval::new(72.0, 112.0);
/// How much each enemy's ring may differ from that, so they don't share one track.
pub const CIRCLE_RING_SPREAD: f32 = 14.0;
/// How far a warrior steps back after a swing.
pub const STEP_BACK_RANGE: Interval = Interval::new(48.0, 80.0);
/// Fraction of chase speed they circle at.
pub const CIRCLE_PACE: f32 = 0.55;
/// Distance enemies on the ground keep from each other.
pub const CROWD_SPACING: f32 = 46.0;
/// How far ahead they look for obstacles.
pub const OBSTACLE_LOOKAHEAD: f32 = 42.0;

/// Enemies spawned within this distance of one another share a camp.
pub const CAMP_LINK_DISTANCE: f32 = 200.0;
/// An enemy gives up on a target this far from where the enemy spawned.
pub const CAMP_LEASH: f32 = 420.0;
/// How far a ground enemy sees. The view reaches 320 to the sides and 180 up and down, so nothing
/// starts a fight from off screen sideways.
pub const ENEMY_SIGHT_RANGE: f32 = 240.0;

// What isn't a blade also has weight.
/// A bat's teeth, a ball of fire, a bolt of ice, and what a bat spits.
pub const BITE: Impact = Impact {
    knockback: 9.0,
    stagger: 0.1,
    hit_stop: 0.06,
    shake: 2.0,
    is_heavy: false,
    breaks: false,
    mark: HitMark::Bare,
};
pub const FIRE_BOLT: Impact = Impact {
    knockback: 13.0,
    stagger: 0.12,
    hit_stop: 0.045,
    ..BITE
};
pub const ICE_BOLT: Impact = Impact {
    knockback: 17.0,
    stagger: 0.15,
    hit_stop: 0.1,
    shake: 3.0,
    ..BITE
};
pub const SPIT: Impact = Impact {
    knockback: 7.0,
    hit_stop: 0.03,
    shake: 1.5,
    ..BITE
};

/// Seconds a bat hangs in the air, wings up, before it dives: the time to see it and step aside.
pub const BAT_HANGS: f32 = 0.3;
/// How far it rises meanwhile.
pub const BAT_RISES: f32 = 7.0;

/// The first blow that a dodge makes miss stands still for so many real seconds, and time runs slow
/// for a moment after.
pub const EVADED_HIT_STOP: f32 = 0.05;
