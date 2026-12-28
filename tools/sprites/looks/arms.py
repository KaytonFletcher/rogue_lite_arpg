"""The sword arm, drawn from its joints: shoulder, elbow and fist, with the sword running on from the
forearm.

The drawn bodies come with an arm in one pose each. Here it is taken off, and one of two bones of
the same length goes on, so the elbow is where an elbow can be on every frame. A heavy sword is swung
by the arm and not by the wrist: it lies in one line with the forearm, or a little behind it.
"""
import functools
import math

import numpy as np

import paths  # noqa: F401  (finds ../mend and ../../art)
import gait
import knight
import warrior
from pixels import CELL, box, colours, crumbs, flip, has, outline, over
from source import FACINGS
from sword import clean, drawn, held

FRAMES = {"knight": 8, "warrior": 10}
AHEAD = {"south": -90, "east": 0, "north": 90, "west": 180}
BONE = 7.2
SLEEVE = colours("cdc2b8 aea39a 8f857d")
FAR_SLEEVE = colours("aea39a 8f857d 726862")
SKIN = colours("b79f8e 8f7367 664b46")
CUFF = colours("80000c")[0]
SHIRT, SHADE = colours("aea39a 8f857d")
HOSE, HOSE_DARK = colours("574b4e 3b3237")


def hit_frame(who):
    """The first frame that hurts, the same in every direction. `src/combat/looks.rs` has it too."""
    return 3 if who == "knight" else 4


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


@functools.cache
def knight_torso(facing, pose):
    """Him without his sword arm, and where that arm starts. Poses: up, lunge, low."""
    index = {"up": 0, "lunge": 3, "low": 6}[pose]
    side = "east" if facing == "west" else facing
    px = (knight.west(index) if facing == "west" and index != 3 else knight.body("attack", side, index)
          ).copy()
    if side == "south":
        if pose == "up":
            clear(px, (30, 36, 43, 47))
        elif pose == "low":
            fill(px, (43, 53, 49, 60), SHIRT, SHADE)
            fill(px, (43, 60, 49, 66), HOSE, HOSE_DARK)
        else:
            clear(px, (47, 62, 62, 71))
            for row in range(62, 72):      # the arm hid the thigh of the leg in front
                left = 48 + round((row - 62) * 0.45)
                px[row, left:left + 4] = [(*tone, 255) for tone in knight.TROUSERS]
        shoulder = {"up": (43, 47), "lunge": (46, 57), "low": (43, 51)}[pose]
    elif side == "east":
        if pose == "up":
            clear(px, (30, 30, 42, 47), (30, 47, 41, 48), (30, 48, 40, 49))
        elif pose == "low":
            if facing == "east":
                fill(px, (45, 48, 49, 58), SHIRT, SHADE)
                fill(px, (46, 58, 52, 62), HOSE, HOSE_DARK)
        else:
            clear(px, (57, 49, 72, 60))
        shoulder = {"up": (44, 49), "lunge": (54, 53), "low": (47, 49)}[pose]
        if facing == "west" and pose == "lunge":
            px = knight.left_arm(px, 50, 50, -0.35, 11)
    else:
        if pose == "up":
            clear(px, (52, 34, 66, 43), (53, 43, 66, 49))
        elif pose == "low":
            clear(px, (54, 44, 68, 68))
        else:
            clear(px, (30, 51, 42, 60), (38, 34, 42, 35))
        shoulder = {"up": (52, 48), "lunge": (53, 48), "low": (52, 48)}[pose]
    px = crumbs(outline(px, knight.INK, knight.INKS), 9)
    if facing == "west":
        px, shoulder = flip(px), (CELL - 1 - shoulder[0], shoulder[1])
    return px, shoulder


def along(angle, length):
    a = math.radians(angle)
    return math.cos(a) * length, -math.sin(a) * length


