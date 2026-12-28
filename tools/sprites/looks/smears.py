"""The smears of both sword looks, one 160px cell for each attack frame, the fighter in the middle.

A crescent is drawn on a circle round the chest, which is where src/combat/swing.rs measures a blow
from, so what is covered is what gets hurt. Its angles are degrees past straight ahead along the
way the sword goes: on the first frame that hurts, its middle is 0.
"""
import math

import numpy as np
from scipy import ndimage

import arms
from palette import c
from pixels import AROUND
from arms import AHEAD, FACINGS, FRAMES, hit_frame
from sword import tip

SIZE = 160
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


# The colour under the white of a drifter's: his is the river's, theirs the fire's, so that one look
# tells whose blow it is.
TINT = {"knight": [c("river", 6), c("river", 5), c("river", 4)],
        "warrior": [c("fire", 3), c("fire", 2), c("fire", 1)]}


def shards(at, radius, tail, front, thick, count, gap):
    """A crescent in pieces, each a small crescent of its own."""
    out = np.zeros((SIZE, SIZE), bool)
    step = (front - tail) / count
    for k in range(count):
        share = 0.45 + 0.55 * (k + 1) / count
        first = tail + step * k
        out |= crescent(at, radius, first, first + step * (1 - gap), thick * share)[0]
    return out


def last(kind, facing):
    """How far past straight ahead the sword has gone when it shows again."""
    angle = arms.knight_frames(kind, facing)[6][3]
    turn = (-1 if facing == "east" else 1) * (-1 if kind == "second" else 1)
    return ((angle - AHEAD[facing]) * turn + 180) % 360 - 180


def swipe(look, kind, facing):
    """Across in front of him: all of it there on the first frame that hurts, straight ahead, then
    what is left of it runs on to where the sword shows again."""
    cells = [blank() for _ in range(FRAMES["knight"])]
    way = -1 if kind == "second" else 1
    end, hit = last(kind, facing), hit_frame("knight")
    # A swipe that can't reach far round starts that much earlier instead.
    front = min(end + 8, 98)
    if look == "crescent":
        at = polar(CHEST, facing, way)
        for i, (tail, to, thick) in enumerate(
                [(-104, front - 14, 25), (-34, front, 18), (front - 84, front + 1, 9),
                 (front - 44, front + 1, 3)]):
            paint(cells[hit + i], crescent(at, 50, tail, to, thick)[0], WHITE)
        return cells
    at = polar(CHEST, facing, way, 0.88)
    light, mid, dark = TINT["knight"]
    mask, deep, _ = crescent(at, 50, -98, front, 23)
    paint(cells[hit], mask, WHITE)
    paint(cells[hit], mask & (deep > 0.66), light)
    mask, deep, _ = crescent(at, 51, -40, front + 2, 15, 0.55)
    paint(cells[hit + 1], mask, WHITE)
    paint(cells[hit + 1], mask & (deep > 0.45), mid)
    paint(cells[hit + 2], shards(at, 52, front - 120, front + 3, 8, 4, 0.22), mid)
    paint(cells[hit + 3], shards(at, 53, front - 74, front + 3, 3, 3, 0.45), dark)
    return cells


def chop(look, who, facing):
    """Over the top and straight down, and it ends dead ahead."""
    cells = [blank() for _ in range(FRAMES[who])]
    held = arms.knight_frames("third", facing) if who == "knight" else arms.warrior_frames(facing)
    sword = {"knight": arms.knight.SWORD, "warrior": arms.warrior.SWORD}[who]
    r, wide = (57, 20) if who == "knight" else (48, 14)
    hit = hit_frame(who)
    raised = held[2]
    point = tip(sword, raised[2], raised[3])
    # The point of the raised sword catches the light: this is the moment to move.
    glint(cells[2], point, 6 if who == "warrior" else 4)
    light, mid, _ = TINT[who]

    def put(cell, mask, inside, tone):
        paint(cell, mask, WHITE)
        if look == "drifter":
            paint(cell, mask & inside, tone)
    if facing in ("south", "north"):
        # Seen from the front the arc is a line: from the raised sword to the ground straight ahead.
        s = 1 if facing == "south" else -1
        aim = held[hit + 2][2][0]
        far = CHEST[1] + s * r
        if s < 0:       # he hides most of it
            wide, far = wide + 4, far - 3
        start = point if facing == "south" else (raised[2][0], raised[2][1] + 22)
        for i, (a, b, thick, tone) in enumerate(
                [(start, (aim, far), wide, light),
                 ((aim, CHEST[1] + s * 6), (aim, far + s * 2), wide * 0.6, mid),
                 ((aim, CHEST[1] + s * 32), (aim, far + s * 3), 2.2, mid)]):
            mask = strip(a, b, thick, 0.72)
            put(cells[hit + i], mask, ~strip(a, b, thick * 0.55, 0.72), tone)
        if who == "warrior":
            over = strip(point, ((point[0] + aim) / 2, point[1] + 48), wide * 0.7, 0.6) if s > 0 \
                else strip(raised[2], (aim + 1, point[1] - 5), wide * 0.6, 0.6)
            paint(cells[hit - 1], over, WHITE if look == "crescent" else mid)
        return cells
    at = polar((CHEST[0], CHEST[1] - 2), facing, 1)
    if who == "warrior":
        paint(cells[hit - 1], crescent(at, r, -140, -58, wide * 0.8, 0.65)[0],
              WHITE if look == "crescent" else mid)
    for i, (tail, front, thick, tone) in enumerate(
            [(-134, 9, wide * 1.15, light), (-62, 10, wide * 0.7, mid), (-30, 10, 3, mid)]):
        mask, deep, _ = crescent(at, r + i, tail, front, thick, 0.64)
        put(cells[hit + i], mask, deep > 0.6, tone)
    return cells


LOOKS = ["crescent", "drifter"]
COLUMNS = 10


def rows(look):
    """Rows of a look's sheet: the knight's three blows, then the warrior's; four directions each."""
    for kind in ("first", "second", "third"):
        for facing in FACINGS:
            yield chop(look, "knight", facing) if kind == "third" else swipe(look, kind, facing)
    for facing in FACINGS:
        yield chop(look, "warrior", facing)


def sheet(look):
    out = np.zeros((SIZE * 16, SIZE * COLUMNS, 4), np.uint8)
    for row, cells in enumerate(rows(look)):
        for i, cell in enumerate(cells):
            out[row * SIZE:(row + 1) * SIZE, i * SIZE:(i + 1) * SIZE] = cell
    return out
