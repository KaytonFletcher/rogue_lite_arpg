"""The Leavings: game that was shot and left to rot, pulled together again by the blood that soaked into the
ground there. An elk of bones over nothing, with a fifth leg that was a man's.

python3 tools/sprites/leavings.py assets/enemies/leavings.png      writes its sheet
python3 tools/sprites/leavings.py --look OUT.png                   looks at it, enlarged

It is one skeleton in space, x ahead, y to its right and z up, in pixels, and every picture is that seen from
one side. So its bones keep their length, and all four directions agree. Every bone also has a place in the
heap it starts as and falls back into (`heap`).

The rows are those of the other fighters (sheet34.py): idle and walk, four each in the order down, right, up,
left, its death, four for each blow, it pulling itself together, to the right and to the left, and
four for a blow of it that is stopped. Its cells
are 160 pixels and its soles stand on row 111, as far below the middle as everyone's.
"""
import argparse
import math
import os
import sys

import numpy as np
from PIL import Image
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "art")]
from palette import c  # noqa: E402

CELL, COLUMNS, SOLES = 160, 10, 111
# How much of a step toward us is seen as a step down.
SLANT = 0.5
FACINGS = ("south", "east", "north", "west")
INK = c("ash", 0)
NEAR = (c("ash", 7), c("ash", 6), c("ash", 4))
MID = (c("ash", 6), c("ash", 5), c("ash", 3))
FAR = (c("ash", 5), c("ash", 3), c("ash", 2))
BLOOD = (c("blood", 1), c("blood", 2))


def v(*values):
    return np.array(values, float)


def bend(top, low, upper, lower, ahead):
    """The joint between two bones, to the front (1) or the back (-1) of the line between their ends."""
    way = low - top
    far = min(max(np.linalg.norm(way), 1e-6), upper + lower - 0.01)
    along = (upper ** 2 - lower ** 2 + far ** 2) / (2 * far)
    off = math.sqrt(max(upper ** 2 - along ** 2, 0))
    unit = way / np.linalg.norm(way)
    side = v(-unit[2], 0, unit[0]) * -ahead
    return top + unit * along + side * off


def turn(point, about, pitch=0.0, yaw=0.0):
    """`point` nodding down by `pitch` and turned to its right by `yaw`, in degrees."""
    x, y, z = point - about
    a, b = math.radians(pitch), math.radians(yaw)
    x, z = x * math.cos(a) + z * math.sin(a), -x * math.sin(a) + z * math.cos(a)
    x, y = x * math.cos(b) - y * math.sin(b), x * math.sin(b) + y * math.cos(b)
    return about + v(x, y, z)


