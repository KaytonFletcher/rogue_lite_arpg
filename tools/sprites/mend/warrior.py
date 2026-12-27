"""The Kingdom warrior: his drawn frames, each with one straight sword of one length, and an upper
body that is the same drawing in every step."""
import functools
import math

import numpy as np
from scipy import ndimage

import gait
from pixels import (AROUND, CROSS, box, colours, crumbs, flip, has, heal, lifted, outline, over,
                    shift)
from source import BREATH, FACINGS, Frame, drawn_frames
from sword import Sword

INK, NIGHT = colours("0c0a0e 141720")
BRIGHT = colours("e9f1f6 dfe5eb")
STEEL = BRIGHT + colours("aeb5bd c6c2bc 9da4ae 979ca2 90949a")
FIST = colours("808790 aeb5bd 555b64")
MAIL = colours("aea39a 8f857d 574b4e")
TUNIC = colours("383f67 1f2646 141720")
BELT_LEATHER = colours("493326")[0]
# Near leg, far leg.
HOSE = [colours("383f67 1f2646 141720"), colours("1f2646 141720 141720")]
BOOT = [colours("7e654f 644b3a 2f1d14"), colours("644b3a 493326 2f1d14")]
SWORD = Sword(length=20, rows=2, tones=(STEEL[0], STEEL[1], STEEL[2]), line=INK)

# Where the drawn hilt ends and how the sword hangs while he stands or walks.
HOLD = {"south": ((37, 65), 225), "east": ((49, 63), -27), "north": ((61, 65), -27),
        "west": ((41, 65), 207)}
BELT = {"south": 59, "east": 59, "north": 58, "west": 60}
# The sword arm where it reaches below the belt.
ARM = {"south": (34, 57, 43, 68), "north": (55, 57, 63, 68)}

# The cut, frame by frame: (drawn frame to use, dy, row to squash at, hand, angle). Frames that
# show one pose share one drawing. The blow lands with the upper body one pixel lower.
CUT = {
    "south": [(0, 0, 0, (37, 59), 135), (1, 0, 0, (40, 26), 104), (2, 0, 0, (45, 62), 250),
              (3, -1, 58, (57, 71), 297), (3, -1, 0, (57, 70), 304), (3, -1, 0, (57, 70), 304),
              (6, 0, 0, (51, 68), 297), (7, 0, 0, (44, 64), 270), (None, 0, 0, (37, 65), 225),
              (None, 0, 0, (37, 65), 225)],
    "east": [(0, 0, 0, (48, 57), 56), (1, 0, 0, (34, 37), 124), (2, 0, 0, (65, 42), 72),
             (3, 0, 0, (68, 59), 14), (4, -1, 58, (69, 67), -45), (4, -1, 0, (69, 66), -56),
             (6, 0, 0, (62, 66), -50), (7, 0, 0, (60, 66), -27), (None, 0, 0, (49, 63), -27),
             (None, 0, 0, (49, 63), -27)],
    "north": [(0, 0, 0, (61, 60), 56), (1, 0, 0, (56, 32), 56), (2, 0, 0, None, 0),
              (4, 0, 56, (34, 63), 214), (4, 0, 0, (34, 62), 225), (4, 0, 0, (34, 62), 225),
              (6, 0, 0, (37, 63), 236), (2, 0, 0, (46, 62), 270), (None, 0, 0, (61, 65), -27),
              (None, 0, 0, (61, 65), -27)],
    "west": [(0, 0, 0, (41, 61), 124), (1, 0, 0, (61, 36), 56), (2, 0, 0, (29, 40), 108),
             (3, 0, 0, (28, 59), 166), (4, -1, 58, (27, 68), 225), (4, -1, 0, (27, 67), 236),
             (6, 0, 0, (33, 66), 230), (7, 0, 0, (36, 63), 207), (None, 0, 0, (41, 65), 207),
             (None, 0, 0, (41, 65), 207)],
}

# Facing away, the sword comes back to his right side in front of him, out of our sight.
ACROSS = {("north", 7)}


def find_blade(px):
    """Hand end and tip of the drawn blade: the longest thin run of bright steel."""
    parts, count = ndimage.label(has(px, BRIGHT), AROUND)
    best = None
    for part in range(1, count + 1):
        ys, xs = np.nonzero(parts == part)
        points = np.stack([xs, ys], 1).astype(float)
        if len(points) < 8:
            continue
        middle = points.mean(0)
        along, across = np.linalg.svd(points - middle)[2]
        t = (points - middle) @ along
        if np.ptp(t) > 9 and np.abs((points - middle) @ across).max() < 2.6 and (
                best is None or np.ptp(t) > best[0]):
            best = (np.ptp(t), middle + along * t.min(), middle + along * t.max())
    if best is None:
        return None
    ends = sorted(best[1:], key=lambda p: math.hypot(p[0] - 47, p[1] - 58))
    return ends[0], ends[1]


