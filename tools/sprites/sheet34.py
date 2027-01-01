"""Packs the approved 3/4 characters (knight, Kingdom warrior, Risen) into the sheets the game reads.

python3 tools/sprites/sheet34.py tools/sprites/pixellab34 assets

mend/ goes over the knight's and the warrior's standing, walking and dodging, blows/ draws their
attacks. The mages are mage.py's. The deaths and the Risen are as they came, with our swords in hand. The smears are blows/smears.py's.

pixellab34/ holds the PixelLab strips exactly as its read-only tools returned them: `join --as
rows` sheets for the bodies (an 18px label header, frames on flat slate). Nothing is recoloured.

Every body frame goes into a 96x96 cell, centred: PixelLab draws south on 96px and the other
directions on 80px, and the feet only line up when the canvases share a centre (Game Bible, Art
pipeline 8). A sheet is 10 columns wide. Its rows are the same for every fighter: idle and walk, four
each in the order down, right, up, left, then the one-direction death, then four for each blow, and
last what only some have: the knight's dodge with him on his knees (kneel.py) after it, and the Risen standing up (rise.py) facing right and
left, and then, for who can be stopped in the middle of a blow, that. `AnimationSheet` in src/character/animation.rs counts them the same way.
"""
import argparse
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "mend"))
import kneel  # noqa: E402
import mage  # noqa: E402
import rearmed  # noqa: E402
import rise  # noqa: E402
import worn  # noqa: E402

STRIPS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "pixellab34")
HEADER = 18
SLATE = (31, 37, 44)
CELL = 96
COLUMNS = 10
DEATH = 8            # its row, after idle and walk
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


def row_of(who, state, direction):
    """Where a clip lies in the packed sheet of `who`."""
    names = ["cast"] if who in mage.ORDERS else blows(who)
    first = {"idle": 0, "walk": 4, "death": DEATH, "dodge": DEATH + 1 + 4 * len(names)}
    first |= {name: DEATH + 1 + 4 * i for i, name in enumerate(names)}
    if state == "rise":
        return first["dodge"] + rise.SIDES.index(direction)
    first["stopped"] = first["dodge"] + (2 if who == "risen" else 0)
    return first[state] + (0 if state == "death" else DIRECTIONS.index(direction))


def kit():
    """blows/kit.py, which reads the strips through this file."""
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "blows"))
    import kit
    return kit


def blows(who):
    """The names of a fighter's blows in the order of their rows."""
    return list(kit().fighter(who).blows)


def finished(who, frames, naked=False):
    """`frames` with what mend/ and blows/ make of them; `naked` for the bodies without a sword."""
    import build as mend  # it reads the strips through this file
    out = {key: px for key, px in frames.items() if key[0] != "attack"}
    out |= {key: frame.body if naked else held(frame, kit().fighter(who).sword)
            for key, frame in rearmed.frames(who).items()}
    if who not in mend.WHO:
        # Before he stood up he was a warrior, and lay as one.
        out |= rise.frames(finished("warrior", approved("warrior"), naked), out)
    elif naked:
        out |= {(state, facing, i): frame.body for state in mend.WHO[who].CLIPS
                for facing in DIRECTIONS for i, frame in enumerate(mend.clip(who, state, facing))}
    else:
        out |= mend.frames(who)
    out |= {(blow, facing, i): drawn.naked if naked else drawn.px for blow in blows(who)
            for facing in DIRECTIONS for i, drawn in enumerate(kit().frames(who, blow, facing))}
    if kit().fighter(who).stopped:
        out |= {("stopped", facing, i): drawn.naked if naked else drawn.px for facing in DIRECTIONS
                for i, drawn in enumerate(kit().stopped(who, facing))}
    if who == "risen" and not naked:
        out = {key: worn.worn(px, is_down(*key)) for key, px in out.items()}
        out = {key: worn.hollow(px) if key[1] == "south" and not is_down(*key) and key[0] in FACED
               else px for key, px in out.items()}
    return out


def swords(who):
    """{(state, facing, index): (hand, angle)} for every finished frame, or None where the smear is the sword.
    The second half of a mirrored pair is missing: it is the first turned round."""
    import build as mend
    out = {key: (frame.at, frame.angle) for key, frame in rearmed.frames(who).items()}
    if who in mend.WHO:
        out |= {(state, facing, i): (frame.at, frame.angle) for state in mend.WHO[who].CLIPS
                for facing in DIRECTIONS for i, frame in enumerate(mend.clip(who, state, facing))}
    for blow in blows(who):
        hidden = kit().fighter(who).blows[blow].hidden
        out |= {(blow, facing, i): None if i in hidden else (drawn.at, drawn.angle) for facing in DIRECTIONS
                for i, drawn in enumerate(kit().frames(who, blow, facing))}
    if kit().fighter(who).stopped:
        out |= {("stopped", facing, i): (drawn.at, drawn.angle) for facing in DIRECTIONS
                for i, drawn in enumerate(kit().stopped(who, facing))}
    if who == "knight":
        out |= {("dodge", "east", kneel.FIRST_COLUMN + i): kneel.HOLDS for i in range(3)}
    return out


# Where a Risen is seen from the front and upright.
FACED = ("idle", "walk", "cut", "arm first", "drill", "furrow", "stopped")


def is_down(state, _, index):
    """Whether a Risen lies or sits on a frame."""
    return (state == "death" and index > 1) or (state == "rise" and index < 5)


def pack(frames, who):
    rows = 1 + max(row_of(who, state, direction) for state, direction, _ in frames)
    out = np.zeros((CELL * rows, CELL * COLUMNS, 4), np.uint8)
    for (state, direction, c), cell in frames.items():
        row = row_of(who, state, direction)
        out[row * CELL:(row + 1) * CELL, c * CELL:(c + 1) * CELL] = cell
    return out


def held(frame, sword):
    from sword import held as with_sword
    return with_sword(frame.body, sword, frame.at, frame.angle, frame.behind)


def approved(who, source=STRIPS):
    """The strips of `who`, and the knight on his knees."""
    frames = load_bodies(os.path.join(source, who), BODIES[who])
    return frames | kneel.frames() if who == "knight" else frames


def save(array, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    Image.fromarray(array).save(path, optimize=True)
    print(path, array.shape[1], "x", array.shape[0])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source")
    parser.add_argument("assets")
    args = parser.parse_args()
    for who in BODIES:
        frames = finished(who, approved(who, args.source))
        save(pack(frames, who), os.path.join(args.assets, OUTPUTS[who]))
    soldiers = approved("warrior", args.source)
    for who in mage.ORDERS:
        save(pack(mage.frames(who, soldiers), who),
             os.path.join(args.assets, f"enemies/{who}_34.png"))


if __name__ == "__main__":
    main()
