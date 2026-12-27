"""Draws what a fight leaves behind and the flash of a landed blow, in the 81 style colours.

python3 tools/sprites/draw_blood.py assets [--preview OUT.png]

- vfx/stains.png: marks on the ground. 16px cells; across: 4 drops, 4 splats, 4 smears (flying
  right, up right, up, up left), 4 scraps torn off someone. Down: fresh, settled and dry
  for each of KINDS.
- vfx/pools.png: what runs out from under a body. 64x32 cells; across: 5 steps of spreading, then
  drying and dry. Down: VARIANTS shapes for each of KINDS.
- vfx/impact.png: the slash where a blade bites. 48px cells; across: 4 frames; down: the blow going
  right, up right, up, up left, then the same four for a heavy blow.
"""
import argparse
import math
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "art"))
from palette import c  # noqa: E402

# Edge, body, rim light, and the brightest wet spot: as it spurts, once it has settled, and dry.
STATES = ["fresh", "settled", "dry"]
KINDS = {
    "red": dict(fresh=[c("blood", 0), c("blood", 1), c("blood", 2), c("blood", 3)],
                settled=[c("cedar", 0), c("blood", 0), c("blood", 1), c("blood", 2)],
                dry=[c("earth", 0), c("cedar", 0), c("rust", 0), c("rust", 1)],
                scrap=[c("blood", 1), c("flesh", 2), c("banner", 2)]),
    # What the Risen are full of: grave water and ash.
    "ichor": dict(fresh=[c("ash", 0), c("ash", 1), c("ash", 3), c("ash", 5)],
                  settled=[c("ash", 0), c("ash", 1), c("ash", 2), c("ash", 4)],
                  dry=[c("ash", 1), c("ash", 1), c("ash", 2), c("ash", 2)],
                  scrap=[c("ash", 5), c("ash", 6), c("banner", 1)]),
    "bat": dict(fresh=[c("bruise", 0), c("bruise", 1), c("bruise", 2), c("bruise", 3)],
                settled=[c("bruise", 0), c("bruise", 1), c("bruise", 1), c("bruise", 2)],
                dry=[c("bruise", 0), c("bruise", 0), c("bruise", 1), c("bruise", 1)],
                scrap=[c("bruise", 2), c("bruise", 3), c("bruise", 1)]),
}
VARIANTS = 4


def shaded(mask, tones, rng, glints=0, gloss=0.75):
    """A flat puddle: a dark edge below and to the right, a light rim inside the upper left."""
    padded = np.pad(mask, 1)
    up, down = padded[:-2, 1:-1], padded[2:, 1:-1]
    left, right = padded[1:-1, :-2], padded[1:-1, 2:]
    out = np.zeros((*mask.shape, 4), np.uint8)
    out[mask] = (*tones[1], 255)
    out[mask & (~down | ~right)] = (*tones[0], 255)
    inside = np.pad(mask & up & left & down & right, 1)
    core = inside[1:-1, 1:-1]
    rim = core & ~(inside[:-2, 1:-1] & inside[1:-1, :-2])
    out[rim & (rng.random(mask.shape) < gloss)] = (*tones[2], 255)
    ys, xs = np.nonzero(rim)
    for pick in rng.permutation(len(xs))[:glints]:
        out[ys[pick], xs[pick]] = (*tones[3], 255)
    return out


# --- stains --------------------------------------------------------------------------------------

DROPS = [["#"], ["##"], ["##", ".#"], [".#.", "###"]]
SPLATS = [
    [".##...", "####.#", ".###..", "...#.."],
    ["..#....", ".####..", "######.", ".###..#"],
    ["#...##..", "..#####.", ".######.", "..####..", "#...#..."],
    ["...##..#.", ".#####...", "########.", ".######.#", "...##....", ".#......."],
]
SMEARS = [
    ["#.##....", ".#######.##", "..####....."],
    ["......#", "...##..", "..###..", ".###...", "###....", "#......"],
    [".#", "..", "##", "##", "##", ".#", "##", ".#"],
    ["#......", "..##...", "..###..", "...###.", "....###", "......#"],
]
# a edge, b meat or bone, l light, k cloth; lying in a little of what it was full of.
SCRAPS = [
    ["..ab..", ".abbl.", "aabba.", ".aaa.."],
    [".a....", "abl.a.", ".abba.", "..aa.."],
    ["..kk..", ".kkkk.", "akkka.", ".aa..."],
    ["kk....", ".kkk..", "..kkk.", "...a.."],
]