def joints(shoulder, upper, fore):
    dx, dy = along(upper, BONE)
    elbow = shoulder[0] + dx, shoulder[1] + dy
    dx, dy = along(fore, BONE)
    return elbow, (round(elbow[0] + dx), round(elbow[1] + dy))


def knight_arm(shoulder, upper, fore, far):
    """The arm on a cell of its own, and where its fist is."""
    elbow, hand = joints(shoulder, upper, fore)
    px = gait.tube(gait.clear(), elbow, hand, SKIN, 1.25)
    ys, xs = np.mgrid[:CELL, :CELL]
    dx, dy = along(fore, 1)
    from_hand = (hand[0] - xs) * dx + (hand[1] - ys) * dy
    px[(px[..., 3] > 0) & (from_hand > 1.9) & (from_hand < 3.1)] = (*CUFF, 255)
    px = gait.tube(px, shoulder, elbow, FAR_SLEEVE if far else SLEEVE, 1.6)
    return outline(px, knight.INK, knight.INKS), hand


def knight_frame(facing, pose, upper, fore, lag=0, shown=True, sink=0):
    """(as in the game, without the sword) of one pose. Going west the angles are those going east."""
    torso, shoulder = knight_torso(facing, pose)
    if facing == "north" and math.cos(math.radians(fore)) < -0.5:
        # Reaching across in front of himself he turns that shoulder in.
        shoulder = shoulder[0] - 6, shoulder[1] + 1
    if facing == "west":
        upper, fore, lag = 180 - upper, 180 - fore, -lag
    behind = facing in ("north", "west")
    arm, hand = knight_arm(shoulder, upper, fore, behind)
    out = []
    for blade in (shown, False):
        layer = held(arm, knight.SWORD, hand, fore + lag, blade=blade)
        whole = over(layer, torso) if behind else over(torso, layer)
        out.append(np.roll(whole, sink, 0))
    return (*out, (hand[0], hand[1] + sink), fore + lag)


# Upper arm, forearm: degrees on screen, counterclockwise from the right, and how far the sword
# trails. A string of three: across, back again, and straight down. Each starts in the pose the
# last one ended in and goes on the way a real arm would, so nothing jumps between them.
KNIGHT = {
    "east": {
        "first": [("up", 238, 248, -10), ("up", 178, 190, -8), ("up", 140, 158, 0),
                  ("lunge", 0, 4), ("lunge", -38, -32), ("lunge", -62, -54),
                  ("lunge", -68, -62, 0), ("low", -72, -64, 0)],
        "second": [("low", -76, -68, 0), ("low", -84, -76, 0), ("low", -84, -79, 0),
                   ("lunge", -4, 0), ("lunge", 44, 56), ("lunge", 84, 98),
                   ("lunge", 98, 112, 0), ("low", 104, 120, 0)],
        "third": [("up", 106, 126, 0), ("up", 112, 142, 0), ("up", 116, 152, 0),
                  ("lunge", 0, 0), ("lunge", 0, 0), ("lunge", -2, 0, 0),
                  ("lunge", -6, -2, 0), ("low", -50, -34, 0)],
    },
    "south": {
        "first": [("up", 222, 212, 8), ("up", 176, 160, 8), ("up", 150, 128, 0),
                  ("lunge", 292, 290), ("lunge", 306, 330), ("lunge", 316, 346),
                  ("lunge", 318, 350, 0), ("low", 312, 340, 0)],
        "second": [("low", 316, 350, 0), ("low", 322, 364, 0), ("low", 322, 368, 0),
                   ("lunge", 280, 270), ("lunge", 236, 214), ("lunge", 208, 186),
                   ("lunge", 200, 180, 0), ("low", 186, 164, 0)],
        "third": [("up", 172, 158, 0), ("up", 142, 114, 0), ("up", 122, 92, 0),
                  ("lunge", 296, 270), ("lunge", 296, 270), ("lunge", 296, 270, 0),
                  ("lunge", 294, 270, 0), ("low", 270, 262, 0)],
    },
    "north": {
        "first": [("up", -42, -32, -8), ("up", 4, 20, -8), ("up", 30, 54, 0),
                  ("lunge", 78, 90), ("lunge", 150, 160), ("lunge", 190, 184),
                  ("lunge", 196, 186, 0), ("low", 204, 196, 0)],
        "second": [("low", 206, 200, 0), ("low", 210, 208, 0), ("low", 210, 212, 0),
                   ("lunge", 84, 90), ("lunge", 30, 34), ("lunge", 6, 4),
                   ("lunge", 2, -2, 0), ("low", -2, 8, 0)],
        "third": [("up", 8, 22, 0), ("up", 38, 66, 0), ("up", 54, 90, 0),
                  ("lunge", 104, 90), ("lunge", 104, 90), ("lunge", 104, 90, 0),
                  ("lunge", 104, 90, 0), ("low", -40, -45, 0)],
    },
}
# Going west that arm is the far one, so it keeps clear of his legs and head.
KNIGHT["west"] = {
    "first": KNIGHT["east"]["first"][:6] + [("lunge", -64, -58, 0), ("low", -56, -50, 0)],
    "second": [("low", -58, -52, 0), ("low", -62, -56, 0), ("low", -62, -58, 0),
               ("lunge", -4, 0), ("lunge", 44, 56), ("lunge", 110, 122),
               ("lunge", 118, 128, 0), ("low", 124, 134, 0)],
    "third": [("up", 126, 138, 0), ("up", 130, 148, 0), ("up", 132, 156, 0)]
    + KNIGHT["east"]["third"][3:7] + [("low", -40, -32, 0)],
}
HIDDEN = (3, 4, 5)


