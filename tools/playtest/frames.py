"""Reads off a film which frame of his sheet the knight shows, and fails if he blinks: if he stands or
walks for a moment between two blows, or shows one frame of a blow twice. At full speed that looks
like a wiggle nobody can place.

python3 tools/playtest/frames.py OUT_air [--from 40 --to 200] [--all]

For the swings in the air that swings.py films, whose marks.json it needs. In a fight blood, flashes
and other bodies mislead it. --all prints every frame. The art here must be what the build had.
"""

import argparse
import itertools
import json
import sys

import cv2
import numpy as np

from game import REPO, WORK

sys.path.insert(0, str(REPO / "tools/sprites"))
import sheet34  # noqa: E402

SEARCH = 12  # pixels round where the reticle puts him
BLINK = 4  # frames at 60 a second: anyone who stands for longer means it
STANDING = ("idle", "walk")


def layered(body, smear, is_in_front):
    """A frame of a blow with as much of its smear as lies in the cell."""
    inset = (smear.shape[0] - body.shape[0]) // 2
    smear = smear[inset:-inset, inset:-inset]
    under, top = (body, smear) if is_in_front else (smear, body)
    return np.where(top[..., 3:] > 0, top, under)


def pictures():
    """(state, facing, frame), the pixels, their mask and where they lie in the cell."""
    sheet = cv2.imread(str(REPO / "assets" / sheet34.OUTPUTS["knight"]), cv2.IMREAD_UNCHANGED)
    smears = cv2.imread(str(REPO / "assets/vfx/swings.png"), cv2.IMREAD_UNCHANGED)
    size, wide, blows = sheet34.CELL, smears.shape[1] // sheet34.COLUMNS, sheet34.blows("knight")
    for state in ("idle", "walk", *blows, "dodge"):
        for facing in sheet34.DIRECTIONS:
            row = sheet34.row_of("knight", state, facing)
            for i in range(sheet34.COLUMNS):
                cell = sheet[row * size : (row + 1) * size, i * size : (i + 1) * size]
                if not cell.any():
                    break
                if state in blows:  # he is the first on the sheet of smears
                    y = (blows.index(state) * 4 + sheet34.DIRECTIONS.index(facing)) * wide
                    smear = smears[y : y + wide, i * wide : (i + 1) * wide]
                    cell = layered(cell, smear, facing == "south")
                ys, xs = np.nonzero(cell[..., 3])
                box = np.s_[ys.min() : ys.max() + 1, xs.min() : xs.max() + 1]
                mask = cv2.merge([(cell[box][..., 3] > 0).astype(np.uint8)] * 3)
                yield (state, facing, i), cell[box][..., :3].copy(), mask, (xs.min(), ys.min())


def shown(image, place, every):
    """The picture that fits best round `place`."""
    best = (np.inf, None)
    for name, px, mask, (left, top) in every:
        x, y = int(place[0]) - 48 + left - SEARCH, int(place[1]) - 48 + top - SEARCH
        height, width = px.shape[:2]
        part = image[max(y, 0) : y + height + 2 * SEARCH, max(x, 0) : x + width + 2 * SEARCH]
        if part.shape[0] < height or part.shape[1] < width:
            continue
        off = cv2.matchTemplate(part, px, cv2.TM_SQDIFF, mask=mask).min() / mask[..., 0].sum()
        best = min(best, (float(off), name))
    return best[1]


def blinks(names, first):
    """What goes wrong from one frame to the next."""
    runs, at = [], first
    for name, group in itertools.groupby(names):
        count = len(list(group))
        runs.append((name, at, count))
        at += count
    spells = []
    for is_standing, group in itertools.groupby(runs, key=lambda run: run[0][0] in STANDING):
        group = list(group)
        spells.append((is_standing, group[0][1], sum(run[2] for run in group)))
    for is_standing, start, count in spells[1:-1]:
        if is_standing and count <= BLINK:
            yield f"frame {start}: he stands for {count} between two blows"
    for a, b in zip(runs, runs[1:]):
        same = a[0][:2] == b[0][:2] and a[0][0] not in STANDING
        if same and 0 < a[0][2] - b[0][2] and b[0][2] > 0:
            yield f"frame {b[1]}: {b[0][0]} goes back from frame {a[0][2]} to {b[0][2]}"


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("run")
    parser.add_argument("--from", type=int, dest="first")
    parser.add_argument("--to", type=int)
    parser.add_argument("--all", action="store_true")
    args = parser.parse_args()
    folder = WORK / args.run
    marks = json.loads((folder / "marks.json").read_text())
    path = marks["path"]
    if args.first is None:
        args.first = max(marks.get("south", 0) - 4, 0)
    every, last = list(pictures()), min(args.to or len(path), len(path))
    names = []
    for number in range(args.first, last):
        image = cv2.imread(str(folder / f"{number:05d}.png"))
        names.append(shown(image, path[number], every))
        if args.all:
            print(number, *names[-1])
    blows = [name for name, _ in itertools.groupby(name[:2] for name in names)
             if name[0] not in STANDING]
    print(f"{len(names)} frames, {len(blows)} blows:", ", ".join(" ".join(blow) for blow in blows))
    wrong = list(blinks(names, args.first))
    print("\n".join(wrong) or "no blinks")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
