"""Smears: the white shape a sword sweeps while it is too quick to see.

Each is what the blade really covers, from where it was wound up to where it is held in its frame:
the front edge runs from the fist along the sword to a point, the outer edge follows its tip, and
the inner edge closes on that toward the tail. As it dies the tail lets go from the inside out, in a
few long strands, and the last frame leaves only two thin arcs that run into the sword's tip.
"""
import math

import numpy as np
from scipy import ndimage

from pixels import AROUND, CROSS
from sword import clean, drawn, tip

SIZE = 128
INSET = 16           # of the 96px body cell in the smear's
CELLS = 4
RIM = 2.2            # pixels of shade along the inner edge
AHEAD = 11           # degrees by which the point runs ahead of the fist


def path(who, facing, frames):
    """Where the sword's tip is over the cut, one key per frame from the wind-up on: degrees about
    the shoulder, turning one way, and the distance from it. Then the sword's own angle off that,
    and how far the hand is from the tip."""
    way = -1 if facing == "east" else 1
    middle, keys = who.SWING[facing], []
    for i in range(who.TRAIL - 1, who.TRAIL + CELLS):
        at, angle = who.UNSEEN.get((facing, i), (frames[i].at, frames[i].angle))
        x, y = tip(who.SWORD, at, angle)
        dx, dy = x - middle[0], middle[1] - y
        about = math.degrees(math.atan2(dy, dx))
        if keys:
            turn = (about - keys[-1][0]) * way % 360
            about = keys[-1][0] + (0 if turn > 300 else turn) * way
        lean = (clean(angle) - about + 180) % 360 - 180
        keys.append((about, math.hypot(dx, dy), lean, math.dist((x, y), at)))
    keys[0] = (keys[0][0] - who.EARLY[facing] * way, *keys[0][1:])
    return np.array(keys), way


def tidy(kept, least):
    """No pinholes and no crumbs."""
    holes, count = ndimage.label(~np.pad(kept, 1, constant_values=False), CROSS)
    holes = holes[1:-1, 1:-1]
    for hole in range(1, count + 1):
        if (holes == hole).sum() < 9:
            kept[holes == hole] = True
    parts, count = ndimage.label(kept, AROUND)
    for part in range(1, count + 1):
        if (parts == part).sum() < least:
            kept[parts == part] = False
    return kept


