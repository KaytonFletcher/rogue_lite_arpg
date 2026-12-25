"""Packs the approved 3/4 characters (knight, Kingdom warrior, Risen) into the sheets the game
reads. Their blade smears are drawn by draw_fx.py.

python3 tools/sprites/sheet34.py tools/sprites/pixellab34 assets [--check people.webp layout.json]

pixellab34/ holds the PixelLab strips exactly as its read-only tools returned them: `join --as
rows` sheets for the bodies (an 18px label header, frames on flat slate). fallen_warrior.png is the
mock world's dead soldier, cut from its battlefield atlas. Nothing is recoloured.

Every body frame goes into a 96x96 cell, centred: PixelLab draws south on 96px and the other
directions on 80px, and the feet only line up when the canvases share a centre (Game Bible, Art
pipeline 8). One sheet is 10 columns by 13 rows: idle, walk and attack in the order down, right,
up, left, then the one-direction death.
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

# The Risen's swing came with a pale smear painted over these attack frames. They hold the pose the
# blow ends in instead, and draw_fx.py draws the smear, quieter than the knight's.
RISEN_SMEARED, RISEN_BLOW = (4, 5), 6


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
    for direction in DIRECTIONS:
        for frame in RISEN_SMEARED:
            bodies["risen"]["attack", direction, frame] = bodies["risen"]["attack", direction,
                                                                          RISEN_BLOW]
    for who, frames in bodies.items():
        save(pack(frames), os.path.join(args.assets, OUTPUTS[who]))
    save(np.array(Image.open(os.path.join(args.source, "fx/fallen_warrior.png"))),
         os.path.join(args.assets, "enemies/fallen_warrior.png"))
    if args.check:
        check(bodies, *args.check)


if __name__ == "__main__":
    main()
