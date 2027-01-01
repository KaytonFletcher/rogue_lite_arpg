"""The knight on one knee over someone fallen: back bent, head bowed, everything else quiet.

Legs, cloak and arms come from their joints (mend/gait.py); his trunk and head are those he stands with,
so his face is the same face. Three frames: on his way down, settled, and a breath. They stand after the
frames of his dodge in the rows for right and left (sheet34.py).

python3 tools/sprites/kneel.py OUT.png        looks at them, and at the other poses, enlarged
"""
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "mend"), os.path.join(HERE, "blows"), os.path.join(HERE, "..", "art")]
import gait  # noqa: E402
import knight  # noqa: E402
from pixels import box, colours, crumbs, flip, outline, over, shift  # noqa: E402
from sword import drawn  # noqa: E402

FIRST_COLUMN = 5            # after the five of the dodge
INK, INKS = knight.INK, knight.INKS
SLEEVE = colours("cdc2b8 aea39a 8f857d")
FAR_SLEEVE = colours("aea39a 8f857d 726862")
SKIN = colours("b79f8e 8f7367 664b46")
CUFF = colours("80000c")[0]
GRIP, POMMEL, STRAP = colours("4e2218 808790 4e2218")
BELT, NECK = 61, 46         # rows of the drawing he stands in
HIP = 46, 67                # on one knee


SHUT = {(51, 43): SKIN[1], (52, 43): SKIN[2], (53, 43): SKIN[2]}


def lined(px):
    return outline(px, INK, INKS)


def legs(down):
    """One knee on the ground, the other foot set ahead. `down` from 0, half way, to 1."""
    hip = HIP[0], HIP[1] - round(3 * (1 - down))
    far = gait.tube(gait.clear(), (54.5, 65.5), (55, 72), knight.FAR, 1.6)
    far = gait.tube(far, hip, (54.5, 65.5), knight.FAR, 1.9)
    far = gait.boot_side(far, (55, 72), 0, 0, knight.FAR_BOOT)
    knee = hip[0] + 2, 72.5 - round(2 * (1 - down))
    near = gait.tube(gait.clear(), knee, (39, 73), knight.TROUSERS, 1.3)
    near = gait.tube(near, hip, knee, knight.TROUSERS, 1.9)
    light, mid, dark = knight.BOOT
    for y, row in ((70, (mid, light)), (71, (mid, light, light)), (72, (mid, light, mid, mid)),
                   (73, (dark, mid, mid, dark)), (74, (dark, dark, mid, dark))):
        for i, tone in enumerate(row):
            near[y, 36 + i] = (*tone, 255)
    return lined(far), lined(near), hip


def turned(px, degrees, about):
    """`px` turned clockwise, every pixel the colour that fills most of it."""
    fine = 7
    a = np.radians(degrees)
    votes = {}
    ys, xs = np.nonzero(px[..., 3])
    for y in range(max(ys.min() - 4, 0), ys.max() + 6):
        for x in range(max(xs.min() - 4, 0), xs.max() + 6):
            tally = {}
            for j in range(fine):
                for i in range(fine):
                    dx, dy = x + (i + 0.5) / fine - about[0], y + (j + 0.5) / fine - about[1]
                    u, v = about[0] + dx * np.cos(a) + dy * np.sin(a), about[1] - dx * np.sin(a) + dy * np.cos(a)
                    tone = tuple(int(c) for c in px[int(v), int(u)])
                    tally[tone] = tally.get(tone, 0) + 1
            votes[y, x] = max(tally, key=tally.get)
    out = np.zeros_like(px)
    for (y, x), tone in votes.items():
        if tone[3]:
            out[y, x] = tone
    return out


def head(bow):
    """His own, bowed by so many degrees round the nape."""
    px = box(knight.standing("east"), (42, 30, 56, NECK))
    px[43:, :44] = 0
    for ink in INKS:            # the line goes on again afterward
        px[(px[..., :3] == ink).all(-1)] = 0
    px = crumbs(px, 9)
    if bow < 15:
        return lined(turned(px, bow, (46, 45)))
    px = turned(px, bow, (46, 45))
    # No tuft; his eyes are shut.
    top = np.flatnonzero(px[..., 3].any(1))[0]
    if (px[top, :, 3] > 0).sum() < 3:
        px[top] = 0
    for (x, y), tone in SHUT.items():
        px[y, x] = (*tone, 255)
    return lined(px)


def trunk(sink, bend, bow):
    """His upper body as he stands, lowered, bent forward and with his head bowed. His arm and cloak go."""
    still = knight.standing("east")
    px = box(still, (41, NECK - 2, 56, BELT))
    px[NECK + 3:, :44] = 0
    px[NECK - 2:NECK, 47:] = 0
    # Where the arm with the sword hung: shirt, and a belt over it.
    for y in range(47, BELT):
        for x in range(44, 51):
            if px[y, x, 3] or y > 55:
                px[y, x] = (*(SLEEVE[1] if x < 47 else SLEEVE[2] if x < 49 else FAR_SLEEVE[2]), 255)
    px[BELT - 3, 44:51] = (*STRAP, 255)
    out = np.zeros_like(px)
    for y in range(96):
        out[y] = np.roll(px[y], round(bend * min(max((BELT - y) / (BELT - NECK), 0), 1)), 0)
    return crumbs(shift(over(lined(out), shift(head(bow), 1 if bow else 0, bend)), sink), 9)