def stand(feet=None, rise=0.0, pitch=0.0, ribs=0.0, neck=0.0, yaw=0.0, belly=1.0, ahead=0.0, drag=0.0):
    """Its bones as {name: (from, to, half width there, half width here)}. `feet` is (ahead, up) for front
    right, front left, back right, back left and the man's; `rise` lifts the trunk, `pitch` lowers its front;
    `ribs` opens them, `neck` lowers the skull and `yaw` turns it; `belly` is how much nothing is in it."""
    feet = feet or [(0, 0)] * 5
    hips = v(-20, 0, 33 + rise)

    def trunk(x, y, z):
        return turn(v(x + ahead, y, z + rise), v(-18 + ahead, 0, 33 + rise), pitch)
    spine = [trunk(*p) for p in ((-25, 0, 34), (-13, 0, 42), (1, 0, 43), (15, 0, 39), (25, 0, 31))]
    bones = {f"spine {i}": (a, b, r, s) for i, (a, b, r, s) in
             enumerate(zip(spine, spine[1:], (2.0, 2.6, 3.0, 2.6), (2.6, 3.0, 2.6, 2.0)))}
    bones["tail"] = (spine[0], spine[0] + v(-5, 0, -7), 1.4, 0.7)
    for i, (x, long) in enumerate(((-13, 13), (-7, 16), (-1, 17), (5, 16), (11, 13))):
        for side in (-1, 1):
            out = 9.5 + ribs * 4
            a, b, d = trunk(x, side * 1.5, 41), trunk(x - 2.5, side * out, 41 - long * 0.5), \
                trunk(x + 0.5, side * (5.5 + ribs * 8), 41 - long)
            bones[f"rib {i} {side} up"] = (a, b, 1.0, 1.0)
            bones[f"rib {i} {side} down"] = (b, d, 1.0, 0.6)
    for n, side in ((0, 1), (1, -1)):
        top, foot = trunk(12, side * 7, 35), v(14 + ahead + feet[n][0], side * 8, feet[n][1])
        knee = bend(top, foot, 17.5, 18, 1)
        bones[f"front {side} up"] = (top, knee, 2.7, 1.7)
        bones[f"front {side} down"] = (knee, foot, 1.7, 1.2)
    for n, side in ((2, 1), (3, -1)):
        top, foot = trunk(-20, side * 6.5, 35), v(-20 + ahead + feet[n][0], side * 8, feet[n][1])
        hock = foot + v(-4, 0, 13)
        knee = bend(top, hock, 15, 13.5, 1)
        bones[f"back {side} up"] = (top, knee, 3.1, 2.0)
        bones[f"back {side} shin"] = (knee, hock, 1.9, 1.5)
        bones[f"back {side} down"] = (hock, foot, 1.5, 1.2)
    top, foot = trunk(-4, 3, 28), v(-7 + ahead + feet[4][0], 4, feet[4][1])
    knee = bend(top, foot, 14.5, 14.5, 1)
    bones["man up"], bones["man down"] = (top, knee, 1.7, 1.4), (knee, foot, 1.4, 1.0)
    bones["man foot"] = (foot, foot + v(5, 0, 0.5), 1.1, 0.8)
    base = spine[-1]

    def head(x, y, z):
        return turn(base + v(x, y, z), base, neck, yaw)
    bones["skull"] = (head(0, 0, 0), head(7, 0, -5), 4.6, 3.6)
    bones["snout"] = (head(7, 0, -5), head(16, 0, -13), 3.2, 1.7)
    for side in (-1, 1):
        root, fork, tine = head(0, side * 3, 3), head(-5, side * 12, 10), head(-3, side * 21, 18)
        bones[f"antler {side} root"] = (root, fork, 1.7, 1.4)
        bones[f"antler {side} beam"] = (fork, tine, 1.4, 1.1)
        bones[f"antler {side} tip"] = (tine, head(-6, side * 23, 29), 1.0, 0.6)
        bones[f"antler {side} tine"] = (fork, head(6, side * 11, 20), 1.1, 0.8)
        bones[f"antler {side} tine tip"] = (head(6, side * 11, 20), head(9, side * 9, 27), 0.8, 0.5)
        bones[f"antler {side} prong"] = (tine, head(5, side * 28, 24), 0.9, 0.5)
        bones[f"antler {side} low"] = (fork, head(6, side * 17, 9), 0.9, 0.5)
    spots = {"belly": (trunk(-1, 0, 32), (18 * belly, (8.5 + 3 * ribs) * belly, 9 * belly)),
             "chest": (trunk(9, 0, 31), (8 * belly, 7 * belly, 9 * belly)), "eye": (head(4, 3.4, -1), None), "other eye": (head(4, -3.4, -1), None), "hips": (hips, None)}
    return bones, spots


def chance(name, salt):
    value = math.sin(sum(ord(ch) * (i + 3) for i, ch in enumerate(name)) * 0.731 + salt * 7.77) * 43758.5453
    return value - math.floor(value)


def heap():
    """Every bone lying in the heap, as long as it is when it stands. Skull and antlers on top."""
    bones, _ = stand()
    out = {}
    for name, (a, b, r, s) in bones.items():
        long = np.linalg.norm(b - a)
        angle = chance(name, 1) * math.tau
        away = 3 + 15 * chance(name, 2)
        where = chance(name, 3) * math.tau
        middle = v(math.cos(where) * away * 1.25, math.sin(where) * away * 0.9, 1.5 + 5 * chance(name, 4) * (1 - away / 20))
        half = v(math.cos(angle), math.sin(angle), 0) * long / 2
        out[name] = (middle - half, middle + half, r, s)
    shown, _ = stand(neck=35)
    down = shown["skull"][0] - v(6, -5, 7)
    for name, (a, b, r, s) in shown.items():
        if name.split()[0] in ("skull", "snout", "antler"):
            out[name] = (a - down, b - down, r, s)
    return out


HEAP = heap()
ORDER = ("front", "back", "man", "spine", "tail", "rib", "skull", "snout", "antler")


