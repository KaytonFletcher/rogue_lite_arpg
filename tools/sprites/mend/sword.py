"""One straight sword, the same length and thickness at every angle.

A sword is worked out once for every angle and then only moved, so two frames that hold it the same way show
the same pixels, whoever draws them: standing, walking, a blow, a fall. Thickness is measured across the
blade. Counted in rows, as it was at first, a level or upright blade came out half as thick again as a
slanted one, and looked like another weapon.

Angles snap to slopes whose pixel steps repeat, so an edge never looks chewed.
"""
import functools
import math
from dataclasses import dataclass

import numpy as np
from scipy import ndimage

from pixels import CELL, CROSS, over

SLOPES = [(1, 0), (4, 1), (3, 1), (2, 1), (3, 2), (1, 1), (2, 3), (1, 2), (1, 3), (1, 4)]
CLEAN = sorted(math.degrees(math.atan2(y, x)) + 90 * q for x, y in SLOPES for q in range(4))


@dataclass(frozen=True)
class Sword:
    length: int
    width: float           # pixels across
    tones: tuple           # the side to the light, and the other
    line: tuple
    guard: tuple = ()      # with a fist: drawn from the hand out. Without: the art has the hilt
    grip: tuple = ()
    fist: tuple = ()
    cuff: tuple = ()
    start: float = 0.0     # from the given point to the blade


def clean(angle):
    return min(CLEAN, key=lambda a: abs((angle - a + 180) % 360 - 180))


def direction(angle):
    a = math.radians(clean(angle))
    return math.cos(a), -math.sin(a)


def tip(sword, at, angle):
    dx, dy = direction(angle)
    reach = sword.start + sword.length
    return at[0] + 0.5 + dx * reach, at[1] + 0.5 + dy * reach


MIDDLE = CELL // 2


def laid(angle, off=0.0):
    """For every pixel of a cell with the hand in its middle: how far along the sword it is, and how far beside
    it, less `off`."""
    dx, dy = direction(angle)
    ys, xs = np.mgrid[:CELL, :CELL] - MIDDLE
    return xs * dx + ys * dy, ys * dx - xs * dy - off


def blade(sword, angle, off):
    u, v = laid(angle, off)
    end = sword.start + sword.length
    half = np.minimum(sword.width / 2, (end - u) * 0.42 + 0.3)       # it comes to a point
    return (u >= sword.start - 1e-6) & (u <= end) & (np.abs(v) <= half + 1e-6)


@functools.cache
def pattern(sword, angle):
    """{(x, y) from the hand: tone} of the sword alone, the same every time."""
    # The grid can be laid a little beside the middle of the blade; best where it is as thick as it should be.
    wanted = sword.width * sword.length - 2.2
    off = min(np.linspace(-0.5, 0.5, 41), key=lambda off: (round(abs(blade(sword, angle, off).sum() - wanted)),
                                                           abs(off)))
    mask = blade(sword, angle, off)
    u, v = laid(angle, off)
    dx, dy = direction(angle)
    # The light comes from the upper left: of its two sides the one that looks there more.
    lit = v < 0 if dx - dy * 0.5 > 0 else v > 0
    out = np.zeros((CELL, CELL, 4), np.uint8)
    out[mask] = (*sword.tones[1], 255)
    out[mask & (lit | (np.abs(v) < 0.12))] = (*sword.tones[0], 255)
    if sword.guard:
        bar = (np.abs(u - 2.1) <= 0.55) & (np.abs(v) <= 2.45) & ~mask
        out[bar & lit] = (*sword.guard[0], 255)
        out[bar & ~lit] = (*sword.guard[1], 255)
        knob = np.hypot(u + 2.9, v) <= 0.72
        out[knob] = (*sword.guard[1], 255)
        grip = (np.abs(v) <= 0.6) & (u < 1.6) & (u > -2.3) & ~knob
        out[grip] = (*sword.grip, 255)
    solid = out[..., 3] > 0
    ring = ndimage.binary_dilation(solid, CROSS) & ~solid
    if not sword.guard:
        ring &= u > -0.2        # no line across the end that sits in the drawn hilt
    out[ring] = (*sword.line, 255)
    ys, xs = np.nonzero(out[..., 3])
    return {(int(x) - MIDDLE, int(y) - MIDDLE): tuple(int(c) for c in out[y, x]) for y, x in zip(ys, xs)}


def drawn(sword, at, angle):
    """The sword alone on a cell, held at `at`."""
    layer = np.zeros((CELL, CELL, 4), np.uint8)
    for (x, y), tone in pattern(sword, clean(angle)).items():
        x, y = x + at[0], y + at[1]
        if 0 <= x < CELL and 0 <= y < CELL:
            layer[y, x] = tone
    return layer


def held(px, sword, at, angle, behind=False, blade=True):
    """`px` with the sword in hand; `behind` for a hand on the far side of the body. Without
    `blade` only the fist is drawn, for a frame whose smear is the sword."""
    layer = drawn(sword, at, angle) if blade else np.zeros_like(px)
    if sword.fist:
        light, mid, dark = sword.fist
        hand = np.zeros((CELL, CELL), bool)
        shape = ["lll", "lmm", "mmd"] if blade else [".ll.", "llmd", "lmmd", ".md."]
        for j, row in enumerate(shape):
            for i, tone in enumerate(row[::-1] if behind and not blade else row):
                if tone != ".":
                    x, y = at[0] - 1 + i - (behind and not blade), at[1] - (1 if blade else 2) + j
                    hand[y, x] = True
                    layer[y, x] = (*{"l": light, "m": mid, "d": dark}[tone], 255)
        ring = ndimage.binary_dilation(hand, CROSS) & (layer[..., 3] == 0) & (px[..., 3] == 0)
        layer[ring] = (*sword.cuff, 255)
    return over(layer, px) if behind else over(px, layer)
