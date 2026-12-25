"""Paints a map in Python with the game's own rules, to judge the ground sheets by eye.

python3 tools/tileset/preview_ground.py --set moor --map map.txt [--ash ash.txt] --out out.png

Map rows are tile glyphs (`src/world/map/tiles.rs`), top row north. Ash rows are a digit per
tile, 0 none to 9 all. The picker here mirrors
`src/world/map/ground_pieces.rs`; the hash is the same, so a preview matches the game's picks for
the same seed.
"""
import argparse
import os

import numpy as np
from PIL import Image
from scipy import ndimage

import build_ground as bg

T = 32
M64 = (1 << 64) - 1
WATER, DEPTHS = "~=", (2, 3, 4)


def tile_hash(seed, salt, x, y):
    h = (seed ^ (salt * 0x9E3779B185EBCA87 & M64) ^ ((x & 0xFFFFFFFF) * 0xC2B2AE3D27D4EB4F & M64)
         ^ ((y & 0xFFFFFFFF) * 0x165667B19E3779F9 & M64))
    h ^= h >> 30
    h = h * 0xBF58476D1CE4E5B9 & M64
    h ^= h >> 27
    h = h * 0x94D049BB133111EB & M64
    return h ^ (h >> 31)


def smooth_noise(seed, salt, x, y, cells):
    lx, ly = x // cells, y // cells

    def ease(v):
        v = (v % cells) / cells
        return v * v * (3 - 2 * v)

    fx, fy = ease(x), ease(y)
    v = [[tile_hash(seed, salt, lx + i, ly + j) % 1000 / 999 for i in (0, 1)] for j in (0, 1)]
    return ((v[0][0] * (1 - fx) + v[0][1] * fx) * (1 - fy)
            + (v[1][0] * (1 - fx) + v[1][1] * fx) * fy)


class Map:
    """Cells indexed (x, y) with y up, like the game."""

    def __init__(self, rows, seed):
        self.rows, self.seed = rows[::-1], seed
        self.w, self.h = len(rows[0]), len(rows)
        self.surface = self.spread_land(".,cm%")
        self.under = self.spread_land(".,m%")  # what lies between the slabs of a stone cell
        self.depth = self.water_depth()
        self.ash = np.zeros((self.h, self.w))  # 0..1, y up

    def kind(self, x, y):
        return self.rows[min(max(y, 0), self.h - 1)][min(max(x, 0), self.w - 1)]

    def spread_land(self, open_kinds):
        """Open terrain under every cell: its own, or the nearest cell's for water and walls."""
        grid = {}
        for y in range(self.h):
            for x in range(self.w):
                kind = self.rows[y][x]
                if kind in open_kinds:
                    grid[x, y] = "," if kind == "%" else kind
        front = sorted(grid)
        while front:
            following = []
            for x, y in front:
                for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                    if 0 <= n[0] < self.w and 0 <= n[1] < self.h and n not in grid:
                        grid[n] = grid[x, y]
                        following.append(n)
            front = following
        return grid

    def water_depth(self):
        """Steps to the nearest dry cell, diagonals included; 0 on land."""
        depth = np.array([[99 if k in WATER else 0 for k in row] for row in self.rows])
        for step in range(1, 6):
            pad = np.pad(depth, 1, mode="edge")
            low = np.min([pad[1 + j:1 + j + self.h, 1 + i:1 + i + self.w]
                          for i in (-1, 0, 1) for j in (-1, 0, 1)], axis=0)
            depth = np.where((depth == 99) & (low == step - 1), step, depth)
        return depth

    def covers(self, layer, x, y):
        x, y = min(max(x, 0), self.w - 1), min(max(y, 0), self.h - 1)
        if layer == "shore":
            return self.rows[y][x] not in WATER
        if layer == "pit":
            return self.rows[y][x] == "o"
        if isinstance(layer, int):
            return self.depth[y, x] >= layer
        land = self.surface if layer == "c" else self.under
        return land.get((x, y), ".") == layer


# Side: (cell a, cell b, my cell past a, past b, far cell past a, past b), as offsets from the
# dual corner; the four cells around it are (-1, 0) NW, (0, 0) NE, (-1, -1) SW, (0, -1) SE.
CELLS = {1: (-1, 0), 2: (0, 0), 4: (-1, -1), 8: (0, -1)}
STEP = {"N": (0, 1), "W": (-1, 0), "E": (1, 0), "S": (0, -1)}
SALTS = {",": 2, "m": 3, "c": 4, "shore": 5, "pit": 16}


