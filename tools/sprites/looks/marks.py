"""What is seen where a blow of each look lands, in 96px cells of six frames.

Rows: the blow going right, up right, up and up left; those four again with the sword crossing the
other way; then all eight for a heavy blow. The drifter has none: his blows show on the body and in
the pixels that fly off it (src/vfx/blows.rs).
"""
import math

import numpy as np
from scipy import ndimage

from palette import c

SIZE, FRAMES = 96, 6
WHITE, INK = c("steel", 5), c("steel", 0)
RED, DEEP = c("blood", 3), c("blood", 1)
PALE, GOLD = c("gold", 5), c("gold", 4)
LOOKS = ["penitent", "ribbon", "headsman"]


def lens(angle, half, wide, first=-1.0, last=1.0, middle=(0, 0)):
    """A cut `half` long either way along `angle`, of which only `first` to `last` shows."""
    ys, xs = np.mgrid[:SIZE, :SIZE]
    x, y = xs - SIZE / 2 + 0.5 - middle[0], SIZE / 2 - ys - 0.5 - middle[1]
    along = (x * math.cos(angle) + y * math.sin(angle)) / half
    across = np.abs(-x * math.sin(angle) + y * math.cos(angle))
    centre, reach = (first + last) / 2, (last - first) / 2
    at = np.clip(1 - np.abs(along - centre) / reach, 0, 1)
    return (at > 0) & (across <= np.maximum(wide * np.sqrt(at), 0.55 * (at > 0.04)))


def rimmed(mask, tone, rim):
    out = np.zeros((SIZE, SIZE, 4), np.uint8)
    if rim:
        out[ndimage.binary_dilation(mask, [[0, 1, 0], [1, 1, 1], [0, 1, 0]])] = (*rim, 255)
    out[mask] = (*tone, 255)
    return out


def penitent(turn, other_way, heavy, frame):
    """A line as thin as the blade right through the body, that stands while time does, then bleeds
    away."""
    way = -1 if other_way else 1
    a = turn + way * (math.pi / 2 - math.radians(24))
    half = 40 if heavy else 32
    shown = [(-1, 0.3, 2.2), (-1, 1, 1.8), (-0.85, 1, 1.3), (-0.4, 1, 1.0), (0.1, 1, 0.8),
             (0.6, 1, 0.55)][frame]
    cut = lens(a, half, shown[2] * (1.35 if heavy else 1), *shown[:2])
    if heavy and frame:
        cross = [(-1, 0.3, 2.0), (-1, 1, 1.6), (-0.5, 1, 1.2), (0, 1, 0.8), (0.6, 1, 0.55)][frame - 1]
        cut |= lens(turn - way * (math.pi / 2 - math.radians(30)), half * 0.8, cross[2], *cross[:2])
    return rimmed(cut, WHITE if frame < 4 else RED, RED if frame < 2 else DEEP if frame < 4 else None)


# Degrees off the blow, and how long each spike of the burst is.
SPIKES = [(0, 1.0), (52, 0.62), (100, 0.8), (150, 0.5), (196, 0.62), (247, 0.8), (304, 0.66)]


def ribbon(turn, other_way, heavy, frame):
    """A burst with a dark outline: struck, not cut. Pale yellow, or it would be lost on the steel."""
    reach = (27 if heavy else 20) * (0.62, 1.0, 1.08, 1.16, 1.2, 0)[frame]
    if frame == 5:
        return np.zeros((SIZE, SIZE, 4), np.uint8)
    out = np.zeros((SIZE, SIZE), bool)
    for off, long in SPIKES:
        a = turn + math.radians(-off if other_way else off)
        far = reach * long
        inner = (0, 0, 0.5, 0.7, 0.84)[frame] * far
        middle = (far + inner) / 2
        wide = (3.8, 4.0, 2.4, 1.5, 0.9)[frame]
        if frame < 2:
            # Widest at the heart.
            out |= lens(a, far, wide, -0.25, 1.0)
        else:
            out |= lens(a, (far - inner) / 2, wide, middle=(math.cos(a) * middle,
                                                            math.sin(a) * middle))
    return rimmed(out, PALE if frame < 3 else GOLD, INK if frame < 3 else None)


def headsman(turn, other_way, heavy, frame):
    """One thick stroke the way the blow goes, in and out on the other side, and what it knocks
    loose to both sides."""
    half = 30 if heavy else 24
    shown = [(-1, 0.1, 4.6), (-0.8, 0.8, 4.0), (-0.1, 1.05, 2.8), (0.45, 1.15, 1.6), (0.8, 1.2, 0.9),
             (0, 0, 0)][frame]
    if frame == 5:
        return np.zeros((SIZE, SIZE, 4), np.uint8)
    cut = lens(turn, half, shown[2] * (1.25 if heavy else 1), *shown[:2])
    for off, long, wide in ((68, 0.62, 2.0), (-68, 0.62, 2.0), (38, 0.8, 1.5), (-38, 0.8, 1.5)):
        if frame == 0:
            break
        a = turn + math.radians(off)
        far = half * long * (0, 0.85, 1.15, 1.35, 1.45)[frame]
        long_now = (0, 7, 6, 4, 2)[frame]
        cut |= lens(a, long_now, wide * (0, 1, 0.8, 0.6, 0.5)[frame],
                    middle=(math.cos(a) * far, math.sin(a) * far))
    return rimmed(cut, WHITE, INK if frame < 2 else None)


DRAW = {"penitent": penitent, "ribbon": ribbon, "headsman": headsman}


def sheet(look):
    return np.concatenate([np.concatenate(
        [DRAW[look](turn * math.pi / 4, other_way, heavy, frame) for frame in range(FRAMES)], axis=1)
        for heavy in (False, True) for other_way in (False, True) for turn in range(4)])
