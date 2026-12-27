"""Builds the animation bench: one HTML file to look at every frame, with the sword's path on top.

python3 tools/sprites/mend/bench.py assets OUT.html [--smear-only ASSETS] [--before FOLDER]

ASSETS is a copy of the assets built with --smear-only. FOLDER holds older copies of the sheets, under
the same names, to compare with.
"""
import argparse
import base64
import json
import os

import build
from check import check
from sword import tip

SHEETS = {"knight": ("player/knight_sword_34.png", 0, 12),
          "warrior": ("enemies/warrior_34.png", 4, None)}


def png(path):
    with open(path, "rb") as file:
        return "data:image/png;base64," + base64.b64encode(file.read()).decode()


def swords(name, state):
    """Hand and tip on every frame, by facing."""
    who = build.WHO[name]
    return {facing: [frame.at and [[frame.at[0] + 0.5, frame.at[1] + 0.5],
                                   [round(v, 1) for v in tip(who.SWORD, frame.at, frame.angle)]]
                     for frame in build.clip(name, state, facing)] for facing in build.FACINGS}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets")
    parser.add_argument("out")
    parser.add_argument("--before")
    parser.add_argument("--smear-only")
    args = parser.parse_args()
    data = {"trails": png(os.path.join(args.assets, "vfx/sword_swing.png")), "who": {}}
    if args.smear_only:
        data["trails_whole"] = png(os.path.join(args.smear_only, "vfx/sword_swing.png"))
    if args.before:
        data["trails_before"] = png(os.path.join(args.before, "sword_swing.png"))
    for name, (sheet, row, heavy) in SHEETS.items():
        who = build.WHO[name]
        broken, notes = check(name)
        if broken:
            raise SystemExit("\n".join(broken))
        entry = {"sheet": png(os.path.join(args.assets, sheet)), "fx": row, "heavy": heavy, "notes": notes,
                 "first": who.TRAIL, "clips": {}}
        if args.smear_only:
            entry["whole"] = png(os.path.join(args.smear_only, sheet))
        if args.before:
            entry["before"] = png(os.path.join(args.before, os.path.basename(sheet)))
        for state, seconds in who.SECONDS.items():
            entry["clips"][state] = {"seconds": seconds, "swords": swords(name, state),
                                     "strike": who.STRIKE if state == "attack" else []}
        data["who"][name] = entry
    here = os.path.dirname(os.path.abspath(__file__))
    with open(os.path.join(here, "bench.html"), encoding="utf-8") as file:
        page = file.read().replace("/*DATA*/null", json.dumps(data, separators=(",", ":")))
    with open(args.out, "w", encoding="utf-8") as file:
        file.write(page)
    print(args.out, len(page) // 1024, "KB")


if __name__ == "__main__":
    main()
