"""The trail of a cut, painted where the blade goes between one drawn frame and the next. It starts
where the sword was and ends on the sword that is drawn."""
import math

import numpy as np

from pixels import CELL
from sword import clean

SIZE, FINE = 128, 4
BAYER = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16 + 1 / 32
LEAST = 100      # degrees a first trail covers; it reaches further back when a frame turned less


def path(frames):
    """Hand and running angle per frame, the angle always turning the way the cut does."""
    held = [(f.path or (f.at, f.angle)) for f in frames]
    hands = [np.array(at, float) + 0.5 for at, _ in held]
    angles = [clean(held[0][1])]
    for _, angle in held[1:]:
        angles.append(angles[-1] + (clean(angle) - angles[-1] + 180) % 360 - 180)
    return hands, angles


def unwound(angles, first, wound, way):
    """A cut that turns more than half way round between two frames goes the long way."""
    out = list(angles)
    for i in range(wound + 1, len(out)):
        step = out[i] - out[i - 1]
        if i <= first + 1 and step * way < 0:
            out[i:] = [a + 360 * way for a in out[i:]]
    return out


def cell(sword, hands, angles, frame, shape, tones, bigger=0.0):
    back, wide, crumble = shape
    n = SIZE * FINE
    newest, depth = np.full((n, n), -1.0), np.zeros((n, n))
    length = sword.start + sword.length
    for a in np.linspace(0, 1, 300):
        at = max(frame - back * (1 - a), 0)
        i = min(int(at), len(hands) - 2)
        t = at - i
        hand = hands[i] + (hands[i + 1] - hands[i]) * t
        turn = math.radians(angles[i] + (angles[i + 1] - angles[i]) * t)
        outer = length + (3.0 + bigger) * math.sin(math.pi * a) ** 0.7
        width = (length * 0.62 + bigger) * wide * a ** 0.75
        rho = np.linspace(max(outer - width, 3.0), outer, 90)
        x = (hand[0] + math.cos(turn) * rho + (SIZE - CELL) / 2) * FINE
        y = (hand[1] - math.sin(turn) * rho + (SIZE - CELL) / 2) * FINE
        ok = (x >= 0) & (x < n) & (y >= 0) & (y < n)
        xi, yi = x[ok].astype(int), y[ok].astype(int)
        newest[yi, xi] = a
        depth[yi, xi] = ((outer - rho) / max(width, 0.01))[ok]

    def blocks(q):
        return q.reshape(SIZE, FINE, SIZE, FINE).transpose(0, 2, 1, 3).reshape(SIZE, SIZE, -1)
    newest, depth = blocks(newest), blocks(depth)
    hit = newest >= 0
    count = hit.sum(-1)
    inside = count >= FINE * FINE * 0.4
    along = (newest * hit).sum(-1) / np.maximum(count, 1)
    deep = (depth * hit).sum(-1) / np.maximum(count, 1)
    inside &= np.tile(BAYER, (SIZE // 4, SIZE // 4)) < np.clip(along / crumble, 0, 1)
    tone = np.where(deep < 0.24, 0, np.where(deep < 0.62, 1, 2))
    tone = np.minimum(tone + (along < 0.5) + (crumble > 0.85), 2)
    out = np.zeros((SIZE, SIZE, 4), np.uint8)
    for index, colour in enumerate(tones):
        out[inside & (tone == index)] = (*colour, 255)
    return out


def row(who, facing, frames, tones, bigger=0.0):
    """Three cells: the trail over three frames of the cut."""
    first, shapes = who.TRAIL
    hands, angles = path(frames)
    # South and north the cut turns counterclockwise, as does west; east it falls the other way.
    way = -1 if facing == "east" else 1
    angles = unwound(angles, first, 1, way)
    cells = []
    for k, (back, wide, crumble) in enumerate(shapes):
        if k == 0:
            while back < first - 1 and abs(angles[first] - angles[first - int(back)]) < LEAST:
                back += 1
        cells.append(cell(who.SWORD, hands, angles, first + k, (back, wide, crumble), tones,
                          bigger))
    return np.concatenate(cells, axis=1)