def between(bones, come):
    """Every bone on its way from the heap to its place: `come` says how far, 0 to 1, by the part it is of."""
    out = {}
    for name, (a, b, r, s) in bones.items():
        part = come[name.split()[0]]
        t = part * part * (3 - 2 * part)
        low = HEAP[name]
        lift = v(0, 0, 7 * math.sin(math.pi * t) * (0.5 + chance(name, 6)))
        ends = [low[0] + (a - low[0]) * t + lift, low[1] + (b - low[1]) * t + lift]
        # It keeps its length on the way.
        middle, way = (ends[0] + ends[1]) / 2, ends[1] - ends[0]
        half = way / max(np.linalg.norm(way), 1e-6) * np.linalg.norm(b - a) / 2
        out[name] = (middle - half, middle + half, r, s)
    return out


def seen(point, facing):
    """Where a point shows in the cell, and how near it is."""
    x, y, z = point
    across, near = {"east": (x, y), "west": (-x, -y), "south": (-y, x), "north": (y, -x)}[facing]
    return CELL / 2 + across, SOLES + near * SLANT - z, near


GRID_Y, GRID_X = np.mgrid[:CELL, :CELL]


def tube(px, a, b, r, s, tones, line=True):
    (ax, ay), (bx, by) = a[:2], b[:2]
    dx, dy = bx - ax, by - ay
    t = np.clip(((GRID_X - ax) * dx + (GRID_Y - ay) * dy) / max(dx * dx + dy * dy, 1e-6), 0, 1)
    ox, oy = GRID_X - ax - dx * t, GRID_Y - ay - dy * t
    away, half = np.hypot(ox, oy), r + (s - r) * t
    if line:
        px[away <= half + (1.1 if max(r, s) > 1.45 else 0.75)] = (*INK, 255)
    lit = (oy + ox * 0.4) / np.maximum(half, 0.8)
    inside = away <= np.maximum(half, 0.62)
    for tone, mask in ((0, lit < -0.2), (1, (lit >= -0.2) & (lit < 0.5)), (2, lit >= 0.5)):
        px[inside & mask] = (*tones[tone], 255)


def drawn(bones, spots, facing, belly=1.0, blood=0.0, pulse=0):
    """The picture of it. `blood` is how many of the threads that hold it show, 0 to 1."""
    px = np.zeros((CELL, CELL, 4), np.uint8)
    parts = []
    for name, (a, b, r, s) in bones.items():
        one, other = seen(a, facing), seen(b, facing)
        parts.append(((one[2] + other[2]) / 2, name, one, other, r, s))
    for spot in ("belly", "chest") if belly > 0.05 else ():
        middle, (rx, ry, rz) = spots[spot]
        sx, sy, near = seen(middle, facing)
        wide = rx if facing in ("east", "west") else ry
        tall = rz + (ry if facing in ("east", "west") else rx * 0.8) * SLANT * 0.5
        parts.append((near - 1.0, "belly", (sx, sy), (wide, tall), 0, 0))
    span = [p[0] for p in parts]
    low, high = min(span), max(span)
    for near, name, one, other, r, s in sorted(parts, key=lambda part: part[0]):
        if name == "belly":
            mask = ((GRID_X - one[0]) / other[0]) ** 2 + ((GRID_Y - one[1]) / other[1]) ** 2 <= 1
            px[mask] = (*INK, 255)
            continue
        share = (near - low) / max(high - low, 1e-6)
        tones = NEAR if share > 0.55 or name.split()[0] in ("skull", "snout", "spine", "antler") and share > 0.15 else MID if share > 0.3 else FAR
        if facing == "south" and name.split()[0] in ("front", "man"):
            tones = MID         # the skull hangs before them
        tube(px, one, other, r, s, tones)
    for name in ("eye", "other eye"):
        x, y, near = seen(spots[name][0], facing)
        hides = seen(spots["eye" if name == "other eye" else "other eye"][0], facing)[2] > near + 3
        if not hides and facing != "north" and blood >= 0:
            if facing == "south":       # two holes, side by side
                x += 1.2 if x < seen(bones["skull"][0], facing)[0] else -1.2
                y += 1
            px[round(y) - 1:round(y) + 1, round(x) - 1:round(x) + 1] = (*INK, 255)
    # What holds it together.
    ties = [("spine 1", 1, "rib 2 1 up", 1), ("spine 0", 1, "back 1 up", 1), ("spine 3", 0, "front 1 up", 1),
            ("spine 3", 1, "skull", 1), ("man up", 0, "man down", 0)]
    for n, (first, i, second, j) in enumerate(ties[:round(len(ties) * max(blood, 0))]):
        a, b = seen(bones[first][i], facing), seen(bones[second][j], facing)
        steps = int(max(abs(a[0] - b[0]), abs(a[1] - b[1]), 1))
        for k in range(steps + 1):
            x, y = round(a[0] + (b[0] - a[0]) * k / steps), round(a[1] + (b[1] - a[1]) * k / steps)
            if px[y, x, 3]:
                px[y, x] = (*BLOOD[(k + pulse * 3 + n) % 8 == 0], 255)
    solid = px[..., 3] > 0
    ring = ndimage.binary_dilation(solid, [[0, 1, 0], [1, 1, 1], [0, 1, 0]]) & ~solid
    px[ring] = (*INK, 255)
    return px


