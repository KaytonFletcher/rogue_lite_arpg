"""Draws what a fight leaves behind and the flash of a landed blow, in the 81 style colours.

python3 tools/sprites/draw_blood.py assets [--preview OUT.png]

- vfx/stains.png: marks on the ground. 16px cells; across: 4 drops, 4 splats, 4 smears (flying
  right, up right, up, up left), 4 scraps torn off someone. Down: fresh and dried for each of
  KINDS.
- vfx/pools.png: what runs out from under a body. 64x32 cells; across: 5 steps of spreading, then
  drying and dry. Down: VARIANTS shapes for each of KINDS.
- vfx/impact.png: the star where a blade bites. 48px cells; across: 3 frames; down: the blow going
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

# Edge, body, rim light, and the brightest wet spot; then edge, body and rim once dry.
KINDS = {
    "red": dict(fresh=[c("blood", 0), c("blood", 1), c("blood", 2), c("blood", 3)],
                dry=[c("earth", 0), c("blood", 0), c("rust", 0), c("rust", 1)],
                scrap=[c("blood", 0), c("blood", 2), c("flesh", 2), c("banner", 2)]),
    # What the Risen are full of: grave water and ash.
    "ichor": dict(fresh=[c("ash", 0), c("ash", 1), c("ash", 3), c("ash", 5)],
                  dry=[c("ash", 1), c("ash", 1), c("ash", 2), c("ash", 3)],
                  scrap=[c("ash", 0), c("ash", 5), c("ash", 6), c("banner", 1)]),
    "bat": dict(fresh=[c("bruise", 0), c("bruise", 1), c("bruise", 2), c("bruise", 3)],
                dry=[c("bruise", 0), c("bruise", 0), c("bruise", 1), c("bruise", 1)],
                scrap=[c("bruise", 0), c("bruise", 2), c("bruise", 3), c("bruise", 1)]),
}
VARIANTS = 4


def shrunk(mask, times):
    for _ in range(times):
        padded = np.pad(mask, 1)
        mask = (mask & padded[:-2, 1:-1] & padded[2:, 1:-1] & padded[1:-1, :-2]
                & padded[1:-1, 2:])
    return mask


def shaded(mask, tones, rng, glints=0):
    """A flat puddle, darkest where it is deep: a dark edge below and to the right, a light rim
    inside the upper left."""
    padded = np.pad(mask, 1)
    up, down = padded[:-2, 1:-1], padded[2:, 1:-1]
    left, right = padded[1:-1, :-2], padded[1:-1, 2:]
    out = np.zeros((*mask.shape, 4), np.uint8)
    out[mask] = (*tones[1], 255)
    out[mask & (~down | ~right)] = (*tones[0], 255)
    inside = np.pad(mask & up & left & down & right, 1)
    core = inside[1:-1, 1:-1]
    rim = core & ~(inside[:-2, 1:-1] & inside[1:-1, :-2])
    out[rim & (rng.random(mask.shape) < 0.75)] = (*tones[2], 255)
    if glints:
        out[shrunk(mask, 3) & (np.roll(shrunk(mask, 2), 1, 1))] = (*tones[0], 255)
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
        for state in ("fresh", "dry"):
            row = []
            for shape in DROPS + SPLATS + SMEARS:
                mask = picture(shape, {"#": (0, 0, 0)})[..., 3] > 0
                row.append(shaded(mask, tones[state], np.random.default_rng(1)))
            edge, meat, light, cloth = tones["scrap"]
            row += [picture(shape, dict(a=tones[state][0], b=meat, l=light, k=cloth))
                    for shape in SCRAPS]
            rows.append(np.concatenate([centred(cell, 16, 16) for cell in row], axis=1))
    return np.concatenate(rows)


# --- pools ---------------------------------------------------------------------------------------

POOL = (64, 32)
# How far the edge has run at each step.
SPREAD = [0.3, 0.52, 0.72, 0.88, 1.0]


def pool_masks(seed):
    """One pool at every step of its spread. The edge runs out along a few arms faster than between
    them; a step never gives ground back."""
    rng = np.random.default_rng(seed)
    width, height = POOL
    ys, xs = np.mgrid[0:height, 0:width]
    dx, dy = (xs + 0.5 - width / 2) / 24, (ys + 0.5 - height / 2) / 10.5
    angle, radius = np.arctan2(dy, dx), np.hypot(dx, dy)
    waves = [(rng.integers(2, 4), 0.09), (rng.integers(4, 6), 0.09), (rng.integers(7, 10), 0.07)]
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
        turn, reach = rng.uniform(0, 2 * math.pi), rng.uniform(1.02, 1.2)
        x = int(width / 2 + math.cos(turn) * reach * 24)
        y = int(height / 2 + math.sin(turn) * reach * 10.5)
        spots[max(y, 0):y + 1, max(x, 0):x + rng.integers(1, 3)] = True
    return [masks[0], masks[1], *(mask | spots for mask in masks[2:])]


def pool_sheet():
    rows = []
    for tones in KINDS.values():
        for variant in range(VARIANTS):
            masks = pool_masks(20 + variant)
            row = [shaded(mask, tones["fresh"], np.random.default_rng(step), 1 + step)
                   for step, mask in enumerate(masks)]
            full = masks[-1]
            # It dries from the edge in.
            drying = shaded(full, tones["fresh"], np.random.default_rng(4), 1)
            dry = shaded(full, tones["dry"], np.random.default_rng(4))
            row += [np.where(masks[2][..., None], drying, dry), dry]
            rows.append(np.concatenate(row, axis=1))
    return np.concatenate(rows)


# --- the star of a blow --------------------------------------------------------------------------

STAR = 48
HOT, WARM, COOL = c("gold", 5), c("fire", 3), c("fire", 2)


def star(turn, frame, heavy):
    """A thick four-pointed star, its long arm along the blow; the arms thin out as it dies."""
    size = 1.35 if heavy else 1.0
    along, across, waist = [(13, 8, 3.6), (17, 9, 2.6), (19, 10, 1.2)][frame]
    along, across, waist = along * size, across * size, waist * size
    ys, xs = np.mgrid[0:STAR, 0:STAR]
    x, y = xs + 0.5 - STAR / 2, -(ys + 0.5 - STAR / 2)
    a = x * math.cos(turn) + y * math.sin(turn)
    b = -x * math.sin(turn) + y * math.cos(turn)
    # Longer the way the blow goes than back.
    ahead = np.where(a > 0, along, along * 0.62)

    def inside(scale):
        reach_a, reach_b = ahead * scale, across * scale
        thick = waist * scale
        spike_a = (np.abs(a) < reach_a) & (np.abs(b) < thick * (1 - np.abs(a) / reach_a))
        spike_b = (np.abs(b) < reach_b) & (np.abs(a) < thick * (1 - np.abs(b) / reach_b))
        round_ = np.hypot(a, b) < thick * 1.25
        return spike_a | spike_b | round_

    out = np.zeros((STAR, STAR, 4), np.uint8)
    outer, middle, inner = [(COOL, WARM, HOT), (COOL, WARM, HOT), (COOL, COOL, WARM)][frame]
    out[inside(1.25)] = (*outer, 255)
    out[inside(1.0)] = (*middle, 255)
    out[inside(0.78 if frame < 2 else 0.6)] = (*inner, 255)
    if frame == 2:
        # Only the ends of the arms are left.
        out[np.hypot(a, b) < 6 * size] = 0
    return out


def star_sheet():
    return np.concatenate([
        np.concatenate([star(turn * math.pi / 4, frame, heavy) for frame in range(3)], axis=1)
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
