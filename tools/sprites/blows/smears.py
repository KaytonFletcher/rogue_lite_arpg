"""The smears of every blow, one 160px cell for each frame that has one, the fighter in the middle.

python3 tools/sprites/blows/smears.py assets        writes assets/vfx/swings.png

A crescent is drawn on a circle round the chest, which is where src/combat/swing.rs measures a blow
from, so what is covered is what gets hurt. Its angles are degrees past straight ahead along the
way the sword goes: on the first frame that hurts, its middle is 0. White outside, gray inside, the same
for everyone, and it goes in shards.

A blow takes COLUMNS cells side by side, from the second frame before it hurts on, and a row of the sheet
holds ACROSS blows: in one column it would be too tall for the graphics of a phone.
"""
import argparse
import math
import os

import numpy as np
from PIL import Image
from scipy import ndimage

import kit  # first: it finds ../mend and ../../art
from kit import AHEAD, FACINGS, ROSTER
from palette import c
from pixels import AROUND
from sword import tip

SIZE = 160
COLUMNS = 6
BEFORE = 2                  # frames before the one that hurts that a smear can start on
ACROSS = 4
INSET = (SIZE - 96) // 2
CHEST = (48, 56)            # in the body's cell
WHITE = c("steel", 5)
TINT = c("steel", 4), c("steel", 3), c("steel", 3)        # light to dark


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


def spear(a, b, wide, peak=0.7):
    """Mask of a long point from `a` to `b`: a thin tail, widest at `peak`, and sharp."""
    ys, xs = np.mgrid[:SIZE, :SIZE] + 0.5 - INSET
    dx, dy = b[0] - a[0], b[1] - a[1]
    long = math.hypot(dx, dy)
    along = ((xs - a[0]) * dx + (ys - a[1]) * dy) / long ** 2
    off = np.abs(-(xs - a[0]) * dy + (ys - a[1]) * dx) / long
    half = wide / 2 * np.where(along < peak, np.clip(along / peak, 0, 1) ** 1.3,
                               np.clip((1 - along) / (1 - peak), 0, 1) ** 0.9)
    return (along >= 0) & (along <= 1) & (off <= np.maximum(half, 0.5))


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
    at, r, thick = polar(CHEST, facing, way, blow.squash), blow.reach, blow.width / 23
    light, mid, dark = TINT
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
    light, mid, _ = TINT
    # The frame on which the sword is held up: with a trace of it falling between that and the hit, or not.
    up = hit - (2 if who.warns else 1)
    raised = drawn[up]
    point = tip(who.sword, raised.at, raised.angle)
    # The point of the raised sword catches the light: this is the moment to move.
    glint(cells[up], point, who.glint)
    if facing in ("south", "north"):
        # Seen from the front the arc is a line: from the raised sword to the ground straight ahead.
        s = 1 if facing == "south" else -1
        aim = drawn[hit + 2].at[0]
        far = CHEST[1] + s * r
        if s < 0:       # he hides most of it
            wide, far = wide + 4, far - 3
        start = point if facing == "south" else (raised.at[0], raised.at[1] + 22)
        # One who leans far back holds it out to the side; the blow still comes down over his head.
        start = min(max(start[0], aim - 14), aim + 14), start[1]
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


def thrust(who, name, facing):
    """Straight ahead: a needle from the hand to the point, thickest near the point, and then what is
    left of it flying on."""
    blow, drawn = who.blows[name], kit.frames(who.name, name, facing)
    cells = [blank() for _ in drawn]
    hit, r, wide = blow.hit, blow.reach, blow.width
    light, mid, dark = TINT
    last = drawn[hit - 1]
    glint(cells[hit - 1], tip(who.sword, last.at, last.angle), who.glint)
    way = {"east": (1, 0), "west": (-1, 0), "south": (0, 1), "north": (0, -1)}[facing]
    # It goes out from the hand to a place straight ahead of the chest, as far as the cell lets it.
    x, y = drawn[hit].at
    room = {"east": 78, "west": 78, "south": 69, "north": 86}[facing]
    r = min(r, room - 6)
    first = (x, CHEST[1]) if way[0] == 0 else (CHEST[0], y)
    end = CHEST[0] + way[0] * r, CHEST[1] + way[1] * r
    if way[0]:
        end = end[0], y

    def out(far):
        share, past = min(far / r, 1), max(far - r, 0)
        return (first[0] + (end[0] - first[0]) * share + way[0] * past,
                first[1] + (end[1] - first[1]) * share + way[1] * past)
    # It starts at his hand; seen from behind he hides that much more of it.
    near = 8 if facing != "north" else 16
    under = np.abs(np.array(way[::-1]))
    needle = spear(out(near), out(r), wide)
    paint(cells[hit], needle, WHITE)
    shade = spear(tuple(out(near) + under * 2.6), tuple(out(r - 4) + under * 2.6), wide * 0.8)
    paint(cells[hit], needle & shade & ~spear(out(near), out(r), wide * 0.3), light)
    # The air it has split, on both sides of the point.
    for side in (-1, 1):
        a = tuple(out(r - 20) + under * side * (wide / 2 + 5))
        paint(cells[hit], spear(a, tuple(out(r - 2) + under * side * (wide / 2 + 1)), 2.6), light)
    paint(cells[hit + 1], spear(out(near + 16), out(r + 4), 3.4, 0.45), WHITE)
    paint(cells[hit + 1], spear(out(near + 16), out(near + 34), 2.4, 0.45), mid)
    for k, (start, off) in enumerate(((r - 24, -5), (r - 14, 4), (r - 9, -1))):
        side = (way[1] * off, way[0] * off)
        a, b = (tuple(v + w for v, w in zip(out(far), side)) for far in (start, start + 9))
        paint(cells[hit + 2], strip(a, b, 2.6), mid)
        if hit + 3 < len(cells):
            a, b = (tuple(v + w * 1.6 for v, w in zip(out(far + 5), side)) for far in (start, start + 5))
            paint(cells[hit + 3], strip(a, b, 2.0), dark)
    return cells


SHAPES = {"chop": chop, "thrust": thrust, "across": swipe, "back": swipe}


def cells(name, blow, facing):
    who = kit.fighter(name)
    return SHAPES[who.blows[blow].way](who, blow, facing)


def rows():
    """(name, blow, facing, cells) of every row."""
    for name in ROSTER:
        for blow in kit.fighter(name).blows:
            for facing in FACINGS:
                yield name, blow, facing, cells(name, blow, facing)


def sheet():
    every = [(name, blow, row) for name, blow, _, row in rows()]
    tall = -(-len(every) // (4 * ACROSS)) * 4
    out = np.zeros((SIZE * tall, SIZE * COLUMNS * ACROSS, 4), np.uint8)
    for n, (name, blow, row) in enumerate(every):
        first = kit.fighter(name).blows[blow].hit - BEFORE
        block, facing = divmod(n, 4)
        y, x = block // ACROSS * 4 + facing, block % ACROSS * COLUMNS
        for i, cell in enumerate(row):
            if cell[..., 3].any():
                assert first <= i < first + COLUMNS, f"smear of {name} {blow} on frame {i}"
                at = (x + i - first) * SIZE
                out[y * SIZE:(y + 1) * SIZE, at:at + SIZE] = cell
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
