"""The knight: his drawn bodies with a new sword. His old one was a club facing south and a stub
facing north, so it is cut out whole, fist and hilt included, and drawn again from the hand.

Facing west he is east turned round, but the sword stays in his right hand: it is carried on the
far side, and the near arm is his left.
"""
import functools

import numpy as np
from scipy import ndimage

from pixels import (CROSS, best_shift, box, colours, crumbs, flip, has, heal, joined, lifted,
                    outline, over, shift, swap)
from source import BREATH, FACINGS, STEP, Frame, drawn_frames
from sword import Sword

INK = colours("160a05")[0]
INKS = colours("160a05 0c0a0e 141720 270d0a")
OLD_STEEL = colours("141720 2f333b 555b64 6f747e 636872 808790 91969d 9ea1a9 aeb5bd d3d7dc dfe5eb "
                    "7c7a7c 1f2646 2b3054 383f67 0b1023")
TROUSERS = colours("574b4e 726862 574b4e 3b3237")
LEGS = colours("3b3237 574b4e 726862 4b4144 201a21 685c5a 7e654f 644b3a 493326 2f1d14 563e30 "
               "664b46 67362b 472019 3c2826 8f7367 8f857d")
CAPE = colours("2f1d14 493326 644b3a 563e30 160a05 270d0a 472019 67362b 664b46 3c2826 201a21")
SWORD = Sword(length=18, rows=3, tones=tuple(colours("dfe5eb aeb5bd 808790")),
              line=colours("141720")[0], guard=tuple(colours("808790 555b64")),
              fist=tuple(colours("b79f8e 8f7367 664b46")), cuff=INK, start=2.6)

# The old sword in each drawing: boxes, and whether to take only steel or everything.
STEEL, ALL = True, False
OLD = {
    ("idle", "south", 0): [((33, 56, 43, 77), STEEL), ((30, 61, 42, 77), ALL)],
    ("idle", "east", 0): [((48, 58, 66, 74), STEEL), ((52, 57, 66, 74), ALL)],
    ("idle", "north", 0): [((53, 57, 61, 71), STEEL), ((57, 57, 62, 72), ALL)],
    ("attack", "south", 0): [((36, 16, 43, 40), ALL), ((43, 16, 46, 34), ALL)],
    ("attack", "south", 1): [((36, 12, 54, 33), ALL), ((36, 33, 44, 37), STEEL)],
    ("attack", "south", 2): [((44, 14, 58, 33), ALL), ((38, 14, 44, 31), ALL)],
    ("attack", "south", 3): [((48, 43, 54, 47), ALL), ((56, 55, 78, 70), STEEL),
                             ((63, 54, 80, 71), ALL), ((58, 62, 80, 71), ALL)],
    ("attack", "south", 6): [((47, 57, 72, 65), STEEL), ((58, 57, 72, 66), ALL)],
    ("attack", "east", 0): [((20, 34, 39, 52), STEEL), ((18, 34, 38, 50), ALL)],
    ("attack", "east", 3): [((64, 44, 84, 60), STEEL), ((65, 44, 84, 60), ALL)],
    ("attack", "east", 6): [((51, 57, 68, 74), STEEL), ((54, 56, 68, 67), ALL),
                            ((56, 66, 68, 76), ALL)],
    ("attack", "north", 0): [((51, 28, 59, 39), ALL)],
    ("attack", "north", 2): [((50, 26, 57, 38), ALL)],
    ("attack", "north", 3): [((26, 48, 39, 58), STEEL), ((26, 46, 34, 63), ALL)],
    ("attack", "north", 6): [((53, 57, 61, 71), STEEL), ((57, 57, 62, 72), ALL)],
}
OLD_WALK = {
    "south": [((33, 56, 43, 77), STEEL), ((30, 62, 42, 80), ALL)],
    "east": [((50, 56, 72, 77), STEEL)],
    "north": [((53, 57, 62, 71), STEEL), ((57, 57, 70, 74), ALL), ((55, 66, 70, 74), ALL)],
}
# Rests of the old hilt round the fist: the box to clear and the skin (and red cuff) to put back.
LIGHT, MID, DARK, RED = *colours("b79f8e 8f7367 664b46"), colours("80000c")[0]
RESTS = {
    ("south", 6): ((55, 61, 61, 66), {(55, 61): LIGHT, (56, 61): MID, (57, 61): MID,
                                      (55, 62): MID, (56, 62): MID, (57, 62): DARK}),
    ("east", 3): ((62, 48, 74, 62), {(61, 54): RED,
                                     (62, 53): LIGHT, (63, 53): LIGHT, (62, 54): LIGHT,
                                     (63, 54): MID, (62, 55): MID, (63, 55): DARK}),
    ("north", 3): ((28, 48, 39, 60), {(38, 55): RED, (38, 56): RED, (38, 57): RED,
                                      (39, 55): RED, (39, 56): RED, (39, 57): RED}),
}
# Thighs that the old sword hid facing east: hip and knee, trailing leg first.
THIGHS = {0: [(46, 61, 44, 68), (48, 61, 50, 69)], 1: [(46, 61, 46, 68), (48, 61, 50, 69)],
          6: [(46, 60, 47, 66), (48, 60, 51, 65)], 7: [(46, 60, 47, 67), (48, 60, 49, 67)]}

