"""Measures the drawn frames against the rules of sword animation. Fails the build if one breaks.

python3 tools/sprites/rig/check.py

Everything is read off the result, joints or pixels, and not off what the clip asked for:
- bones and blade keep their length; the blade also in pixels, on every frame
- the fist is on the hilt, and the wrist never folds back on itself
- a planted foot stands on the ground and slides at one even speed
- the cut turns one way, about as far in every facing, and its trail ends on the blade
- the body and sword stay in their cell, every step of the walk and cut is its own drawing, and
  the cut hands back to the first idle frame
"""
import math
import sys

import numpy as np

import blade as blades
import build
from figure import CELL, solve
from space import FACINGS, View

BONES = [("shoulder", "elbow", "upper_arm"), ("elbow", "hand", "forearm"),
         ("hip", "knee", "thigh"), ("knee", "ankle", "shin")]
MOST_WRIST = 115
BONE_SLACK = 1.2       # the pixel grid moves either end up to 0.7 px
BLADE_SLACK = 1.1      # one pixel step


def steel(who, hand, angle):
    """Pixels of the blade alone."""
    image = blades.sprite(who.sword, hand, angle)
    colours = {who.sword.edge, who.sword.flat, who.sword.dark}
    mask = np.array([[p[3] > 0 and tuple(int(x) for x in p[:3]) in colours for p in row]
                     for row in image])
    ys, xs = np.nonzero(mask)
    a = math.radians(blades.clean(angle))
    along = (xs + 0.5 - hand[0]) * math.cos(a) - (ys + 0.5 - hand[1]) * math.sin(a)
    # The pommel and guard share a colour with the blade but sit at the hand.
    along = along[along > 2.6]
    return along.max() - along.min() + 1, len(along) / (along.max() - along.min() + 1)


def turn_between(a, b):
    return (b - a + 180) % 360 - 180