def limb(shoulder, hand, side, tones, half=1.5):
    """An arm of two bones, its elbow bent to `side`."""
    dx, dy = hand[0] - shoulder[0], hand[1] - shoulder[1]
    far = max(np.hypot(dx, dy), 1e-6)
    bend = np.sqrt(max(7.2 ** 2 - far * far / 4, 0)) * side
    elbow = shoulder[0] + dx / 2 - dy / far * bend, shoulder[1] + dy / 2 + dx / far * bend
    px = gait.tube(gait.clear(), elbow, hand, tones, 1.2)
    px = gait.tube(px, shoulder, elbow, tones, half)
    along = np.hypot(elbow[0] - hand[0], elbow[1] - hand[1])
    cuff = [hand[i] + (elbow[i] - hand[i]) * 2.4 / along for i in (0, 1)]
    ys, xs = np.mgrid[:96, :96]
    way = ((xs - cuff[0]) * (elbow[0] - hand[0]) + (ys - cuff[1]) * (elbow[1] - hand[1])) / along
    px[(px[..., 3] > 0) & (abs(way) < 0.5) & (np.hypot(xs - cuff[0], ys - cuff[1]) < 1.6)] = (*CUFF, 255)
    x, y = round(hand[0]), round(hand[1])
    for j, row in enumerate(((0, 1), (1, 2))):
        for i, tone in enumerate(row):
            px[y + j, x + i] = (*SKIN[tone], 255)
    return lined(px)


def planted(at):
    """His sword standing in the earth, the grip up."""
    x, y = at
    px = drawn(knight.SWORD, (x, y), -90)
    px[77:] = 0
    for dy, tone in ((-3, POMMEL), (-2, GRIP), (-1, GRIP), (0, GRIP), (1, GRIP)):
        px[y + dy, x] = (*tone, 255)
    px = lined(px)
    px[77:] = 0
    return px


def lying():
    px = drawn(knight.SWORD, (40, 80), 0)
    for x in (37, 38, 39, 40, 41):
        px[80, x] = (*(POMMEL if x == 37 else GRIP), 255)
    return lined(px)


def kneeling(pose, down=1.0, breath=0):
    """`pose` is what his hands do. `breath` lowers his shoulders."""
    far_leg, near_leg, hip = legs(down)
    sink = hip[1] - 60 + breath
    body = trunk(sink, 4 if down == 1 else 2, 24 if down == 1 else 8)
    cloak = gait.cloak(0, (46, 48 + sink), knight.CLOTH, 17 if down == 1 else 18, 27, INK, INKS, (1.6, 3.2), 0)
    near, far = (50, 49 + sink), (53, 49 + sink)
    none = gait.clear()
    back, front, sword = {
        "hand laid on": (none, limb(near, (57, 70 + breath), 1, SLEEVE), lying()),
        "both on the sword": (limb(far, (60, 58), 1, FAR_SLEEVE), limb(near, (59, 60), 1, SLEEVE), planted((60, 59))),
        "one on each": (limb(far, (60, 59), 1, FAR_SLEEVE), limb(near, (55, 71 + breath), 1, SLEEVE), planted((61, 59))),
        "on his knee": (none, limb(near, (55, 63), 1, SLEEVE), lying()),
    }[pose]
    under = [sword] if pose in ("one on each",) else []
    on_top = [sword] if pose not in ("one on each",) else []
    if pose == "both on the sword":
        return crumbs(gait.together(sword, back, far_leg, near_leg, cloak, body, front), 9)
    return crumbs(gait.together(*under, back, far_leg, near_leg, cloak, body, front, *on_top), 9)


POSES = ("hand laid on", "both on the sword", "one on each", "on his knee")
POSE = POSES[1]


def row(pose):
    return [kneeling(pose, 0.0), kneeling(pose), kneeling(pose, breath=1)]


def frames():
    """{("dodge", side, column): picture}."""
    return {("dodge", side, FIRST_COLUMN + i): flip(px) if side == "west" else px
            for side in ("east", "west") for i, px in enumerate(row(POSE))}


def main():
    sheet = np.vstack([np.hstack([px[26:86, 24:80] for px in row(pose)]) for pose in POSES])
    sheet = np.hstack([sheet[:120], sheet[120:]])
    ground = np.full((*sheet.shape[:2], 3), (66, 84, 60), np.uint8)
    ground[sheet[..., 3] > 0] = sheet[sheet[..., 3] > 0][:, :3]
    Image.fromarray(ground.repeat(6, 0).repeat(6, 1)).save(sys.argv[1])


if __name__ == "__main__":
    main()
