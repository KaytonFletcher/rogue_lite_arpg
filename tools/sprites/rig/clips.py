"""The motions. A clip gives one `Pose` per frame and facing; nothing here can stretch a limb or a
sword, only aim them.

All four facings share the same body motion, so the sword hand is the same hand everywhere. Only
the sword's angle on screen is given per facing: a cut comes from over the right shoulder down to
the left hip, which on screen runs round the front facing south, away facing north, and straight
down facing east and west.
"""
import math
from dataclasses import dataclass, field

import numpy as np

from cloth import ROWS
from figure import Pose
from smear import FULL, LAST, REST

FACINGS = ["south", "east", "north", "west"]


@dataclass
class Clip:
    frames: dict                     # facing -> [Pose]
    seconds: list
    loop: bool
    wind: object = lambda i: (0, 0, 0)
    smear: tuple = ()                # first trailing frame, the shape of each trail
    strike: dict = field(default_factory=dict)
    through: int = 0                 # frame the cut has gone all the way through
    planted: float = 0               # px a planted foot moves back per frame


def streaming(back, lift, flutter, turns, count):
    """Wind for a cape: back and up, with a wave that runs down the cloth `turns` times a loop."""
    row = np.arange(ROWS)[:, None]

    def wind(i):
        wave = np.sin(2 * math.pi * (turns * i / count - row / (ROWS - 1) * 0.8))
        grown = flutter * wave * row / (ROWS - 1)
        return np.stack([np.zeros_like(wave), -back + 0.3 * grown, lift + grown], -1)
    return wind


# Facing west the sword hand is the far one, and facing north the cape hangs over it. It is carried
# a little ahead of the hip or out from the side, so the fist on the hilt shows.
AHEAD = {"west": (-5, -1), "north": (3, 0)}


def per_facing(make):
    return {facing: make(facing) for facing in FACINGS}


def mirrored(east):
    return [180 - a for a in east]


def idle(rest, angles, count=8, seconds=0.15, sway=9):
    """Breath in the knees, the chest and the sword hand, each a frame after the last."""
    def sink(k):
        return -1.15 * (0.5 - 0.5 * math.cos(2 * math.pi * k / count))

    def frames(facing):
        out = []
        for k in range(count):
            late = sink(k - 1) - sink(k)
            hand, other = rest.right_hand, rest.left_hand
            out.append(rest.but(
                hip=(rest.hip[0], rest.hip[1], rest.hip[2] + sink(k)),
                lean=rest.lean + 1.5 * -sink(k),
                head=(0, 0, late * 0.6),
                right_hand=(hand[0], hand[1], hand[2] + late),
                left_hand=(other[0], other[1], other[2] + late),
                blade=angles[facing], shift=AHEAD.get(facing, (0, 0))))
        return out
    return Clip(per_facing(frames), [seconds] * count, True,
                wind=streaming(50, 0, sway * 6, 1, count))


def step(phase, stance, half, lift):
    """Foot (f, u, toe) at `phase`; 0 is the heel landing."""
    phase %= 1
    if phase < stance:
        t = phase / stance
        heel = max(0, t - 0.6) / 0.4
        return half - 2 * half * t, heel * 1.3, -12 * max(0, 1 - t * 5) + 34 * heel
    t = (phase - stance) / (1 - stance)
    swing = t * t * (3 - 2 * t)
    # The heel comes up first and the foot reaches out low.
    up = math.sin(math.pi * min(t * 1.08, 1) ** 0.72) * lift
    return -half + 2 * half * swing, up + 1.3 * (1 - t) ** 2, 34 + (-46) * t


