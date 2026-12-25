"""Packs the approved 3/4 characters (knight, Kingdom warrior, Risen) and their effects into the
sheets the game reads.

python3 tools/sprites/sheet34.py tools/sprites/pixellab34 assets [--check people.webp layout.json]

pixellab34/ holds the PixelLab strips exactly as its read-only tools returned them: `join --as
rows` sheets for the bodies (an 18px label header, frames on flat slate) and `render` contact
sheets for the effects (2x or 3x cells on a checker). fallen_warrior.png is the mock world's dead
soldier, cut from its battlefield atlas. Nothing is recoloured, and only the dust puff is drawn
here.

Every body frame goes into a 96x96 cell, centred: PixelLab draws south on 96px and the other
directions on 80px, and the feet only line up when the canvases share a centre (Game Bible, Art
pipeline 8). One sheet is 10 columns by 13 rows: idle, walk and attack in the order down, right,
up, left, then the one-direction death. Swing effects go into 128x128 cells centred on the same
point: 4 columns (attack frames 3-6) by 4 directions.
"""
import argparse
import json
import os

import numpy as np
from PIL import Image

HEADER = 18
SLATE = (31, 37, 44)
CELL = 96
COLUMNS = 10
STATES = ["idle", "walk", "attack"]
DIRECTIONS = ["south", "east", "north", "west"]

# Row -> (state, direction, frames) of every joined strip.
BODIES = {
    "warrior": {
        "side.png": (80, [("attack", "east", 10), ("attack", "north", 10), ("attack", "west", 10),
                          ("walk", "east", 8), ("walk", "north", 8), ("walk", "west", 8),
                          ("idle", "east", 4), ("idle", "north", 4), ("idle", "west", 4),
                          ("death", "east", 7)]),
        "south.png": (96, [("attack", "south", 10), ("walk", "south", 8), ("idle", "south", 4)]),
    },
    "risen": {
        "side.png": (80, [("attack", "east", 8), ("attack", "north", 8), ("attack", "west", 8),
                          ("walk", "east", 8), ("walk", "north", 8), ("walk", "west", 8),
                          ("idle", "east", 8), ("idle", "north", 8), ("idle", "west", 8),
                          ("death", "east", 7)]),
        "south.png": (96, [("attack", "south", 8), ("walk", "south", 8), ("idle", "south", 8)]),
    },
    "knight": {
        "moves.png": (80, [(state, direction, 8) for state in ["attack", "walk"]
                           for direction in DIRECTIONS]),
        "idle_death.png": (80, [("idle", direction, 4) for direction in DIRECTIONS]
                           + [("death", "east", 7)]),
    },
}
OUTPUTS = {"warrior": "enemies/warrior_34.png", "risen": "enemies/risen_34.png",
           "knight": "player/knight_sword_34.png"}

# Contact sheet geometry of the effect renders: cells per row, the crop origin the render
# reported, and the offset from effect canvas to body canvas (sprite box in the body canvas minus
# the sprite box the render reported), then the body canvas size.
CHECKER = [(40, 40, 54), (30, 30, 40)]
GUTTER = (14, 14, 18)
FX_CELL = 128
FX_FRAMES = [3, 4, 5, 6]
SWINGS = {
    "south": dict(crop=(19, 28, 75, 107), to_body=(0, -10), body=96),
    "east": dict(crop=(6, 0, 89, 82), to_body=(5, -6), body=80),
    "north": dict(crop=(4, 13, 63, 86), to_body=(-4, -16), body=80),
    "west": dict(crop=(0, 0, 87, 84), to_body=(-15, -8), body=80),
}
SPARK_FRAMES = 7


def load_bodies(folder, spec):
    frames = {}
    for name, (size, rows) in spec.items():
        sheet = np.array(Image.open(os.path.join(folder, name)).convert("RGBA"))[HEADER:]
        sheet[(sheet[..., :3] == SLATE).all(-1)] = 0
        for r, (state, direction, count) in enumerate(rows):
            pad = (CELL - size) // 2
            for c in range(count):
                cell = np.zeros((CELL, CELL, 4), np.uint8)
                cell[pad:pad + size, pad:pad + size] = sheet[r * size:(r + 1) * size,
                                                             c * size:(c + 1) * size]
                frames[state, direction, c] = cell
    return frames


def pack(frames):
    out = np.zeros((CELL * 13, CELL * COLUMNS, 4), np.uint8)
    for (state, direction, c), cell in frames.items():
        row = 12 if state == "death" else STATES.index(state) * 4 + DIRECTIONS.index(direction)
        out[row * CELL:(row + 1) * CELL, c * CELL:(c + 1) * CELL] = cell
    return out