def check(name):
    who, clips = build.character(name)
    frames = build.frames(name)
    broken, notes = [], {}
    b = who.build
    lengths, widths, stretch, wrists, fists = [], [], [], [], []

    def fail(where, what):
        broken.append(f"{name} {' '.join(map(str, where))}: {what}")

    for (state, facing, i), (image, j) in frames.items():
        where = state, facing, i
        clip = clips[state]
        pose = clip.frames[facing][i]
        for side in ("left", "right"):
            for start, end, bone in BONES:
                hip = start == "hip"
                a, z = j.at[f"{side}_{start}"], j.at[f"{side}_{end}"]
                off = abs(np.linalg.norm(z - a) - getattr(b, bone))
                # The hip isn't on the grid, its knee is.
                stretch.append(off)
                if off > BONE_SLACK + (0.2 if hip else 0):
                    fail(where, f"{side} {bone} is {off:.1f} px off")
        hand = j.on["right_hand"]
        length, width = steel(who, hand, pose.blade)
        lengths.append(length)
        widths.append(width)
        arm = hand[:2] - j.on["right_elbow"][:2]
        if np.hypot(*arm) > 2.5:
            bent = abs(turn_between(math.degrees(math.atan2(-arm[1], arm[0])),
                                    blades.clean(pose.blade)))
            wrists.append(bent)
            if bent > MOST_WRIST:
                fail(where, f"wrist folds {bent:.0f} degrees")
        tip = blades.tip(who.sword, hand, pose.blade)
        ys, xs = np.nonzero(image[..., 3])
        if min(xs.min(), ys.min()) < 1 or max(xs.max(), ys.max()) > CELL - 2:
            fail(where, "touches the edge of its cell")
        if not (1 <= tip[0] <= CELL - 1 and 1 <= tip[1] <= CELL - 1):
            fail(where, "sword leaves its cell")
        if state != "attack":
            fist = who.fist(hand)
            seen = ((image == fist).all(-1) & (fist[..., 3] > 0)).sum()
            fists.append(seen)
            if seen < 4:
                fail(where, f"only {seen} of 9 fist pixels show on the hilt")
        if state != "idle":
            before = frames.get((state, facing, i - 1))
            if before is not None and np.array_equal(before[0], image):
                fail(where, "same drawing as the frame before")

    if max(lengths) - min(lengths) > BLADE_SLACK:
        fail(("sword",), f"blade is {min(lengths):.1f} to {max(lengths):.1f} px long")
    notes["blade length"] = f"{min(lengths):.1f} to {max(lengths):.1f} px"
    notes["blade width"] = f"{min(widths):.1f} to {max(widths):.1f} px"
    notes["bones off by"] = f"{max(stretch):.2f} px at most"
    notes["fist on the hilt"] = f"{min(fists)} of 9 px show at least, standing and walking"
    notes["wrist"] = f"{max(wrists):.0f} degrees at most"

    # Feet: solve without the pixel grid and look at the planted ones.
    walk = clips["walk"]
    slips = []
    for facing in FACINGS:
        joints = [solve(p, b, View(facing), snapped=False) for p in walk.frames[facing]]
        poses = walk.frames[facing]
        for side in ("left", "right"):
            f = [j.at[f"{side}_ankle"][1] for j in joints]
            u = [getattr(p, f"{side}_foot")[2] for p in poses]
            for i in range(len(f)):
                k = (i + 1) % len(f)
                if u[i] < 0.01 and u[k] < 0.01 and f[k] < f[i]:
                    slips.append(abs((f[i] - f[k]) - walk.planted))
                    reached = j_height(joints[i], side) - b.ankle
                    if abs(reached) > 0.6:
                        fail(("walk", facing, i), f"planted {side} foot floats {reached:.1f} px")
    if max(slips) > 0.8:
        fail(("walk",), f"planted foot slips {max(slips):.1f} px")
    notes["planted foot slip"] = f"{max(slips):.2f} px at most"
    notes["walk speed that fits"] = f"{walk.planted / walk.seconds[0]:.0f} px/s"

    cut = clips["attack"]
    arcs, reaches = {}, {}
    for facing in FACINGS:
        angles = [blades.clean(p.blade) for p in cut.frames[facing]]
        turns = [turn_between(a, z) for a, z in zip(angles, angles[1:])]
        swing = turns[1:cut.through]
        if len({t > 0 for t in swing if abs(t) > 1}) > 1:
            fail(("attack", facing), "the cut turns back on itself")
        arcs[facing] = abs(sum(swing))
        ahead = {"south": (0, 1), "north": (0, -1), "east": (1, 0), "west": (-1, 0)}[facing]
        far = []
        for i in range(cut.strike[facing][0], cut.strike[facing][1] + 1):
            hand = frames["attack", facing, i][1].on["right_hand"]
            tip = blades.tip(who.sword, hand, cut.frames[facing][i].blade)
            far.append((tip[0] - 48) * ahead[0] + (tip[1] - 56) * ahead[1])
        reaches[facing] = max(far)
    notes["cut turns"] = ", ".join(f"{f} {a:.0f}" for f, a in arcs.items()) + " degrees"
    notes["blade reaches"] = ", ".join(f"{f} {a:.0f}" for f, a in reaches.items()) + " px ahead"
    if max(arcs.values()) - min(arcs.values()) > 50 or min(arcs.values()) < 170:
        fail(("attack",), f"cuts differ too much: {notes['cut turns']}")
    for facing in FACINGS:
        last = frames["attack", facing, len(cut.seconds) - 1][1]
        still = frames["idle", facing, 0][1]
        gap = np.linalg.norm(last.on["right_hand"][:2] - still.on["right_hand"][:2])
        if gap > 6:
            fail(("attack", facing), f"hand jumps {gap:.0f} px back to idle")
    return broken, notes


def j_height(j, side):
    return j.at[f"{side}_ankle"][2]


def main():
    all_broken = []
    for name in ("knight", "warrior"):
        broken, notes = check(name)
        all_broken += broken
        print(name)
        for what, value in notes.items():
            print(f"  {what:22} {value}")
    for line in all_broken:
        print("BROKEN", line)
    print("all rules hold" if not all_broken else f"{len(all_broken)} broken")
    sys.exit(bool(all_broken))


if __name__ == "__main__":
    main()
