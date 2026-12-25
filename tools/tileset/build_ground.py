"""Builds the layered ground sheets: assets/tilesets/ground/<set>/*.png.

Run from the repo root:  python3 tools/tileset/build_ground.py [--set village] [--preview]

The game paints a map's ground once, at load, from these files (`src/world/map/ground.rs`):

- Fills (`dirt`, `grass`, `mud`, `stone`, `silt`, `water0..3`): pictures that wrap. They are
  sampled by map position, so nothing in them is ever cut at a tile line.
- Edge sheets (`grass_edge`, `mud_edge`, `stone_edge`, `shore_edge`, `depth_edge`): 32x32
  tiles of 32px, one piece per shape a border can take through a dual-grid tile.
- `keys.png`: one pixel per fill, in the order of FILLS, then the colours of river glints and cart ruts. An edge-sheet pixel of a key colour
  means "show that fill here"; any other opaque pixel is painted as drawn. Because a key is
  the fill's own main colour, the sheets also read as ordinary tiles in an image editor, and
  a sheet with no key pixels at all still works.

Edge pieces. A dual-grid tile sits where four cells meet. Its border shape enters and leaves
through two tile sides, and each of these crossings is in one of nine states that both
tiles sharing the side work out alone: how the border curls on the far side (3) and a seeded
offset (3). So a sheet holds 12 corner masks x 9 x 9 pieces plus the 2 saddles, and diagonals
come out as slanted curves instead of steps. `piece_index` has the order.

Every set shares the same shapes: sheets are drawn as (ramp, step) roles and coloured last.
Only the marks on the grass differ, see OWN_FILLS.

Stone is drawn over the grass, and its gaps are clear, so turf shows between the slabs.
"""
import argparse
import os
import sys

import numpy as np
from PIL import Image
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "art"))
from palette import SETS  # noqa: E402

T = 32
PAD = 12
SHEET = 32  # tiles per sheet side
OUT = os.path.join(HERE, "..", "..", "assets", "tilesets", "ground")

# --- roles --------------------------------------------------------------------------------
# A role is one number standing for (ramp, step); 0 is transparent.

RAMPS = list(SETS["village"])
ROLES = [None] + [(ramp, step) for ramp in RAMPS for step in range(len(SETS["village"][ramp]))]
ROLE_OF = {role: index for index, role in enumerate(ROLES) if role}


def role(ramp, step):
    return ROLE_OF[(ramp, step)]


def ramp_roles(*pairs):
    """Roles for ("ramp", first, last) runs, darkest first."""
    return np.array([role(name, i) for name, first, last in pairs for i in range(first, last + 1)])


FILLS = ["dirt", "grass", "mud", "stone", "silt", "water0", "water1", "water2", "water3", "pit"]
KEY = {
    "dirt": role("dirt", 5),
    "grass": role("grass", 3),
    "mud": role("mud", 2),
    "stone": role("stone", 3),
    "silt": role("silt", 6),
    "water0": role("water", 8),
    "water1": role("water", 5),
    "water2": role("water", 3),
    "water3": role("water", 1),
    "pit": role("rift", 0),
}

# Fills a set draws in its own way; everything else is one drawing in each set's colours.
OWN_FILLS = {"moor": {"grass": "grass_rough"}, "moor_olive": {"grass": "grass_rough"},
             "ash": {"grass": "grass_ash"}}
SHIPPED = ("village", "moor", "ash")

# --- wrapping noise -----------------------------------------------------------------------


def value_noise(rng, size, cells):
    """Smooth noise in -1..1 on a size x size picture that wraps."""
    grid = rng.random((cells, cells)) * 2 - 1
    pos = (np.arange(size) + 0.5) / size * cells
    low = np.floor(pos).astype(int)
    frac = pos - low
    frac = frac * frac * (3 - 2 * frac)
    low, high = low % cells, (low + 1) % cells
    rows = grid[low] * (1 - frac)[:, None] + grid[high] * frac[:, None]
    return rows[:, low] * (1 - frac) + rows[:, high] * frac


def drifted(rng, field, reach):
    """Bends a wrapping field by two others, which hides the noise lattice's rows and columns."""
    size = field.shape[0]
    yy, xx = np.mgrid[0:size, 0:size]
    dy = (value_noise(rng, size, 5) * reach).astype(int)
    dx = (value_noise(rng, size, 5) * reach).astype(int)
    return field[(yy + dy) % size, (xx + dx) % size]


def fractal(rng, size, cells, octaves=3, gain=0.5):
    total, weight, norm = 0, 1.0, 0
    for _ in range(octaves):
        total = total + value_noise(rng, size, cells) * weight
        norm += weight
        weight *= gain
        cells *= 2
    return total / norm


def voronoi(rng, size, spacing, stretch=1.0, jitter=0.9):
    """Nearest and second-nearest seed of a wrapping jittered grid: (id, d1, d2, sy, sx)."""
    n = max(1, round(size / spacing))
    step = size / n
    cy, cx = np.mgrid[0:n, 0:n]
    sy = (cy + 0.5 + (rng.random((n, n)) - 0.5) * jitter) * step
    sx = (cx + 0.5 + (rng.random((n, n)) - 0.5) * jitter) * step
    yy, xx = np.mgrid[0:size, 0:size] + 0.5
    gy, gx = (yy / step).astype(int), (xx / step).astype(int)
    d1 = np.full((size, size), 1e9)
    d2 = d1.copy()
    owner = np.zeros((size, size), int)
    for oy in range(-2, 3):
        for ox in range(-2, 3):
            ny, nx = (gy + oy) % n, (gx + ox) % n
            dy = (sy[ny, nx] - yy + size / 2) % size - size / 2
            dx = (sx[ny, nx] - xx + size / 2) % size - size / 2
            d = np.hypot(dy * stretch, dx)
            ident = ny * n + nx
            nearer = d < d1
            d2 = np.where(nearer, d1, np.minimum(d2, d))
            owner = np.where(nearer, ident, owner)
            d1 = np.where(nearer, d, d1)
    return owner, d1, d2, sy.ravel(), sx.ravel()


def mosaic(rng, field, spacing):
    """Resamples a field at Voronoi seeds, which gives the ragged flat patches of the mock."""
    size = field.shape[0]
    owner, _, _, sy, sx = voronoi(rng, size, spacing)
    return field[sy.astype(int) % size, sx.astype(int) % size][owner]


def bands(field, roles, spread=1.0):
    """Quantises a -1..1 field to a run of roles, by rank so every step keeps its share."""
    order = np.argsort(np.argsort(field.ravel(), kind="stable")).reshape(field.shape)
    level = order / field.size  # 0..1, flat histogram
    level = 0.5 + (level - 0.5) * spread
    return roles[np.clip((level * len(roles)).astype(int), 0, len(roles) - 1)]


