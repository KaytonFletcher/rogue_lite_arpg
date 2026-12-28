"""Where a fighter's wounds are on every frame of his sheet, for src/vfx/flesh.rs.

python3 tools/sprites/mend/wounds.py src/vfx/wounds [--preview OUT.png]

A wound stays on the part of the body it was struck on: the same ten places are found again on each
frame, always on a pixel of cloth, mail or skin inside the outline, never on air or on the sword.
Each file holds rows by columns by PLACES times three bytes: x and y in the cell, and how many
pixels blood can run down from there before the body ends.
"""
import argparse
import os
import sys

import numpy as np
from PIL import Image
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..")]
import build  # noqa: E402
import sheet34  # noqa: E402

COLUMNS = 10
# (across, down): across in halves of the trunk from its middle, down from the top of the head to
# the soles. In the order fighters without a seed of their own would open them.
PLACES = [(-0.1, 0.44), (0.65, 0.40), (-0.6, 0.55), (0.35, 0.57), (-0.45, 0.74), (0.3, 0.22),
          (-0.85, 0.42), (0.5, 0.78), (0.1, 0.33), (0.8, 0.52)]
# Half the width of the trunk by facing; for the death, of a body on its side.
HALF = {"south": 7, "north": 7, "east": 4, "west": 4}
LONGEST_RUN = 17
DARKEST = 62        # sum of the channels: darker is outline


def flesh(px):
    """What can show a wound: opaque, not outline, and not a lone pixel at the edge."""
    solid = px[..., 3] > 0
    lit = px[..., :3].astype(int).sum(-1) > DARKEST
    inside = ndimage.binary_erosion(solid, np.ones((3, 3), bool))
    return solid & lit & inside


def without_steel(px):
    """The Risen's sword is part of its drawing: take away what is as thin as a blade and pale."""
    out = px.copy()
    solid = px[..., 3] > 0
    trunk = ndimage.binary_opening(solid, np.ones((6, 6), bool))
    near = ndimage.binary_dilation(trunk, np.ones((3, 3), bool), iterations=2)
    out[solid & ~near] = 0
    return out


def runs(mask, solid, x, y):
    """Pixels straight down that are still body."""
    length = 0
    while length < LONGEST_RUN and y + length + 1 < 96 and solid[y + length + 1, x]:
        length += 1
    return length


def nearest(mask, x, y, taken):
    """The fleshy pixel closest to where the place should be, apart from the others."""
    ys, xs = np.nonzero(mask)
    far = (xs - x) ** 2 + (ys - y) ** 2 * 1.0
    for tx, ty in taken:
        far += np.where((xs - tx) ** 2 + (ys - ty) ** 2 < 9, 60, 0)
    k = int(np.argmin(far))
    return int(xs[k]), int(ys[k])


def upright(px, facing):
    mask, solid = flesh(px), px[..., 3] > 0
    trunk = ndimage.binary_opening(solid, np.ones((7, 7), bool))
    trunk = trunk if trunk.any() else solid
    ys, xs = np.nonzero(solid)
    top, bottom = ys.min(), ys.max()
    # A cloak in the wind or a raised arm must not pull the middle over: go by the head and, half
    # way down, by the thick of the body nearest under it.
    head = np.median(xs[ys < top + 9])
    tys, txs = np.nonzero(trunk)
    band = (tys > top + 16) & (tys < top + 30) & (np.abs(txs - head) < 11)
    waist = np.median(txs[band]) if band.any() else head
    waist = float(np.clip(waist, head - 5, head + 5))
    out = []
    for across, down in PLACES:
        y = top + down * (bottom - top)
        t = np.clip((down - 0.15) / 0.4, 0, 1)
        out.append(nearest(mask, head + (waist - head) * t + across * HALF[facing], y, out))
    return [(x, y, runs(mask, solid, x, y)) for x, y in out]


def fallen(px, frame):
    """On the way down and on the ground: spread over the thick of the body, the trunk first."""
    solid = px[..., 3] > 0
    thick = ndimage.distance_transform_edt(solid)
    mask = flesh(px)
    ys, xs = np.nonzero(mask)
    order, out = thick[ys, xs].copy(), []
    for _ in PLACES:
        far = np.full(len(xs), 9.0)
        for x, y in out:
            far = np.minimum(far, np.hypot(xs - x, ys - y))
        k = int(np.argmax(np.minimum(order, 5) + np.minimum(far, 8) * 1.2))
        out.append((int(xs[k]), int(ys[k])))
    # Blood runs to the ground on the way down and has none left to run on it.
    return [(x, y, 0 if frame > 2 else min(runs(mask, solid, x, y), 6)) for x, y in out]


def frames_of(who):
    """{(state, facing, index): the body without its sword}"""
    source = os.path.join(HERE, "..", "pixellab34", who)
    frames = {k: without_steel(v) for k, v in
              sheet34.load_bodies(source, sheet34.BODIES[who]).items()}
    if who in build.WHO:
        frames |= {(state, facing, i): frame.body for state in build.WHO[who].CLIPS
                   for facing in sheet34.DIRECTIONS
                   for i, frame in enumerate(build.clip(who, state, facing))}
        frames |= sheet34.look_sheets().naked(who)
    return frames


def table(who):
    frames = frames_of(who)
    rows = 1 + max(sheet34.row_of(state, facing, who) for state, facing, _ in frames)
    out = np.zeros((rows, COLUMNS, len(PLACES), 3), np.uint8)
    for (state, facing, i), px in frames.items():
        out[sheet34.row_of(state, facing, who), i] = \
            fallen(px, i) if state == "death" else upright(px, facing)
    return out


def preview(tables, path):
    boards = []
    for who, places in tables.items():
        sheet = sheet34.pack({**frames_of(who)}, who)
        for r in range(places.shape[0]):
            for col in range(COLUMNS):
                for x, y, run in places[r, col].tolist():
                    if x:
                        sheet[r * 96 + y:r * 96 + y + run + 1, col * 96 + x] = (166, 0, 17, 255)
                        sheet[r * 96 + y, col * 96 + x] = (255, 240, 60, 255)
        boards.append(Image.fromarray(sheet))
    height = max(b.height for b in boards)
    out = Image.new("RGBA", (sum(b.width for b in boards), height), (66, 84, 60, 255))
    left = 0
    for board in boards:
        out.alpha_composite(board, (left, 0))
        left += board.width
    out.save(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out")
    parser.add_argument("--preview")
    args = parser.parse_args()
    os.makedirs(args.out, exist_ok=True)
    tables = {who: table(who) for who in sheet34.BODIES}
    for who, places in tables.items():
        with open(os.path.join(args.out, f"{who}.bin"), "wb") as file:
            file.write(places.tobytes())
        print(who, places.shape)
    if args.preview:
        preview(tables, args.preview)


if __name__ == "__main__":
    main()