def picture(rows, colours):
    width = max(map(len, rows))
    out = np.zeros((len(rows), width, 4), np.uint8)
    for y, row in enumerate(rows):
        for x, letter in enumerate(row):
            if letter in colours:
                out[y, x] = (*colours[letter], 255)
    return out


def centred(cell, width, height):
    out = np.zeros((height, width, 4), np.uint8)
    top, left = (height - cell.shape[0]) // 2, (width - cell.shape[1]) // 2
    out[top:top + cell.shape[0], left:left + cell.shape[1]] = cell
    return out


def stain_sheet():
    rows = []
    for tones in KINDS.values():
        for state in STATES:
            row = []
            for shape in DROPS + SPLATS + SMEARS:
                mask = picture(shape, {"#": (0, 0, 0)})[..., 3] > 0
                row.append(shaded(mask, tones[state], np.random.default_rng(1), gloss=0.4))
            meat, light, cloth = tones["scrap"]
            row += [picture(shape, dict(a=tones[state][0], b=meat, l=light, k=cloth))
                    for shape in SCRAPS]
            rows.append(np.concatenate([centred(cell, 16, 16) for cell in row], axis=1))
    return np.concatenate(rows)


# --- pools ---------------------------------------------------------------------------------------

POOL = (64, 32)
# How far the edge has run at each step.
SPREAD = [0.3, 0.52, 0.72, 0.88, 1.0]
SEEDS = [3, 8, 14, 21]


def pool_masks(seed):
    """One pool at every step of its spread. The edge runs out along a few arms faster than between
    them; a step never gives ground back."""
    rng = np.random.default_rng(seed)
    width, height = POOL
    ys, xs = np.mgrid[0:height, 0:width]
    dx, dy = (xs + 0.5 - width / 2) / 28, (ys + 0.5 - height / 2) / 13.5
    angle, radius = np.arctan2(dy, dx), np.hypot(dx, dy)
    waves = [(2, 0.05), (rng.integers(3, 6), 0.09), (rng.integers(6, 10), 0.08)]
    lobes = [(k, size, rng.uniform(0, 2 * math.pi)) for k, size in waves]
    grain = rng.random((height, width)) * 0.08
    masks, covered = [], np.zeros((height, width), bool)
    for step, spread in enumerate(SPREAD):
        edge = spread * (0.86 + sum(size * (0.5 + spread / 2) * np.sin(k * angle + phase)
                                    for k, size, phase in lobes))
        covered = covered | (radius + grain < edge)
        masks.append(covered)
    # A few drops thrown clear of it.
    spots = np.zeros((height, width), bool)
    for _ in range(5):
        turn, reach = rng.uniform(0, 2 * math.pi), rng.uniform(1.0, 1.1)
        x = int(width / 2 + math.cos(turn) * reach * 28)
        y = int(height / 2 + math.sin(turn) * reach * 13.5)
        spots[max(y, 0):y + 1, max(x, 0):x + rng.integers(1, 3)] = True
    return [masks[0], masks[1], *(mask | spots for mask in masks[2:])]


def pool_sheet():
    rows = []
    for tones in KINDS.values():
        for variant in range(VARIANTS):
            masks = pool_masks(SEEDS[variant])
            # It wells up bright and settles as it spreads, then dries from the edge in.
            row = [shaded(mask, tones["fresh" if step == 0 else "settled"],
                          np.random.default_rng(step), 2, 0.6) for step, mask in enumerate(masks)]
            dry = shaded(masks[-1], tones["dry"], np.random.default_rng(4), gloss=0.6)
            row += [np.where(masks[2][..., None], row[-1], dry), dry]
            rows.append(np.concatenate(row, axis=1))
    return np.concatenate(rows)


# --- the mark of a blow --------------------------------------------------------------------------

