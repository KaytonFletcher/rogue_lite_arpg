"""Smears: the white shape a sword sweeps while it is too quick to see.

Each is what the blade really covers, from where it was wound up to where it is held in its frame:
the front edge lies along the sword, the outer edge follows its tip, and the inner edge leaves the
hand and closes on the tip's path toward the tail. The tail tears into streaks that run along the
cut, and the last frame leaves only a few of them.
"""
import math

import numpy as np
from scipy import ndimage

from pixels import AROUND, CROSS
from sword import clean, tip

SIZE = 128
INSET = 16           # of the 96px body cell in the smear's
CELLS = 4
RIM = 2.6            # pixels of shade along the inner edge


def path(who, facing, frames):
    """Where the sword's tip is over the cut, one key per frame from the wind-up on: degrees about
    the shoulder, turning one way, and the distance from it. And the sword's own angles."""
    way = -1 if facing == "east" else 1
    middle, keys = who.SWING[facing], []
    for i in range(who.TRAIL - 1, who.TRAIL + 3):
        at, angle = who.UNSEEN.get((facing, i), (frames[i].at, frames[i].angle))
        x, y = tip(who.SWORD, at, angle)
        dx, dy = x - middle[0], middle[1] - y
        about = math.degrees(math.atan2(dy, dx))
        if keys:
            turn = (about - keys[-1][0]) * way % 360
            about = keys[-1][0] + (0 if turn > 300 else turn) * way
        lean = (clean(angle) - about + 180) % 360 - 180
        keys.append((about, math.hypot(dx, dy), lean))
    # It starts farther back than the drawn wind-up, so that it opens over the shoulder.
    keys[0] = (keys[0][0] - who.EARLY[facing] * way, *keys[0][1:])
    return np.array(keys), way


def smear(middle, keys, way, over, look, tones, seed):
    """One cell, with its front on the last of `keys`; `look` says how much of the sweep is left."""
    s = np.linspace(0, 1, 1400)
    turned = np.abs(keys[:, 0] - keys[0, 0])
    total = turned[-1] + look["lead"]
    start = max(total - look["most"], 0)
    now = start + (total - start) * s
    grow = np.maximum.accumulate(turned + np.arange(len(turned)) * 1e-6)
    far = ndimage.gaussian_filter1d(np.interp(now, grow, keys[:, 1]), 220, mode="nearest")
    # Square to its path, but for the front, which lies along the sword.
    front = np.clip((s - 0.72) / 0.28, 0, 1) ** 1.5
    about = np.radians(keys[0, 0] + now * way)
    angle = about + np.radians(np.clip(keys[-1, 2], -40, 40)) * front
    far = far + over * np.clip(s / 0.35, 0, 1) ** 0.5
    far *= 1 - 0.05 * np.clip((s - 0.93) / 0.07, 0, 1) ** 2
    tx, ty = middle[0] + np.cos(about) * far, middle[1] - np.sin(about) * far
    dx, dy = np.cos(angle), -np.sin(angle)
    # Swells from a point at the tail to the whole blade at the front.
    width = look["thick"] * np.clip(s / look["swell"], 0, 1) ** 0.75
    width *= 1 - 0.10 * np.clip((s - 0.9) / 0.1, 0, 1) ** 2
    q = (np.arange(160) + 0.5) / 160
    r = width[:, None] * q[None]
    # The outer end of the front runs a little ahead of the inner one.
    keep = s[:, None] <= 1 - 0.07 * q[None]
    px = tx[:, None] - dx[:, None] * r + INSET
    py = ty[:, None] - dy[:, None] * r + INSET
    ax, ay = np.gradient(px, axis=0), np.gradient(py, axis=0)
    area = np.abs(ax * dy[:, None] - ay * dx[:, None]) * width[:, None] / 160
    # Streaks: every thread of the brush lets go at its own point of the tail.
    rng = np.random.default_rng(seed)
    threads = 13
    ends = rng.random(threads) * 0.75 + np.abs(np.linspace(-0.35, 1, threads)) * 0.35
    ends[0] *= 0.5
    thread = np.minimum((q * threads).astype(int), threads - 1)
    keep &= s[:, None] >= ends[thread][None] * look["torn"]
    for _ in range(look["gaps"]):
        t, at, span = rng.integers(threads), rng.random(), 0.05 + 0.10 * rng.random()
        at = at * look["torn"]
        keep &= ~((thread == t)[None] & (np.abs(s[:, None] - at) < span / 2))
    ok = keep & (px >= 0) & (px < SIZE) & (py >= 0) & (py < SIZE)
    ix, iy = px[ok].astype(int), py[ok].astype(int)
    weigh = np.broadcast_to(area, px.shape)[ok]
    cover, deep, along = (np.zeros((SIZE, SIZE)) for _ in range(3))
    np.add.at(cover, (iy, ix), weigh)
    np.add.at(deep, (iy, ix), weigh * np.broadcast_to(q[None], px.shape)[ok])
    np.add.at(along, (iy, ix), weigh * np.broadcast_to(s[:, None], px.shape)[ok])
    deep, along = deep / np.maximum(cover, 1e-6), along / np.maximum(cover, 1e-6)
    kept = cover >= 0.45
    # No pinholes and no lone pixels.
    kept |= ndimage.convolve(kept.astype(int), CROSS.astype(int), mode="constant") >= 4
    parts, count = ndimage.label(kept, AROUND)
    for part in range(1, count + 1):
        if (parts == part).sum() < 3:
            kept[parts == part] = False
    out = np.zeros((SIZE, SIZE, 4), np.uint8)
    out[kept] = (*tones[0], 255)
    solid = np.pad(ndimage.binary_closing(np.pad(kept, 4), iterations=2)[4:-4, 4:-4], 1)
    edge = ndimage.distance_transform_edt(solid)[1:-1, 1:-1]
    out[kept & (deep > 0.5) & (edge <= RIM * look["rim"])] = (*tones[1], 255)
    return out


def row(who, facing, frames, tones, bigger=0):
    """Four cells: the smear over three frames of the cut, and what hangs in the air after it."""
    keys, way = path(who, facing, frames)
    cells = []
    for k, look in enumerate(who.SMEAR):
        look = {"lead": 6, "swell": 0.6, "torn": 0.3, "gaps": 3, "rim": 1, **look}
        look["thick"] *= 1 + bigger / 26
        cells.append(smear(who.SWING[facing], keys[:min(k + 1, 3) + 1], way, who.OVER + bigger,
                           look, tones, 11 + k))
    return np.concatenate(cells, axis=1)
