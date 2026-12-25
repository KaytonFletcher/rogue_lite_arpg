"""Assembles the knight's axe, staff and unarmed sheets from their PixelLab strips: 13 columns x 21
rows of 64x64 frames, the LPC layout `AnimationSheet::knight` reads, cleaned onto the palette.
His sword sheet is a 3/4 one, packed by sheet34.py.

python3 tools/sprites/lpc_sheet.py

`pixellab/knight_<weapon>/` holds the strips as PixelLab's `pixelart_workbench join ... --as rows`
returned them (an 18px label header, then one row per direction in the order south, east, north,
west):

    rot.png      the four rotations, one row
    walk.png     8 frames per direction   -> rows 8-11, the rotation + 8 frames
    idle.png     4 frames per direction   -> rows 12-15
    attack.png   8 or 9 frames            -> rows 16-19; with 8 the rotation is put in front
    death.png    7 frames facing east     -> row 20

Loose specks (sparkle effects) under 24 pixels that don't touch the body are dropped.
Strips drawn on a bigger canvas (v3 animations come back at 80x80) are cropped to 64x64 at the
offset where their first frame best overlaps the rotation, so the feet stay put. LPC rows run
up, left, down, right.
"""
import os
import sys

import numpy as np
from PIL import Image
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "art"))
from clean import clean  # noqa: E402
from palette import PAL, srgb_to_oklab  # noqa: E402

HEADER = 18
BACKGROUND = (31, 37, 44)
CELL = 64
COLUMNS, ROWS = 13, 21
DIRECTIONS = ["south", "east", "north", "west"]  # row order in the PixelLab strips
LPC_ORDER = ["north", "west", "south", "east"]  # LPC row order: up, left, down, right
RAMPS = ["steel", "ash", "earth", "flesh", "cedar", "rust", "banner", "reed"]
# Grey cloth and steel snap to these first, so a neutral grey can't land on a warm ramp like flesh.
NEUTRAL_RAMPS = ["ash", "steel"]


def strip(path, rows):
    """Frames of a joined strip as [row][frame] RGBA arrays, background made transparent."""
    sheet = np.array(Image.open(path).convert("RGBA"))[HEADER:]
    # The strip is flattened onto a dark slate, so soft glow pixels came back as near-slate
    # colours; they count as background too, or they glue sparkles to the body.
    distance = np.abs(sheet[..., :3].astype(int) - BACKGROUND).max(-1)
    background = distance <= 10
    sheet[background] = 0
    size = sheet.shape[0] // rows
    columns = sheet.shape[1] // size
    return [[sheet[r * size:(r + 1) * size, c * size:(c + 1) * size] for c in range(columns)]
            for r in range(rows)]


def drop_specks(frame, smallest=24):
    """Clears loose bits (sparkles, stray effects) that don't touch the body: any connected
    piece under `smallest` pixels apart from the largest one."""
    solid = frame[..., 3] > 0
    labels, count = ndimage.label(solid, structure=np.ones((3, 3)))
    if count < 2:
        return frame
    sizes = ndimage.sum(solid, labels, range(1, count + 1))
    out = frame.copy()
    for index, size in enumerate(sizes, start=1):
        if size < smallest and size < sizes.max():
            out[labels == index] = 0
    return out


def snap_neutrals(sheet, max_chroma=0.015):
    """Snaps every opaque pixel whose OKLab chroma is under `max_chroma` to the nearest colour of
    NEUTRAL_RAMPS. They are exact palette colours then, so the cleaner keeps them."""
    colours = np.array([c for name in NEUTRAL_RAMPS for c in PAL[name]], np.uint8)
    lab_palette = srgb_to_oklab(colours)
    lab = srgb_to_oklab(sheet[..., :3])
    chroma = np.hypot(lab[..., 1], lab[..., 2])
    pick = (sheet[..., 3] > 0) & (chroma < max_chroma)
    nearest = np.argmin(((lab[pick][:, None] - lab_palette[None]) ** 2).sum(-1), axis=1)
    out = sheet.copy()
    out[pick, :3] = colours[nearest]
    return out


def fit(frames, rotation):
    """Crops a row of frames to 64x64 at the offset where frame 0 best matches the rotation."""
    size = frames[0].shape[0]
    if size == CELL:
        return frames
    target = rotation[..., 3] > 0
    best, offset = -1, (0, 0)
    for oy in range(size - CELL + 1):
        for ox in range(size - CELL + 1):
            window = frames[0][oy:oy + CELL, ox:ox + CELL, 3] > 0
            score = (window & target).sum() - (window ^ target).sum()
            if score > best:
                best, offset = score, (oy, ox)
    oy, ox = offset
    return [frame[oy:oy + CELL, ox:ox + CELL] for frame in frames]


def build(folder):
    rotations = dict(zip(DIRECTIONS, strip(os.path.join(folder, "rot.png"), 1)[0]))
    sheet = np.zeros((ROWS * CELL, COLUMNS * CELL, 4), np.uint8)

    def put(row, column, frame):
        sheet[row * CELL:(row + 1) * CELL, column * CELL:(column + 1) * CELL] = frame

    def place(name, first_row, count):
        """`count` frames per direction; one short, the rotation goes in front."""
        path = os.path.join(folder, name)
        if not os.path.exists(path):  # The unarmed knight has no attack.
            return
        rows = dict(zip(DIRECTIONS, strip(path, 4)))
        for offset, direction in enumerate(LPC_ORDER):
            frames = fit(rows[direction], rotations[direction])
            frames = [drop_specks(frame) for frame in frames[:count]]
            if len(frames) < count:
                frames.insert(0, rotations[direction])
            for column, frame in enumerate(frames):
                put(first_row + offset, column, frame)

    place("walk.png", 8, 9)
    place("idle.png", 12, 4)
    place("attack.png", 16, 9)
    death = fit(strip(os.path.join(folder, "death.png"), 1)[0], rotations["east"])
    for column, frame in enumerate(death[:7]):
        put(20, column, frame)
    return clean(snap_neutrals(sheet), scale=1, ramps=RAMPS, background="none")[0]


def main():
    for weapon in ("axe", "staff", "unarmed"):
        out = os.path.join(HERE, "..", "..", "assets", "player", f"knight_{weapon}.png")
        sheet = build(os.path.join(HERE, "pixellab", f"knight_{weapon}"))
        Image.fromarray(sheet).save(out)
        print("wrote", os.path.normpath(out))


if __name__ == "__main__":
    main()
