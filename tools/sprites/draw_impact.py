"""Draws the mark of a landed blow, in the 81 style colours. Blood needs no pictures: see
src/vfx/stains.wesl and src/vfx/flesh.wesl.

python3 tools/sprites/draw_impact.py assets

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
    sheet = star_sheet()
    path = os.path.join(parser.parse_args().assets, "vfx/impact.png")
    Image.fromarray(sheet).save(path, optimize=True)
    print(path, sheet.shape[1], "x", sheet.shape[0])


if __name__ == "__main__":
    main()
