"""The smears of every sword look, one 160px cell for each attack frame, the fighter in the middle.

A crescent is drawn on a circle round the chest, which is where src/combat/swing.rs measures a blow
from, so what is covered is what gets hurt. Its angles are degrees past straight ahead along the
way the sword goes: on the first frame that hurts, its middle is 0.
"""
import math

import numpy as np
from scipy import ndimage

import poses
from palette import c
from pixels import AROUND
from poses import AHEAD, FRAMES, hit_frame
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


def bar(cell, a, b, wide, tone, peak=0.5):
    """A straight smear from `a` to `b`, a lens in shape."""
    ys, xs = np.mgrid[:SIZE, :SIZE] + 0.5 - INSET
    dx, dy = b[0] - a[0], b[1] - a[1]
    long = math.hypot(dx, dy)
    along = ((xs - a[0]) * dx + (ys - a[1]) * dy) / long ** 2
    off = np.abs(-(xs - a[0]) * dy + (ys - a[1]) * dx) / long
    half = wide / 2 * lens(along, peak)
    return paint(cell, (along >= 0) & (along <= 1) & (off <= half) & (half > 0.3), tone)


def glint(cell, at, size, tone=WHITE):
    """A four-pointed twinkle."""
    x, y = math.floor(at[0]) + INSET, math.floor(at[1]) + INSET
    for k in range(-size, size + 1):
        cell[y, x + k] = cell[y + k, x] = (*tone, 255)
    if size > 2:
        cell[y - 1:y + 2, x - 1:x + 2] = (*tone, 255)
    return cell


# --- drifter: flat colour, whole at once, then broken into shards -------------------------------

# The colour under the white: his is the river's, theirs the fire's, so that one look tells whose
# blow it is.
TINT = {"knight": [c("river", 6), c("river", 5), c("river", 4)],
        "warrior": [c("fire", 3), c("fire", 2), c("fire", 1)]}
SQUASH = 0.88


def shards(at, radius, tail, front, thick, count, gap):
    """A crescent in pieces, each a small crescent of its own."""
    out = np.zeros((SIZE, SIZE), bool)
    step = (front - tail) / count
    for k in range(count):
        share = 0.45 + 0.55 * (k + 1) / count
        first = tail + step * k
        out |= crescent(at, radius, first, first + step * (1 - gap), thick * share)[0]
    return out


def drifter(who, facing, back, heavy):
    way = -1 if back else 1
    at = polar(CHEST, facing, way, SQUASH)
    big = 5 if heavy else 0
    r, thick = (50 if who == "knight" else 46) + big, 23 + big
    tint = TINT[who]
    cells = [blank() for _ in range(FRAMES[who])]
    hit = 3
    if who == "warrior":        # the blade lights up before it falls, and the light runs ahead
        cells[2] = paint(cells[2], crescent(at, r, -125, -35, 11, 0.7)[0], tint[1])
    mask, deep, _ = crescent(at, r, -98, 98, thick)
    paint(cells[hit], mask, WHITE)
    paint(cells[hit], mask & (deep > 0.66), tint[0])
    mask, deep, _ = crescent(at, r + 1, -46, 106, thick * 0.66, 0.55)
    paint(cells[hit + 1], mask, WHITE)
    paint(cells[hit + 1], mask & (deep > 0.45), tint[1])
    paint(cells[hit + 2], shards(at, r + 2, -30, 108, thick * 0.36, 4, 0.22), tint[1])
    paint(cells[hit + 3], shards(at, r + 3, 20, 110, 3, 3, 0.45), tint[2])
    return cells


# --- penitent: a razor line at the tip of a sword that never goes away --------------------------

def penitent(who, facing, back, heavy):
    way = -1 if back else 1
    at = polar(CHEST, facing, way)
    big = 5 if heavy else 0
    r = (47 if who == "knight" else 44) + big
    cells = [blank() for _ in range(FRAMES[who])]
    hit = 3
    # Tail, front and thickness of the edge, then of the two lines that follow inside it.
    plan = [(-120, 12, 8), (-62, 52, 6.5), (2, 78, 4), (48, 88, 2)]
    if who == "warrior":
        paint(cells[2], crescent(at, r, -135, -42, 5, 0.7)[0], WHITE)
    for k, (tail, front, thick) in enumerate(plan):
        if hit + k >= len(cells):
            break
        cell = cells[hit + k]
        for inner, (late, short, wide, tone) in enumerate(
                [(0, 0, thick + big / 3, WHITE), (16, 20, thick * 0.42, c("steel", 4)),
                 (34, 44, thick * 0.3, c("steel", 4))]):
            if front - short - tail - late < 24 or (inner and k == 3):
                continue
            mask = crescent(at, r - inner * 8 - (inner > 0) * 2, tail + late, front - short,
                            max(wide, 1.6), 0.68)[0]
            paint(cell, mask, tone)
    return cells


# --- ribbon: the sword is gone and its smear is the sword ---------------------------------------

STEEL = [c("steel", 5), c("steel", 4), c("steel", 3)]
INK = c("steel", 0)