def gait(rest, angles, *, half, lift, stance, bob, lean, swing, sword_swing, turn, sway, wind,
         seconds, crouch=0, run=False, count=8):
    def frames(facing):
        out = []
        for k in range(count):
            p = k / count
            wave = math.cos(2 * math.pi * p)
            r, l = step(p, stance, half, lift), step(p + 0.5, stance, half, lift)
            # Lowest just after each foot lands; a run also leaves the ground between.
            low = math.cos(4 * math.pi * (p - (0.12 if run else 0.06)))
            late = math.cos(4 * math.pi * (p - 0.125 - (0.12 if run else 0.06)))
            wide = rest.right_foot[0] * (0.6 if run else 0.8)
            hand, other = rest.right_hand, rest.left_hand
            lag = math.cos(2 * math.pi * (p - 0.1))
            out.append(rest.but(
                hip=(0, lean * 0.04, rest.hip[2] - crouch - bob * low),
                hip_yaw=turn * wave, twist=rest.twist * 0.5 - turn * wave,
                lean=lean, side=0,
                head=(0, 0, bob * (low - late) * 0.5),
                right_foot=(wide, r[0], r[1]), right_toe=r[2],
                left_foot=(-wide, l[0], l[1]), left_toe=l[2],
                right_hand=(hand[0], hand[1] - sword_swing * lag,
                            hand[2] + 0.7 * abs(lag)),
                left_hand=(other[0] + 0.4, other[1] + swing * lag,
                           other[2] + abs(lag) * swing * 0.45),
                left_elbow=(-0.6, -1, -0.2),
                shift=AHEAD.get(facing, (0, 0)),
                blade=angles[facing] + sway * math.sin(2 * math.pi * (p - 0.05))))
        return out
    return Clip(per_facing(frames), [seconds] * count, True,
                wind=streaming(wind, 0, wind * 0.75, 2, count),
                planted=2 * half / (stance * count))


# --- the diagonal cut -----------------------------------------------------------------------------

COIL = dict(hip=(0, -1, -1.2), twist=-16, lean=-2, right_hand=(4.5, -5.0, -6.0),
            left_hand=(-1.5, 5, -10), right_elbow=(1, -0.6, 0.2),
            right_foot=(3.4, -2.5, 0), left_foot=(-3.1, 1, 0))
WOUND = dict(hip=(0, -2.5, -1.6), twist=-40, lean=-6, side=3, right_hand=(3.0, -4.5, 9.0),
             left_hand=(0.5, 10, -3.5), right_elbow=(1, -0.4, 0.4), left_elbow=(-1, 0, -0.6),
             right_foot=(3.6, -5, 0), left_foot=(-3.2, 2.5, 0))
LOOSED = dict(hip=(0, 1.5, -1.2), twist=-8, lean=6, right_hand=(2.5, 1.5, 13.0),
              left_hand=(-3.5, 6, -8), right_elbow=(1, 0, 0.1),
              right_foot=(3.2, 1.5, 2.6), right_toe=10, left_foot=(-3.2, 0, 0))
CUT = dict(hip=(0, 4, -3.4), twist=20, lean=19, right_hand=(-1.0, 12.2, -2.0),
           left_hand=(-6, -5, -8), right_elbow=(1, 0, -0.5), left_elbow=(-0.6, -1, 0.4),
           right_foot=(3.0, 9, 0), left_foot=(-3.2, -5, 0.4), left_toe=22)
LOW = dict(hip=(0, 5, -4.6), twist=38, lean=26, side=-5, right_hand=(-6.0, 9.0, -8.2),
           left_hand=(-6.5, -7.5, -6), right_elbow=(0.9, 0.2, -0.4), left_elbow=(-0.5, -1, 0.6),
           right_foot=(3.0, 10, 0), left_foot=(-3.2, -6, 0.8), left_toe=30)
THROUGH = dict(hip=(0, 4.8, -4.2), twist=43, lean=23, side=-4, right_hand=(-8.0, 6.8, -8.6),
               left_hand=(-6.5, -6.5, -7), right_elbow=(0.9, 0.2, -0.4),
               left_elbow=(-0.5, -1, 0.6), right_foot=(3.0, 10, 0),
               left_foot=(-3.2, -6, 0.6), left_toe=26)
RISE = dict(hip=(0, 3, -2.2), twist=20, lean=12, right_hand=(-3.2, 7.5, -10.5),
            left_hand=(-4, -1.5, -11.5), right_elbow=(1, -0.5, -0.2),
            right_foot=(3.1, 6.5, 0), left_foot=(-3.2, -3.5, 0), left_toe=8)
SETTLE = dict(hip=(0, 1.2, -1.0), twist=4, lean=5, right_hand=(0.6, 4.2, -12.0),
              left_hand=(-2, 1, -12.6), right_foot=(3.1, 2.6, 0), left_foot=(-3.1, -1.2, 0))