def hidden(kind):
    """Frames without the sword: all of a swipe, and a chop until it has landed."""
    return HIDDEN[:2] if kind == "third" else HIDDEN


def knight_frames(kind, facing):
    out = []
    for i, (pose, upper, fore, *lag) in enumerate(KNIGHT[facing][kind]):
        out.append(knight_frame(facing, pose, upper, fore, lag[0] if lag else 0,
                                i not in hidden(kind), 1 if i == 3 else 0))
    return out


TUNIC, TUNIC_DARK, TUNIC_BLACK = colours("383f67 1f2646 141720")


@functools.cache
def warrior_torso(facing, pose):
    """As knight_torso. Poses: stand, up, lunge, low."""
    index = {"stand": None, "up": 1, "lunge": 4 if facing == "north" else 3, "low": 6}[pose]
    if index == 1 and facing in ("south", "north"):
        index = None
    px = (warrior.body("idle", facing, 0) if index is None
          else warrior.body("attack", facing, index)).copy()
    if facing == "south":
        if index is None:
            clear(px, (30, 50, 43, 68))
            shoulder = (43, 50)
        elif pose == "lunge":
            fill(px, (44, 57, 50, 67), TUNIC, TUNIC_DARK)
            fill(px, (49, 66, 53, 72), TUNIC_DARK, TUNIC_BLACK)
            clear(px, (53, 62, 64, 73))
            shoulder = (45, 58)
        else:
            clear(px, (38, 50, 42, 62))
            fill(px, (42, 53, 47, 60), TUNIC)
            fill(px, (45, 60, 52, 68), TUNIC_DARK)
            shoulder = (43, 53)
    elif facing == "east":
        if index is None:
            fill(px, (43, 49, 49, 64), TUNIC, TUNIC_DARK)
            shoulder = (46, 49)
        elif pose == "up":
            clear(px, (30, 35, 39, 41), (30, 41, 42, 46), (30, 46, 41, 51))
            fill(px, (41, 46, 46, 51), TUNIC_DARK)
            shoulder = (44, 48)
        elif pose == "lunge":
            clear(px, (58, 52, 72, 63))
            fill(px, (55, 52, 58, 62), TUNIC_DARK)
            shoulder = (56, 52)
        else:
            clear(px, (57, 51, 72, 70))
            fill(px, (53, 49, 57, 61), TUNIC_DARK)
            shoulder = (54, 51)
    elif facing == "north":
        if index is None:
            clear(px, (54, 47, 72, 68))
        shoulder = {"stand": (52, 49), "up": (52, 49), "lunge": (50, 47), "low": (52, 48)}[pose]
    else:
        if index is None:
            clear(px, (30, 56, 42, 68))
            fill(px, (42, 58, 48, 66), TUNIC_DARK, TUNIC_BLACK)
            shoulder = (45, 49)
        elif pose == "up":
            clear(px, (57, 33, 68, 41), (55, 41, 68, 48))
            shoulder = (53, 49)
        elif pose == "lunge":
            clear(px, (26, 54, 38, 64))
            shoulder = (39, 54)
        else:
            clear(px, (28, 51, 39, 69), (39, 56, 40, 69))
            shoulder = (41, 51)
    return warrior.finish(px), shoulder