def ribbon_shape(facing, way, hand, radius, tail, front):
    """A horn of steel: the sword in every place it has been, from the fist to its tip where it is
    now and running out to a point along the tip's path. How far behind the front each pixel is, 0
    to 1; over 1 outside."""
    lag = np.full((SIZE, SIZE), 9.0)
    turn = -way if facing == "east" else way
    fist = np.array([hand[0] + 0.5, hand[1] + 0.5])
    for behind in np.linspace(1, 0, 260):
        a = math.radians(AHEAD[facing] + (front - behind * (front - tail)) * turn)
        point = np.array([CHEST[0] + math.cos(a) * radius, CHEST[1] - math.sin(a) * radius])
        # The older, the less of the blade is left, and what is left is its point.
        inner = point + (fist - point) * 0.92 * (1 - behind) ** 1.15
        for share in np.arange(0, 1.001, 0.3 / max(np.hypot(*(inner - point)), 0.3)):
            x, y = np.floor(point + (inner - point) * share).astype(int) + INSET
            lag[y, x] = behind
    return lag


def ribbon(who, facing, back, heavy):
    way = -1 if back else 1
    big = 5 if heavy else 0
    r = (49 if who == "knight" else 46) + big
    cells = [blank() for _ in range(FRAMES[who])]
    held = poses.frames(who, "ribbon", facing, back)
    # Where the raised hand is on the frame that hides it.
    over = {"south": (40, 48), "north": (56, 48), "east": (65, 42), "west": (29, 40)}
    plan = {2: (-165, -62, -3)} if who == "warrior" else {}
    plan |= {3: (-122, 22, 0), 4: (-48, 50, 0), 5: (20, 70, -4)}
    for i, (tail, front, longer) in plan.items():
        hand = held[i][0].at if i != 2 else over[facing]
        lag = ribbon_shape(facing, way, hand, r + longer, tail, front)
        mask = lag <= 1
        line = ndimage.binary_dilation(mask, [[0, 1, 0], [1, 1, 1], [0, 1, 0]]) & ~mask
        # Outlined like the sword, but only where it is still sharp.
        near = ndimage.minimum_filter(lag, 3)
        paint(cells[i], line & (near < 0.5), INK)
        for tone, least in zip(STEEL, (0, 0.24, 0.58)):
            paint(cells[i], mask & (lag >= least), tone)
    # What is left in the air when the sword is back.
    at = polar(CHEST, facing, way)
    paint(cells[6], crescent(at, r, 34, 80, 2.4)[0], STEEL[1])
    return cells


# --- headsman: straight down, dead ahead --------------------------------------------------------

def headsman(who, facing, back, heavy):
    big = 5 if heavy else 0
    r = (52 if who == "knight" else 48) + big
    cells = [blank() for _ in range(FRAMES[who])]
    held = poses.frames(who, "headsman", facing)
    sword = {"knight": poses.knight.SWORD, "warrior": poses.warrior.SWORD}[who]
    # The point of the raised sword catches the light: this is the moment to move.
    for i, size in ({2: 6} if who == "warrior" else {2: 3}).items():
        frame = held[i][0]
        glint(cells[i], tip(sword, frame.at, frame.angle), size)
    hit = hit_frame(who, "headsman")
    wide = (15 if who == "knight" else 13) + big
    if facing in ("south", "north"):
        # Seen from the front the arc is a line: from the raised sword over his right shoulder to the
        # ground straight ahead of him.
        s = 1 if facing == "south" else -1
        up = (39, 8) if facing == "south" else (57, 62)
        aim, far = CHEST[0], CHEST[1] + s * r
        fist = held[hit + 1][0].at
        if who == "warrior":
            if facing == "south":
                bar(cells[hit - 1], (39, 4), (43, 62), wide * 0.7, WHITE, 0.6)
            else:
                bar(cells[hit - 1], (59, 34), (53, 2), wide * 0.7, WHITE, 0.6)
        bar(cells[hit], up, (aim, far), wide, WHITE, 0.72)
        bar(cells[hit + 1], ((fist[0] + aim) / 2, CHEST[1] + s * 8), (aim, far + s * 2), wide * 0.6,
            WHITE, 0.72)
        bar(cells[hit + 2], (aim, CHEST[1] + s * 30), (aim, far + s * 3), 2.2, WHITE, 0.7)
    else:
        at = polar((CHEST[0], CHEST[1] + 2), facing, 1)
        if who == "warrior":
            paint(cells[hit - 1], crescent(at, r, -150, -62, wide * 0.7, 0.65)[0], WHITE)
        # Over the top, and it ends straight ahead instead of going through.
        paint(cells[hit], crescent(at, r, -138, 10, wide * 1.35, 0.72)[0], WHITE)
        paint(cells[hit + 1], crescent(at, r + 1, -62, 11, wide * 0.7, 0.72)[0], WHITE)
        paint(cells[hit + 2], crescent(at, r + 2, -30, 11, 3, 0.7)[0], WHITE)
    return cells


DRAW = {"drifter": drifter, "penitent": penitent, "ribbon": ribbon, "headsman": headsman}
# Rows of a look's sheet: forehand, backhand and heavy forehand of the knight, then the warrior;
# four directions each.
KINDS = [("knight", False, False), ("knight", True, False), ("knight", False, True),
         ("warrior", False, False)]
COLUMNS = 10


def sheet(look):
    out = np.zeros((SIZE * 4 * len(KINDS), SIZE * COLUMNS, 4), np.uint8)
    for k, (who, back, heavy) in enumerate(KINDS):
        for d, facing in enumerate(poses.FACINGS):
            row = (k * 4 + d) * SIZE
            for i, cell in enumerate(DRAW[look](who, facing, back, heavy)):
                out[row:row + SIZE, i * SIZE:(i + 1) * SIZE] = cell
    return out