def without_sword(px):
    blade = find_blade(px)
    if blade is None:
        return px
    hand, tip = blade
    length = math.dist(hand, tip)
    dx, dy = (tip - hand) / length
    ys, xs = np.mgrid[:96, :96]
    along = (xs - hand[0]) * dx + (ys - hand[1]) * dy
    aside = np.abs(-(xs - hand[0]) * dy + (ys - hand[1]) * dx)
    near = (along >= -0.3) & (along <= length + 2.6)
    steel = near & (aside <= 2.2) & has(px, STEEL)
    dark = (near & (aside <= 3.2) & has(px, [INK, NIGHT])
            & ndimage.binary_dilation(steel, AROUND))
    body = (px[..., 3] > 0) & ~steel & ~has(px, [INK, NIGHT])
    shared = dark & ndimage.binary_dilation(body, CROSS)
    out = px.copy()
    out[steel | (dark & ~shared)] = 0
    out = heal(out, steel | dark, [INK, NIGHT])
    return crumbs(outline(out, INK, [INK]), 6)


@functools.cache
def body(state, facing, index):
    return without_sword(source()[state, facing, index])


@functools.cache
def source():
    return drawn_frames("warrior")


def finish(px):
    return crumbs(outline(px, INK, [INK]), 6)


def fist(px, at, angle):
    """A gauntlet and guard for the one frame whose own is hidden."""
    a = math.radians(angle)
    dx, dy = math.cos(a), -math.sin(a)
    out, x, y = px.copy(), round(at[0] - dx * 2.4), round(at[1] - dy * 2.4)
    for j in (-1, 0, 1):
        for i in (-1, 0, 1):
            out[y + j, x + i] = (*(FIST[1] if i + j < 0 else FIST[0] if i + j == 0 else FIST[2]),
                                 255)
    for s in (-1, 1):
        out[round(at[1] + dx * s * 1.6 - dy * 0.6),
            round(at[0] - dy * s * 1.6 - dx * 0.6)] = (*FIST[1 if s < 0 else 0], 255)
    return out


def idle(facing):
    still, (at, angle) = body("idle", facing, 0), HOLD[facing]
    arm = ARM.get(facing)
    return [Frame(finish(lifted(still, BELT[facing], dy, arm)),
                  (at[0], at[1] + (dy if arm else 0)), angle) for dy in BREATH]


def free_arm(i):
    """Going right, his left arm: on the far side, swinging out in front of him and behind."""
    swing = gait.wave(i, -0.25)
    elbow = (48 + 4 * swing, 56)
    hand = (elbow[0] + 1 + 4 * swing, 61 - 4 * max(swing, 0))
    px = gait.tube(gait.clear(), (48, 50), elbow, MAIL, 1.5)
    px = gait.tube(px, elbow, hand, MAIL, 1.2)
    return outline(px, INK, [INK])


def near_arm(i):
    """Going left, his left arm is the near one: shoulder, elbow and glove, drawn going right."""
    swing = gait.wave(i, -0.25)
    elbow = (46 - 1 + 4 * swing, 56)
    hand = (elbow[0] + 2 + 4 * swing, 61 - 3 * max(swing, 0))
    px = gait.tube(gait.clear(), (46, 50), elbow, MAIL, 1.7)
    px = gait.tube(px, elbow, hand, MAIL, 1.5)
    x, y = round(hand[0]), round(hand[1])
    for j, line in enumerate((FIST[1], FIST[0], FIST[2])):
        px[y - 1 + j, x - 1:x + 2] = (*line, 255)
    return outline(px, INK, [INK])


