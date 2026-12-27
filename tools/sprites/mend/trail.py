"""Smears: big white crescents that swallow the sword while it is quickest.

The warrior's are the approved ones, drawn in PixelLab and kept in pixellab34/warrior/swing.png
(his four "Warrior swing" effects). The knight's are made here in the same style, and aimed by his
blade: each runs from where the sword was wound up to the tip of the sword in its frame.
"""
import math
import os

import numpy as np
from PIL import Image
from scipy import ndimage

from sword import tip

SIZE, FINE = 128, 6
INSET = 16           # of the 96px body cell in the smear's
INNER_WHITE = (0xdf, 0xe5, 0xeb)
RIM = 3.0


def shaded(kept, inner, tones):
    """White, but for a rim of RIM pixels along the inner edge."""
    out = np.zeros((*kept.shape, 4), np.uint8)
    out[kept] = (*tones[0], 255)
    solid = ndimage.binary_closing(np.pad(kept, 4), iterations=2)[4:-4, 4:-4]
    out[kept & inner & (ndimage.distance_transform_edt(solid) <= RIM)] = (*tones[1], 255)
    return out


def approved(folder, tones):
    """Four rows of three cells. Their two whites aren't in the style palette, so its one white
    stands for both."""
    drawn = np.array(Image.open(os.path.join(folder, "swing.png")).convert("RGBA"))
    kept = drawn[..., 3] > 0
    return shaded(kept, kept & (drawn[..., :3] == INNER_WHITE).all(-1), tones)


def crescent(middle, radius, start, sweep, thick, torn, tones):
    """`start` and `sweep` in degrees, counterclockwise from the right; the front is at the end of
    the sweep. `torn` is the share of the tail that has holes in it."""
    n = SIZE * FINE
    ys, xs = (np.mgrid[:n, :n] + 0.5) / FINE
    dx, dy = xs - middle[0] - INSET, middle[1] + INSET - ys
    way = math.copysign(1, sweep)
    turned = np.degrees(np.arctan2(dy, dx)) - start
    along = np.mod(turned * way + 40, 360) - 40
    along /= abs(sweep)
    out_by = radius - np.hypot(dx, dy)
    # Swells quickly out of a thin tail, then keeps its width; the front is cut off blunt and a
    # little slanted, its outer edge ahead.
    width = thick * np.clip(along / 0.5, 0, 1) ** 0.6
    front = 1 - 0.05 * np.clip(out_by / thick, 0, 1) - 0.06 * np.clip(1 - out_by / 5, 0, 1) ** 2
    inside = (along >= 0) & (along <= front) & (out_by >= 0) & (out_by <= width)

    def blocks(q):
        return q.reshape(SIZE, FINE, SIZE, FINE).transpose(0, 2, 1, 3).reshape(SIZE, SIZE, -1)
    inside, along, deep = blocks(inside), blocks(along), blocks(out_by / np.maximum(width, 0.1))
    count = np.maximum(inside.sum(-1), 1)
    kept = inside.mean(-1) >= 0.5
    along, deep = ((q * inside).sum(-1) / count for q in (along, deep))
    # Holes of a few pixels, thicker toward the end of the tail.
    grain = np.random.default_rng(7).random((SIZE // 2, SIZE // 2)).repeat(2, 0).repeat(2, 1)
    fine = np.random.default_rng(3).random((SIZE, SIZE))
    kept &= grain * 0.75 + fine * 0.25 < 0.15 + np.clip(along / max(torn, 0.01), 0, 1) * 0.95
    return shaded(kept, kept & (deep > 0.55), tones)


def row(who, facing, frames, tones, bigger=0):
    """Three cells: the smear over three frames of the cut."""
    # Every cut turns counterclockwise on screen, but for the one facing east.
    way = -1 if facing == "east" else 1
    middle, first = who.SWING[facing], who.TRAIL

    def around(index, ahead):
        """Where the sword's tip is in a frame, as an angle about the middle of the swing."""
        x, y = tip(who.SWORD, frames[index].at, frames[index].angle)
        return math.degrees(math.atan2(middle[1] - y, x - middle[0])) + ahead * way
    wound = around(first - 1, 0)
    cells = []
    for k, (most, thick, torn) in enumerate(who.SMEAR):
        front = around(first + k, 10)
        sweep = min((front - wound) * way % 360, most)
        cells.append(crescent(middle, who.RADIUS + bigger, front - sweep * way, sweep * way,
                              thick * (1 + bigger / 18), torn, tones))
    return np.concatenate(cells, axis=1)