def step(i, lag, long=9, high=5):
    """(ahead, up) of a foot on frame `i` of eight: back along the ground for five, and forward in three."""
    t = (i / 8 + lag) % 1
    if t < 0.62:
        return long * (1 - 2 * t / 0.62), 0
    u = (t - 0.62) / 0.38
    return long * (2 * u - 1), high * math.sin(math.pi * u)


def idle():
    for i in range(4):
        breath = (0, 0.3, 0.55, 0.3)[i]
        yield stand(rise=(0, 0, -1, -1)[i], ribs=breath, neck=(10, 12, 15, 12)[i], yaw=(0, 4, 6, 2)[i]), dict(pulse=i)


def walk():
    for i in range(8):
        feet = [step(i, 0), step(i, 0.5), step(i, 0.5), step(i, 0), None]
        drag = (i / 8) % 1
        feet[4] = (7 - 17 * drag, 0) if drag < 0.85 else (-3, 4)
        bob = (0, -1, 0, 1, 0, -1, 0, 1)[i]
        yield stand(feet, rise=bob, pitch=(2, 3, 1, 0, 2, 3, 1, 0)[i], neck=14 + 4 * math.sin(i / 8 * math.tau),
                    yaw=5 * math.sin(i / 8 * math.tau + 1)), dict(pulse=i)


def rake():
    """Head down and back to one side, dead still, and the antlers mow across."""
    wide = [(3, 0), (3, 0), (-3, 0), (-3, 0), (0, 0)]
    for neck, yaw, pitch, rise, ahead in ((24, -14, 6, -1, -1), (44, -38, 12, -3, -3), (58, -62, 15, -4, -5),
                                          (60, -68, 16, -4, -5), (62, 20, 20, -5, 6), (58, 66, 18, -4, 7),
                                          (40, 52, 12, -3, 4), (18, 20, 5, -1, 1)):
        yield stand(wide, rise=rise, pitch=pitch, neck=neck, yaw=yaw, ahead=ahead, ribs=0.2), {}


def charge():
    """It rears with its ribs wide open, hangs there, and is on its way; then it has its antlers in the ground."""
    up = [(4, 14), (8, 20), (0, 0), (-2, 0), (0, 0)]
    yield stand([(2, 5), (4, 8), (0, 0), (0, 0), (0, 0)], rise=1, pitch=-10, neck=-6, ribs=0.4), {}
    yield stand([(3, 11), (6, 16), (0, 0), (-1, 0), (0, 0)], rise=2, pitch=-22, neck=-4, ribs=0.8), {}
    yield stand(up, rise=3, pitch=-32, neck=4, ribs=1.2), {}
    yield stand(up, rise=3, pitch=-33, neck=8, ribs=1.35), {}
    for front, back, pitch in ((12, -9, 6), (2, 4, 14), (-10, 12, 10), (4, 0, 8)):
        yield stand([(front, 3), (front - 4, 1), (back, 1), (back - 4, 4), (-10, 2)], rise=-2, pitch=pitch, neck=46,
                    ahead=4), {}
    yield stand([(9, 0), (5, 0), (6, 0), (2, 0), (-6, 0)], rise=-6, pitch=32, neck=58, ahead=5), {}
    yield stand([(8, 0), (4, 0), (4, 0), (0, 0), (-4, 0)], rise=-5, pitch=27, neck=54, yaw=10, ahead=4), {}


