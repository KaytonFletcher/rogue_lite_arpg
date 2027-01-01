"""What the dark does with a Risen: an empty chest with the ribs over it, black arms, and what is left of him
when he goes. It is not drawn into his sheet, but marked there, so that the game can turn each of it on and
off and have it move: a marked pixel keeps its color, and its alpha is under 255 and says what it is and
how far along (`code`). src/vfx/flesh.wesl reads that, and draws it opaque.

python3 tools/sprites/hollow.py OUT.png       looks at all of it, switched on
"""
import os
import sys

import numpy as np
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "mend"), os.path.join(HERE, "..", "art")]
from palette import c  # noqa: E402

KINDS = ("void", "bone", "lit bone")
TONES = {"void": c("ash", 0), "bone": c("ash", 5), "lit bone": c("ash", 7), "arm": c("ash", 0)}
# Alpha from which the marks of his chest go down, row by row from the brim, three kinds in each; those of his
# arms, step by step from the hand; and that of steel.
CHEST_FROM, ARM_FROM, STEEL = 254, 214, 196
ARM_STEPS = 12


def code(mark, step=0):
    if mark == "steel":
        return STEEL
    return ARM_FROM - step if mark == "arm" else CHEST_FROM - 3 * step - KINDS.index(mark)


# Rows from the brim of his helmet: where the chest starts, and how long it is.
CHEST = 12
RIBS = (1, 4, 7, 10)


def light(px):
    return px[..., :3].astype(int).sum(-1)


def parts(px):
    """Masks of his cloth, his arms and his steel, inside the outline."""
    red, green, blue = (px[..., i].astype(int) for i in range(3))
    solid = px[..., 3] > 0
    lit = light(px) > 50
    cloth = solid & lit & (blue > red + 8) & (blue > green + 8) & (light(px) < 330)
    hands = solid & (red > green + 22) & (blue > green + 22)
    pale = solid & lit & ~cloth & ~hands
    warm = pale & (red > blue + 5) & (red < 1.5 * blue) & (light(px) > 150)
    return cloth, warm | hands, pale & ~warm & (light(px) > 200)


def brim(px):
    """The lowest row of his helmet, and its middle."""
    solid = px[..., 3] > 0
    pale = solid & (light(px) > 250)
    rows = [np.nonzero(pale[y])[0] for y in range(96)]
    crown = next((y for y in range(80) if len(rows[y]) >= 5 and np.ptp(rows[y]) < 18
                  and all(len(rows[min(y + k, 95)]) >= 5 for k in range(4))), None)
    if crown is None:
        return None
    middle = int(round(np.median(rows[crown + 2])))
    wide = [sum(pale[y, max(middle - 9, 0):middle + 10]) for y in range(crown, min(crown + 15, 96))]
    last = crown + max(i for i in range(4, len(wide)) if wide[i] >= 8 or i == 4)
    return last, middle


def row_of_cloth(cloth, y, near):
    """The run of cloth in row `y` nearest to column `near`, as (first, last)."""
    xs = np.nonzero(cloth[y])[0]
    if not len(xs):
        return None
    runs, start = [], xs[0]
    for before, x in zip(xs, [*xs[1:], 999]):
        if x - before > 4:          # an emblem or a belt buckle may lie between
            runs.append((start, before))
            start = x
    return min(runs, key=lambda run: 0 if run[0] <= near <= run[1] else min(abs(run[0] - near), abs(run[1] - near)))


def marked(px, state, facing, is_down=False):
    """`px` with its marks."""
    out = px.copy()
    cloth, arms, steel = parts(px)
    found = brim(px)
    helmet = np.zeros_like(steel)
    if found:
        helmet[max(found[0] - 15, 0):found[0] + 1, max(found[1] - 11, 0):found[1] + 12] = True
    arms &= ~helmet
    if state in ("idle", "walk"):       # his old sword is as pale as his arms in places, and thinner
        import wounds  # it reads the sheets through the file that calls this one
        arms &= wounds.without_steel(px)[..., 3] > 0
    red, green, blue = (px[..., i].astype(int) for i in range(3))
    hands = arms & (red > green + 22) & (blue > green + 22)
    if hands.any():
        away = ndimage.distance_transform_edt(~hands)
        out[arms, 3] = ARM_FROM - np.clip(away[arms] / 1.5, 0, ARM_STEPS - 1).astype(int)
    else:
        out[arms, 3] = ARM_FROM
    out[(steel | helmet & (light(px) > 62)) & (px[..., 3] > 0), 3] = STEEL
    if is_down or not found:
        return out
    if facing in ("south", "north"):
        return front(out, arms, facing, found[0])
    return side(out, cloth, arms, facing, *found)


