"""The Kingdom warrior: his drawn frames, each with one straight sword of one length, and an upper
body that is the same drawing in every step."""
import functools
import math

import numpy as np
from scipy import ndimage

import gait
from pixels import (AROUND, CROSS, box, colours, crumbs, flip, has, heal, lifted, outline, over,
                    shift)
from source import BREATH, Frame, drawn_frames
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


# How long each frame shows in the viewer, and how many there are.
SECONDS = {"idle": [0.3] * 4, "walk": [0.1] * 8}
CLIPS = {"idle": idle, "walk": walk}
