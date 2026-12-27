"""One straight sword, the same length and thickness at every angle.

Angles snap to slopes whose pixel steps repeat, so an edge never looks chewed.
"""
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
    rows: int              # pixels across
    tones: tuple           # lit edge, flat, shaded edge
    line: tuple
    guard: tuple = ()      # with a fist: drawn from the hand out. Without: the art has the hilt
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


def core(at, angle, start, stop):
    """Pixels down the middle of the blade."""
    dx, dy = direction(angle)
    big = max(abs(dx), abs(dy))
    out, i = [], 0
    while i / big <= stop + 0.5 / big:
        if i / big >= start - 1e-6:
            out.append((math.floor(at[0] + 0.5 + dx * i / big + 1e-6),
                        math.floor(at[1] + 0.5 + dy * i / big + 1e-6)))
        i += 1
    return out


def drawn(sword, at, angle):
    """The sword alone on a cell, held at `at`."""
    layer = np.zeros((CELL, CELL, 4), np.uint8)
    dx, dy = direction(angle)

    def put(x, y, colour):
        if 0 <= x < CELL and 0 <= y < CELL:
            layer[y, x] = (*colour, 255)
    # Rows of the blade lie side by side across its flatter axis.
    ox, oy = (1, 0) if abs(dy) > abs(dx) + 1e-6 else (0, 1)
    edge, flat, dark = sword.tones
    middle = core(at, angle, sword.start, sword.start + sword.length - 1)
    first = -(sword.rows // 2) if sword.rows > 2 else 0
    for i, (x, y) in enumerate(middle):
        left = len(middle) - 1 - i
        for row in range(sword.rows):
            off = abs(row + first)
            if left < off * 1.5 + (0.6 if first and row + first > 0 else 0):
                continue
            tone = (edge if row == 0 or left < 1 else dark if row == sword.rows - 1 else flat)
            put(x + ox * (row + first), y + oy * (row + first), tone)
    cx, cy = at[0] + 0.5, at[1] + 0.5
    if sword.guard:
        for s in (-1, 0, 1):
            put(math.floor(cx + dx * 2.1 - dy * s * 2), math.floor(cy + dy * 2.1 + dx * s * 2),
                sword.guard[0 if s <= 0 else 1])
        put(math.floor(cx - dx * 2.3), math.floor(cy - dy * 2.3), sword.guard[1])
    solid = layer[..., 3] > 0
    ring = ndimage.binary_dilation(solid, CROSS) & ~solid
    if not sword.guard:
        # No line across the end that sits in the drawn hilt.
        ys, xs = np.mgrid[:CELL, :CELL]
        ring &= (xs - at[0]) * dx + (ys - at[1]) * dy > -0.2
    layer[ring] = (*sword.line, 255)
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