def front(px, arms, facing, brim_row):
    """Seen from before or behind: a hole that narrows down to the belt, a spine and four pairs of ribs."""
    import wounds
    _, _, head, waist = wounds.line(wounds.without_steel(shown(px)))
    first = brim_row + (6 if facing == "south" else 5)
    for step in range(CHEST):
        y = first + step
        middle = head + (waist - head) * (0.35 + 0.65 * step / CHEST)
        half = 5 if step < CHEST - 4 else CHEST - step
        for x in range(round(middle) - 5, round(middle) + 6):
            off = x - round(middle)
            is_arm = arms[y, x] and abs(off) > 2
            if y > 90 or px[y, x, 3] == 0 or abs(off) > half or is_arm:
                continue
            # From behind a rib falls from the spine; from before, its end drops.
            fall = step + (1 if abs(off) <= 3 else 0) if facing == "north" else step - (1 if abs(off) == 2 else 0)
            mark = "void"
            if off == 0:
                mark = "lit bone" if step % 2 == 0 else "bone"
                if facing == "south":
                    mark = "bone" if step % 2 == 0 else "void"
            elif fall in (RIBS if facing == "north" else RIBS[:3]) and abs(off) >= (2 if facing == "south" else 1):
                mark = "lit bone" if off < 0 else "bone"
            px[y, x, 3] = code(mark, step)
    return px


def side(px, cloth, arms, facing, top, near):
    """Seen from the side: all of his tabard down to the belt, with the ribs across."""
    first = None
    for y in range(top + 1, min(top + 12, 90)):
        run = row_of_cloth(cloth, y, near)
        if run and run[1] - run[0] >= 3:
            first = y
            break
    if first is None:
        return px
    for step in range(CHEST - 1):
        y = first + step
        run = row_of_cloth(cloth, y, near) if y < 90 else None
        if not run:
            break
        middle = near = (run[0] + run[1]) / 2
        for x in range(run[0], run[1] + 1):
            if px[y, x, 3] == 0 or arms[y, x]:
                continue
            off = x - middle
            ahead = off if facing == "east" else -off
            # Each rib falls a pixel toward the front.
            is_rib = (step - (1 if ahead > 0 else 0)) in RIBS
            px[y, x, 3] = code(("lit bone" if off < 0 else "bone") if is_rib else "void", step)
    return px


def shown(px, *marks):
    """`px` with what is under `marks` seen, as the shader does it."""
    out = px.copy()
    for mark in marks:
        for step in range(ARM_STEPS if mark == "arm" else CHEST):
            out[px[..., 3] == code(mark, step), :3] = TONES[mark]
    out[px[..., 3] > 0, 3] = 255
    return out


def main():
    from PIL import Image

    import sheet34
    source = os.path.join(HERE, "pixellab34")
    frames = sheet34.finished("risen", sheet34.approved("risen", source))
    rows = []
    for state, i in (("idle", 0), ("walk", 3), ("cut", 1), ("cut", 5), ("cut", 7), ("arm first", 3), ("stopped", 1)):
        row = []
        for facing in sheet34.DIRECTIONS:
            px = frames[state, facing, i][16:88, 8:88]
            row += [shown(px), shown(px, "void", "bone", "lit bone"), shown(px, "void", "bone", "lit bone", "arm")]
        rows.append(np.hstack(row))
    sheet = np.vstack(rows)
    ground = np.full((*sheet.shape[:2], 3), (66, 84, 60), np.uint8)
    ground[sheet[..., 3] > 0] = sheet[sheet[..., 3] > 0][:, :3]
    Image.fromarray(ground.repeat(3, 0).repeat(3, 1)).save(sys.argv[1])


if __name__ == "__main__":
    main()
