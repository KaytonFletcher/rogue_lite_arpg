"""What every armed fighter shares: the sword arm drawn from its joints, and the shape of a blow.

The drawn bodies come with an arm in one pose each. A fighter's file in fighters/ takes it off, and
here one of two bones of the same length goes on, so the elbow is where an elbow can be on every
frame. A heavy sword is swung by the arm and not by the wrist: it lies in one line with the forearm,
or a little behind it.
"""
import functools
import math
import os
import sys
from dataclasses import dataclass, field
from typing import Callable

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "mend"), os.path.join(HERE, "..", "..", "art")]
import gait  # noqa: E402
from pixels import CELL, over  # noqa: E402
from source import FACINGS  # noqa: E402
from sword import Sword, held  # noqa: E402

# Straight ahead, in degrees counterclockwise on screen from the right. So are all angles here.
AHEAD = {"south": -90, "east": 0, "north": 90, "west": 180}
BONE = 7.2
# Frames on which he stands as he does when idle: the end of a blow that nothing follows.
STAND = "stand"
# Facing away and reaching across in front of himself he turns that shoulder in.
TURNED_IN = (-6, 1)
SINK = 1             # pixels the body drops on the frame that hurts


@dataclass(frozen=True)
class Blow:
    """One blow. A pose is (body, upper arm, forearm[, how far the sword trails it]), by facing. Going
    west the angles are those going east: they are turned round here."""
    way: str              # "across", "back" the way that came, "chop" or "thrust"
    spec: str             # its SwingSpec in src/tuning.rs
    hit: int              # first frame that hurts, the same in every direction
    hidden: tuple         # frames on which the smear is the sword
    poses: dict
    reach: int            # radius of its smear, from the chest
    width: int            # and its thickness
    # By frame, for a body that throws itself about: pixels its head leans the way the cut goes, and how
    # many times as long as it should be the arm is.
    lean: tuple = ()
    long: tuple = ()
    # Whether it goes on from the end of the blow before it. Others start when they are called for.
    in_a_row: bool = True
    # The most an elbow bends in it. A swing needs little, a thrust is drawn far back.
    bends: int = 60
    # How flat its circle lies, 1 for upright.
    squash: float = 0.88


@dataclass(frozen=True)
class Fighter:
    name: str
    string: str                   # its list of blows in src/tuning.rs
    sword: Sword
    torso: Callable               # (facing, body) -> (picture without the sword arm, shoulder)
    arm: Callable                 # (shoulder, elbow, hand, forearm angle, is it the far one) -> picture
    stand: Callable               # facing -> Drawn: the first frame of his idle, where a blow ends
    glint: int                    # size of the twinkle on a raised sword
    blows: dict = field(default_factory=dict)
    # (picture of the arm, hand, angle, is the sword shown) -> (picture with it, where it is held)
    hold: Callable = None
    finish: Callable = lambda px: px
    # By facing, like a blow's: his blow is stopped. How much his body leans on each frame is LEANT_OPEN.
    stopped: dict = field(default_factory=dict)
    # Whether a chop leaves a trace on the frame before it hurts: for whom it is a warning.
    warns: bool = False


@dataclass(frozen=True)
class Drawn:
    px: np.ndarray        # as in the game
    naked: np.ndarray     # without the sword, for the wounds
    at: tuple             # where the sword is held
    angle: float


def clear(px, *boxes):
    for x0, y0, x1, y1 in boxes:
        px[y0:y1, x0:x1] = 0