def attack(rest, keys, seconds, angles, smear, strike, travel=None, wind=()):
    """`keys` are pose changes on `rest`; `angles` the sword per facing; `travel` art pixels the
    body goes forward per frame in facings whose step the art draws itself."""
    def frames(facing):
        out = []
        for i, key in enumerate(keys):
            pose = rest.but(**key, blade=angles[facing][i])
            if facing in AHEAD:
                # Drawing back, the far hand stays below the face.
                back = (1, 5) if facing == "west" else (0, 0)
                pose = pose.but(shift={0: back, len(keys) - 2: AHEAD[facing],
                                       len(keys) - 1: AHEAD[facing]}.get(i, (0, 0)))
            if travel and facing in travel:
                pose = pose.but(root=(0, travel[facing][i], 0))
            out.append(pose)
        return out
    return Clip(per_facing(frames), list(seconds), False, smear=smear, strike=strike,
                through=keys.index(THROUGH),
                wind=lambda i: (0, wind[i] if i < len(wind) else -60, 0))


def knight():
    rest = Pose(right_hand=(1.8, 3.2, -12.3), left_hand=(-1.0, 1.6, -13), hip=(0, 0, -0.4),
                right_foot=(3.2, -0.8, 0), left_foot=(-3.2, 0.8, 0), twist=-6)
    still = {"south": 243, "east": -27, "north": -45, "west": 207}
    run = {"south": 243, "east": -14, "north": -45, "west": 194}
    east = [207, 153, 104, 14, -45, -63, -45, -27]
    return rest, {
        "idle": idle(rest, still),
        "walk": gait(rest, run, half=9.0, lift=7.0, stance=0.375, bob=1.3, lean=13, swing=7.5,
                     sword_swing=3.0, turn=12, sway=0, wind=560, seconds=0.07, crouch=1.2,
                     run=True),
        "attack": attack(
            rest, [COIL, WOUND, LOOSED, CUT, LOW, THROUGH, RISE, SETTLE],
            [0.04, 0.04, 0.04, 0.05, 0.05, 0.05, 0.07, 0.10],
            {"south": [180, 104, 135, 243, 315, 333, 297, 257], "east": east,
             "north": [0, 27, 63, 117, 180, 207, 256, 297], "west": mirrored(east)},
            smear=(3, (FULL, REST, LAST)), strike=dict.fromkeys(FACINGS, (3, 4)),
            wind=[-100, 300, -900, -1300, -700, -200, 0, 0]),
    }


def warrior():
    rest = Pose(right_hand=(2.2, 2.6, -12.4), left_hand=(-1.2, 0.8, -13), hip=(0, 0, -0.3),
                right_foot=(3.1, -0.6, 0), left_foot=(-3.1, 0.6, 0), twist=-4)
    still = {"south": 225, "east": -27, "north": -27, "west": 207}
    east = [207, 153, 104, 14, -45, -63, -63, -45, -27, -27]
    travel = [0, -2, -3, -3, 0, 3, 3, 1, 0, 0]
    last = {}
    return rest, {
        "idle": idle(rest, still),
        "walk": gait(rest, still, half=10, lift=4.8, stance=0.5, bob=0.9, lean=5, swing=6.0,
                     sword_swing=2.0, turn=8, sway=0, wind=0, seconds=0.1, crouch=0.6),
        "attack": attack(
            rest, [COIL, WOUND, LOOSED, CUT, LOW, THROUGH, dict(THROUGH, lean=19, twist=34),
                   RISE, SETTLE, last],
            [0.15, 0.18, 0.045, 0.06, 0.12, 0.08, 0.08, 0.08, 0.08, 0.24],
            {"south": [180, 104, 135, 243, 315, 333, 315, 284, 243, 225], "east": east,
             "north": [0, 27, 63, 135, 194, 207, 225, 270, 315, 333], "west": mirrored(east)},
            smear=(2, (None, FULL, REST)), strike={"south": (3, 3), "north": (3, 3), "east": (4, 4),
                                  "west": (4, 4)},
            travel={"east": travel, "west": travel}),
    }


CLIPS = {"knight": knight, "warrior": warrior}