def smear(middle, keys, way, over, look, tones, seed):
    """One cell, with its front on the last of `keys`; `look` says how much of the sweep is left."""
    s, q = np.linspace(0, 1, 1600), (np.arange(200) + 0.5) / 200
    turned = np.abs(keys[:, 0] - keys[0, 0])
    total = turned[-1] + (0 if "arcs" in look else AHEAD)
    sweep = min(look["most"], total * look.get("share", 1))
    now = total - sweep + sweep * s
    grow = np.maximum.accumulate(turned + np.arange(len(turned)) * 1e-6)
    far = ndimage.gaussian_filter1d(np.interp(now, grow, keys[:, 1]), 1600 * 26 / sweep,
                                    mode="nearest")
    left = (1 - s) * sweep             # degrees behind the point
    near_front = np.clip(1 - left / 50, 0, 1)
    about = np.radians(keys[0, 0] + now * way)
    # Square to its path, but for the front, which lies along the sword.
    angle = about + np.radians(np.clip(keys[-1, 2], -40, 40)) * near_front ** 1.5
    far += over * np.clip(s / 0.35, 0, 1) ** 0.5 * (0.4 if "arcs" in look else 1)
    if "arcs" not in look:
        far -= 5 * np.clip(1 - left / 16, 0, 1) ** 2         # the outer edge bends into the point
    tx, ty = middle[0] + np.cos(about) * far, middle[1] - np.sin(about) * far
    dx, dy = np.cos(angle), -np.sin(angle)
    # Swells from a point at the tail; at the front it reaches the fist.
    width = look["thick"] * np.clip(s / look.get("swell", 0.6), 0, 1) ** 0.75
    hand = keys[-1, 3] + over - 3
    width += (hand - width) * near_front ** 0.7 * (width > 0) * ("arcs" not in look)
    s2, q2 = s[:, None], q[None]
    if "arcs" in look:
        # Two brush hairs: the outer one longer and thicker, both thin at either end.
        deep = q2 * look["thick"]
        body = np.sin(np.pi * np.clip(s2, 0, 1) ** 1.4) ** 0.6
        keep = deep <= look["arcs"] * body
        inner = np.sin(np.pi * np.clip((s2 - 0.42) / 0.5, 0, 1)) ** 0.6
        keep |= (deep >= 5) & (deep <= 5 + 1.7 * inner) & (inner > 0.35)
        rim = np.zeros_like(keep)
    else:
        # The front runs from the fist (inside) to the point (outside), bulging a little.
        keep = left[:, None] >= AHEAD * (1 - (1 - q2) ** 0.8)
        # The tail lets go from the inside out; each strand of the brush a little sooner or later.
        rng, strands = np.random.default_rng(seed), look.get("strands", 5)
        strand = np.minimum((q * strands).astype(int), strands - 1)
        jitter = rng.permutation(np.linspace(-1, 1, strands)) * 0.13
        jitter[0] = -0.1
        torn = look["torn"]
        lets_go = torn * np.clip(q ** 0.8 + jitter[strand], 0, 1.1)
        # Between two strands there is a slit that opens at the tail.
        slit = np.abs(q * strands - np.round(q * strands)) < 0.13
        slit &= (np.round(q * strands) > 0) & (np.round(q * strands) < strands)
        keep &= s2 >= lets_go[None]
        keep &= ~(slit[None] & (s2 < (lets_go + 0.16 * torn)[None])) | (torn < 0.1)
        inside = (width[:, None] * (1 - q2)) <= RIM * np.clip(left / 14, 0, 1)[:, None]
        tear = (s2 - lets_go[None]) * math.radians(sweep) * far[:, None]
        rim = (inside & (s2 > torn * 1.02)) | ((tear < RIM * 1.6) & (q2 > 0.45) & (torn > 0.2))
    r = width[:, None] * q2
    px, py = tx[:, None] - dx[:, None] * r + INSET, ty[:, None] - dy[:, None] * r + INSET
    ax, ay = np.gradient(px, axis=0), np.gradient(py, axis=0)
    area = np.abs(ax * dy[:, None] - ay * dx[:, None]) * width[:, None] / len(q)
    seen = (px >= 0) & (px < SIZE) & (py >= 0) & (py < SIZE)

    def cover(mask):
        out = np.zeros((SIZE, SIZE))
        ok = mask & seen
        np.add.at(out, (py[ok].astype(int), px[ok].astype(int)), area[ok])
        return out
    kept = tidy(cover(keep) >= 0.45, 8 if "arcs" in look else 14)
    shade = kept & (cover(keep & rim) >= 0.42)
    parts, count = ndimage.label(shade, AROUND)
    for part in range(1, count + 1):
        if (parts == part).sum() < 9:
            shade[parts == part] = False
    out = np.zeros((SIZE, SIZE, 4), np.uint8)
    out[kept] = (*tones[0], 255)
    out[shade] = (*tones[1], 255)
    return out


def row(who, facing, frames, tones, bigger=0, shown=()):
    """Four cells: the smear over three frames of the cut, and what hangs in the air after it. The
    sword of the frames in `shown` is cut out of the smear in front of it, so that it lies on top."""
    keys, way = path(who, facing, frames)
    cells = []
    for k, look in enumerate(who.SMEAR):
        look = {**look, "thick": look["thick"] * (1 + bigger / 26)}
        cell = smear(who.SWING[facing], keys[:k + 2], way, who.OVER + bigger, look, tones, 5 + k)
        frame = frames[who.TRAIL + k]
        if facing != "north" and who.TRAIL + k in shown:
            blade = drawn(who.SWORD, frame.at, frame.angle)[..., 3] > 0
            cell[INSET:-INSET, INSET:-INSET][blade] = 0
        cells.append(cell)
    return np.concatenate(cells, axis=1)
