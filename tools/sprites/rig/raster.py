"""Solid shapes to pixel art: ellipsoids into a fine depth buffer, then one decision per pixel.

A pixel takes the material most of its samples show, that material's average light picks a step of
its ramp, and a darker line goes where one body part passes in front of another. No blending, so
every colour is a palette colour.
"""
import numpy as np

SS = 6
LIGHT = np.array([-0.52, -0.62, 0.59])
LIGHT = LIGHT / np.linalg.norm(LIGHT)


class Buffer:
    def __init__(self, size):
        n = size * SS
        self.size = size
        self.depth = np.full((n, n), -1e9)
        self.part = np.full((n, n), -1, np.int16)
        self.mat = np.full((n, n), -1, np.int16)
        self.light = np.zeros((n, n))

    def ellipsoid(self, centre, axes, part, paint, sole=None):
        """`axes` columns are the half axes on screen (x, y, n). `paint(local)` gives material
        numbers and a light offset from unit local coordinates (..., 3)."""
        reach = np.sqrt((axes ** 2).sum(1))
        n = self.depth.shape[0]
        x0, x1 = int((centre[0] - reach[0]) * SS), int((centre[0] + reach[0]) * SS) + 2
        y0, y1 = int((centre[1] - reach[1]) * SS), int((centre[1] + reach[1]) * SS) + 2
        x0, y0, x1, y1 = max(x0, 0), max(y0, 0), min(x1, n), min(y1, n)
        if x0 >= x1 or y0 >= y1:
            return
        ys, xs = np.mgrid[y0:y1, x0:x1]
        dx, dy = (xs + 0.5) / SS - centre[0], (ys + 0.5) / SS - centre[1]
        inverse = np.linalg.inv(axes)
        q = inverse.T @ inverse
        b = q[0, 2] * dx + q[1, 2] * dy
        c = q[0, 0] * dx * dx + 2 * q[0, 1] * dx * dy + q[1, 1] * dy * dy - 1
        disc = b * b - q[2, 2] * c
        hit = disc > 0
        dn = (-b + np.sqrt(np.maximum(disc, 0))) / q[2, 2]
        depth = centre[2] + dn
        window = (slice(y0, y1), slice(x0, x1))
        hit &= depth > self.depth[window]
        if sole is not None:
            # Flat underneath: nothing below the plane of the sole.
            (px, py, pn), (nx, ny, nn) = sole
            hit &= ((dx + centre[0] - px) * nx + (dy + centre[1] - py) * ny
                    + (depth - pn) * nn) > 0
        if not hit.any():
            return
        d = np.stack([dx[hit], dy[hit], dn[hit]], -1)
        normal = d @ q
        normal /= np.linalg.norm(normal, axis=1, keepdims=True)
        mats, offset = paint(d @ inverse.T)
        self.depth[window][hit] = depth[hit]
        self.part[window][hit] = part
        self.mat[window][hit] = mats
        self.light[window][hit] = normal @ LIGHT + offset

    def shadows(self, reach=2.2, gap=1.6, dark=0.3):
        """What stands nearer the light darkens what is right behind it."""
        sx, sy = int(LIGHT[0] * reach * SS), int(LIGHT[1] * reach * SS)
        near = np.roll(self.depth, (-sy, -sx), (0, 1))
        other = np.roll(self.part, (-sy, -sx), (0, 1))
        cast = (near > self.depth + gap) & (other != self.part) & (self.part >= 0)
        self.light[cast] -= dark


def pixels(buffer, materials, line_gap=1.3, cover=0.5):
    """(rgba, depth, part) at art size. `materials`: list of dicts ramp, cuts, line."""
    s = buffer.size
    block = lambda a: a.reshape(s, SS, s, SS).transpose(0, 2, 1, 3).reshape(s, s, -1)  # noqa: E731
    mat, part, light, depth = map(block, (buffer.mat, buffer.part, buffer.light, buffer.depth))
    rgba = np.zeros((s, s, 4), np.uint8)
    out_part = np.full((s, s), -1, int)
    out_depth = np.full((s, s), -1e9)
    out_mat = np.full((s, s), -1, int)
    step = np.zeros((s, s), int)
    for y, x in np.argwhere((mat >= 0).mean(-1) >= cover):
        m = mat[y, x]
        weight = np.bincount(m[m >= 0], minlength=len(materials)) * WEIGHTS(materials)
        best = int(weight.argmax())
        mine = m == best
        parts = part[y, x][mine]
        p = int(np.bincount(parts).argmax())
        mine &= part[y, x] == p
        out_mat[y, x], out_part[y, x] = best, p
        out_depth[y, x] = depth[y, x][mine].mean()
        step[y, x] = np.searchsorted(materials[best]["cuts"], light[y, x][mine].mean())
    for y, x in spurs(out_mat >= 0):
        out_mat[y, x], out_part[y, x], out_depth[y, x] = -1, -1, -1e9
    clean_steps(out_mat, step)
    for y, x in np.argwhere(out_mat >= 0):
        ramp = materials[out_mat[y, x]]["ramp"]
        rgba[y, x] = (*ramp[min(step[y, x], len(ramp) - 1)], 255)
    # Lines inside the shape: on the farther side of a step in depth between two parts.
    line = np.zeros((s, s), bool)
    for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
        p2 = np.roll(out_part, (dy, dx), (0, 1))
        d2 = np.roll(out_depth, (dy, dx), (0, 1))
        line |= (out_part >= 0) & (p2 >= 0) & (p2 != out_part) & (d2 > out_depth + line_gap)
    for y, x in np.argwhere(line):
        rgba[y, x] = (*materials[out_mat[y, x]]["line"], 255)
    return rgba, out_depth, out_part


def WEIGHTS(materials):
    return np.array([m["weight"] for m in materials])


def spurs(solid):
    """Single pixels sticking out of the shape: a round heel caught between two rows."""
    s = np.pad(solid, 1).astype(int)
    beside = s[:-2, 1:-1] + s[2:, 1:-1] + s[1:-1, :-2] + s[1:-1, 2:]
    return np.argwhere(solid & (beside <= 1))


def clean_steps(mat, step):
    """A step of light that no neighbour of the same material shares is noise, not a cluster."""
    s = mat.shape[0]
    for _ in range(2):
        before = step.copy()
        for y, x in np.argwhere(mat >= 0):
            y0, x0 = max(y - 1, 0), max(x - 1, 0)
            near = [(y2, x2) for y2 in range(y0, min(y + 2, s)) for x2 in range(x0, min(x + 2, s))
                    if (y2, x2) != (y, x) and mat[y2, x2] == mat[y, x]]
            same = sum(before[q] == before[y, x] for q in near)
            if len(near) >= 3 and same == 0:
                steps = [before[q] for q in near]
                step[y, x] = max(set(steps), key=steps.count)


def outline(rgba, colour, inked):
    """One pixel round everything that has no outline yet, where nothing is."""
    filled = rgba[..., 3] > 0
    solid = filled & ~inked
    near = np.zeros_like(solid)
    near[1:] |= solid[:-1]
    near[:-1] |= solid[1:]
    near[:, 1:] |= solid[:, :-1]
    near[:, :-1] |= solid[:, 1:]
    out = rgba.copy()
    out[near & ~filled] = (*colour, 255)
    return out