def despeckle(picture, size=3):
    """Drops specks with a wrapping majority vote."""
    values = np.unique(picture)
    votes = [ndimage.uniform_filter((picture == v).astype(float), size, mode="wrap")
             for v in values]
    return values[np.argmax(votes, axis=0)]


def stamp(picture, y, x, rows):
    """Paints ((dy, dx, role), ...) with wrap."""
    size = picture.shape[0]
    for dy, dx, value in rows:
        picture[(y + dy) % size, (x + dx) % size] = value


def drift_points(rng, size, count, cells, cutoff):
    """Random points kept only where smooth noise is high, so marks gather in drifts."""
    field = fractal(rng, size, cells, 2)
    field = field / np.abs(field).max()
    points = []
    while len(points) < count:
        y, x = rng.integers(0, size, 2)
        if field[y, x] > cutoff + rng.random() * 0.4:
            points.append((int(y), int(x)))
    return points


# --- fills --------------------------------------------------------------------------------


def grass_fill(rng, size=512, rough=False):
    g = ramp_roles(("grass", 0, 6))
    tone = drifted(rng, fractal(rng, size, 6, 4, 0.6), 60)
    picture = despeckle(bands(mosaic(rng, tone, 7), g[[1, 2, 2, 3, 3, 3, 4, 4, 5]], 0.98), 5)
    # Broad patches of darker sward.
    sward = mosaic(rng, drifted(rng, fractal(rng, size, 3, 4, 0.5), 40), 8)
    picture = np.where((sward > np.quantile(sward, 0.72)) & (picture > g[0]), picture - 1, picture)
    # A few faint lobes one step up, like light falling between clouds.
    glow = mosaic(rng, fractal(rng, size, 9, 2), 6)
    picture = np.where((glow > 0.55) & (picture < g[5]), picture + 1, picture)
    dark, mid = role("tuft", 1), role("tuft", 2)
    tufts = [
        [(0, 0, mid), (0, 2, dark), (0, 4, mid), (1, 1, dark), (1, 2, dark), (1, 3, dark)],
        [(0, 1, dark), (1, 0, dark), (1, 1, mid), (1, 2, dark)],
        [(0, 0, dark), (1, 1, dark), (0, 2, mid), (1, 0, mid)],
        [(0, 0, dark), (1, 0, dark)],
        [(0, 0, mid), (1, 0, dark), (1, 1, mid)],
        [(-1, 2, dark), (0, 0, mid), (0, 2, dark), (0, 4, mid), (1, 1, mid), (1, 2, dark),
         (1, 3, mid)],
        [(0, 0, g[0]), (0, 1, g[0]), (1, 1, g[1])],
    ]
    for y, x in drift_points(rng, size, 640, 8, -0.15):
        stamp(picture, y, x, tufts[rng.integers(len(tufts))])
    for y, x in drift_points(rng, size, 260, 9, 0.0):  # single blades catching the light
        stamp(picture, y, x, [(0, 0, g[6]), (-1, 0, g[6]), (1, 0, g[0])] if rng.random() < 0.5
              else [(0, 0, g[0]), (0, 1, g[0])])
    if rough:
        rough_grass(rng, picture, g)
    f = ramp_roles(("flower", 0, 2))
    for y, x in drift_points(rng, size, 220, 9, 0.05):
        stamp(picture, y, x, [(0, 0, f[0]), (0, 2, f[1]), (1, 1, f[2] if rng.random() < .3 else f[1])]
              if rng.random() < 0.5 else [(0, 0, f[1]), (1, 1, f[0])])
    return picture


