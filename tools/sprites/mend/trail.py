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
RIM = 2.3            # pixels of shade along the inner edge
AHEAD = (13, 24)     # most degrees by which the first two run ahead of the unseen sword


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


def along_ray(about, r):
    """Steps of length `r` at the angles `about`, with y down the screen."""
    return np.cos(about)[:, None] * r, -np.sin(about)[:, None] * r


def points(px, py, mask):
    out = np.zeros((SIZE, SIZE), bool)
    ok = np.broadcast_to(mask, px.shape) & (px >= 0) & (px < SIZE) & (py >= 0) & (py < SIZE)
    out[py[ok].astype(int), px[ok].astype(int)] = True
    return out


def smear(who, facing, keys, way, over, look, tones, hand, front):
    """One cell, with its front on the last of `keys`: nothing shows past the line from `hand` at
    the angle `front`. `look` says how much of the sweep is left."""
    middle = who.SWING[facing]
    s, q = np.linspace(0, 1, 1600), (np.arange(200) + 0.5) / 200
    turned = np.abs(keys[:, 0] - keys[0, 0])
    # Swept a little too far, then cut off along the sword.
    extra = 0 if "arcs" in look else 40
    total = turned[-1] + extra
    sweep = min(look["most"], turned[-1] * look.get("share", 1)) + extra
    now = total - sweep + sweep * s
    grow = np.maximum.accumulate(turned + np.arange(len(turned)) * 1e-6)
    far = ndimage.gaussian_filter1d(np.interp(now, grow, keys[:, 1]), 1600 * 26 / sweep,
                                    mode="nearest")
    left = (1 - s) * sweep - extra     # degrees behind the sword
    near_front = np.clip(1 - left / 50, 0, 1)
    s = np.clip(1 - left / (sweep - extra), 0, 1)
    about = np.radians(keys[0, 0] + now * way)
    # Square to its path, but for the front, which lies along the sword.
    angle = about + np.radians(np.clip(keys[-1, 2], -40, 40)) * near_front ** 1.5
    far += over * np.clip(s / 0.35, 0, 1) ** 0.5 * (0.4 if "arcs" in look else 1)
    tx, ty = middle[0] + np.cos(about) * far, middle[1] - np.sin(about) * far
    dx, dy = np.cos(angle), -np.sin(angle)
    # Swells from a point at the tail; at the front it reaches the fist.
    width = look["thick"] * np.clip(s / look.get("swell", 0.6), 0, 1) ** 0.75
    whole = keys[-1, 3] + over + look["grip"]
    width += (whole - width) * near_front ** 0.7 * (width > 0) * ("arcs" not in look)
    s2, q2 = s[:, None], q[None]
    if "arcs" in look:
        # Two brush hairs: the outer one longer and thicker, both thin at either end.
        deep = q2 * look["thick"]
        body = np.sin(np.pi * np.clip(s2, 0, 1) ** 1.4) ** 0.6
        keep = deep <= look["arcs"] * body
        if facing != "south":           # there it would lie flat, like a ripple on the ground
            inner = np.sin(np.pi * np.clip((s2 - 0.42) / 0.5, 0, 1)) ** 0.6
            keep |= (deep >= 5) & (deep <= 5 + 1.7 * inner) & (inner > 0.35)
        lets_go = np.zeros_like(q)
    else:
        # The tail lets go from the inside out, in one clean curve.
        lets_go = look["torn"] * q ** 0.8
        keep = np.broadcast_to(s2 >= lets_go[None], (len(s), len(q)))
    r = width[:, None] * q2
    px, py = tx[:, None] - dx[:, None] * r + INSET, ty[:, None] - dy[:, None] * r + INSET
    ax, ay = np.gradient(px, axis=0), np.gradient(py, axis=0)
    area = np.abs(ax * dy[:, None] - ay * dx[:, None]) * width[:, None] / len(q)
    seen = (px >= 0) & (px < SIZE) & (py >= 0) & (py < SIZE)

    def cover(mask):
        out = np.zeros((SIZE, SIZE))
        ok = mask & seen
        np.add.at(out, (py[ok].astype(int), px[ok].astype(int)), area[ok])
        return out >= 0.45
    kept, arcs = cover(keep), "arcs" in look
    if not arcs:
        # Cut along the sword, with a slight bulge.
        ys, xs = np.mgrid[:SIZE, :SIZE] + 0.5
        dx, dy = xs - hand[0] - INSET, hand[1] + INSET - ys
        a, reach = math.radians(front), keys[-1, 3] + over
        along = dx * math.cos(a) + dy * math.sin(a)
        ahead = (dy * math.cos(a) - dx * math.sin(a)) * way
        bulge = 1.8 * np.sin(np.pi * np.clip(along / reach, 0, 1)) + look.get("past", 0)
        turned_on = np.degrees(np.arctan2(ahead, along))
        kept &= ~((ahead > 0) & (along < 1) & (np.hypot(dx, dy) < 18))
        kept &= np.hypot(dx, dy) >= look["clear"]
        kept &= ~((turned_on > 0) & (turned_on < 120) & (ahead > bulge))
    kept = tidy(kept, 8 if arcs else 30)
    shade = np.zeros_like(kept)
    if not arcs:
        # Shaded along the side that faces him: next to what was let go and what is inside it.
        away = lambda mask: ndimage.distance_transform_edt(~mask)  # noqa: E731
        inside = cover(~keep) & ~kept
        r = width[:, None] * (1 + 0.35 * q2)
        px, py = (tx[:, None] - along_ray(about, r)[0] + INSET, ty[:, None] - along_ray(about, r)[1] + INSET)
        inside |= points(px, py, left[:, None] > 3) & ~kept
        outside = ~kept & ~ndimage.binary_dilation(inside, iterations=2)
        shade = kept & (away(inside) <= RIM) & (away(outside) > 2.3)
        parts, count = ndimage.label(shade, AROUND)
        for part in range(1, count + 1):
            if (parts == part).sum() < 12:
                shade[parts == part] = False
    out = np.zeros((SIZE, SIZE, 4), np.uint8)
    out[kept] = (*tones[0], 255)
    out[shade] = (*tones[1], 255)
    return out


def row(who, facing, frames, tones, bigger=0, shown=()):
    """Four cells: the smear over three frames of the cut, and what hangs in the air after it.
    Where the sword is `shown`, it is cut out of the smear, which is drawn over it."""
    keys, way = path(who, facing, frames)
    cells = []
    for k, look in enumerate(who.SMEAR):
        look = {**look, "thick": look["thick"] * (1 + bigger / 26)}
        look.update(grip=who.GRIP[min(k, 2)] + (facing == "north"),
                    clear=who.CLEAR if k == 2 else 0)
        frame, i = frames[who.TRAIL + k], who.TRAIL + k
        hand, angle = who.UNSEEN.get((facing, i), (frame.at, frame.angle))
        hand, angle = (hand[0] + 0.5, hand[1] + 0.5), clean(angle)
        if k < 2:
            following = who.UNSEEN.get((facing, i + 1), (None, frames[i + 1].angle))[1]
            angle += way * min((following - angle) * way % 360 * 0.85, AHEAD[k])
        else:
            look["past"] = 0.5 if facing == "north" else -0.6 if i in shown else 1
        cell = smear(who, facing, keys[:k + 2], way, who.OVER + bigger, look, tones, hand, angle)
        if facing != "north" and who.TRAIL + k in shown:
            blade = drawn(who.SWORD, frame.at, frame.angle)[..., 3] > 0
            cell[INSET:-INSET, INSET:-INSET][blade] = 0
        cells.append(cell)
    return np.concatenate(cells, axis=1)
