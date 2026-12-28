"""Packs the approved 3/4 characters (knight, Kingdom warrior, Risen) into the sheets the game
reads. Their blade smears are drawn by draw_fx.py.

mend/ goes over the knight's and the warrior's idle, walk and attack first: one straight sword, one
upper body per step (see mend/README.md). Their deaths and the Risen are packed as they came.

python3 tools/sprites/sheet34.py tools/sprites/pixellab34 assets

pixellab34/ holds the PixelLab strips exactly as its read-only tools returned them: `join --as
rows` sheets for the bodies (an 18px label header, frames on flat slate). Nothing is recoloured.

Every body frame goes into a 96x96 cell, centred: PixelLab draws south on 96px and the other
directions on 80px, and the feet only line up when the canvases share a centre (Game Bible, Art
pipeline 8). One sheet is 10 columns by 13 rows: idle, walk and attack in the order down, right,
up, left, then the one-direction death. The knight has four more rows for his dodge. After those come
the attacks of the sword looks (looks/), four rows each.
"""
import argparse
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "mend"))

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


def row_of(state, direction, who=None):
    """Where a clip lies in the packed sheet of `who`."""
    if state == "death":
        return 12
    if state in STATES:
        first = STATES.index(state) * 4
    elif state == "dodge":
        first = 13
    else:
        looks = [name for name, _, _ in look_sheets().states(who)]
        first = (17 if who == "knight" else 13) + looks.index(state) * 4
    return first + DIRECTIONS.index(direction)


def look_sheets():
    """looks/sheets.py, which reads the strips through this file."""
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "looks"))
    import sheets
    return sheets


def pack(frames, who=None):
    """Idle, walk and attack in four rows each, one of death, then what else there is."""
    rows = 1 + max(row_of(state, direction, who) for state, direction, _ in frames)
    out = np.zeros((CELL * rows, CELL * COLUMNS, 4), np.uint8)
    for (state, direction, c), cell in frames.items():
        row = row_of(state, direction, who)
        out[row * CELL:(row + 1) * CELL, c * CELL:(c + 1) * CELL] = cell
    return out


def save(array, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    Image.fromarray(array).save(path, optimize=True)
    print(path, array.shape[1], "x", array.shape[0])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source")
    parser.add_argument("assets")
    parser.add_argument("--smear-only", action="store_true",
                        help="show no sword on any of the three frames of a cut")
    args = parser.parse_args()
    bodies = {who: load_bodies(os.path.join(args.source, who), spec)
              for who, spec in BODIES.items()}
    for direction in DIRECTIONS:
        for frame in RISEN_SMEARED:
            bodies["risen"]["attack", direction, frame] = bodies["risen"]["attack", direction,
                                                                          RISEN_BLOW]
    import build as mend  # it reads the strips through this file
    for who in ("knight", "warrior"):
        bodies[who].update(mend.frames(who, whole=args.smear_only))
        bodies[who].update(look_sheets().bodies(who))
    for who, frames in bodies.items():
        save(pack(frames, who), os.path.join(args.assets, OUTPUTS[who]))


if __name__ == "__main__":
    main()
