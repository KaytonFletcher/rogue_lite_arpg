"""Smears: the white crescent a sword leaves while it is too quick to see.

Each is the space between two circles. The outer one is the path of the sword's tip over the whole
cut, the same for every frame. The inner one meets it in two points, the front one at the sword's
tip and the other at the tail, and passes the fist on its way. From frame to frame the front goes on
with the sword while the tail catches up and the crescent thins away. On the frames that hurt, its
middle is straight ahead of the fighter.
"""
import math

import numpy as np
from scipy import ndimage

from pixels import AROUND
from sword import drawn, tip

SIZE = 128
INSET = 16           # of the 96px body cell in the smear's
CELLS = 4
# Degrees of straight ahead. Sweeps are counted from there, on past it.
AHEAD = {"south": -90, "east": 0, "north": 90, "west": 180}


def held(who, facing, frames, i):
    return who.UNSEEN.get((facing, i), (frames[i].at, frames[i].angle))


def circle(who, facing, frames):
    """The circle that the tip of the sword follows best, near the shoulder. Whole and half pixels
    only, so that both of its halves step alike."""
    tips = np.array([tip(who.SWORD, *held(who, facing, frames, i))
                     for i in range(who.TRAIL - 1, who.TRAIL + 3)])
    best = None
    for dy in np.arange(-9, 9.5, 0.5):
        for dx in np.arange(-9, 9.5, 0.5):
            x, y = who.SWING[facing][0] + dx, who.SWING[facing][1] + dy
            far = np.hypot(tips[:, 0] - x, tips[:, 1] - y)
            off = ((far - far.mean()) ** 2).sum() + 0.15 * (dx * dx + dy * dy)
            if best is None or off < best[0]:
                best = (off, x, y, round(far.mean() * 2) / 2)
    return best[1:]


def disc(x, y, r):
    """The pixels of a circle. It grows by tenths until none of its four sides ends in a lone
    nub, which is what makes a drawn circle look dented."""
    ys, xs = np.mgrid[:SIZE, :SIZE] + 0.5 - INSET
    far = np.hypot(xs - x, ys - y)
    for more in np.arange(0, 1.2, 0.1):
        px = far <= r + more
        flat = min(line.sum() for line in ends(px))
        if flat == 0 or flat >= math.sqrt(r):
            break
    return px


def ends(px):
    """The outermost rows and columns of a shape, 0 for one that runs off the cell."""
    ys, xs = np.nonzero(px)
    if not len(ys) or min(ys.min(), xs.min()) == 0 or max(ys.max(), xs.max()) == SIZE - 1:
        return [np.zeros(1)]
    return [px[ys.min()], px[ys.max()], px[:, xs.min()], px[:, xs.max()]]


def through(a, b, c):
    """Centre and radius of the circle through three points."""
    (ax, ay), (bx, by), (cx, cy) = a, b, c
    d = 2 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by))
    aa, bb, cc = ax * ax + ay * ay, bx * bx + by * by, cx * cx + cy * cy
    x = (aa * (by - cy) + bb * (cy - ay) + cc * (ay - by)) / d
    y = (aa * (cx - bx) + bb * (ax - cx) + cc * (bx - ax)) / d
    return x, y, math.hypot(ax - x, ay - y)


def crescent(outer, front, span, thick, way, tone):
    """The space between the circle `outer` and one that leaves it at `front` degrees, comes back
    to it `span` degrees behind, and is `thick` pixels inside it halfway."""
    x, y, r = outer

    def on(angle, radius):
        a = math.radians(angle)
        return x + math.cos(a) * radius, y - math.sin(a) * radius
    # Never so thick that its inside bulges.
    thick = min(thick, 0.6 * r * (1 - math.cos(math.radians(span / 2))))
    ix, iy, ir = through(on(front, r), on(front - span * way, r),
                         on(front - span / 2 * way, r - thick))
    ix, iy = round(ix * 2) / 2, round(iy * 2) / 2
    kept = disc(x, y, r) & ~disc(ix, iy, ir)
    parts, count = ndimage.label(kept, AROUND)
    if count > 1:
        sizes = ndimage.sum(kept, parts, range(1, count + 1))
        kept = parts == 1 + int(np.argmax(sizes))
    out = np.zeros((SIZE, SIZE, 4), np.uint8)
    out[kept] = (*tone, 255)
    return out


def row(who, facing, frames, tone, bigger=0, shown=()):
    """Four cells: the smear over three frames of the cut, and what hangs in the air after it. A
    sweep is how far the front is past straight ahead, how long the crescent is and how thick.
    Where the sword is `shown`, it is cut out of the smear, which is drawn over it."""
    way = -1 if facing == "east" else 1
    x, y, r = getattr(who, "CIRCLE", {}).get(facing) or circle(who, facing, frames)
    r += who.OVER + bigger
    cells = []
    for i, (front, span, thick) in enumerate(who.SWEEP[facing], who.TRAIL):
        if i in shown:      # the smear ends at the sword or runs ahead of it
            tx, ty = tip(who.SWORD, *held(who, facing, frames, i))
            past = (math.degrees(math.atan2(y - ty, tx - x)) - AHEAD[facing]) * way
            front = max(front, (past + 180) % 360 - 180 + 6)
        cell = crescent((x, y, r), AHEAD[facing] + front * way, span, thick * (1 + bigger / 40), way,
                        tone)
        if facing != "north" and i in shown:
            blade = drawn(who.SWORD, frames[i].at, frames[i].angle)[..., 3] > 0
            cell[INSET:-INSET, INSET:-INSET][blade] = 0
        cells.append(cell)
    return np.concatenate(cells, axis=1)