def rough_grass(rng, picture, g):
    """What the open moor has over village turf: more tussocks, dry blades, field stones."""
    size = picture.shape[0]
    t, f, s = (ramp_roles((name, 0, last)) for name, last in (("tuft", 2), ("flower", 2), ("stone", 7)))
    for y, x in drift_points(rng, size, 90, 8, 0.05):  # tussocks: a fan of blades, dark foot
        width = int(rng.integers(3, 8))
        rows = [(1, i, t[0]) for i in range(1, width - 1)]
        for i in range(width):
            tall = int(rng.integers(1, 4)) if 0 < i < width - 1 else 1
            rows += [(-j, i, t[2] if j else t[1]) for j in range(tall)]
        stamp(picture, y, x, rows)
    for y, x in drift_points(rng, size, 110, 10, 0.05):  # dry blades, all bent downwind
        length = int(rng.integers(2, 4))
        stamp(picture, y, x, [(-i, i // 2, f[1] if i else f[0]) for i in range(length)])
    for y, x in drift_points(rng, size, 14, 7, 0.1):  # field stones
        wide = int(rng.integers(2, 6))
        stamp(picture, y, x, [(0, i, s[5]) for i in range(1, wide)]
              + [(1, i, s[4]) for i in range(wide + 1)]
              + [(2, i, s[2]) for i in range(1, wide + 1)]
              + [(3, i, t[0]) for i in range(1, wide + 2)])


def ash_fill(rng, size=512):
    """Settled ash: flat pale tones in wide drifts, hard-edged darker patches of every size."""
    g = ramp_roles(("grass", 0, 6))
    tone = drifted(rng, fractal(rng, size, 5, 3, 0.5), 50)
    picture = despeckle(bands(mosaic(rng, tone, 8), g[[2, 2, 3, 3, 3, 3, 4, 4, 5]]), 5)
    # Whole stretches where the wind took the pale top off, down to the darker layer.
    bare = mosaic(rng, drifted(rng, fractal(rng, size, 4, 4, 0.55), 40), 5)
    picture = np.where(bare > np.quantile(bare, 0.80), g[1], picture)
    picture = np.where(bare > np.quantile(bare, 0.92), g[0], picture)
    for cells, share, step in ((14, 0.94, 0), (26, 0.93, 1), (34, 0.95, 0), (20, 0.95, 5)):
        patch = mosaic(rng, drifted(rng, fractal(rng, size, cells, 3, 0.45), 40), 3)
        picture = np.where(patch > np.quantile(patch, share), g[step], picture)
    picture = despeckle(picture, 3)
    t, f = ramp_roles(("tuft", 0, 2)), ramp_roles(("flower", 0, 2))
    for y, x in drift_points(rng, size, 130, 8, -0.1):  # flecks and scratches
        stamp(picture, y, x, [[(0, 0, g[0]), (0, 2, g[0]), (1, 1, g[0]), (1, 3, g[0])],
                              [(0, 0, g[1]), (0, 1, g[1]), (1, 1, g[1])],
                              [(-i, i, g[5]) for i in range(int(rng.integers(3, 7)))],
                              [(0, 0, f[2])]][rng.integers(4)])
    for y, x in drift_points(rng, size, 16, 6, 0.1):  # what is left of the green
        for _ in range(int(rng.integers(1, 4))):
            cy, cx = rng.integers(-5, 6, 2)
            r, lean = rng.uniform(1.2, 3.2), rng.uniform(-0.8, 0.8)
            stamp(picture, y + cy, x + cx,
                  [(dy, dx, t[1 + (rng.random() < 0.1)]) for dy in range(-4, 5)
                   for dx in range(-4, 5) if np.hypot(dy + lean * dx, dx * 0.8) < r])
    return picture


def splotch_mask(rng, size=512):
    """How early ash takes each spot, as rank 0..255: a share `a` of the picture is below `a`.
    Splotches of every size, with ragged little edges."""
    field = (fractal(rng, size, 13, 2, 0.5) * 0.55 + fractal(rng, size, 40, 2, 0.5)
             + fractal(rng, size, 75, 1) * 0.5)
    field = drifted(rng, field, 14)
    field = mosaic(rng, field, 2.2)
    order = np.argsort(np.argsort(field.ravel(), kind="stable")).reshape(field.shape)
    return (order * 256 // order.size).astype(np.uint8)


def dirt_fill(rng, size=512):
    d = ramp_roles(("dirt", 0, 8))
    tone = drifted(rng, fractal(rng, size, 5, 4, 0.6), 60)
    picture = despeckle(bands(mosaic(rng, tone, 8), d[[2, 3, 3, 4, 4, 5, 5, 5, 6, 6, 7]], 0.98), 5)
    # Patches that turn in hue, not only in light: the cool loam between the red earth.
    loam = mosaic(rng, fractal(rng, size, 6, 3), 8)
    cool = ramp_roles(("loam", 0, 2))
    lift = np.clip((picture - d[2]) // 2, 0, 2)
    picture = np.where(loam > 0.58, cool[lift], picture)
    picture = despeckle(picture, 5)
    for y, x in drift_points(rng, size, 260, 9, -0.1):  # dents
        stamp(picture, y, x, [[(0, 0, d[1]), (0, 1, d[1]), (1, 1, d[2])], [(0, 0, d[1])],
                              [(0, 0, d[1]), (1, 1, d[1]), (0, 2, d[2])],
                              [(0, 0, d[0]), (0, 1, d[1]), (0, 2, d[1]), (1, 1, d[1])]]
              [rng.integers(4)])
    s = ramp_roles(("straw", 0, 2))
    for y, x in drift_points(rng, size, 40, 8, 0.1):  # straw and chips, leaning one way
        length = int(rng.integers(3, 9))
        line = [(-(i // 2), i, d[8] if i % 3 else s[0]) for i in range(length)]
        stamp(picture, y, x, line + [(0, 0, s[1]), (-(length // 2), length, s[2])])
    for y, x in drift_points(rng, size, 90, 8, 0.0):  # pebbles
        stamp(picture, y, x, [(0, 0, cool[2]), (0, 1, d[8]), (1, 0, d[1]), (1, 1, d[1])]
              if rng.random() < 0.6 else [(0, 0, s[0])])
    return picture


def mud_fill(rng, size=256):
    m = ramp_roles(("mud", 0, 5))
    tone = fractal(rng, size, 5, 3, 0.55)
    picture = despeckle(bands(mosaic(rng, tone, 7), m[1:4], 0.95), 5)
    # Standing water: a few flat pools, lit along their far lip.
    pool = fractal(rng, size, 7, 2, 0.4)
    wet = pool > np.quantile(pool, 0.94)
    picture = np.where(ndimage.binary_dilation(wet, iterations=2), m[1], picture)
    picture = np.where(wet, m[0], picture)
    lip = wet & ~np.roll(wet, 1, 0)
    glint = mosaic(rng, fractal(rng, size, 20, 1), 5) > 0
    picture = np.where(np.roll(lip, 1, 0) & glint, m[4], picture)
    for y, x in drift_points(rng, size, 70, 6, -0.1):  # hoof and boot prints
        stamp(picture, y, x, [(0, 0, m[0]), (0, 1, m[0]), (0, 2, m[1]), (1, 0, m[1]), (1, 1, m[3])])
    for y, x in drift_points(rng, size, 40, 6, -0.1):
        stamp(picture, y, x, [(0, i, m[3]) for i in range(int(rng.integers(2, 5)))])
    return picture


def slab(canvas, inside, tones):
    """Shades slabs: lit along the top, a dark broken face along the bottom."""
    s = ramp_roles(("stone", 0, 7))
    top = inside & ~np.roll(inside, 1, 0)
    bottom = inside & ~np.roll(inside, -1, 0)
    right = inside & ~np.roll(inside, -1, 1)
    canvas = np.where(inside, s[tones], canvas)
    canvas = np.where(top, s[np.clip(tones + 1, 0, 7)], canvas)
    canvas = np.where(right, s[np.clip(tones - 1, 0, 7)], canvas)
    canvas = np.where(bottom, s[1], canvas)
    under = np.roll(inside, 1, 0) & ~inside
    return np.where(under, s[0], canvas)


def stone_fill(rng, size=256):
    """Weathered slabs breaking through the turf. The gaps are clear: whatever land lies
    around the outcrop grows up between them."""
    # Uneven slabs: every seed gets a size, so big plates sit among rubble.
    owner, d1, d2, _, _ = voronoi(rng, size, 24, 1.45, 1.0)
    small, s1, s2, _, _ = voronoi(rng, size, 11, 1.35, 1.0)
    split = (rng.random(owner.max() + 1) < 0.4)[owner]
    gap = np.where(split, np.minimum(d2 - d1, s2 - s1), d2 - d1)
    owner = np.where(split, owner.max() + 1 + small, owner)
    count = owner.max() + 1
    # Gaps run from hairline to a hand's width, and whole slabs have sunk out of sight.
    sunk = fractal(rng, size, 6, 3)
    wear = 1.4 + np.clip(sunk + 0.35, 0, 1) * 5 + mosaic(rng, fractal(rng, size, 24, 1), 4) * 0.9
    lost = rng.random(count) < 0.08
    inside = (gap > wear) & ~lost[owner] & (sunk < 0.6)
    inside = ndimage.binary_opening(np.pad(inside, 4, mode="wrap"), iterations=1)[4:-4, 4:-4]
    tone = rng.integers(3, 6, count)[owner]
    grain = mosaic(rng, fractal(rng, size, 14, 2), 5)
    tone = np.clip(tone + (grain > 0.4).astype(int) - (grain < -0.4), 2, 6)
    picture = slab(np.zeros((size, size), int), inside, tone)
    s, moss = ramp_roles(("stone", 0, 7)), ramp_roles(("tuft", 0, 2))
    dirt = ramp_roles(("dirt", 0, 8))
    # Earth in the narrow gaps; the wide ones stay open to the turf.
    near = ndimage.binary_dilation(np.pad(inside, 4, mode="wrap"), iterations=1)[4:-4, 4:-4]
    picture = np.where((picture == 0) & near & (grain > -0.1), dirt[2], picture)

    def mark(y, x, rows):
        if all(inside[(y + dy) % size, (x + dx) % size] for dy, dx, _ in rows):
            stamp(picture, y, x, rows)

    for y, x in drift_points(rng, size, 90, 6, -0.2):  # chips and hairline cracks
        length, slope = int(rng.integers(3, 8)), rng.choice([-1, 1])
        mark(y, x, [(slope * (i // 2), i, s[2]) for i in range(length)])
    for y, x in drift_points(rng, size, 90, 5, -0.1):  # lichen and moss
        mark(y, x, [(0, 0, moss[2]), (0, 1, moss[1]), (1, 1, moss[2])])
    return picture


def silt_fill(rng, size=256):
    s = ramp_roles(("silt", 0, 9))
    tone = fractal(rng, size, 6, 3, 0.55)
    picture = despeckle(bands(mosaic(rng, tone, 7), s[[4, 5, 6, 6, 7, 7]], 0.98), 5)
    for y, x in drift_points(rng, size, 260, 10, 0.1):  # raked hollows, lit on the far lip
        length = int(rng.integers(3, 8))
        stamp(picture, y, x, [(0, i, s[3]) for i in range(length)] + [(1, i + 1, s[8]) for i in range(length - 2)])
    for y, x in drift_points(rng, size, 1100, 9, 0.05):  # grit in drifts
        stamp(picture, y, x, [[(0, 0, s[8]), (0, 1, s[8]), (1, 0, s[4])], [(0, 0, s[9]), (1, 1, s[4])],
                              [(0, 0, s[4]), (0, 1, s[4])], [(0, 0, s[8])]][rng.integers(4)])
    for y, x in drift_points(rng, size, 170, 9, -0.3):  # twigs and cracks
        length = int(rng.integers(3, 9))
        slope = rng.choice([-1, 1])
        run = int(rng.integers(2, 4))
        stamp(picture, y, x, [(slope * (i // run), i, s[0] if i % 4 else s[1]) for i in range(length)])
    for y, x in drift_points(rng, size, 22, 6, -0.2):  # stones
        rows = [(0, 1, s[4]), (0, 2, s[4]), (0, 3, s[3]), (1, 0, s[3]), (1, 1, s[8]), (1, 2, s[4]),
                (1, 3, s[2]), (1, 4, s[1]), (2, 0, s[1]), (2, 1, s[2]), (2, 2, s[1]), (2, 3, s[0]),
                (2, 4, s[0]), (3, 1, s[0]), (3, 2, s[0]), (3, 3, s[0])]
        stamp(picture, y, x, rows)
    return picture


def water_fill(rng, first, last, size=256):
    w = ramp_roles(("water", first, last))
    tone = fractal(rng, size, 4, 3, 0.55)
    # Wider than tall: water patches lie along the river.
    tone = np.array(Image.fromarray(tone.astype(np.float32)).resize((size, size // 2)))
    tone = np.concatenate([tone, np.roll(tone, size // 3, 1)])
    blend = np.linspace(0, 1, 24)[:, None]
    for seam in (0, size // 2):
        rows = [(seam + i - 12) % size for i in range(24)]
        a, b = tone[rows[0]], tone[rows[-1]]
        tone[rows] = a * (1 - blend) + b * blend
    return despeckle(bands(mosaic(rng, tone, 8), w, 1.0), 5)


# --- border shapes ------------------------------------------------------------------------
# Corners in bit order: north-west 1, north-east 2, south-west 4, south-east 8 (image space:
# y down). A set bit means the corner cell holds the layer's terrain.

CORNER = {1: (0, 0), 2: (T, 0), 4: (0, T), 8: (T, T)}
# side: (corner a, corner b, neighbour corner past a on my side, past b on my side, outward)
SIDES = {
    "N": (1, 2, 4, 8, (0, -1)),
    "W": (1, 4, 2, 8, (-1, 0)),
    "E": (2, 8, 1, 4, (1, 0)),
    "S": (4, 8, 1, 2, (0, 1)),
}
SIDE_ORDER = "NWES"
OPPOSITE = {1: 8, 2: 4, 4: 2, 8: 1}
MASKS = [1, 2, 3, 4, 5, 7, 8, 10, 11, 12, 13, 14]
STRAIGHT = [3, 5, 10, 12]
SADDLES = [6, 9]
SHIFT = 6  # px a crossing moves toward the side the border curls to
JITTER = 5  # px of the seeded offset


def crossed_sides(mask):
    return [s for s in SIDE_ORDER
            if bool(mask & SIDES[s][0]) != bool(mask & SIDES[s][1])]


def curl(inside_far, outside_far):
    """How a border bends past a side: -1 round its own cell, 0 straight, +1 the other way."""
    return int(inside_far) + int(outside_far) - 1


def my_curl(mask, side):
    a, b, past_a, past_b, _ = SIDES[side]
    if not mask & a:
        past_a, past_b = past_b, past_a
    return curl(bool(mask & past_a), bool(mask & past_b))


def piece_index(mask, states):
    """Sheet slot of a piece; `states` holds one (far curl + 1) * 3 + offset per crossing."""
    if mask in SADDLES:
        return 972 + SADDLES.index(mask)
    return MASKS.index(mask) * 81 + states[0] * 9 + states[1]


def straight_alt_index(mask, states):
    """Second drawing of the commonest pieces: straight borders with no curl at either end."""
    return 974 + STRAIGHT.index(mask) * 9 + (states[0] % 3) * 3 + states[1] % 3


class Crossing:
    """Where and at what slope a border passes a tile side."""

    def __init__(self, mask, side, state, saddle=False):
        a, b, _, _, out = SIDES[side]
        inside, outside = (a, b) if mask & a else (b, a)
        start, end = np.array(CORNER[inside], float), np.array(CORNER[outside], float)
        self.toward = (end - start) / T  # from the terrain to the open side
        self.out = np.array(out, float)
        near = 0 if saddle else my_curl(mask, side)
        far, self.offset = (0, 1) if saddle else (state // 3 - 1, state % 3)
        total = near + far
        self.shift = SHIFT * total if abs(total) == 1 else 0
        self.slope = 0 if saddle else (far - near) / 2
        self.middle = (start + end) / 2

    def point(self, offset):
        return self.middle + self.toward * offset

    def heading(self):
        """Unit direction of the border as it leaves the tile."""
        way = self.out + self.toward * self.slope
        return way / np.hypot(*way)


YY, XX = np.mgrid[-PAD:T + PAD, -PAD:T + PAD] + 0.5


def curve(first, first_offset, last, last_offset):
    """Smooth border from one crossing to another, running straight on past both."""
    p0, p1 = first.point(first_offset), last.point(last_offset)
    span = np.hypot(*(p1 - p0))
    m0, m1 = -first.heading() * span * 1.15, last.heading() * span * 1.15
    t = np.linspace(0, 1, 60)[:, None]
    line = ((2 * t**3 - 3 * t**2 + 1) * p0 + (t**3 - 2 * t**2 + t) * m0
            + (-2 * t**3 + 3 * t**2) * p1 + (t**3 - t**2) * m1)
    tail = np.linspace(PAD * 1.6, 0.4, 24)[:, None]
    return np.concatenate([p0 + first.heading() * tail, line, p1 + last.heading() * tail[::-1]])


def signed_distance(line, inside_point):
    """Distance to `line`, positive on the side of `inside_point`, and the nearest index."""
    points = np.stack([XX, YY], -1)
    delta = points[:, :, None, :] - line[None, None]
    dist2 = (delta**2).sum(-1)
    near = dist2.argmin(-1)
    tangent = np.gradient(line, axis=0)
    at = np.take_along_axis(delta, near[..., None, None], 2)[:, :, 0]
    tan = tangent[near]
    cross = tan[..., 0] * at[..., 1] - tan[..., 1] * at[..., 0]
    dist = np.sqrt(dist2.min(-1))
    d0 = np.array(inside_point, float) - line
    i = (d0**2).sum(-1).argmin()
    flip = np.sign(tangent[i, 0] * d0[i, 1] - tangent[i, 1] * d0[i, 0])
    return dist * np.where(np.sign(cross) == flip, 1, -1), near


def window(margin=7.0):
    """1 in the middle of the tile, 0 at its sides and beyond."""
    edge = np.minimum(np.minimum(XX, T - XX), np.minimum(YY, T - YY))
    return np.clip(edge / margin, 0, 1)


WINDOW = window()
_shared = np.random.default_rng(77)
# Repeats every 32px, so it may touch tile sides; everything else is faded out by WINDOW.
SHARED_FINE = np.pad(fractal(_shared, T, 6, 2), PAD, mode="wrap")
SHARED_SOFT = np.pad(fractal(_shared, T, 3, 2), PAD, mode="wrap")


def own_noise(rng, cells):
    size = T + 2 * PAD
    return fractal(rng, size, cells, 2)


def shifted(mask, dy, dx):
    """`mask` moved by (dy, dx) without wrapping (the pad keeps the edge honest)."""
    return ndimage.shift(mask.astype(np.uint8), (dy, dx), order=0, mode="nearest").astype(bool)


# --- piece painters -----------------------------------------------------------------------
# A painter gets the crossings and an inside point per border line, and returns a role canvas.


def leafy_mask(rng, line, dist, near):
    """Grass cover: rounded leaf lobes where the edge hangs down or sideways over the dirt,
    thin upright blades where the grass grows up in front of it."""
    tangent = np.gradient(line, axis=0)
    normal = np.stack([tangent[:, 1], -tangent[:, 0]], -1)
    normal /= np.linalg.norm(normal, axis=1)[:, None]
    # Point the normal out of the grass.
    mid = len(line) // 2
    probe = line[mid] + normal[mid] * 3
    iy, ix = int(probe[1] + PAD), int(probe[0] + PAD)
    if dist[np.clip(iy, 0, T + 2 * PAD - 1), np.clip(ix, 0, T + 2 * PAD - 1)] > 0:
        normal = -normal
    wobble = (own_noise(rng, 3) * 5.0 + own_noise(rng, 5) * 5.0) * WINDOW + SHARED_FINE * 1.2
    mask = dist + wobble > 0.8

    # Lobes: discs strung along the border. One of fixed size sits on each crossing, so both
    # tiles draw the same half; the rest stay clear of the tile sides.
    arc = np.r_[0, np.cumsum(np.hypot(*np.diff(line, axis=0).T))]
    start, end = arc[24], arc[-25]
    spots = [(start, 3.6, 0.2), (end, 3.6, 0.2)]
    s = start + rng.uniform(5, 7.5)
    while s < end - 5:
        r = rng.choice([2.6, 3.2, 3.9, 4.7, 5.6], p=[.15, .25, .3, .2, .1])
        spots.append((s, r, rng.uniform(0.0, 0.8)))
        s += r * rng.uniform(1.4, 2.6)
    for s, r, push in spots:
        i = int(np.searchsorted(arc, s).clip(0, len(line) - 1))
        n = normal[i]
        if n[1] < -0.55:
            continue
        inner = s in (start, end)
        c = line[i] + n * r * push
        if not inner:
            room = min(c[0], T - c[0], c[1], T - c[1])
            if room < 1.5:
                continue
            r = min(r, room - 0.5)
        # Leaves droop: a little longer down than wide.
        for back in (0.0, 0.5, 1.0) if not inner else (0.0,):  # a stem, so no leaf floats free
            sx, sy = c - n * r * push * back - n * 1.5 * back
            mask |= np.hypot(XX - sx, (YY - sy) / 1.12) < r * (1 - 0.12 * back)

    # A thin slit between lobes reads as a comb, so close it.
    hanging = normal[near][..., 1] > -0.3
    for left, right in ((1, 1), (1, 2), (2, 1), (2, 2)):
        mask |= hanging & shifted(mask, 0, left) & shifted(mask, 0, -right)

    # Close pinholes the lobes left behind them.
    open_ground, count = ndimage.label(~mask)
    for index in range(1, count + 1):
        hole = open_ground == index
        if hole.sum() < 60 and not (hole & (WINDOW == 0)).any():
            mask |= hole
    patches, count = ndimage.label(mask)
    for index in range(1, count + 1):
        patch = patches == index
        if patch.sum() < 60 and not (patch & (WINDOW == 0)).any():
            mask &= ~patch

    # Blades: columns that stand up from every edge with open ground above it.
    top = mask & ~shifted(mask, 1, 0)
    ys, xs = np.nonzero(top)
    grown = mask.copy()
    pattern = np.random.default_rng(5).integers(0, 4, 32)  # by map column: agrees across tiles
    for y, x in zip(ys, xs):
        up = normal[near[y, x]][1]
        if up > -0.3:
            continue
        column = (x - PAD) % T
        tall = [0, 1, 1, 3][pattern[column]]
        if WINDOW[y, x] > 0.3 and rng.random() < 0.55:
            tall = int(rng.choice([0, 1, 2, 3, 4, 5], p=[.24, .22, .2, .17, .11, .06]))
        grown[max(0, y - tall):y, x] = True
    return grown


def grass_piece(rng, crossings, inside_points):
    canvas = np.zeros_like(XX, int)
    cover = np.zeros_like(XX, bool)
    for (first, last), inside in zip(crossings, inside_points):
        line = curve(first, first.shift + (first.offset - 1) * JITTER,
                     last, last.shift + (last.offset - 1) * JITTER)
        dist, near = signed_distance(line, inside)
        cover |= leafy_mask(rng, line, dist, near)
    dirt = ramp_roles(("dirt", 0, 8))
    canvas[shifted(cover, 2, 1) | shifted(cover, 1, 1)] = dirt[1]
    canvas[shifted(cover, 1, 0)] = dirt[0]
    canvas[cover] = KEY["grass"]
    above_open = cover & ~shifted(cover, 1, 0)
    below_open = cover & ~shifted(cover, -1, 0)
    canvas[below_open] = role("grass", 0)
    canvas[above_open] = role("grass", 6)
    return canvas


def mud_piece(rng, crossings, inside_points):
    canvas = np.zeros_like(XX, int)
    dist = np.full_like(XX, -99)
    for (first, last), inside in zip(crossings, inside_points):
        line = curve(first, first.shift + (first.offset - 1) * JITTER,
                     last, last.shift + (last.offset - 1) * JITTER)
        dist = np.maximum(dist, signed_distance(line, inside)[0])
    field = dist + own_noise(rng, 5) * 7 * WINDOW + SHARED_SOFT * 2
    cover = field > 0
    dirt, mud = ramp_roles(("dirt", 0, 8)), ramp_roles(("mud", 0, 5))
    canvas[(field > -2.6)] = dirt[2]  # damp earth round it
    canvas[cover] = KEY["mud"]
    canvas[cover & (field < 1.6)] = mud[3]
    canvas[cover & ~shifted(cover, 1, 0)] = mud[0]
    canvas[cover & ~shifted(cover, 0, 1)] = mud[1]
    # Loose clods thrown out past the edge, clear of the tile sides.
    for _ in range(5):
        y, x = rng.integers(4, T - 5, 2) + PAD
        if -8 < field[y, x] < -3:
            canvas[y:y + 2, x:x + 3] = mud[3]
            canvas[y + 1, x + 1:x + 3] = mud[1]
    return canvas


def loose_stone(rng, canvas, cy, cx, radius, tone):
    """One whole slab: a lopsided polygon, wider than tall."""
    angles = np.linspace(0, 2 * np.pi, 7)[:-1] + rng.uniform(-0.35, 0.35, 6)
    reach = radius * rng.uniform(0.75, 1.15, 6)
    dy, dx = YY - cy, XX - cx
    inside = np.ones_like(XX, bool)
    for angle, r in zip(angles, reach):
        inside &= dx * np.cos(angle) + dy * 1.4 * np.sin(angle) < r
    shaded = slab(canvas, inside, np.full(XX.shape, tone))
    return np.where(inside | np.roll(inside, 1, 0), shaded, canvas)


def stone_piece(rng, crossings, inside_points):
    canvas = np.zeros_like(XX, int)
    dist = np.full_like(XX, -99)
    for (first, last), inside in zip(crossings, inside_points):
        line = curve(first, first.shift + (first.offset - 1) * JITTER,
                     last, last.shift + (last.offset - 1) * JITTER)
        dist = np.maximum(dist, signed_distance(line, inside)[0])
    # The outcrop proper stops short of the border, broken in flat facets.
    owner, _, _, _, _ = voronoi(rng, T + 2 * PAD, 8)
    jag = (rng.random(owner.max() + 1) * 2 - 1)[owner] * WINDOW
    cover = dist + jag * 8 > 5
    canvas[cover] = KEY["stone"]
    # Past it lie slabs of their own, thinning out into the turf.
    placed = []
    for _ in range(60):
        cy, cx = rng.uniform(4, T - 4, 2)
        at = dist[int(cy) + PAD, int(cx) + PAD]
        if not -11 < at < 5:
            continue
        radius = rng.uniform(2.2, 6.0) if at > -3 else rng.uniform(1.6, 3.4)
        radius = min(radius, cy, T - cy, cx, T - cx)
        if radius < 1.6 or any(np.hypot(cy - y, (cx - x) * 0.8) < radius + r + 0.6
                               for y, x, r in placed):
            continue
        if rng.random() < 0.25 + max(0, -at) * 0.05:
            continue
        placed.append((cy, cx, radius))
        canvas = loose_stone(rng, canvas, cy, cx, radius, int(rng.integers(3, 6)))
    return canvas


# Shore: the beach is a band between two border lines, the waterline and where grass starts.
# Per offset state (undercut bank, narrow beach, wide beach): px the waterline sits past the
# cell border, which makes room for a beach on the land side, and the width of the beach.
WATER_OUT = [2, 4, 6]
BEACH = [4, 14, 23]


def shore_offsets(crossing):
    water = crossing.shift * 0.8 + WATER_OUT[crossing.offset]
    land = max(water - BEACH[crossing.offset], -14)
    return water, land


def shore_piece(rng, crossings, inside_points):
    canvas = np.zeros_like(XX, int)
    d_water = np.full_like(XX, -99)
    d_grass = np.full_like(XX, -99)
    lift = np.zeros_like(XX)
    for (first, last), inside in zip(crossings, inside_points):
        (w0, g0), (w1, g1) = shore_offsets(first), shore_offsets(last)
        dw, _ = signed_distance(curve(first, w0, last, w1), inside)
        line = curve(first, g0, last, g1)
        dg, near = signed_distance(line, inside)
        # Which way the bank faces: > 0 when the grass lies above it on screen.
        tangent = np.gradient(line, axis=0)
        facing = np.abs(tangent[:, 0]) / np.hypot(*tangent.T)
        above = np.sign((inside[1] - line[near][..., 1])) * -1
        lift = np.where(dw > d_water, facing[near] * above, lift)
        d_water, d_grass = np.maximum(d_water, dw), np.maximum(d_grass, dg)
    d_water = d_water + own_noise(rng, 2) * 5.0 * WINDOW + SHARED_SOFT * 0.4
    band = d_water - d_grass  # beach width here, before the ragged edge
    beach = band > 7
    d_grass = d_grass + ((own_noise(rng, 3) * 9 + own_noise(rng, 8) * 5) * WINDOW + SHARED_FINE * 1.5) * np.clip((band - 4) / 8, 0, 1)
    d_grass = np.minimum(d_grass, d_water - 3.2)
    land = d_water > 0
    sand = land & (d_grass <= 0)

    # Grass below the beach grows up over it in blades.
    top = land & ~sand & shifted(sand, 1, 0)
    ys, xs = np.nonzero(top)
    pattern = np.random.default_rng(9).integers(0, 4, 32)
    for y, x in zip(ys, xs):
        if lift[y, x] > -0.3:
            continue
        tall = [0, 1, 2, 3][pattern[(x - PAD) % T]]
        if WINDOW[y, x] > 0.3 and rng.random() < 0.6:
            tall = int(rng.choice([0, 1, 2, 3, 4], p=[.25, .25, .22, .18, .1]))
        sand[max(0, y - tall):y, x] = False
    sand &= land

    silt, bank = ramp_roles(("silt", 0, 9)), ramp_roles(("bank", 0, 3))
    rough = own_noise(rng, 4) * WINDOW * 5.0 + SHARED_SOFT * 0.4
    canvas[sand] = KEY["silt"]
    canvas[sand & (d_water + rough < 6.0)] = silt[4]
    canvas[sand & (d_water + rough < 3.6)] = silt[2]
    canvas[sand & (d_water + rough < 1.8)] = silt[1]
    grass = land & ~sand
    canvas[sand & (shifted(grass, 1, 0) | shifted(grass, 1, 1))] = silt[3]
    canvas[sand & shifted(grass, 1, 0) & (own_noise(rng, 12) * WINDOW > 0.1)] = silt[1]
    # Undercut bank: bare earth under the turf, darkest at the water.
    under = sand & ~beach
    canvas[under] = bank[2]
    canvas[under & (d_water < 2.6)] = bank[1]
    canvas[under & (d_water < 1.3)] = bank[0]
    canvas[under & shifted(grass, 1, 0) & ((XX.astype(int) * 7 + YY.astype(int) * 3) % 5 < 2)] = bank[3]

    # Water: wet line, a second broken line, then the bed fading out.
    water = ~land
    depth = -d_water + own_noise(rng, 6) * 3 * WINDOW + SHARED_SOFT * 1.2
    canvas[water] = KEY["water0"]
    canvas[water & (depth < 13)] = role("water", 9)
    canvas[water & (depth < 8.5)] = role("shallow", 0)
    canvas[water & (depth < 5.5)] = role("shallow", 1)
    canvas[water & (depth < 2.6)] = role("shallow", 2)
    lap = own_noise(rng, 8)
    ring = np.abs(-d_water - (4.6 + SHARED_SOFT * 1.5 + lap * WINDOW * 3)) < 0.55
    canvas[water & ring & (own_noise(rng, 5) * WINDOW > 0.03)] = role("foam", 0)
    canvas[water & (-d_water <= 1.05)] = role("foam", 1)
    return canvas


def depth_piece(rng, crossings, inside_points):
    canvas = np.zeros_like(XX, int)
    dist = np.full_like(XX, -99)
    for (first, last), inside in zip(crossings, inside_points):
        line = curve(first, first.shift + (first.offset - 1) * JITTER,
                     last, last.shift + (last.offset - 1) * JITTER)
        dist = np.maximum(dist, signed_distance(line, inside)[0])
    size = T + 2 * PAD
    owner, _, _, _, _ = voronoi(rng, size, 6)
    jag = (rng.random(owner.max() + 1) * 2 - 1)[owner] * WINDOW
    canvas[dist + jag * 4 + own_noise(rng, 4) * 8 * WINDOW + SHARED_SOFT * 2 > 0] = KEY["water1"]
    return canvas


def torn_line(rng, count, reach):
    """One offset per column: sharp uneven teeth, flat stretches between them."""
    line = np.zeros(count)
    at = 0
    while at < count:
        wide = int(rng.integers(4, 11))
        peak = rng.uniform(0.35, 1.0) * reach * (rng.random() < 0.7)
        lean = rng.choice([0.08, 0.3, 0.7, 0.92])
        t = (np.arange(wide) + 0.5) / wide
        line[at:at + wide] = (np.minimum(t / lean, (1 - t) / (1 - lean)) * peak)[:count - at]
        at += wide
    return line


def pit_piece(rng, crossings, inside_points):
    canvas = np.zeros_like(XX, int)
    dist = np.full_like(XX, -99)
    ny = np.zeros_like(XX)
    for (first, last), inside in zip(crossings, inside_points):
        line = curve(first, first.shift + (first.offset - 1) * JITTER,
                     last, last.shift + (last.offset - 1) * JITTER)
        d, near = signed_distance(line, inside)
        tangent = np.gradient(line, axis=0)
        flat = np.abs(tangent[:, 0]) / np.hypot(*tangent.T)  # 1 where the rim runs level
        below = np.sign(inside[1] - line[near][..., 1])  # the hole lies below the rim
        ny = np.where(d > dist, flat[near] * below, ny)
        dist = np.maximum(dist, d)
    size = T + 2 * PAD
    # The far rim is torn upward in long slits; the near rim keeps short teeth.
    far, close = torn_line(rng, size, 12), torn_line(rng, size, 7)
    side = torn_line(rng, size, 8)
    reach = np.where(ny > 0.35, far[None, :], np.where(ny < -0.35, close[None, :], side[:, None]))
    hole = dist + (reach - 2 + own_noise(rng, 4) * 5) * WINDOW > 0
    parts, count = ndimage.label(hole)
    for index in range(1, count + 1):
        if (parts == index).sum() < 80 and not ((parts == index) & (WINDOW == 0)).any():
            hole &= parts != index
    lip = ndimage.binary_dilation(hole, iterations=1) & ~hole
    outer = ndimage.binary_dilation(hole, iterations=3) & ~hole & ~lip
    g, r = ramp_roles(("grass", 0, 6)), ramp_roles(("rift", 0, 6))
    canvas[outer] = g[2]
    canvas[outer & shifted(outer | lip, 0, 1) & shifted(outer | lip, 1, 0)] = g[1]
    canvas[lip] = g[6]
    canvas[shifted(hole, 1, 0) & lip] = g[0]  # under the near rim's own edge
    canvas[hole] = KEY["pit"]
    # Earth wall under the far rim, darker the deeper, in uneven columns.
    drop = np.zeros_like(XX, int)
    for y in range(1, size):
        drop[y] = np.where(hole[y], np.where(hole[y - 1], drop[y - 1] + 1, 1), 0)
    drop[0] = 99
    started = np.cumsum(~hole, axis=0) > 0
    column = np.repeat(rng.uniform(0.6, 1.6, size), rng.integers(2, 7, size))[:size]
    depth = drop / column[None, :]
    wall = hole & started & (drop > 0) & (ny > -0.2)
    for limit, step in ((10, 1), (7, 2), (4.4, 3), (1.9, 4)):
        canvas[wall & (depth < limit)] = r[step]
    # A few living blades cling to the wall.
    ys, xs = np.nonzero(wall & (drop > 2) & (drop < 9) & (WINDOW > 0.6))
    if len(ys) and rng.random() < 0.3:
        pick = rng.integers(len(ys))
        lean = rng.choice([-1, 1])
        for i in range(int(rng.integers(3, 8))):
            y, x = ys[pick] + i // 2 + i // 3, xs[pick] + lean * i
            if 0 <= y < size - 1 and 0 <= x < size - 1 and hole[y, x]:
                canvas[y, x] = r[6 if i % 3 else 5]
                canvas[y + 1, x] = r[5]
    return canvas


PAINTERS = {
    "grass_edge": (grass_piece, 11),
    "mud_edge": (mud_piece, 23),
    "stone_edge": (stone_piece, 37),
    "shore_edge": (shore_piece, 51),  # inside = land
    "depth_edge": (depth_piece, 67),
    "pit_edge": (pit_piece, 83),
}


def paint(painter, seed, mask, states, slot):
    """One 32x32 role tile."""
    rng = np.random.default_rng([seed, slot])
    if mask in SADDLES:
        # Two lone corners: each is cut off by its own border.
        corners = [bit for bit in (1, 2, 4, 8) if mask & bit]
        pairs, points = [], []
        for bit in corners:
            sides = [s for s in SIDE_ORDER if bit in SIDES[s][:2]]
            pairs.append([Crossing(mask, s, 1, saddle=True) for s in sides])
            points.append(CORNER[bit])
    else:
        sides = crossed_sides(mask)
        pairs = [[Crossing(mask, s, state) for s, state in zip(sides, states)]]
        bits = [bit for bit in (1, 2, 4, 8) if mask & bit]
        # A point well inside: the corner facing the gap when only one is open.
        points = [CORNER[OPPOSITE[15 - mask]] if len(bits) == 3 else CORNER[bits[0]]]
    return painter(rng, pairs, points)[PAD:PAD + T, PAD:PAD + T]


def edge_sheet(name):
    painter, seed = PAINTERS[name]
    sheet = np.zeros((SHEET * T, SHEET * T), int)

    def put(slot, tile):
        row, col = divmod(slot, SHEET)
        sheet[row * T:row * T + T, col * T:col * T + T] = tile

    for mask in MASKS:
        for s0 in range(9):
            for s1 in range(9):
                slot = piece_index(mask, (s0, s1))
                put(slot, paint(painter, seed, mask, (s0, s1), slot))
                if mask in STRAIGHT and s0 // 3 == 1 and s1 // 3 == 1:
                    slot = straight_alt_index(mask, (s0, s1))
                    put(slot, paint(painter, seed, mask, (s0, s1), slot))
    for mask in SADDLES:
        slot = piece_index(mask, None)
        put(slot, paint(painter, seed, mask, None, slot))
    return sheet


# --- output -------------------------------------------------------------------------------


def colour(picture, set_name):
    """Role picture to RGBA in one set's colours."""
    table = np.zeros((len(ROLES), 4), np.uint8)
    for index, entry in enumerate(ROLES):
        if entry:
            table[index] = (*SETS[set_name][entry[0]][entry[1]], 255)
    return table[picture]


def save(rgba, path):
    """Writes a PNG, palette-indexed (one entry transparent) so the files stay small."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    opaque = rgba[..., 3] > 0
    keys = (rgba[..., 0].astype(int) << 16) | (rgba[..., 1].astype(int) << 8) | rgba[..., 2]
    keys = np.where(opaque, keys, -1)
    values, index = np.unique(keys, return_inverse=True)
    image = Image.fromarray(index.reshape(keys.shape).astype(np.uint8), "P")
    flat = []
    for v in values:
        v = max(int(v), 0)
        flat += [v >> 16, (v >> 8) & 255, v & 255]
    image.putpalette(flat)
    extra = {"transparency": 0} if values[0] == -1 else {}
    image.save(path, optimize=True, **extra)


def roles():
    """Every sheet and fill as role pictures, shared by all sets."""
    rng = np.random.default_rng
    pictures = {
        "dirt": dirt_fill(rng(101)),
        "grass": grass_fill(rng(102)),
        "mud": mud_fill(rng(103)),
        "stone": stone_fill(rng(104)),
        "silt": silt_fill(rng(105)),
        "water0": water_fill(rng(106), 7, 8),
        "water1": water_fill(rng(107), 4, 6),
        "water2": water_fill(rng(108), 2, 3),
        "water3": water_fill(rng(109), 0, 1),
    }
    pictures["pit"] = np.full((T, T), KEY["pit"])
    pictures["grass_rough"] = grass_fill(rng(102), rough=True)
    pictures["grass_ash"] = ash_fill(rng(110))
    for name in PAINTERS:
        pictures[name] = edge_sheet(name)
    pictures["keys"] = np.array([[KEY[name] for name in FILLS] + [role("foam", 2), role("dirt", 1)]])
    return pictures


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--set", action="append", choices=list(SETS))
    parser.add_argument("--out", default=OUT)
    args = parser.parse_args()
    pictures = roles()
    for set_name in args.set or SHIPPED:
        own = {name: picture for name, picture in pictures.items()
               if not name.startswith("grass_") or name == "grass_edge"}
        for name, drawing in OWN_FILLS.get(set_name, {}).items():
            own[name] = pictures[drawing]
        for name, picture in own.items():
            save(colour(picture, set_name), os.path.join(args.out, set_name, f"{name}.png"))
        print("wrote", os.path.join(args.out, set_name))
    if not args.set or "ash" in args.set:
        mask = Image.fromarray(splotch_mask(np.random.default_rng(111)), "L")
        mask.save(os.path.join(args.out, "ash", "spread_mask.png"), optimize=True)


if __name__ == "__main__":
    main()
