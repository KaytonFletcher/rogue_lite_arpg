"""Cutting, moving and closing up drawn pixels. Nothing here blends or resamples, so what isn't cut
stays exactly as it was drawn."""
import numpy as np
from scipy import ndimage

CELL = 96
CROSS = np.array([[0, 1, 0], [1, 1, 1], [0, 1, 0]])
AROUND = np.ones((3, 3), int)


def colours(text):
    return [tuple(int(h[i:i + 2], 16) for i in (0, 2, 4)) for h in text.split()]


def has(px, wanted):
    mask = np.zeros(px.shape[:2], bool)
    for colour in wanted:
        mask |= (px[..., :3] == colour).all(-1)
    return mask & (px[..., 3] > 0)


def over(under, top):
    out, mask = under.copy(), top[..., 3] > 0
    out[mask] = top[mask]
    return out


def shift(px, dy=0, dx=0):
    return np.roll(px, (dy, dx), (0, 1))


def box(px, bounds):
    """Only what lies in x0, y0, x1, y1."""
    out, (x0, y0, x1, y1) = np.zeros_like(px), bounds
    out[y0:y1, x0:x1] = px[y0:y1, x0:x1]
    return out


def swap(px, other, bounds):
    out, (x0, y0, x1, y1) = px.copy(), bounds
    out[y0:y1, x0:x1] = other[y0:y1, x0:x1]
    return out


def flip(px):
    return px[:, ::-1].copy()


def outline(px, ink, inks):
    """One pixel of `ink` round whatever has no outline yet; `inks` already are outline."""
    solid = (px[..., 3] > 0) & ~has(px, inks)
    out = px.copy()
    out[ndimage.binary_dilation(solid, CROSS) & (px[..., 3] == 0)] = (*ink, 255)
    return out


def crumbs(px, least):
    """Without loose bits smaller than `least` pixels."""
    parts, count = ndimage.label(px[..., 3] > 0, AROUND)
    out = px.copy()
    for part in range(1, count + 1):
        if (parts == part).sum() < least:
            out[parts == part] = 0
    return out


def heal(px, holes, inks):
    """Closes holes inside the body with the commonest colour round each."""
    out, holes = px.copy(), holes.copy()
    for _ in range(6):
        found = []
        for y, x in np.argwhere(holes):
            near = [tuple(int(v) for v in out[y + j, x + i])
                    for j in (-1, 0, 1) for i in (-1, 0, 1) if i or j]
            near = [q for q in near if q[3]]
            flesh = [q for q in near if q[:3] not in inks]
            if len(near) >= 6 and len(flesh) >= 3:
                found.append((y, x, max(sorted(set(flesh)), key=flesh.count)))
        for y, x, colour in found:
            out[y, x] = colour
            holes[y, x] = False
    return out


def lifted(px, belt, dy, carried=None):
    """Everything above row `belt` moved up (dy < 0) or down in whole pixels on legs that stay.
    The row at the belt shows twice or is covered. `carried` is a box below the belt, such as the
    sword hand, that moves along."""
    if dy == 0:
        return px
    up, low = px.copy(), px.copy()
    up[belt:] = 0
    low[:belt] = 0
    if carried:
        up = over(up, box(px, (carried[0], belt, carried[2], carried[3])))
        low[belt:carried[3], carried[0]:carried[2]] = 0
    return joined(up, low, belt, dy)


def joined(up, low, belt, dy):
    if dy > 0:
        return over(shift(up, dy), low)
    out = low.copy()
    for k in range(-dy):
        row = up[belt - 1]
        out[belt - 1 - k] = np.where(row[:, 3:] > 0, row, out[belt - 1 - k])
    return over(out, shift(up, dy))


def best_shift(px, part):
    """How far `part` (an RGBA cut-out) has moved in `px`: (mismatch, dy, dx)."""
    best = None
    for dy in range(-4, 5):
        for dx in range(-4, 6):
            moved = shift(part, dy, dx)
            mask = moved[..., 3] > 0
            off = ((px != moved).any(-1) & mask).sum() / mask.sum()
            if best is None or off < best[0]:
                best = (off, dy, dx)
    return best