def stopped():
    """Its antlers are struck aside: the skull is flung up and round, and it staggers on its hind legs."""
    for neck, yaw, pitch, rise, ahead in ((-16, 26, -10, 1, -3), (-26, 44, -16, 1, -6), (-4, 30, -4, -2, -6),
                                          (34, 12, 12, -6, -3), (30, 6, 9, -4, -2)):
        yield stand([(2, 3 if pitch < -5 else 0), (-3, 0), (4, 0), (-4, 0), (5, 0)], rise=rise, pitch=pitch, neck=neck,
                    yaw=yaw, ahead=ahead, ribs=0.9 if pitch < 0 else 0.4), {}


def parts(legs, spine, ribs, skull):
    return {**dict.fromkeys(("front", "back", "man"), legs), **dict.fromkeys(("spine", "tail"), spine), "rib": ribs,
            **dict.fromkeys(("skull", "snout", "antler"), skull)}


def gathering():
    """Out of the heap: the legs stand up alone, the spine drops on them, the ribs close, nothing fills them, and
    the skull is last."""
    for legs, spine, ribs, skull, belly, blood in (
            (0, 0, 0, 0, 0, 0), (0.16, 0.05, 0.05, 0, 0, 0.3), (0.55, 0.2, 0.1, 0.05, 0, 0.5), (0.92, 0.45, 0.2, 0.1, 0, 0.7),
            (1, 0.85, 0.4, 0.15, 0, 0.8), (1, 1, 0.75, 0.25, 0.3, 1), (1, 1, 1, 0.45, 0.8, 1), (1, 1, 1, 0.8, 1, 1),
            (1, 1, 1, 1, 1, 1)):
        bones, spots = stand(ribs=0.6 * (1 - belly), neck=18, belly=max(belly, 0.01))
        yield (between(bones, parts(legs, spine, ribs, skull)), spots), dict(belly=belly, blood=blood if skull > 0.9 or blood < 1 else 1)


def falling():
    """Nothing goes out of it, and then there is nothing to hold it up."""
    for legs, spine, ribs, skull, belly in ((1, 1, 1, 1, 0.6), (1, 0.9, 0.7, 0.8, 0), (0.8, 0.6, 0.35, 0.5, 0),
                                            (0.45, 0.3, 0.12, 0.25, 0), (0.15, 0.08, 0, 0.06, 0), (0, 0, 0, 0, 0)):
        bones, spots = stand(rise=-2 if belly else -5, pitch=6, neck=26, ribs=1 - belly, belly=max(belly, 0.01))
        yield (between(bones, parts(legs, spine, ribs, skull)), spots), dict(belly=belly, blood=0.4 if belly else 0)


def picture(frame, facing):
    (bones, spots), more = frame
    upright = {"blood": 1.0, **more}
    return drawn(bones, spots, facing, **upright)


def rows():
    """(name, facing, pictures) of every row of the sheet."""
    for name, clip in (("idle", idle), ("walk", walk)):
        for facing in FACINGS:
            yield name, facing, [picture(frame, facing) for frame in clip()]
    yield "death", "east", [picture(frame, "east") for frame in falling()]
    for name, clip in (("rake", rake), ("charge", charge)):
        for facing in FACINGS:
            yield name, facing, [picture(frame, facing) for frame in clip()]
    for facing in ("east", "west"):
        yield "gathering", facing, [picture(frame, facing) for frame in gathering()]
    for facing in FACINGS:
        yield "stopped", facing, [picture(frame, facing) for frame in stopped()]


def sheet():
    every = list(rows())
    out = np.zeros((CELL * len(every), CELL * COLUMNS, 4), np.uint8)
    for r, (name, facing, pictures) in enumerate(every):
        for i, px in enumerate(pictures):
            edge = np.concatenate([px[0, :, 3], px[-1, :, 3], px[:, 0, 3], px[:, -1, 3]])
            if edge.any():
                raise SystemExit(f"{name} {facing} {i} is cut off by its cell")
            out[r * CELL:(r + 1) * CELL, i * CELL:(i + 1) * CELL] = px
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", nargs="?")
    parser.add_argument("--look")
    args = parser.parse_args()
    px = sheet()
    if args.look:
        ground = np.full((*px.shape[:2], 3), (66, 84, 60), np.uint8)
        ground[px[..., 3] > 0] = px[px[..., 3] > 0][:, :3]
        Image.fromarray(ground.repeat(2, 0).repeat(2, 1)).save(args.look)
    if args.out:
        Image.fromarray(px).save(args.out, optimize=True)
        print(args.out, px.shape[1], "x", px.shape[0])


if __name__ == "__main__":
    main()
