"""Builds the animation bench: one HTML file to look at every frame, with the skeleton on top.

python3 tools/sprites/rig/bench.py assets OUT.html [--before FOLDER]

FOLDER holds older copies of the sheets, under the same names, to compare with.
"""
import argparse
import base64
import json
import os

import blade as blades
import build
from check import check

SHEETS = {"knight": ("player/knight_sword_34.png", 0), "warrior": ("enemies/warrior_34.png", 4)}
# Frames and times of the clips the rig replaced.
BEFORE = {"knight": {"idle": [0.3] * 4, "walk": [0.1] * 8},
          "warrior": {"idle": [0.3] * 4, "walk": [0.1] * 8}}


def png(path):
    with open(path, "rb") as file:
        return "data:image/png;base64," + base64.b64encode(file.read()).decode()


def joints(who, clip, state, frames):
    out = {}
    for facing in build.FACINGS:
        out[facing] = []
        for i, pose in enumerate(clip.frames[facing]):
            on = frames[state, facing, i][1].on
            points = {name: [round(float(q), 1) for q in p[:2]] for name, p in on.items()}
            points["tip"] = [round(q, 1) for q in blades.tip(who.sword, on["right_hand"], pose.blade)]
            out[facing].append(points)
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets")
    parser.add_argument("out")
    parser.add_argument("--before")
    args = parser.parse_args()
    data = {"trails": png(os.path.join(args.assets, "vfx/sword_swing.png")), "who": {}}
    if args.before:
        data["trails_before"] = png(os.path.join(args.before, "sword_swing.png"))
    for name, (sheet, row) in SHEETS.items():
        who, clips = build.character(name)
        frames = build.frames(name)
        broken, notes = check(name)
        if broken:
            raise SystemExit("\n".join(broken))
        entry = {"sheet": png(os.path.join(args.assets, sheet)), "fx": row, "notes": notes,
                 "first": clips["attack"].smear[0], "clips": {}}
        if args.before:
            entry["before"] = png(os.path.join(args.before, os.path.basename(sheet)))
        for state, clip in clips.items():
            strike = sorted({i for a, z in clip.strike.values() for i in range(a, z + 1)})
            entry["clips"][state] = {"seconds": clip.seconds, "strike": strike,
                                     "joints": joints(who, clip, state, frames)}
            if args.before and state in BEFORE[name]:
                entry["clips"][state]["before"] = BEFORE[name][state]
        data["who"][name] = entry
    here = os.path.dirname(os.path.abspath(__file__))
    with open(os.path.join(here, "bench.html"), encoding="utf-8") as file:
        page = file.read().replace("/*DATA*/null", json.dumps(data, separators=(",", ":")))
    with open(args.out, "w", encoding="utf-8") as file:
        file.write(page)
    print(args.out, len(page) // 1024, "KB")


if __name__ == "__main__":
    main()
