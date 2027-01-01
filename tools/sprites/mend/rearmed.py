"""Frames that came with a sword of the generator's own, every one a little different: that sword is cut
out, and the fighter's one sword put in its place. The Risen's standing and walking, and all three deaths.
"""
import functools
from dataclasses import replace

import numpy as np
from scipy import ndimage

from pixels import AROUND, CROSS, colours, crumbs, heal, outline, over, shift
from source import FACINGS, Frame, drawn_frames
from sword import direction, drawn

INKS = {"knight": colours("160a05 0c0a0e 141720 270d0a"), "warrior": colours("0c0a0e 141720"),
        "risen": colours("0c0a0e 141720 201a21")}

# Where in the Risen's frames to look for the blade, and how ours hangs while he stands and walks. The
# hand is found from where the drawn blade starts.
BLADE = {"south": (18, 61, 40, 84), "east": (50, 64, 76, 84), "north": (58, 60, 80, 80),
         "west": (0, 62, 42, 84)}
HANGS = {"south": (225, 225), "east": (-34, -27), "north": (-27, -27), "west": (207, 207)}
# What else of the drawn sword goes: its guard and the fist that is drawn with ours.
HILT = {"south": [(36, 57, 41, 68)], "east": [(50, 63, 54, 69)], "north": [(57, 59, 64, 70)],
        "west": [(0, 62, 41, 96)]}
# The fall, frame by frame: fist, angle, and boxes to clear first. None: as it was drawn.
DEATHS = {
    "knight": [
        ((51, 64), -34, [(51, 60, 66, 77)]),
        ((51, 67), 0, [(52, 62, 70, 71)]),
        ((52, 67), 0, [(53, 58, 57, 71), (57, 57, 66, 66), (60, 55, 66, 58)]),
        ((52, 67), -14, [(53, 58, 57, 71), (57, 57, 66, 66), (61, 55, 66, 58)]),
        ((51, 67), -18, [(52, 60, 57, 71), (57, 57, 66, 66), (60, 53, 66, 58)]),
        ((41, 73), 0, []),
        ((31, 80), 0, [(32, 56, 38, 60)]),
    ],
    "warrior": [
        ((51, 65), -18, []), ((54, 67), 14, []), ((54, 69), 18, []), ((54, 69), 18, []), ((54, 69), 18, []),
        ((57, 68), 34, []), ((36, 83), 0, []),
    ],
    # His blade would leave the cell where he lies, so he falls three pixels short of it.
    "risen": [
        ((46, 63), -27, []), ((48, 66), -18, []), ((54, 71), -14, []), ((61, 73), 0, []),
        ((66, 77), 18, []), ((70, 80), 14, []), ((70, 80), 14, []),
    ],
}
# Where the drawn blade lies in each.
FELL = {
    "warrior": [(51, 62, 74, 76), (54, 58, 76, 72), (55, 58, 76, 73), (55, 58, 76, 73), (54, 58, 76, 73),
                (57, 50, 80, 71), (35, 81, 60, 90)],
    "risen": [(48, 62, 70, 78), (50, 64, 74, 80), (57, 68, 80, 80), (63, 70, 88, 78), (69, 68, 92, 80),
              (73, 72, 96, 82), (73, 72, 96, 82)],
}


def grey(px):
    """Steel, whatever its tone."""
    rgb = px[..., :3].astype(int)
    return (px[..., 3] > 0) & (rgb.sum(-1) > 270) & (np.ptp(rgb, -1) < 40)


def ends(px, bounds):
    """Hand end and tip of the drawn blade inside `bounds`."""
    mask = np.zeros(px.shape[:2], bool)
    x0, y0, x1, y1 = bounds
    mask[y0:y1, x0:x1] = grey(px)[y0:y1, x0:x1]
    parts, count = ndimage.label(mask, AROUND)
    ys, xs = np.nonzero(parts == max(range(1, count + 1), key=lambda part: (parts == part).sum()))
    points = np.stack([xs, ys], 1).astype(float)
    middle = points.mean(0)
    way = np.linalg.svd(points - middle)[2][0]
    t = (points - middle) @ way
    both = middle + way * t.min(), middle + way * t.max()
    return sorted(both, key=lambda p: np.hypot(p[0] - 48, p[1] - 58))


def without_blade(px, hand, tip, inks, wide=2.4):
    """`px` without the blade between two points and its outline, save where that is the body's too."""
    length = np.hypot(*(np.subtract(tip, hand)))
    dx, dy = np.subtract(tip, hand) / length
    ys, xs = np.mgrid[:96, :96]
    along = (xs - hand[0]) * dx + (ys - hand[1]) * dy
    aside = np.abs((ys - hand[1]) * dx - (xs - hand[0]) * dy)
    near = (along >= -0.6) & (along <= length + 2.8)
    rgb = px[..., :3].astype(int)
    steel = near & (aside <= wide) & (px[..., 3] > 0) & (rgb.sum(-1) > 150)
    line = near & (aside <= wide + 1.2) & (px[..., 3] > 0) & (rgb.sum(-1) <= 150)
    body = (px[..., 3] > 0) & ~steel & ~line & (rgb.sum(-1) > 110)
    gone = steel | (line & ~ndimage.binary_dilation(body, CROSS))
    out = px.copy()
    out[gone] = 0
    return crumbs(outline(heal(out, gone, inks), inks[0], inks), 9)


@functools.cache
def risen(state, facing):
    """The Risen's eight frames of standing or walking."""
    out = []
    for i in range(8):
        px = drawn_frames("risen")[state, facing, i]
        hand, tip = ends(px, BLADE[facing])
        px = without_blade(px, hand, tip, INKS["risen"], 3.4 if facing == "west" else 2.4)
        for x0, y0, x1, y1 in HILT[facing]:
            px[y0:y1, x0:x1] = 0
        px = crumbs(outline(px, INKS["risen"][0], INKS["risen"]), 12)
        angle = HANGS[facing][state == "walk"]
        dx, dy = direction(angle)
        at = round(hand[0] - dx * 3), round(hand[1] - dy * 3)
        out.append(Frame(px, at, angle, behind=facing == "west"))
    return out


def with_hilt(px, at):
    """`px` with the grip and guard of a warrior's sword that lies level on the ground, its blade from `at`. In
    every other frame they are in the drawing, in his hand."""
    import warrior
    whole = replace(warrior.SWORD, guard=tuple(colours("aeb5bd 808790")), grip=warrior.BELT_LEATHER, start=2.6)
    hilt = drawn(whole, (at[0] - 3, at[1]), 0)
    hilt[:, at[0]:] = 0
    return over(px, hilt)


@functools.cache
def death(who):
    out = []
    for i, (at, angle, boxes) in enumerate(DEATHS[who]):
        px = drawn_frames(who)["death", "east", i].copy()
        if who == "risen" and i > 3:
            px = shift(px, 0, -1 if i == 4 else -3)
        for x0, y0, x1, y1 in boxes:
            px[y0:y1, x0:x1] = 0
        if who != "knight":
            px = without_blade(px, *ends(px, FELL[who][i]), INKS[who])
        px = crumbs(outline(px, INKS[who][0], INKS[who]), 9)
        out.append(Frame(with_hilt(px, at) if who == "warrior" and i == 6 else px, at, angle))
    return out


def frames(who):
    """{(state, facing, index): Frame}"""
    out = {("death", "east", i): frame for i, frame in enumerate(death(who))}
    if who == "risen":
        out |= {(state, facing, i): frame for state in ("idle", "walk") for facing in FACINGS
                for i, frame in enumerate(risen(state, facing))}
    return out
