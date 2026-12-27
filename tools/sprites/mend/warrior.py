"""The Kingdom warrior: his drawn frames, each with one straight sword of one length, and an upper
body that is the same drawing in every step."""
import functools
import math

import numpy as np
from scipy import ndimage

from pixels import (AROUND, CROSS, best_shift, box, colours, crumbs, has, heal, joined, lifted,
                    outline, over, shift, swap)
from source import BREATH, FACINGS, STEP, Frame, drawn_frames
from sword import Sword

INK, NIGHT = colours("0c0a0e 141720")
BRIGHT = colours("e9f1f6 dfe5eb")
STEEL = BRIGHT + colours("aeb5bd c6c2bc 9da4ae 979ca2 90949a")
FIST = colours("808790 aeb5bd 555b64")
SWORD = Sword(length=20, rows=2, tones=(STEEL[0], STEEL[1], STEEL[2]), line=INK)

# Where the drawn hilt ends and how the sword hangs while he stands or walks.
HOLD = {"south": ((37, 65), 225), "east": ((49, 63), -27), "north": ((61, 65), -27),
        "west": ((41, 65), 207)}
BELT = {"south": 59, "east": 59, "north": 58, "west": 60}
HEAD = {"south": (38, 28, 60, 46), "east": (38, 28, 64, 46), "north": (36, 28, 62, 43),
        "west": (34, 28, 60, 46)}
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


def walk(facing):
    """His own legs and free arm under one upper body."""
    still, (at, angle) = body("idle", facing, 0), HOLD[facing]
    split = {"south": 61, "east": 64, "north": 60, "west": 64}[facing]
    head = box(still, HEAD[facing])

    def pose(index):
        """Drawn walk frame `index`, moved so its head is where the standing one's is."""
        px = body("walk", facing, index)
        _, dy, dx = best_shift(px, head)
        return px, dy, dx
    out = []
    for i, dy in enumerate(STEP):
        low = body("walk", facing, i).copy()
        low[:split] = 0
        up = still.copy()
        up[split:] = 0
        if facing == "west":
            # The near arm swings across the trunk: four poses, each held for two frames.
            px, py, px_dx = pose([0, 0, 3, 3, 4, 4, 7, 7][i])
            up = shift(px, -py)
            up[split:] = 0
            x0, y0, x1, y1 = HEAD[facing]
            up[y0:y1 - 3, x0:x1] = 0
            up = over(up, shift(head, 0, px_dx))
            up = over(up, box(still, (41, 46, 47, 56)))
        if facing == "south":
            low[:68, :43] = 0
            low[:66, 54:] = 0
            up = over(up, box(still, ARM[facing]))
            if i in (0, 1, 4, 5):
                px, py, _ = pose(i // 4 * 4)
                up = swap(up, shift(px, -py), (54, 48, 64, 66))
        if facing == "north":
            low[:67, 57:] = 0
            low[:66, :41] = 0
            up = over(up, box(still, ARM[facing]))
            if i in (0, 1):
                px, py, _ = pose(0)
                up = swap(up, shift(px, -py), (32, 46, 41, 66))
        if facing == "east" and i in (0, 1, 4, 5):
            px, py, px_dx = pose(i // 4 * 4)
            far = (53, 49, 61, 59) if i < 2 else (36, 44, 45, 59)
            up = over(box(shift(px, -py, -px_dx), far), up)
        out.append(Frame(finish(joined(up, low, split, dy)), (at[0], at[1] + dy), angle))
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
OVER = 5
GRIP = (2, 2, -2)
CLEAR = 4
EARLY = {"south": 15, "east": 10, "north": 6, "west": 10}
SWING = {"south": (55, 45), "east": (52, 52), "north": (52, 50), "west": (42, 52)}
# Where the sword is on a frame that doesn't show it.
UNSEEN = {("north", 2): ((44, 44), 171), ("south", 2): ((45, 62), 270)}
SMEAR = [dict(most=170, thick=24, torn=0.16), dict(most=220, thick=25, torn=0.32),
         dict(most=120, thick=24, torn=0.62, swell=0.7), dict(most=65, thick=9, arcs=3.2)]
# On these the smear is the sword.
SWALLOWED = [2, 3]
SECONDS = {"idle": [0.3] * 4, "walk": [0.1] * 8,
           "attack": [0.15, 0.18, 0.045, 0.06, 0.12, 0.08, 0.08, 0.08, 0.08, 0.24]}
THROUGH = 5          # frame where the cut has gone all the way through
STRIKE = [3, 4]       # frames that hurt
CLIPS = {"idle": idle, "walk": walk, "attack": attack}
__all__ = ["CLIPS", "SWORD", "TRAIL", "SECONDS", "THROUGH", "FACINGS", "source"]
