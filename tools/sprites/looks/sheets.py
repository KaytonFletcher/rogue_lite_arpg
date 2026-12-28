"""Writes the smears and hit marks of every sword look; their bodies go into the fighters' own sheets
through ../sheet34.py. A look can be dropped by taking it out of poses.LOOKS and src/combat/looks.rs.

python3 tools/sprites/looks/sheets.py assets
"""
import argparse
import os
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "..", "art")]
import marks  # noqa: E402
import poses  # noqa: E402
import smears  # noqa: E402


def bodies(who):
    """{(state, facing, index): rgba 96x96}, a state for each look and one more for its backhand."""
    return {(state, facing, i): poses.image(who, frame, shown)
            for state, look, back in states(who) for facing in poses.FACINGS
            for i, (frame, shown) in enumerate(poses.frames(who, look, facing, back))}


def naked(who):
    """The same without the sword, for ../mend/wounds.py."""
    return {(state, facing, i): frame.body
            for state, look, back in states(who) for facing in poses.FACINGS
            for i, (frame, _) in enumerate(poses.frames(who, look, facing, back))}


def states(who):
    """In the order of their rows. Only the knight has a backhand, and not when he chops."""
    for look in poses.LOOKS:
        yield look, look, False
        if who == "knight" and look != "headsman":
            yield f"{look} back", look, True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets")
    folder = os.path.join(parser.parse_args().assets, "vfx")
    for look in poses.LOOKS:
        pictures = {f"swing_{look}.png": smears.sheet(look)}
        if look in marks.LOOKS:
            pictures[f"impact_{look}.png"] = marks.sheet(look)
        for name, array in pictures.items():
            path = os.path.join(folder, name)
            Image.fromarray(array).save(path, optimize=True)
            print(path, array.shape[1], "x", array.shape[0])


if __name__ == "__main__":
    main()