def fill(px, bounds, *tones):
    """Paints over what is drawn in x0, y0, x1, y1, the last tone on its right side."""
    x0, y0, x1, y1 = bounds
    for y in range(y0, y1):
        for x in range(x0, x1):
            if px[y, x, 3]:
                px[y, x] = (*tones[min((x - x0) * len(tones) // (x1 - x0), len(tones) - 1)], 255)


def along(angle, length):
    a = math.radians(angle)
    return math.cos(a) * length, -math.sin(a) * length


def joints(shoulder, upper, fore, long=1.0):
    dx, dy = along(upper, BONE * long)
    elbow = shoulder[0] + dx, shoulder[1] + dy
    dx, dy = along(fore, BONE * long)
    return elbow, (round(elbow[0] + dx), round(elbow[1] + dy))


def limbs(fighter, facing, pose, long=1.0):
    """Shoulder, elbow, hand, and the angles of forearm and sword on screen."""
    body, upper, fore, *lag = pose
    lag = lag[0] if lag else 0
    shoulder = fighter.torso(facing, body)[1]
    if facing == "north" and math.cos(math.radians(fore)) < -0.5:
        shoulder = shoulder[0] + TURNED_IN[0], shoulder[1] + TURNED_IN[1]
    if facing == "west":
        upper, fore, lag = 180 - upper, 180 - fore, -lag
    return (shoulder, *joints(shoulder, upper, fore, long), fore, fore + lag)


def in_hand(sword):
    """Holds a sword whose fist is drawn with it (Sword.fist)."""
    return lambda px, hand, angle, shown: (held(px, sword, hand, angle, blade=shown), hand)


def standing(sword, body, at, angle):
    """For Fighter.stand, where the sword is not in the drawing already."""
    return Drawn(held(body, sword, at, angle), body, at, angle)


def leant(y, lean):
    """How far a row of a leaning body is off its place."""
    return round(lean * min(max((76 - y) / 42, 0), 1.4))


def leaning(px, lean):
    """Every row of the picture moved over, more the higher it is. The feet stay."""
    out = np.zeros_like(px)
    for y in range(CELL):
        by = leant(y, lean)
        if by >= 0:
            out[y, by:] = px[y, :CELL - by]
        else:
            out[y, :by] = px[y, -by:]
    return out


# Which way on screen a cut goes.
ONWARD = {"south": 1, "east": 1, "north": -1, "west": -1}


def frame(fighter, facing, pose, shown=True, sink=0, lean=0, long=1.0):
    if pose == STAND:
        return fighter.stand(facing)
    lean *= ONWARD[facing]
    torso = np.roll(leaning(fighter.torso(facing, pose[0])[0], lean), sink, 0)
    *joined, fore, angle = limbs(fighter, facing, pose, long)
    # His joints go along with him. What he holds is drawn there as it always is: leaning the finished
    # picture bent the sword.
    shoulder, elbow, hand = [(x + leant(y, lean), y + sink) for x, y in joined]
    # Facing away and going left his sword arm is the far one.
    is_far = facing in ("north", "west")
    arm = fighter.arm(shoulder, elbow, hand, fore, is_far)
    hold = fighter.hold or in_hand(fighter.sword)
    out = []
    for blade in (shown, False):
        layer, at = hold(arm, hand, angle, blade)
        out.append(fighter.finish(over(layer, torso) if is_far else over(torso, layer)))
    return Drawn(*out, at, angle)


@functools.cache
def frames(name, blow, facing):
    """Every frame of a blow."""
    who = fighter(name)
    this = who.blows[blow]
    return [frame(who, facing, pose, i not in this.hidden, SINK if i == this.hit else 0,
                  this.lean[i] if this.lean else 0, this.long[i] if this.long else 1.0)
            for i, pose in enumerate(this.poses[facing])]


# Frame by frame how far he is thrown back by it, the way he faces, and a pixel down where he catches
# himself.
THROWN_BACK = (-7, -10, -6, 3, 2)
CATCHES = (0, 1, 2, 2, 1)


@functools.cache
def stopped(name, facing):
    """His blow is stopped: the arm is flung wide with the sword, he reels, and hangs over it."""
    who = fighter(name)
    # To or from us a body can only lean to a side: after the sword.
    way = 1 if facing in ("east", "west") else -0.6
    return [frame(who, facing, pose, sink=CATCHES[i], lean=round(THROWN_BACK[i] * way))
            for i, pose in enumerate(who.stopped[facing])]


# In the order of their rows in assets/vfx/swings.png.
ROSTER = ["knight", "warrior", "risen"]
# Checked and shown by look.py, but not in the game: that takes the owner's word.
DRAFTS = []


@functools.cache
def fighter(name):
    from importlib import import_module
    return import_module(f"fighters.{name}").FIGHTER


def tube(*args):
    return gait.tube(*args)


def empty():
    return np.zeros((CELL, CELL, 4), np.uint8)


__all__ = ["AHEAD", "DRAFTS", "FACINGS", "ROSTER", "STAND", "Blow", "Drawn", "Fighter", "clear",
           "empty", "fighter", "fill", "frames", "limbs", "standing", "stopped", "tube"]