STAR, STAR_FRAMES = 48, 4
WHITE, RIM = c("steel", 5), c("earth", 1)
HOT, WARM = c("gold", 5), c("gold", 4)
# Degrees the slash leans off straight across the blow, half its length and half its width.
SLASH, HEAVY_SLASH = (-32, 12, 1.7), (-32, 17, 2.5)
CROSSING = (40, 10, 1.5)
# Which part of its length shows on each frame, from where it starts to where it ends, and how wide.
SHOWN = [(-1.0, 0.35, 0.8), (-1.0, 1.0, 1.0), (-0.35, 1.0, 0.55), (0.35, 1.0, 0.3)]
# Sparks: degrees off the blow, how far each flies, how long it is.
RAYS = [(0, 15, 4), (-38, 13, 3), (31, 14, 3), (165, 9, 2)]
HEAVY_RAYS = [*RAYS, (14, 19, 4), (-60, 15, 3), (56, 15, 3)]


def slash(turn, frame, shape):
    """A lens: a cut that runs along its length and thins away behind."""
    lean, half, wide = shape
    first, last, width = SHOWN[frame]
    a = turn + math.pi / 2 + math.radians(lean)
    ys, xs = np.mgrid[:STAR, :STAR]
    x, y = xs - STAR / 2 + 0.5, STAR / 2 - ys - 0.5
    along = (x * math.cos(a) + y * math.sin(a)) / half
    across = np.abs(-x * math.sin(a) + y * math.cos(a))
    middle, reach = (first + last) / 2, (last - first) / 2
    at = np.clip(1 - np.abs(along - middle) / reach, 0, 1)
    return (at > 0) & (across <= np.maximum(wide * width * np.sqrt(at) * 1.15, 0.5 * (at > 0.06)))


def star(turn, frame, heavy):
    """A small white slash across the blow with a dark rim, so that it shows on pale cloth and on
    the smear, and a few short sparks flying off along the blow."""
    out = np.zeros((STAR, STAR, 4), np.uint8)
    size = 1.15 if heavy else 1.0
    if frame < 3:
        for off, far, long in HEAVY_RAYS if heavy else RAYS:
            a = turn + math.radians(off)
            tip = far * size * (0.55, 0.85, 1.0)[frame]
            tail = max(tip - long * (1.0, 0.8, 0.3)[frame], 2)
            for r in np.arange(tail, tip + 0.1, 0.5):
                out[math.floor(STAR / 2 - math.sin(a) * r),
                    math.floor(STAR / 2 + math.cos(a) * r)] = \
                    (*(HOT if frame < 2 and r > tip - 2 else WARM), 255)
    cut = slash(turn, frame, HEAVY_SLASH if heavy else SLASH)
    if heavy and frame > 0:
        cut |= slash(turn, frame - 1, CROSSING)
    if frame < 3:
        rim = cut.copy()
        rim[1:] |= cut[:-1]
        rim[:-1] |= cut[1:]
        rim[:, 1:] |= cut[:, :-1]
        rim[:, :-1] |= cut[:, 1:]
        out[rim] = (*RIM, 255)
    out[cut] = (*WHITE, 255)
    return out


def star_sheet():
    return np.concatenate([
        np.concatenate([star(turn * math.pi / 4, frame, heavy) for frame in range(STAR_FRAMES)],
                       axis=1)
        for heavy in (False, True) for turn in range(4)])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets")
    parser.add_argument("--preview")
    args = parser.parse_args()
    sheets = {"stains": stain_sheet(), "pools": pool_sheet(), "impact": star_sheet()}
    for name, array in sheets.items():
        path = os.path.join(args.assets, f"vfx/{name}.png")
        Image.fromarray(array).save(path, optimize=True)
        print(path, array.shape[1], "x", array.shape[0])
    if args.preview:
        width = max(sheet.shape[1] for sheet in sheets.values())
        board = Image.new("RGBA", (width, sum(sheet.shape[0] for sheet in sheets.values())),
                          (86, 78, 70, 255))
        top = 0
        for sheet in sheets.values():
            board.alpha_composite(Image.fromarray(sheet), (0, top))
            top += sheet.shape[0]
        board.resize((board.width * 3, board.height * 3), Image.NEAREST).save(args.preview)


if __name__ == "__main__":
    main()
