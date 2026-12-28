"""The smears of every blow, one 160px cell for each attack frame, the fighter in the middle.

python3 tools/sprites/blows/smears.py assets        writes assets/vfx/swings.png

A crescent is drawn on a circle round the chest, which is where src/combat/swing.rs measures a blow
from, so what is covered is what gets hurt. Its angles are degrees past straight ahead along the
way the sword goes: on the first frame that hurts, its middle is 0. White outside, the fighter's
tint inside, and it goes in shards.
"""
import argparse
import math
import os

import numpy as np
from PIL import Image
from scipy import ndimage

import kit  # first: it finds ../mend and ../../art
import ash
from kit import AHEAD, FACINGS, ROSTER
from palette import c
from pixels import AROUND
from sword import tip

SIZE = 160
COLUMNS = 10
INSET = (SIZE - 96) // 2
CHEST = (48, 56)            # in the body's cell
WHITE = c("steel", 5)


def blank():
    return np.zeros((SIZE, SIZE, 4), np.uint8)


def paint(cell, mask, tone):
    cell[mask] = (*tone, 255)
    return cell


def polar(centre, facing, way, squash=1.0):
    """For every pixel: how far it is from `centre`, and how many degrees past straight ahead."""
    ys, xs = np.mgrid[:SIZE, :SIZE] + 0.5 - INSET
    dx, dy = xs - centre[0], (ys - centre[1]) / squash
    angle = np.degrees(np.arctan2(-dy, dx))
    past = (angle - AHEAD[facing]) * (-1 if facing == "east" else 1) * way
    return np.hypot(dx, dy), (past + 180) % 360 - 180


def lens(along, peak=0.5):
    """Thickness of a crescent from its tail (0) to its front (1): nothing at both ends."""
    skew = math.log(0.5) / math.log(peak)
    u = np.clip(along, 0, 1) ** skew
    return np.clip(4 * u * (1 - u), 0, 1) ** 0.8


def crescent(at, radius, tail, front, thick, peak=0.5):
    """Mask of a crescent, and how deep inside it each pixel is: 0 at its outer edge, 1 inside."""
    far, past = at
    along = (past - tail) / (front - tail)
    # One whose tail reaches round behind him.
    along = np.where(along > 1, (past - 360 - tail) / (front - tail), along)
    wide = thick * lens(along, peak)
    mask = (along >= 0) & (along <= 1) & (far <= radius) & (far > radius - wide) & (wide > 0.55)
    return whole(mask), np.clip((radius - far) / np.maximum(wide, 1e-6), 0, 1), along


def whole(mask):
    """Without the lone pixels that a thin point leaves behind."""
    parts, count = ndimage.label(mask, AROUND)
    if count > 1:
        sizes = ndimage.sum(mask, parts, range(1, count + 1))
        mask = parts == 1 + int(np.argmax(sizes))
    return mask


def strip(a, b, wide, peak=0.5):
    """Mask of a straight smear from `a` to `b`, a lens in shape."""
    ys, xs = np.mgrid[:SIZE, :SIZE] + 0.5 - INSET
    dx, dy = b[0] - a[0], b[1] - a[1]
    long = math.hypot(dx, dy)
    along = ((xs - a[0]) * dx + (ys - a[1]) * dy) / long ** 2
    off = np.abs(-(xs - a[0]) * dy + (ys - a[1]) * dx) / long
    half = wide / 2 * lens(along, peak)
    return (along >= 0) & (along <= 1) & (off <= half) & (half > 0.3)


def glint(cell, at, size, tone=WHITE):
    """A four-pointed twinkle."""
    x, y = math.floor(at[0]) + INSET, math.floor(at[1]) + INSET
    for k in range(-size, size + 1):
        cell[y, x + k] = cell[y + k, x] = (*tone, 255)
    if size > 2:
        cell[y - 1:y + 2, x - 1:x + 2] = (*tone, 255)
    return cell


def shards(at, radius, tail, front, thick, count, gap):
    """A crescent in pieces, each a small crescent of its own."""
    out = np.zeros((SIZE, SIZE), bool)
    step = (front - tail) / count
    for k in range(count):
        share = 0.45 + 0.55 * (k + 1) / count
        first = tail + step * k
        out |= crescent(at, radius, first, first + step * (1 - gap), thick * share)[0]
    return out