def offset_state(world, layer, x, y, across):
    """Seeded offset of a crossing between cell (x, y) and its east or south neighbour."""
    salt = SALTS.get(layer, 6 + layer if isinstance(layer, int) else 0) * 2 + across
    if layer == "shore":
        noise = smooth_noise(world.seed, 90, x, y, 5)
        noise += (tile_hash(world.seed, salt + 40, x, y) % 1000 / 999 - 0.5) * 0.3
        return 0 if noise < 0.3 else 1 if noise < 0.5 else 2
    return tile_hash(world.seed, salt + 40, x, y) % 3


def pick(world, layer, cx, cy):
    """Sheet slot at a dual corner: None (nothing), "fill", or a piece index."""
    held = {bit: world.covers(layer, cx + dx, cy + dy) for bit, (dx, dy) in CELLS.items()}
    mask = sum(bit for bit, on in held.items() if on)
    if mask == 0:
        return None
    if mask == 15:
        return "fill"
    if mask in bg.SADDLES:
        return bg.piece_index(mask, None)
    states = []
    for side in bg.crossed_sides(mask):
        a, b, past_a, past_b, _ = bg.SIDES[side]
        sx, sy = STEP[side]
        ca, cb = CELLS[a], CELLS[b]
        far_a = world.covers(layer, cx + ca[0] + sx, cy + ca[1] + sy)
        far_b = world.covers(layer, cx + cb[0] + sx, cy + cb[1] + sy)
        near_in, near_out = held[past_a], held[past_b]
        far_in, far_out = far_a, far_b
        if not held[a]:
            near_in, near_out, far_in, far_out = near_out, near_in, far_out, far_in
        if far_out and not far_in:  # a saddle next door: both sides fall back to a plain middle
            states.append((bg.curl(near_in, near_out) + 1) * 3 + 1)
            continue
        across = 0 if side in "NS" else 1
        offset = offset_state(world, layer, cx + ca[0], cy + ca[1], across)
        states.append((bg.curl(far_in, far_out) + 1) * 3 + offset)
    if mask in bg.STRAIGHT and states[0] // 3 == 1 and states[1] // 3 == 1:
        if tile_hash(world.seed, 77, cx, cy) & 1:
            return bg.straight_alt_index(mask, states)
    return bg.piece_index(mask, states)


LAYERS = [("m", "mud_edge", "mud", None), (",", "grass_edge", "grass", None),
          ("c", "stone_edge", "stone", None), ("shore", "shore_edge", None, "water0"),
          (2, "depth_edge", "water1", None), (3, "depth_edge", "water2", None),
          (4, "depth_edge", "water3", None), ("pit", "pit_edge", "pit", None)]


FILL, NOTHING = -1, -2
WARP_CELLS, WARP = 48, 4.0  # px between warp lattice points, px of drift either way


def warp(world, height, width):
    """Slow drift of where the edge sheets are read, so no border runs straight for long."""
    def field(salt):
        ny, nx = height // WARP_CELLS + 2, width // WARP_CELLS + 2
        grid = np.array([[tile_hash(world.seed, salt, i, j) % 1000 / 999 * 2 - 1
                          for i in range(nx)] for j in range(ny)])
        def ease(n):
            pos = np.arange(n) / WARP_CELLS
            low = pos.astype(int)
            f = pos - low
            return low, f * f * (3 - 2 * f)
        ly, fy = ease(height)
        lx, fx = ease(width)
        rows = grid[ly] * (1 - fy)[:, None] + grid[ly + 1] * fy[:, None]
        value = rows[:, lx] * (1 - fx) + rows[:, lx + 1] * fx
        return np.floor(value * WARP + 0.5).astype(int)
    return field(91), field(92)


MAX_ROAD = 6  # cells; wider earth is a yard, not a road