def contact_cells(path, zoom, width, height):
    """The render's frames, back at 1x, with the checker removed."""
    sheet = np.array(Image.open(path).convert("RGB"))
    step_x, columns = width * zoom + 6, (sheet.shape[1] - 6) // (width * zoom + 6)
    cells = []
    y = 20
    while y + height * zoom <= sheet.shape[0]:
        for c in range(columns):
            x = 6 + c * step_x
            block = sheet[y:y + height * zoom:zoom, x:x + width * zoom:zoom]
            rgba = np.dstack([block, np.full(block.shape[:2], 255, np.uint8)])
            for colour in [*CHECKER, GUTTER]:
                rgba[(block == colour).all(-1)] = 0
            cells.append(rgba)
        y += height * zoom + 20
    return cells


def swing_sheet(folder):
    out = np.zeros((FX_CELL * 4, FX_CELL * len(FX_FRAMES), 4), np.uint8)
    for row, direction in enumerate(DIRECTIONS):
        spec = SWINGS[direction]
        x0, y0, x1, y1 = spec["crop"]
        width, height = x1 - x0 + 1, y1 - y0 + 1
        cells = contact_cells(os.path.join(folder, f"swing_{direction}.png"), 2, width, height)
        for column, frame in enumerate(FX_FRAMES):
            pad = (FX_CELL - spec["body"]) // 2
            left, top = x0 + spec["to_body"][0] + pad, y0 + spec["to_body"][1] + pad
            cell = np.zeros((FX_CELL, FX_CELL, 4), np.uint8)
            cell[top:top + height, left:left + width] = cells[frame - 1]
            out[row * FX_CELL:(row + 1) * FX_CELL,
                column * FX_CELL:(column + 1) * FX_CELL] = cell
    return out


def spark_sheet(folder):
    cells = contact_cells(os.path.join(folder, "sparks.png"), 3, 22, 17)
    return np.concatenate(cells[:SPARK_FRAMES], axis=1)


def dust_sheet():
    """A puff of dust kicked up at the feet: 5 frames of 20x9, drawn here since it is a few
    pixels. Clods start together, spread out along the ground, rise a little and thin out."""
    frames = []
    light, dark = (174, 163, 154), (111, 104, 98)
    clods = [(-1.0, 0.2, 3), (1.0, 0.3, 3), (-0.6, 0.9, 2), (0.55, 1.0, 2), (0.05, 0.7, 2)]
    for step in range(5):
        cell = np.zeros((9, 20, 4), np.uint8)
        spread = 2 + 7 * (step / 4) ** 0.6
        alpha = [150, 135, 105, 70, 38][step]
        for side, rise, size in clods:
            size = max(1, size - (step >= 3) - (step >= 4 and size > 1))
            left = int(round(10 + side * spread - size / 2))
            top = int(round(7 - rise * step * 1.1 - size + 1))
            for y in range(top, top + size):
                for x in range(left, left + size + (step < 3)):
                    if 0 <= y < 9 and 0 <= x < 20:
                        colour = light if y < top + size - 1 or size == 1 else dark
                        cell[y, x] = (*colour, alpha)
        frames.append(cell)
    return np.concatenate(frames, axis=1)


def save(array, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    Image.fromarray(array).save(path, optimize=True)
    print(path, array.shape[1], "x", array.shape[0])


def trimmed(cell):
    ys, xs = np.nonzero(cell[..., 3])
    cut = cell[ys.min():ys.max() + 1, xs.min():xs.max() + 1].copy()
    cut[cut[..., 3] == 0] = 0
    return cut


def check(frames, people, layout):
    """Compares against the mock world's character sheet where it holds the same frames."""
    atlas = np.array(Image.open(people).convert("RGBA"))
    chars = json.load(open(layout))["chars"]
    names = dict(S="south", E="east", N="north", W="west")
    for key, (y, size, count, _) in chars.items():
        who, state, letter = key.split(".")
        if (state, names[letter], 0) not in frames.get(who, {}):
            continue
        differing = 0
        for c in range(count):
            # The mock pads some canvases differently, so compare the trimmed pictures.
            mock = trimmed(atlas[y:y + size, c * size:(c + 1) * size])
            ours = trimmed(frames[who][state, names[letter], c])
            differing += int((mock != ours).any(-1).sum()) if mock.shape == ours.shape else 10**6
        print(f"{key:18} {count} frames, {differing} px differ")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source")
    parser.add_argument("assets")
    parser.add_argument("--check", nargs=2, metavar=("PEOPLE", "LAYOUT"))
    args = parser.parse_args()
    bodies = {who: load_bodies(os.path.join(args.source, who), spec)
              for who, spec in BODIES.items()}
    for who, frames in bodies.items():
        save(pack(frames), os.path.join(args.assets, OUTPUTS[who]))
    save(swing_sheet(os.path.join(args.source, "fx")),
         os.path.join(args.assets, "vfx/sword_swing.png"))
    save(spark_sheet(os.path.join(args.source, "fx")),
         os.path.join(args.assets, "vfx/hit_sparks.png"))
    save(dust_sheet(), os.path.join(args.assets, "vfx/dust_puff.png"))
    save(np.array(Image.open(os.path.join(args.source, "fx/fallen_warrior.png"))),
         os.path.join(args.assets, "enemies/fallen_warrior.png"))
    if args.check:
        check(bodies, *args.check)


if __name__ == "__main__":
    main()
