"""What lying unburied has done to a Risen, painted over every frame he has: his kit has gone dull, the
hem of his tabard is in strips, peat has climbed his legs, his helmet hangs to one side, and there is
nothing under it.

The drawings under it are the same as before, so nothing about how he moves changes here.
"""
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "mend"), os.path.join(HERE, "..", "art")]
from palette import PAL, c  # noqa: E402

INK = c("ash", 0)
PEAT = (c("earth", 0), c("earth", 1), c("earth", 2))


def light(px):
    return px[..., :3].astype(int).sum(-1)


def stepped_down(px, ramp, steps):
    """`px` with every pixel that is nearest to a tone of `ramp` set `steps` tones darker."""
    names = [(name, i) for name, tones in PAL.items() for i in range(len(tones))]
    every = np.array([PAL[name][i] for name, i in names])
    ys, xs = np.nonzero(px[..., 3])
    away = np.abs(px[ys, xs, None, :3].astype(int) - every[None]).sum(-1)
    out = px.copy()
    for y, x, nearest in zip(ys, xs, away.argmin(1)):
        name, i = names[nearest]
        if name == ramp and i > 0:
            out[y, x, :3] = PAL[ramp][max(i - steps, 0)]
    return out


def is_blue(px):
    red, green, blue = (px[..., i].astype(int) for i in range(3))
    return (px[..., 3] > 0) & (blue > red + 18) & (blue > green + 18) & (light(px) < 330)


def scatter(x, y):
    """The same number from 0 to 1 for a place on the body in every frame."""
    value = np.sin(x * 12.9898 + y * 78.233) * 43758.5453
    return value - np.floor(value)


def worn(px, is_down=False):
    """`px` with it all; `is_down` for one lying or sitting, who has no hem to see and no legs."""
    out = px.copy()
    solid = px[..., 3] > 0
    if not solid.any():
        return out
    cloth = is_blue(px)
    out = stepped_down(stepped_down(out, "banner", 1), "steel", 1)
    if is_down:
        return out
    feet = 79
    # The body without its sword: the columns that reach the ground, more or less.
    middle = np.median(np.nonzero(solid[feet - 14:feet])[1]) if solid[feet - 14:feet].any() else 48
    grid_y, grid_x = np.mgrid[:96, :96]
    beside = np.abs(grid_x - middle)
    from_middle = np.round(grid_x - middle)
    # Peat up to the knee, higher here and there.
    tall = 9 + 5 * scatter(from_middle, 1.0)
    legs = solid & (feet - grid_y < tall) & (beside < 11) & (light(px) > 60) & (light(px) < 420)
    tone = np.clip((light(px) - 60) // 90, 0, 2)
    for step in range(3):
        out[legs & (tone == step)] = (*PEAT[step], 255)
    # The hem hangs in strips: where there is cloth low down, some columns of it are gone.
    for x in range(96):
        column = np.nonzero(cloth[:, x])[0]
        column = column[column > feet - 24]
        if len(column) < 3 or abs(x - middle) > 11:
            continue
        gone = int(scatter((x - round(middle)) // 2, 5.0) * 7) - 1
        for y in column[len(column) - max(gone, 0):]:
            if feet - y > 5:
                out[y, x] = (*INK, 255)
    return out


def hollow(px):
    """`px`, seen from the front, with his helmet askew and nothing under its brim."""
    out = px.copy()
    red, _, blue = (px[..., i].astype(int) for i in range(3))
    # The helmet is all pale, and the first thing from above that is a mass and no blade.
    pale = (px[..., 3] > 0) & (light(px) > 250) & (blue < red + 40)
    rows = [np.nonzero(pale[y])[0] for y in range(96)]
    crown = next((y for y in range(80) if len(rows[y]) >= 5 and np.ptp(rows[y]) < 16
                  and all(len(rows[y + k]) >= 5 for k in range(4))), None)
    if crown is None:
        return out
    middle = int(round(np.median(rows[crown + 2])))
    around = range(middle - 8, middle + 9)
    counts = [sum(pale[y, x] for x in around if 0 <= x < 96) for y in range(crown, crown + 15)]
    # Under it comes dark cloth, and then his arms, which are pale too.
    brim = crown + next((i for i in range(6, 14) if counts[i] >= 8 and counts[i + 1] < 8), 11)
    # The dark under it, narrower toward the chin.
    for step, half in enumerate((5, 5, 5, 4, 3)):
        y = brim + 1 + step
        for x in range(middle - half, middle + half + 1):
            if y < 96 and px[y, x, 3]:
                out[y, x] = (*INK, 255)
    # It hangs to one side: every column of it a little lower than the one before.
    helmet = out[crown - 2:brim + 1].copy()
    for x in around:
        down = int(round((x - middle) * 0.2))
        if down == 0 or not 0 <= x < 96:
            continue
        for y in range(len(helmet)):
            came = y - down
            at = crown - 2 + y
            if 0 <= came < len(helmet):
                if helmet[came, x, 3] or at < brim - 2:
                    out[at, x] = helmet[came, x]
        for y in range(brim + 1, brim + 1 + max(down, 0)):
            if helmet[-1 - (brim + down - y), x, 3]:
                out[y, x] = helmet[-1 - (brim + down - y), x]
    return out
