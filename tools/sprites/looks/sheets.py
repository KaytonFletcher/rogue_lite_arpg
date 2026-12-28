"""Writes the smears of both sword looks. The bodies, which they share, go into the fighters' own
sheets through ../sheet34.py.

python3 tools/sprites/looks/sheets.py assets
"""
import argparse
import os
import sys

from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import arms  # noqa: E402
import smears  # noqa: E402

# In the order of their rows, four directions each.
BLOWS = {"knight": ["first", "second", "third"], "warrior": ["chop"]}


def frames(who, blow, facing):
    return arms.knight_frames(blow, facing) if who == "knight" else arms.warrior_frames(facing)


def pictures(who, which):
    return {(blow, facing, i): frame[which] for blow in BLOWS[who] for facing in arms.FACINGS
            for i, frame in enumerate(frames(who, blow, facing))}


def bodies(who):
    """{(blow, facing, index): rgba 96x96}."""
    return pictures(who, 0)


def naked(who):
    """The same without the sword, for ../mend/wounds.py."""
    return pictures(who, 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets")
    folder = os.path.join(parser.parse_args().assets, "vfx")
    for look in smears.LOOKS:
        array = smears.sheet(look)
        path = os.path.join(folder, f"swing_{look}.png")
        Image.fromarray(array).save(path, optimize=True)
        print(path, array.shape[1], "x", array.shape[0])


if __name__ == "__main__":
    main()