HOLD = {"south": ((41, 59), 243), "east": ((50, 59), -34), "north": ((55, 59), -45),
        "west": ((41, 59), 214)}
BELT = {"south": 60, "east": 61, "north": 66, "west": 61}

# The cut: (drawn frame, row to squash at, fist, angle). None is the standing body.
CUT = {
    "south": [(0, 0, (40, 41), 124), (1, 0, (41, 35), 104), (2, 0, (42, 33), 60),
              (3, 59, (56, 67), 304), (3, 0, (56, 66), 326), (3, 0, (56, 66), 346),
              (6, 0, (48, 63), 315), (None, 0, (41, 59), 256)],
    "east": [(0, 0, (39, 39), 124), (0, 0, (39, 39), 194), (0, 0, (39, 39), 162),
             (3, 59, (65, 55), 14), (3, 0, (65, 54), -14), (3, 0, (65, 54), -27),
             (6, 0, (51, 60), -45), (None, 0, (50, 59), -34)],
    "north": [(0, 0, (55, 41), 76), (0, 0, (55, 41), 45), (2, 0, (54, 40), 60),
              (3, 60, (36, 57), 146), (3, 0, (36, 56), 180), (3, 0, (36, 56), 207),
              (6, 0, (40, 61), 252), (None, 0, (55, 59), -45)],
}
# Facing away, the sword comes back to his right side in front of him, out of our sight.
ACROSS = {("north", 6)}
RIGHT_ARM = (54, 45, 66, 68)
WEST_HAND = [(56, 39)] * 3 + [(30, 55), (30, 54), (30, 54), (41, 61), (41, 60)]


@functools.cache
def source():
    return drawn_frames("knight")


@functools.cache
def body(state, facing, index):
    """The drawn frame without its sword, outlined again only where something was cut."""
    px = source()[state, facing, index].copy()
    zone = np.zeros(px.shape[:2], bool)
    for (x0, y0, x1, y1), only_steel in (OLD_WALK[facing] if state == "walk"
                                         else OLD[state, facing, index]):
        gone = np.zeros(px.shape[:2], bool)
        gone[y0:y1, x0:x1] = True
        gone &= has(px, OLD_STEEL) if only_steel else px[..., 3] > 0
        px[gone] = 0
        px = heal(px, gone, INKS[:2])
        zone[max(y0 - 1, 0):y1 + 1, max(x0 - 1, 0):x1 + 1] = True
    lined = outline(px, INK, INKS)
    px[zone] = lined[zone]
    if state == "attack" and (facing, index) in RESTS:
        (x0, y0, x1, y1), skin = RESTS[facing, index]
        px[y0:y1, x0:x1] = 0
        for (x, y), tone in skin.items():
            px[y, x] = (*tone, 255)
        lined = outline(px, INK, INKS)
        near = np.s_[y0 - 1:y1 + 1, x0 - 1:x1 + 1]
        px[near] = lined[near]
    return crumbs(px, 12)


def standing(facing):
    return flip(body("idle", "east", 0)) if facing == "west" else body("idle", facing, 0)


def idle(facing):
    still, ((x, y), angle) = standing(facing), HOLD[facing]
    return [Frame(crumbs(lifted(still, BELT[facing], dy), 9), (x, y + dy), angle,
                  behind=facing == "west") for dy in BREATH]


def legs(px, top):
    """Only trousers and boots below row `top`."""
    keep = has(px, LEGS)
    keep[:top] = False
    parts, count = ndimage.label(keep)
    for part in range(1, count + 1):
        if (parts == part).sum() < 7:
            keep[parts == part] = False
    closed = ndimage.binary_closing(np.pad(keep, 3), CROSS)[3:-3, 3:-3] | keep
    closed[:top] = False
    out = np.zeros_like(px)
    out[closed] = (*TROUSERS[3], 255)
    out[keep] = px[keep]
    return outline(out, INK, INKS)


def thigh(x0, y0, x1, y1):
    out = np.zeros((96, 96, 4), np.uint8)
    for y in range(y0, y1 + 1):
        x = round(x0 + (x1 - x0) * (y - y0) / (y1 - y0))
        for i, tone in enumerate(TROUSERS):
            out[y, x - 1 + i] = (*tone, 255)
    return outline(out, INK, INKS)