def walk(facing):
    """A jog in mail: legs, skirt and free arm drawn from their joints round the upper body he
    stands with."""
    still, (at, angle) = body("idle", facing, 0), HOLD[facing]
    top, hem = {"south": 60, "east": 61, "north": 59, "west": 61}[facing], 69
    trunk = still.copy()
    trunk[hem + 1:] = 0
    away, out = facing == "north", []
    if facing == "west":
        # The arm that hangs in front of his near side goes; what it hid is tunic.
        for y in range(49, 64):
            for x in range(47, 57):
                if x > 52:
                    trunk[y, x] = 0
                elif trunk[y, x, 3]:
                    trunk[y, x] = (*(BELT_LEATHER if y in (58, 59) else TUNIC[1 if x < 51 else 2]),
                                   255)
        trunk = outline(trunk, INK, [INK])
    for i, dy in enumerate(gait.BOB["jog"]):
        if facing in ("east", "west"):
            legs = [gait.leg_side(i + half, gait.JOG, (hip, 61 + dy), 75, 6.6, HOSE[half // 4],
                                  BOOT[half // 4], INK, [INK])
                    for half, hip in ((0, 48), (4, 47))]
            steps = [gait.JOG[(i + half) % 8][0] for half in (0, 4)]
            back, ahead = max(-min(steps), 0) * 0.35, max(max(steps), 0) * 0.35
            if facing == "west":
                legs = [flip(leg) for leg in legs]
                back, ahead = ahead, back
            skirt = gait.spread(trunk, top, hem, back, ahead)
            layers = [shift(skirt, dy)]
            if facing == "east":
                layers = [shift(free_arm(i), dy)] + legs[::-1] + layers
            else:
                layers = legs[::-1] + layers + [flip(shift(near_arm(i + 4), dy))]
        else:
            low = 61 + dy
            lefts = ((0, 44), (4, 50)) if not away else ((0, 50), (4, 43))
            legs = [gait.leg_front(i + half, gait.JOG, left, low, 75, HOSE[0], BOOT[0], INK, [INK],
                                   away) for half, left in lefts]
            arm_box = (54, 50, 62, 67) if not away else (36, 48, 43, 65)
            arm = box(still, arm_box)
            rest = trunk.copy()
            rest[arm_box[1]:arm_box[3], arm_box[0]:arm_box[2]] = 0
            rest = outline(gait.swayed(rest, 61, hem, 1.2, i), INK, [INK])
            swing = round(1.4 * gait.wave(i, -0.25 if not away else 0.25))
            layers = [*legs, shift(over(rest, shift(arm, swing)), dy)]
        out.append(Frame(finish(gait.together(*layers)), (at[0], at[1] + dy),
                         angle + round(3 * gait.wave(i, 0.1))))
    return out


def attack(facing):
    out = []
    for i, (index, dy, belt, at, angle) in enumerate(CUT[facing]):
        px = body("idle", facing, 0) if index is None else shift(body("attack", facing, index), dy)
        if (facing, i) == ("south", 7):     # the old blade had taken a boot with it
            px, still = px.copy(), body("idle", facing, 0)
            px[66:, :58] = still[66:, :58]
            px[66:, :41] = 0
            px[62:, 45:58] = still[62:, 45:58]
        if belt:
            px = lifted(px, belt, 1)
        if (facing, i) == ("south", 2):
            px = fist(px, at, angle)
        out.append(Frame(finish(px), at, angle, behind=(facing, i) in ACROSS))
    return out


# His smears, as in knight.py.
TRAIL = 2
OVER = 4
SWING = {"south": (55, 45), "east": (52, 52), "north": (52, 50), "west": (42, 52)}
# Where the sword is on a frame that doesn't show it.
UNSEEN = {("north", 2): ((44, 44), 171), ("south", 2): ((45, 62), 270)}
SWEEP = dict.fromkeys(("south", "north"), [(-15, 150, 20), (62, 175, 24), (74, 140, 15),
                                           (86, 90, 4)])
# Facing sideways his blow lands a frame later.
SWEEP |= dict.fromkeys(("east", "west"), [(-40, 140, 19), (0, 170, 24), (62, 150, 20), (76, 95, 4)])
# Round his chest: the few frames that show the sword facing us or away would put it to one side.
CIRCLE = {"south": (50, 49, 41), "north": (49, 58, 39)}
# On these the smear is the sword.
SWALLOWED = [2, 3]
SECONDS = {"idle": [0.3] * 4, "walk": [0.1] * 8,
           "attack": [0.15, 0.18, 0.045, 0.06, 0.12, 0.08, 0.08, 0.08, 0.08, 0.24]}
THROUGH = 5          # frame where the cut has gone all the way through
STRIKE = [3, 4]       # frames that hurt
CLIPS = {"idle": idle, "walk": walk, "attack": attack}
__all__ = ["CLIPS", "SWORD", "TRAIL", "SECONDS", "THROUGH", "FACINGS", "source"]