def ruts(world):
    """Pixel rows (from the top) of the cart ruts in every pixel column."""
    runs = []
    for x in range(world.w):
        column, y = [], 0
        while y < world.h:
            top = y
            while y < world.h and world.rows[y][x] == ".":
                y += 1
            if 2 <= y - top <= MAX_ROAD:
                column.append(((top + y) / 2, top, y))
            y = max(y, top + 1)
        runs.append(column)
    tracks = [[] for _ in range(world.w * T)]
    used = set()
    for start in range(world.w):
        for run in runs[start]:
            if (start, run[1]) in used:
                continue
            road, x = [], start
            while run is not None:
                used.add((x, run[1]))
                road.append(run[0])
                x += 1
                following = runs[x] if x < world.w else []
                run = next((r for r in following if r[1] < run[2] and r[2] > run[1]
                            and (x, r[1]) not in used), None)
            if len(road) < 5:
                continue
            road = np.array(road)
            smooth = [road[max(0, i - 2):i + 3].mean() for i in range(len(road))]
            px = np.arange(start * T, (start + len(road)) * T)
            middle = np.interp(px, (np.arange(len(road)) + start + 0.5) * T, smooth) * T
            for lane, side in enumerate((-9, 9)):
                for i, x in enumerate(px):
                    if tile_hash(world.seed, 94 + lane, int(x) // 18, 0) % 4:
                        tracks[x].append(int(world.h * T - middle[i] + side))
    return tracks


def paint(world, folder, warped):
    """One set's picture of the map, and which pixels are grass or stone."""
    art = {f[:-4]: np.array(Image.open(os.path.join(folder, f)).convert("RGBA"))
           for f in os.listdir(folder) if f.endswith(".png")}
    keys = {name: tuple(art["keys"][0, i, :3]) for i, name in enumerate(bg.FILLS)}
    H, W = world.h * T, world.w * T
    yy, xx = np.mgrid[0:H, 0:W]
    fill = {n: art[n][yy % art[n].shape[0], xx % art[n].shape[1]] for n in bg.FILLS}
    out = fill["dirt"][..., :3].copy()
    material = np.zeros((H, W), int)  # 0 bare earth, 1 anything that ash settles on, 2 the rest
    kinds = {",": 1, "c": 1, "pit": 1}

    def show(name, where):
        where = where & (fill[name][..., 3] > 0)
        out[where] = fill[name][where][:, :3]
        return where

    cell_y, cell_x, in_y, in_x = warped
    for layer, sheet, cover, inverse in LAYERS:
        slots = np.full((world.h + 1, world.w + 1), NOTHING)
        for row in range(world.h + 1):
            for cx in range(world.w + 1):
                slot = pick(world, layer, cx, world.h - row)
                slots[row, cx] = NOTHING if slot is None else FILL if slot == "fill" else slot
        slot = slots[cell_y, cell_x]
        drawn = show(inverse, slot == NOTHING) if inverse else show(cover, slot == FILL)
        piece = np.maximum(slot, 0)
        tile = art[sheet][piece // bg.SHEET * T + in_y, piece % bg.SHEET * T + in_x]
        on = (slot >= 0) & (tile[..., 3] > 0)
        for name, key in keys.items():
            hit = on & (tile[..., :3] == key).all(-1)
            on = on & ~hit
            drawn |= show(cover if sheet == "depth_edge" else name, hit)
        out[on] = tile[on][:, :3]
        material[drawn | on] = kinds.get(layer, 2)
    rutted = os.path.basename(folder) != "village"
    for x, rows in enumerate(ruts(world) if rutted else ()):
        for y in rows:
            if 0 <= y < H and material[y, x] == 0:
                out[y, x] = art["keys"][0, len(bg.FILLS) + 1, :3]
    return out, material


ASH_STEPS = 6


def render(world, folder):
    """Pictures are read in map pixels from the top-left corner, like the game's painter."""
    H, W = world.h * T, world.w * T
    yy, xx = np.mgrid[0:H, 0:W]
    dx, dy = warp(world, H, W)
    sx = np.clip(xx + dx + T // 2, 0, W + T - 1)
    sy = np.clip(yy + dy + T // 2, 0, H + T - 1)
    warped = (sy // T, sx // T, sy % T, sx % T)
    out, material = paint(world, folder, warped)
    if not world.ash.any():
        return out
    ash_folder = os.path.join(os.path.dirname(folder), "ash")
    ashen, _ = paint(world, ash_folder, warped)
    spread = np.array(Image.open(os.path.join(ash_folder, "spread_mask.png")))
    top_down = np.pad(world.ash[::-1], 1, mode="edge")
    v, u = (yy + 0.5) / T + 0.5, (xx + 0.5) / T + 0.5
    ash = ndimage.map_coordinates(top_down, [v, u], order=1)
    size = spread.shape[0]
    rank = (spread[yy % size, xx % size] + 0.5) / 256
    share = (rank < ash).astype(float)
    # Earth and water don't take ash in splotches: they gray over in a few flat steps.
    slow = np.clip(ash + (rank - 0.5) * 0.35 * (4 * ash * (1 - ash)), 0, 1)
    slow = np.round(slow * ASH_STEPS) / ASH_STEPS
    share = np.where(material == 1, share, slow)[..., None]
    return (out * (1 - share) + ashen * share + 0.5).astype(np.uint8)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--set", default="village")
    parser.add_argument("--dir", default=bg.OUT)
    parser.add_argument("--map", required=True)
    parser.add_argument("--ash")
    parser.add_argument("--seed", type=int, default=7)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    with open(args.map) as handle:
        rows = [line.rstrip("\n") for line in handle if line.strip()]
    world = Map(rows, args.seed)
    if args.ash:
        with open(args.ash) as handle:
            digits = [[int(d) / 9 for d in line.strip()] for line in handle if line.strip()]
        world.ash = np.array(digits)[::-1]
    picture = render(world, os.path.join(args.dir, args.set))
    Image.fromarray(picture).save(args.out)


if __name__ == "__main__":
    main()