def swipe(who, name, facing):
    """Across in front of him: all of it there on the first frame that hurts, straight ahead, then
    what is left of it runs on to where the sword shows again."""
    blow, drawn = who.blows[name], kit.frames(who.name, name, facing)
    cells = [blank() for _ in drawn]
    way = -1 if blow.way == "back" else 1
    # How far past straight ahead the sword has gone when it shows again.
    angle = drawn[max(blow.hidden) + 1].angle
    turn = (-1 if facing == "east" else 1) * way
    end = ((angle - AHEAD[facing]) * turn + 180) % 360 - 180
    # A swipe that can't reach far round starts that much earlier instead.
    front = min(end + 8, 98)
    at, r, thick = polar(CHEST, facing, way, 0.88), blow.reach, blow.width / 23
    light, mid, dark = who.tint
    mask, deep, _ = crescent(at, r, -98, front, 23 * thick)
    paint(cells[blow.hit], mask, WHITE)
    paint(cells[blow.hit], mask & (deep > 0.66), light)
    mask, deep, _ = crescent(at, r + 1, -40, front + 2, 15 * thick, 0.55)
    paint(cells[blow.hit + 1], mask, WHITE)
    paint(cells[blow.hit + 1], mask & (deep > 0.45), mid)
    paint(cells[blow.hit + 2], shards(at, r + 2, front - 120, front + 3, 8 * thick, 4, 0.22), mid)
    paint(cells[blow.hit + 3], shards(at, r + 3, front - 74, front + 3, 3 * thick, 3, 0.45), dark)
    return cells


def chop(who, name, facing):
    """Over the top and straight down, and it ends dead ahead."""
    blow, drawn = who.blows[name], kit.frames(who.name, name, facing)
    cells = [blank() for _ in drawn]
    hit, r, wide = blow.hit, blow.reach, blow.width
    light, mid, _ = who.tint
    raised = drawn[RAISED]
    point = tip(who.sword, raised.at, raised.angle)
    # The point of the raised sword catches the light: this is the moment to move.
    glint(cells[RAISED], point, who.glint)
    if facing in ("south", "north"):
        # Seen from the front the arc is a line: from the raised sword to the ground straight ahead.
        s = 1 if facing == "south" else -1
        aim = drawn[hit + 2].at[0]
        far = CHEST[1] + s * r
        if s < 0:       # he hides most of it
            wide, far = wide + 4, far - 3
        start = point if facing == "south" else (raised.at[0], raised.at[1] + 22)
        for i, (a, b, thick, tone) in enumerate(
                [(start, (aim, far), wide, light),
                 ((aim, CHEST[1] + s * 6), (aim, far + s * 2), wide * 0.6, mid),
                 ((aim, CHEST[1] + s * 32), (aim, far + s * 3), 2.2, mid)]):
            mask = strip(a, b, thick, 0.72)
            paint(cells[hit + i], mask, WHITE)
            paint(cells[hit + i], mask & ~strip(a, b, thick * 0.55, 0.72), tone)
        if who.warns:
            falls = strip(point, ((point[0] + aim) / 2, point[1] + 48), wide * 0.7, 0.6) if s > 0 \
                else strip(raised.at, (aim + 1, point[1] - 5), wide * 0.6, 0.6)
            paint(cells[hit - 1], falls, mid)
        return cells
    at = polar((CHEST[0], CHEST[1] - 2), facing, 1)
    if who.warns:
        paint(cells[hit - 1], crescent(at, r, -140, -58, wide * 0.8, 0.65)[0], mid)
    for i, (tail, front, thick, tone) in enumerate(
            [(-134, 9, wide * 1.15, light), (-62, 10, wide * 0.7, mid), (-30, 10, 3, mid)]):
        mask, deep, _ = crescent(at, r + i, tail, front, thick, 0.64)
        paint(cells[hit + i], mask, WHITE)
        paint(cells[hit + i], mask & (deep > 0.6), tone)
    return cells


# The frame on which the sword of a chop is held up.
RAISED = 2


def cells(name, blow, facing):
    who = kit.fighter(name)
    return (chop if who.blows[blow].way == "chop" else swipe)(who, blow, facing)


def rows():
    """(name, blow, facing, cells) of every row. The Risen has no file in fighters/ yet and
    comes last."""
    for name in ROSTER:
        for blow in kit.fighter(name).blows:
            for facing in FACINGS:
                yield name, blow, facing, cells(name, blow, facing)
    for facing, row in ash.rows(SIZE, COLUMNS).items():
        yield "risen", "attack", facing, row


def sheet():
    every = [row for *_, row in rows()]
    out = np.zeros((SIZE * len(every), SIZE * COLUMNS, 4), np.uint8)
    for r, row in enumerate(every):
        for i, cell in enumerate(row):
            out[r * SIZE:(r + 1) * SIZE, i * SIZE:(i + 1) * SIZE] = cell
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets")
    path = os.path.join(parser.parse_args().assets, "vfx", "swings.png")
    array = sheet()
    Image.fromarray(array).save(path, optimize=True)
    print(path, array.shape[1], "x", array.shape[0])


if __name__ == "__main__":
    main()