def walk(facing):
    """His own legs, cape and free arm round one upper body."""
    if facing == "west":
        return [Frame(flip(f.body), (91 - f.at[0], f.at[1]), 180 - f.angle, behind=True)
                for f in walk("east")]
    still, ((x, y), angle), split = standing(facing), HOLD[facing], BELT[facing]
    head = box(still, (40, 33, 58, 45))
    out = []
    for i, dy in enumerate(STEP):
        own = body("walk", facing, i)
        low, up, dx = legs(own, split), still.copy(), 0
        up[split:] = 0
        if facing == "east":
            dx = 1 if i in (0, 1, 4, 5) else 0
            up = box(still, (43, 30, 56, 61))
            up[49:, :44] = 0
            cape = box(shift(own, 0, -dx), (28, 46, 46, 72))
            cape[~has(cape, CAPE)] = 0
            cape = outline(cape, INK, INKS)
            if i in (0, 1):
                cape = over(cape, box(shift(body("walk", "east", 0), 0, -1), (52, 48, 60, 56)))
            up = over(cape, up)
            for joint in THIGHS.get(i, []):
                low = over(thigh(*joint), low)
        if facing == "south":
            low[:68, 55:] = 0
            if i in (0, 1, 4, 5):
                px = body("walk", "south", i // 4 * 4)
                _, py, px_dx = best_shift(px, head)
                up = swap(up, shift(px, -py, -px_dx), (54, 48, 62, 65))
            else:
                up = over(up, box(still, (54, 60, 60, 67)))
        out.append(Frame(crumbs(joined(shift(up, 0, dx), low, split, dy), 9),
                         (x + dx, y + dy), angle))
    return out


def left_arm(px, x0, y0, slope, rows):
    """His left arm as it hangs when he stands, row by row, swung back from the shoulder."""
    still, out = body("idle", "east", 0), px.copy()
    for k in range(rows + 1):
        x = round(x0 + slope * k)
        out[y0 + k, x - 1:x + 5] = (*INK, 255)
        if k == rows:
            break
        for i in range(4):
            tone = still[47 + k, (44 if k < 8 else 45) + i]
            if tone[3]:
                out[y0 + k, x + i] = tone
    return out


def west(index):
    """East's attack body with the sword arm on the far side and the left arm on the near one."""
    px = body("attack", "east", index)
    if index == 0:
        trunk = box(shift(body("idle", "east", 0), 0, -2), (39, 47, 52, 61))
        out = px.copy()
        out[47:61, 40:52] = 0
        return crumbs(over(out, trunk), 9)
    return left_arm(px, 50, 50, -0.35, 11) if index == 3 else px


def attack(facing):
    out = []
    for i, (index, belt, at, angle) in enumerate(CUT["east" if facing == "west" else facing]):
        if index is None:
            px = body("idle", "east" if facing == "west" else facing, 0)
        else:
            px = west(index) if facing == "west" else body("attack", facing, index)
        if belt:
            px = crumbs(lifted(px, belt, 1), 9)
        if (facing, i) in ACROSS:
            x0, y0, x1, y1 = RIGHT_ARM
            px = px.copy()
            px[y0:y1, x0:x1] = 0
            px = outline(px, INK, INKS)
            # Only his fist shows past the cape.
            px[58:63, 37:41] = np.where(px[58:63, 37:41, 3:] > 0, px[58:63, 37:41], (*INK, 255))
            px[59:62, 38:41] = [[(*tone, 255) for tone in line] for line in
                                ((LIGHT, LIGHT, MID), (LIGHT, MID, DARK), (MID, DARK, DARK))]
        if facing == "west":
            px, (x, y) = flip(px), WEST_HAND[i]
            if i in range(TRAIL, TRAIL + 3):     # no line between the wrist and the far hand
                px[y - 1:y + 2, x + 1] = [(*tone, 255) for tone in (LIGHT, MID, DARK)]
            out.append(Frame(px, (x, y), 180 - angle, behind=True))
        else:
            out.append(Frame(px, at, angle, behind=(facing, i) in ACROSS))
    return out


# The dodge: a dash as low and long as the lunge of his attack, with the sword trailing. By facing:
# the box his sword arm reaches out in, which goes; then fist and angle on every frame, the way the
# upper body leans per row, and which rows stay put.
REACHING = {"south": (47, 62, 62, 71), "east": (57, 48, 72, 61), "north": (28, 48, 40, 62)}
DASH = {
    "south": [((39, 62), 118), ((38, 58), 104), ((38, 58), 104), ((39, 61), 118), ((41, 61), 225)],
    "east": [((46, 62), 207), ((42, 58), 180), ((42, 58), 180), ((44, 61), 207), ((50, 60), -45)],
    "north": [((57, 61), 288), ((57, 58), 270), ((57, 58), 270), ((57, 61), 288), ((55, 60), 288)],
}
LEAN = [1, 4, 4, 1, 0]
SINK = [3, 1, 1, 3, 1]


# How far the streaks behind him reach on each frame, and how they differ from one to the next.
STREAKS = {"east": [0, 24, 14, 0, 0], "south": [0, 11, 6, 0, 0], "north": [0, 20, 12, 0, 0]}
COMB = [0.55, 1.0, 0.4, 0.8, 0.3, 0.95, 0.6, 0.25, 0.85, 0.5]


def streaked(px, facing, reach):
    """His back edge drawn out against the way he goes, in bands two and three pixels thick that
    each end somewhere else: a smear of cloak, hair and sleeve."""
    # Turned so that he goes right; the streaks then run left from the first pixel of each row.
    turns = {"east": 0, "south": 1, "north": 3}[facing]
    out = np.rot90(px, turns).copy()
    rows = np.flatnonzero(out[..., 3].any(1))
    band, left = 0, 0
    for row in rows:
        if left == 0:
            band, left = band + 1, 3 if band % 3 else 2
        left -= 1
        filled = np.flatnonzero(out[row, :, 3])
        edge = filled[0]
        flesh = [x for x in filled[:8] if tuple(int(v) for v in out[row, x, :3]) not in INKS]
        if not flesh:
            continue
        # His hair and cloak have a dark rim; the smear is of what shows inside it.
        rim = [x for x in flesh if out[row, x, :3].sum() > 160]
        shade = out[row, (rim or flesh)[0]].copy()
        # Shorter at either end of him, so the whole smear comes to a point.
        middle = 1 - abs((row - rows[0]) / max(len(rows) - 1, 1) - 0.45) * 1.1
        length = round(reach * COMB[band % len(COMB)] * max(middle, 0.2))
        start = max(edge - length, 1)
        out[row, start:(rim or flesh)[0]] = shade
    return np.rot90(out, -turns).copy()


def dodge(facing):
    """Push off, two frames of flight, land, rise."""
    side = "east" if facing == "west" else facing
    out = []
    for i, ((x, y), angle) in enumerate(DASH[side]):
        px = body("attack", side, 6 if i == 4 else 3).copy()
        if i < 4:
            x0, y0, x1, y1 = REACHING[side]
            px[y0:y1, x0:x1] = 0
            if side == "south":
                # The arm hid the thigh of the leg in front.
                for row in range(y0, 72):
                    left = 48 + round((row - y0) * 0.45)
                    px[row, left:left + 4, :3] = colours("726862 574b4e 574b4e 3b3237")
                    px[row, left:left + 4, 3] = 255
            px = crumbs(outline(px, INK, INKS), 9)
        if side == "east" and LEAN[i]:
            # Head first: every few rows up go one pixel farther ahead.
            leaning = np.zeros_like(px)
            for row in range(96):
                ahead = round(LEAN[i] * np.clip((78 - row) / 46, 0, 1.1))
                leaning[row] = np.roll(px[row], ahead, 0)
            px = leaning
        if STREAKS[side][i]:
            px = streaked(px, side, STREAKS[side][i])
        px = shift(px, SINK[i])
        behind = side == "south" and i < 4
        if facing == "west":
            # The far hand: past the edge of the cloak while he flies.
            x = 91 - x if i in (0, 3, 4) else 59
            out.append(Frame(flip(px), (x, y), 180 - angle, behind=not STREAKS[side][i]))
        else:
            out.append(Frame(px, (x, y), angle, behind=behind))
    return out


# His smears, see trail.py: the first frame, how far past the sword's tip they reach, about where
# the shoulder is that they turn about, how many degrees they run ahead of a sword that isn't shown,
# and the degrees that each cell covers and its thickness.
TRAIL = 3
OVER = 5
SWING = {"south": (50, 50), "east": (51, 53), "north": (45, 52), "west": (44, 53)}
UNSEEN = {}
LEAD = 34
SMEAR = [(205, 25), (165, 23), (125, 15), (85, 4)]
# On these the smear is the sword.
SWALLOWED = [3, 4]
SECONDS = {"idle": [0.3] * 4, "walk": [0.1] * 8,
           "attack": [0.05, 0.05, 0.045, 0.05, 0.055, 0.06, 0.08, 0.11],
           "dodge": [0.03, 0.06, 0.06, 0.07, 0.06]}
THROUGH = 5          # frame where the cut has gone all the way through
STRIKE = [3, 4]       # frames that hurt
CLIPS = {"idle": idle, "walk": walk, "attack": attack, "dodge": dodge}
__all__ = ["CLIPS", "SWORD", "TRAIL", "SECONDS", "THROUGH", "FACINGS", "source"]
