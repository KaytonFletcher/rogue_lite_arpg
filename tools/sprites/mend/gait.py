"""Legs, cloaks and swinging arms for a walk: drawn from joints, so that every bone keeps its length,
a foot on the ground goes back at an even pace, and nothing jumps from one frame to the next.

Eight frames a cycle; one leg is half a cycle behind the other. Tables count in pixels from a foot
standing right under the hip: ahead, and off the ground.
"""
import math

import numpy as np

from pixels import outline, over

FRAMES = 8
# A run: down ahead, back under him, off behind, and through the air with the shin tucked up.
RUN = [(6, 0), (1, 0), (-5, 0), (-8, 3), (-7, 6), (-2, 6), (4, 4), (8, 2)]
# A jog in mail, lower and shorter.
JOG = [(6, 0), (1, 0), (-4, 0), (-7, 2), (-6, 4), (-1, 5), (4, 3), (7, 1)]
# How far the upper body rises (up is negative) as a foot comes down, takes the weight, pushes, and
# both are in the air.
BOB = {"run": [0, 1, 0, -1] * 2, "jog": [0, 1, 0, 0] * 2}


def clear():
    return np.zeros((96, 96, 4), np.uint8)


def wave(i, lag=0.0):
    return math.sin(2 * math.pi * (i / FRAMES - lag))


def tube(px, a, b, tones, half=1.5):
    """A limb from `a` to `b`, shaded across from its lit edge to its dark one."""
    (ax, ay), (bx, by) = a, b
    dx, dy = bx - ax, by - ay
    length = max(math.hypot(dx, dy), 1e-6)
    for y in range(96):
        for x in range(96):
            t = ((x - ax) * dx + (y - ay) * dy) / length ** 2
            t = min(max(t, 0), 1)
            ox, oy = x - ax - dx * t, y - ay - dy * t
            if ox * ox + oy * oy <= (half + 0.25) ** 2:
                # Light comes from the upper left, whatever way the limb points.
                side = (ox + oy * 0.35) / half
                px[y, x] = (*tones[0 if side < -0.34 else 1 if side < 0.4 else 2], 255)
    return px


def knee(hip, ankle, bone):
    """Where two bones of the same length meet, bent forward (to the right)."""
    dx, dy = ankle[0] - hip[0], ankle[1] - hip[1]
    far = max(math.hypot(dx, dy), 1e-6)
    bend = math.sqrt(max(bone * bone - far * far / 4, 0))
    return hip[0] + dx / 2 + dy / far * bend, hip[1] + dy / 2 - dx / far * bend


def boot_side(px, ankle, lift, ahead, tones):
    """Flat on the ground or coming down; toes hanging while it trails."""
    x, y = round(ankle[0]), round(ankle[1])
    light, mid, dark = tones
    if lift >= 3 and ahead < 0:
        rows = [(-1, "lmd"), (-1, "lmd"), (-1, "mmd"), (0, "md")]
    elif lift >= 3:
        rows = [(-1, "lmd"), (-1, "lmmd"), (0, "mmd")]
    else:
        rows = [(-1, "lmd"), (-1, "lmd"), (-1, "llmm"), (-1, "mmdd")]
    for j, (left, row) in enumerate(rows):
        for i, tone in enumerate(row):
            px[y + j, x + left + i] = (*{"l": light, "m": mid, "d": dark}[tone], 255)
    return px


def leg_side(i, table, hip, ground, bone, trousers, boot, ink, inks):
    """One leg from the side, going right."""
    ahead, lift = table[i % FRAMES]
    ankle = (hip[0] + ahead, ground - 3 - lift)
    dx, dy = ankle[0] - hip[0], ankle[1] - hip[1]
    far, most = math.hypot(dx, dy), bone * 2 - 0.2
    if far > most:      # on its toes rather than longer than it is
        ankle = (hip[0] + dx * most / far, hip[1] + dy * most / far)
    joint = knee(hip, ankle, bone)
    px = tube(tube(clear(), joint, ankle, trousers), hip, joint, trousers, 1.7)
    return outline(boot_side(px, ankle, lift, ahead, boot), ink, inks)


def leg_front(i, table, left, top, ground, trousers, boot, ink, inks, away):
    """One leg from the front or, going `away`, from behind: four pixels wide, its foot lower on
    the screen the nearer it is."""
    ahead, lift = table[i % FRAMES]
    near = -ahead if away else ahead
    # The ground is seen at a slant: a step of three shows as one.
    foot = ground + round(near / 3) - lift
    px = clear()
    trailing = lift >= 3 and ahead < 1
    shaft = 3 if trailing else 4
    for y in range(top, foot):
        tones = trousers if y < foot - shaft else boot
        for x, tone in enumerate((tones[0], tones[1], tones[1], tones[2])):
            px[y, left + x] = (*tone, 255)
    if trailing and away:       # the sole of a boot lifted behind him
        px[foot - 2:foot, left:left + 4, :3] = boot[2]
    return outline(px, ink, inks)


def cloak(i, shoulder, tones, length, base, ink, inks, wide=(2.0, 4.2), swing=16):
    """A cloak that streams behind someone going right: `base` degrees from hanging straight, with
    a wave running down it."""
    px, (x, y) = clear(), shoulder
    line = [(x, y)]
    for step in range(length * 2):
        t = step / (length * 2)
        angle = math.radians(base * (0.55 + 0.6 * t) + swing * t * wave(i * 1.0, 0.55 * t))
        x, y = x - math.sin(angle) * 0.5, y + math.cos(angle) * 0.5
        line.append((x, y))
    for step, (cx, cy) in enumerate(line):
        t = step / (len(line) - 1)
        half = wide[0] + (wide[1] - wide[0]) * t
        nx, ny = line[min(step + 1, len(line) - 1)][0] - line[max(step - 1, 0)][0], \
            line[min(step + 1, len(line) - 1)][1] - line[max(step - 1, 0)][1]
        far = max(math.hypot(nx, ny), 1e-6)
        nx, ny = -ny / far, nx / far        # to the outer, lit side
        for k in np.arange(-half, half + 0.01, 0.4):
            px[round(cy + ny * k), round(cx + nx * k)] = \
                (*tones[2 if k < -half * 0.45 else 1 if k < half * 0.35 else 0], 255)
    return outline(px, ink, inks)


def swayed(px, top, bottom, reach, i, lag=0.15):
    """Rows from `top` to `bottom` swing from side to side, the lowest the farthest."""
    out = px.copy()
    for y in range(top, bottom + 1):
        t = (y - top) / max(bottom - top, 1)
        out[y] = np.roll(px[y], round(reach * t * wave(i, lag * t)), 0)
    return out


def spread(px, top, bottom, back, ahead):
    """A skirt whose hem reaches `back` and `ahead` farther than it hangs, less so higher up."""
    out = px.copy()
    for y in range(top, bottom + 1):
        filled = np.flatnonzero(px[y, :, 3])
        if not len(filled):
            continue
        a, b, t = filled[0], filled[-1], (y - top + 1) / (bottom - top + 1)
        na, nb = a - round(back * t), b + round(ahead * t)
        out[y] = 0
        for x in range(na, nb + 1):
            at = (x - na) / max(nb - na, 1) * (b - a) + a
            # The outline stays one pixel wide.
            at = a if x == na else b if x == nb else min(max(round(at), a + 1), b - 1)
            out[y, x] = px[y, at]
    return out


def together(*layers):
    out = clear()
    for layer in layers:
        out = over(out, layer)
    return out
