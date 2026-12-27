"""One sword, drawn the same way at every angle.

The blade always lies in the plane of the screen, which is a real direction in the world, so a
rigid sword has one length on screen too: it can't shrink, swell or bend. Angles snap to the
directions whose pixel steps are regular.
"""
import math
from dataclasses import dataclass

import numpy as np

SIZE = 96
# Slopes with even steps, as (across, up).
_CLEAN = [(1, 0), (4, 1), (2, 1), (1, 1), (1, 2), (1, 4)]
CLEAN = sorted(math.degrees(math.atan2(y, x)) + 90 * q for x, y in _CLEAN for q in range(4))


@dataclass(frozen=True)
class Sword:
    length: float          # guard to tip
    edge: tuple            # lit edge, flat, shaded edge
    flat: tuple
    dark: tuple
    line: tuple
    guard: tuple           # guard and its light
    grip: tuple
    pommel: tuple
    guard_half: float = 2.0
    width: float = 2.9     # across the blade
    notch: float = 0       # share of the length where the edge is chipped
    grip_length: float = 2.6
    lift: float = -0.4     # nearer the camera than the hand's middle


def clean(angle):
    return min(CLEAN, key=lambda a: abs((angle - a + 180) % 360 - 180))


def tip(sword, hand, angle):
    a = math.radians(clean(angle))
    reach = sword.length + 2.5
    return hand[0] + math.cos(a) * reach, hand[1] - math.sin(a) * reach


def line_pixels(x0, y0, dx, dy, start, stop):
    """Pixels of a one-wide line from (x0, y0) along unit (dx, dy), measured along it."""
    out = []
    if abs(dx) >= abs(dy):
        slope, sx = dy / abs(dx), int(math.copysign(1, dx))
        for i in range(0, 200):
            along = i / abs(dx)
            if along > stop + 0.5 / abs(dx):
                break
            if along >= start:
                out.append((int(math.floor(x0)) + sx * i, int(math.floor(y0 + slope * i))))
    else:
        slope, sy = dx / abs(dy), int(math.copysign(1, dy))
        for i in range(0, 200):
            along = i / abs(dy)
            if along > stop + 0.5 / abs(dy):
                break
            if along >= start:
                out.append((int(math.floor(x0 + slope * i)), int(math.floor(y0)) + sy * i))
    return out


def sprite(sword, hand, angle):
    """The outlined sword held at `hand`, on a cell."""
    a = math.radians(clean(angle))
    dx, dy = math.cos(a), -math.sin(a)
    x, y = math.floor(hand[0]) + 0.5, math.floor(hand[1]) + 0.5
    img = np.zeros((SIZE, SIZE, 4), np.uint8)

    def put(px, py, colour):
        if 0 <= px < SIZE and 0 <= py < SIZE:
            img[py, px] = (*colour, 255)

    # Rows of the blade lie side by side across its flatter axis. A slanted line needs more of them
    # to look as thick, so their number follows the angle.
    steep = abs(dy) > abs(dx)
    ox, oy = (1, 0) if steep else (0, 1)
    rows = int(round(sword.width / max(abs(dx), abs(dy))))
    first = -(rows // 2) if rows > 2 else 0
    end = 2.5 + sword.length
    core = line_pixels(x, y, dx, dy, 2.5, end)
    for i, (px, py) in enumerate(core):
        left = len(core) - 1 - i
        for row in range(rows):
            # The point: outer rows stop short, the middle one runs on.
            off = abs(row + first)
            if left < off * 1.5 + (0.5 if row + first > 0 else 0):
                continue
            chipped = (sword.notch and row == rows - 1
                       and abs(i / len(core) - sword.notch) < 0.6 / len(core))
            if chipped:
                continue
            colour = (sword.edge if row == 0 or left < 2 else
                      sword.dark if row == rows - 1 else sword.flat)
            put(px + ox * (row + first), py + oy * (row + first), colour)
    for px, py in line_pixels(x, y, dx, dy, 0, 2.4):
        put(px, py, sword.grip)
    for px, py in line_pixels(x, y, -dx, -dy, 0, sword.grip_length):
        put(px, py, sword.grip)
    back = line_pixels(x, y, -dx, -dy, 0, sword.grip_length + 1.0)[-1]
    put(*back, sword.pommel)
    gx, gy = x + dx * 2.2, y + dy * 2.2
    for side in (-1, 1):
        for px, py in line_pixels(gx, gy, -dy * side, dx * side, 0, sword.guard_half):
            lit = (-dy * side) * -0.5 + (dx * side) * -0.6 > 0
            put(px, py, sword.guard if not lit else sword.pommel)
    solid = img[..., 3] > 0
    near = np.zeros_like(solid)
    near[1:] |= solid[:-1]
    near[:-1] |= solid[1:]
    near[:, 1:] |= solid[:, :-1]
    near[:, :-1] |= solid[:, 1:]
    img[near & ~solid] = (*sword.line, 255)
    return img
