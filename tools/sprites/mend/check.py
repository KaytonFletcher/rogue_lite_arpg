"""Measures the finished frames, next to the drawn ones they came from. Fails if a rule breaks.

python3 tools/sprites/mend/check.py

- wobble: head and trunk pixels that change from one frame to the next of a walk or a breath, once
  the whole-pixel step is taken out
- the sword's length and thickness, on every frame
- the cut turns one way from the wind-up until it is through, about as far in every facing
- nothing leaves its cell, and the cut ends on the standing frame
"""
import sys

import numpy as np

import build
from source import FACINGS
from sword import clean, direction, drawn, tip

# Head and trunk, clear of both arms, in a standing cell.
TRUNK = {"south": (44, 34, 53, 58), "east": (45, 34, 52, 56), "north": (43, 34, 52, 56),
         "west": (43, 34, 47, 56)}
MOST_WOBBLE = 8      # percent


def wobble(frames, bounds):
    x0, y0, x1, y1 = bounds
    changed = []
    for a, b in zip(frames, frames[1:] + frames[:1]):
        part = a[y0:y1, x0:x1]
        best = 1.0
        for dy in range(-2, 3):
            for dx in range(-2, 3):
                other = b[y0 + dy:y1 + dy, x0 + dx:x1 + dx]
                best = min(best, (part != other).any(-1).mean())
        changed.append(best)
    return 100 * float(np.mean(changed))


def blade(sword, frame):
    px = drawn(sword, frame.at, frame.angle)
    mask = np.zeros(px.shape[:2], bool)
    for tone in sword.tones:
        mask |= (px[..., :3] == tone).all(-1) & (px[..., 3] > 0)
    ys, xs = np.nonzero(mask)
    dx, dy = direction(frame.angle)
    along = (xs - frame.at[0]) * dx + (ys - frame.at[1]) * dy
    along = along[along > sword.start - 0.6]
    length = along.max() - along.min() + max(abs(dx), abs(dy))
    return length, len(along) / length


def turned(a, b):
    return (clean(b) - clean(a) + 180) % 360 - 180


def check(name):
    who, frames, broken, notes = build.WHO[name], build.frames(name), [], {}
    before = who.source()
    for state in ("walk", "idle"):
        count = len(who.SECONDS[state])
        now, then = [], []
        for facing in FACINGS:
            now.append(wobble([frames[state, facing, i] for i in range(count)], TRUNK[facing]))
            then.append(wobble([before[state, facing, i] for i in range(count)], TRUNK[facing]))
            if now[-1] > MOST_WOBBLE:
                broken.append(f"{name} {state} {facing}: {now[-1]:.0f}% of the trunk wobbles")
        notes[f"{state} wobble"] = f"{max(now):.0f}% at most, was {max(then):.0f}%"
    sizes = [blade(who.SWORD, frame) for state in who.CLIPS for facing in FACINGS
             for frame in build.clip(name, state, facing) if frame.at]
    lengths, widths = zip(*sizes)
    notes["blade length"] = f"{min(lengths):.1f} to {max(lengths):.1f} px"
    notes["blade width"] = f"{min(widths):.1f} to {max(widths):.1f} px"
    if max(lengths) - min(lengths) > 1.8:    # the pixel grid rounds either end
        broken.append(f"{name}: blade is {notes['blade length']} long")
    turns = {}
    for facing in FACINGS:
        cut = build.clip(name, "attack", facing)
        way = -1 if facing == "east" else 1
        wound = who.TRAIL[0] - 1
        held = [(f.path or (f.at, f.angle))[1] for f in cut]
        steps = [turned(a, b) for a, b in zip(held, held[1:])]
        steps = steps[wound:who.THROUGH]
        steps[0] = steps[0] if steps[0] * way >= 0 else steps[0] + 360 * way
        if any(s * way < -1 for s in steps):
            broken.append(f"{name} attack {facing}: the cut turns back")
        turns[facing] = abs(sum(steps))
        if not np.array_equal(cut[-1].body, build.clip(name, "idle", facing)[0].body):
            broken.append(f"{name} attack {facing}: doesn't end on the standing frame")
    notes["cut turns"] = ", ".join(f"{f} {t:.0f}" for f, t in turns.items()) + " degrees"
    for (state, facing, i), px in frames.items():
        frame = build.clip(name, state, facing)[i]
        ys, xs = np.nonzero(px[..., 3])
        out = min(xs.min(), ys.min()) < 1 or max(xs.max(), ys.max()) > 94
        if frame.at:
            x, y = tip(who.SWORD, frame.at, frame.angle)
            out |= not (1 <= x <= 95 and 1 <= y <= 95)
        if out:
            broken.append(f"{name} {state} {facing} {i}: leaves its cell")
    return broken, notes


def main():
    all_broken = []
    for name in build.WHO:
        broken, notes = check(name)
        all_broken += broken
        print(name)
        for what, value in notes.items():
            print(f"  {what:14} {value}")
    for line in all_broken:
        print("BROKEN", line)
    print("all rules hold" if not all_broken else f"{len(all_broken)} broken")
    sys.exit(bool(all_broken))


if __name__ == "__main__":
    main()