def warrior_frame(facing, pose, upper, fore, lag=0, shown=True, sink=0):
    torso, shoulder = warrior_torso(facing, pose)
    if facing == "west":
        upper, fore, lag = 180 - upper, 180 - fore, -lag
    behind = facing in ("north", "west")
    elbow, hand = joints(shoulder, upper, fore)
    arm = gait.tube(gait.clear(), elbow, hand, warrior.MAIL, 1.35)
    arm = outline(gait.tube(arm, shoulder, elbow, warrior.MAIL, 1.7), warrior.INK, [warrior.INK])
    dx, dy = along(clean(fore + lag), 2.4)
    at = hand[0] + dx, hand[1] + dy
    fist = warrior.fist(arm, at, clean(fore + lag))
    out = []
    for blade in (shown, False):
        layer = fist
        if blade:
            layer = over(over(arm, drawn(warrior.SWORD, (round(at[0]), round(at[1])), fore + lag)),
                         np.where((fist != arm).any(-1)[..., None], fist, 0).astype(np.uint8))
        whole = warrior.finish(over(layer, torso) if behind else over(torso, layer))
        out.append(np.roll(whole, sink, 0))
    return (*out, (round(at[0]), round(at[1]) + sink), fore + lag)


# A chop: drawn back, up, held there with a glint, over, down, and the sword stays where it struck.
WARRIOR = {
    "south": [("stand", 226, 216, 8), ("up", 132, 106, 0), ("up", 124, 92, 0), ("up", 120, 92),
              ("lunge", 310, 270), ("lunge", 310, 270), ("lunge", 310, 270, 0),
              ("low", 290, 272, 0), ("stand", 252, 246, 0)],
    "east": [("stand", 214, 226, -8), ("up", 104, 122, 0), ("up", 108, 134, 0), ("up", 84, 98),
             ("lunge", -2, 0), ("lunge", -2, 0), ("lunge", -6, -2, 0),
             ("low", -44, -36, 0), ("stand", -66, -50, 0)],
    "north": [("stand", -44, -34, -8), ("up", 46, 74, 0), ("up", 54, 90, 0), ("up", 56, 90),
              ("lunge", 100, 90), ("lunge", 100, 90), ("lunge", 100, 90, 0),
              ("low", 24, 8, 0), ("stand", -34, -28, 0)],
}
WARRIOR["west"] = [("stand", 214, 226, -8), ("up", 118, 130, 0), ("up", 122, 140, 0),
                   *WARRIOR["east"][3:]]
WARRIOR_HIDDEN = (3, 4, 5)


def warrior_frames(facing):
    out = []
    for i, (pose, upper, fore, *lag) in enumerate(WARRIOR[facing]):
        out.append(warrior_frame(facing, pose, upper, fore, lag[0] if lag else 0,
                                 i not in WARRIOR_HIDDEN, 1 if i == 4 else 0))
    at, angle = warrior.HOLD[facing]
    still = warrior.body("idle", facing, 0)
    out.append((held(still, warrior.SWORD, at, angle), still, at, angle))
    return out
