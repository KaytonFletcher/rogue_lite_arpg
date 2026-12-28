"""The Risen's smears, laid by hand over his generated frames: he has no file in fighters/ yet, and his
rusted blade leaves only ash. This goes the day he gets one."""

import numpy as np

from palette import c

BAYER = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16 + 1 / 32
CELL = 128
FIRST = 4            # attack frame of the first of them
ASH = [c("ash", 6), c("ash", 4), c("ash", 3)]


def arc(pivot, start, end, radii, width, squash=1.0, fade=0.45, thin=1.0):
    """One frame of a smear. Angles in degrees, clockwise on screen from the right; the sweep goes
    from `start` (the tail) to `end` (the blade). `radii` are the blade tip's at both ends, `fade`
    is the share of the sweep that dithers away behind it, `thin` how much of all is left."""
    return dict(pivot=pivot, start=start, end=end, radii=radii, width=width, squash=squash,
                fade=fade, thin=thin)


def swing(pivot, start, end, radii, width, squash=1.0):
    """The three frames of the Risen: the whole sweep, a thin rest, a last trace."""
    at = lambda share: start + (end - start) * share  # noqa: E731
    radius = lambda share: radii[0] + (radii[1] - radii[0]) * share  # noqa: E731
    return [
        arc(pivot, start, end, radii, width, squash),
        arc(pivot, at(0.25), end, (radius(0.25), radii[1]), width * 0.7, squash, 0.8, 0.9),
        arc(pivot, at(0.5), end, (radius(0.5), radii[1]), width * 0.45, squash, 1.0, 0.6),
    ]


RISEN = {
    "down": swing((66, 72), -120, -330, (36, 31), 6, 0.95),
    "right": swing((66, 72), -132, 28, (34, 40), 6),
    "up": swing((63, 70), -55, -200, (30, 32), 6),
    "left": swing((62, 72), -48, -208, (34, 40), 6),
}


def draw_arc(spec, tones):
    cell = np.zeros((CELL, CELL, 4), np.uint8)
    sweep = spec["end"] - spec["start"]
    ys, xs = np.mgrid[0:CELL, 0:CELL]
    dx, dy = xs + 0.5 - spec["pivot"][0], (ys + 0.5 - spec["pivot"][1]) / spec["squash"]
    radius = np.hypot(dx, dy)
    turned = np.degrees(np.arctan2(dy, dx)) - spec["start"]
    along = np.mod(turned * np.sign(sweep), 360) / abs(sweep)
    outer = spec["radii"][0] + (spec["radii"][1] - spec["radii"][0]) * along
    # Nothing at the tail, widest near the blade, a point at the blade.
    width = spec["width"] * np.minimum(np.clip(along, 0, 1) ** 0.8,
                                       np.clip((1.02 - along) * 9, 0, 1) ** 0.6)
    inside = (along <= 1) & (radius <= outer) & (radius > outer - width)
    kept = np.clip(along / spec["fade"], 0, 1) * spec["thin"]
    inside &= np.tile(BAYER, (CELL // 4, CELL // 4)) < kept
    depth = (outer - radius) / np.maximum(width, 0.01)
    tone = np.where(depth < 0.3, 0, np.where(depth < 0.68, 1, 2))
    tone = np.where(along < 0.45, np.maximum(tone, 1), tone)
    if spec["thin"] < 1:
        tone = np.minimum(tone + 1, 2)
    for index, colour in enumerate(tones):
        cell[inside & (tone == index)] = (*colour, 255)
    return cell


def rows(size, columns):
    """{facing: cells of `size` for every attack frame}."""
    inset, out = (size - CELL) // 2, {}
    for facing, side in zip(["south", "east", "north", "west"], ["down", "right", "up", "left"]):
        out[facing] = [np.zeros((size, size, 4), np.uint8) for _ in range(columns)]
        for i, spec in enumerate(RISEN[side], FIRST):
            out[facing][i][inset:-inset, inset:-inset] = draw_arc(spec, ASH)
    return out
