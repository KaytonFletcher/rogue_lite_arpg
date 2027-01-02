"""The Kingdom's mages: soldiers of the same company as the warrior, in robe and hood, with a staff.

His bodies are the warrior's (mend/, blows/), every frame of them. Over those go a hood with nothing
to see in it, wide sleeves and a robe that hangs from the belt and follows the legs; the tabard stays, so
that everyone can tell whose they are. The staff is held upright, thrown up while a spell is made, and
points where it goes when it leaves.

`sheet34.py` packs them like the others: standing, walking, the death, and four rows of one cast.
"""
import math
import os
import sys
from dataclasses import dataclass, replace

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "mend"), os.path.join(HERE, "blows"),
                os.path.join(HERE, "..", "art")]
from palette import c  # noqa: E402

INK = c("ash", 0)
CELL = 96
FACINGS = ("south", "east", "north", "west")


@dataclass(frozen=True)
class Order:
    """What tells one kind of mage from the other."""
    robe: tuple       # four tones, dark to light
    hem: tuple        # its border
    wood: tuple       # the staff, dark and light
    glow: tuple       # what burns or freezes in its head: rim, body, heart


ORDERS = {
    "fire_mage": Order(robe=tuple(c("cedar", i) for i in (0, 1, 2, 3)), hem=c("rust", 4),
                       wood=(c("ash", 2), c("ash", 4)),
                       glow=(c("fire", 1), c("fire", 2), c("fire", 4))),
    "ice_mage": Order(robe=tuple(c("river", i) for i in (1, 2, 3, 4)), hem=c("steel", 4),
                      wood=(c("steel", 2), c("steel", 4)),
                      glow=(c("river", 4), c("river", 6), c("steel", 5))),
}

# The cast: (body, upper arm, forearm) like the poses in blows/, and the way the staff points. It comes up
# and back on the first three frames; the spell leaves on the fourth.
CAST = {
    "south": [(("rest", 226, 240), 100), (("up", 140, 118), 118), (("up", 128, 100), 128),
              (("lunge", 310, 280), 268), (("lunge", 306, 280), 272), (("low", 290, 272), 262)],
    "east": [(("rest", 230, 262), 80), (("up", 112, 120), 118), (("up", 108, 128), 132),
             (("lunge", -8, 0), 8), (("lunge", -12, -2), 4), (("low", -44, -30), 22)],
    "north": [(("rest", -44, -34), 80), (("up", 46, 70), 66), (("up", 54, 84), 60),
              (("lunge", 86, 90), 92), (("lunge", 84, 88), 90), (("low", 30, 30), 76)],
}
CAST["west"] = [(pose, 180 - staff) for pose, staff in CAST["east"]]
# How far the staff reaches past the hand, up and down.
ABOVE, BELOW = 25, 13


def light(px):
    return px[..., :3].astype(int).sum(-1)


def is_cloth(px):
    red, green, blue = (px[..., i].astype(int) for i in range(3))
    return (px[..., 3] > 0) & (blue > red + 14) & (blue > green + 8) & (light(px) < 330)


def is_gray(px):
    """Mail, steel and the straps between."""
    red, _, blue = (px[..., i].astype(int) for i in range(3))
    return (px[..., 3] > 0) & (np.abs(blue - red) < 26) & (light(px) > 160)


def tone(value, tones):
    return (*tones[int(np.clip(value, 0, len(tones) - 1))], 255)


def head_of(px):
    """Column of his head and the row of its crown."""
    rows = np.nonzero((px[..., 3] > 0).sum(1) >= 4)[0]
    top = int(rows[0])
    columns = np.nonzero((px[top:top + 5, :, 3] > 0).any(0))[0]
    return int(round(columns.mean())), top


def hooded(px, order, facing):
    """`px` with his kettle hat under a hood."""
    out = px.copy()
    x, top = head_of(px)
    dark, deep, middle, pale = order.robe
    # The brim goes.
    for y in range(top - 1, top + 12):
        for at in range(96):
            if abs(at - x) > 5:
                near_shoulder = y > top + 9 and is_cloth(px[y:y + 1, at:at + 1]).any()
                if not near_shoulder and px[y, at, 3] and abs(at - x) < 13:
                    out[y, at] = 0
    ahead = {"east": 1, "west": -1}.get(facing, 0)
    # Half its width on every row from the tip down to the shoulders.
    halves = [1, 2, 4, 5, 6, 6, 7, 7, 7, 7, 7, 7, 7, 8, 8, 8, 7]
    for step, half in enumerate(halves):
        y = top - 1 + step
        # The tip hangs back a little.
        middle_x = x - ahead * (2 if step < 2 else 1 if step < 4 else 0)
        for at in range(middle_x - half, middle_x + half + 1):
            side = (at - middle_x) / half
            shade = 2.6 - 1.5 * abs(side + 0.35) - step * 0.05
            if facing == "north" and at == middle_x and step > 3:
                shade -= 1
            out[y, at] = tone(round(shade), (deep, deep, middle, pale))
    if facing != "north":
        # And nothing to see in it.
        opening = {4: 2, 5: 3, 6: 4, 7: 4, 8: 4, 9: 4, 10: 4, 11: 4, 12: 3, 13: 2}
        for step, half in opening.items():
            y = top - 1 + step + 1
            middle_x = x + ahead * 4
            for at in range(middle_x - half, middle_x + half + 1):
                if out[y, at, 3] and abs(at - x) < 8:
                    out[y, at] = (*INK, 255)
            if facing == "south" and step in (5, 6, 7, 8, 9):
                for at in (middle_x - half - 1, middle_x + half + 1):
                    out[y, at] = (*pale, 255)
        # A chin, so there is someone.
        chin = x + ahead * 5
        for at in range(chin - 1, chin + 2):
            if out[top + 13, at, 3]:
                out[top + 13, at] = (*c("flesh", 1), 255)
    return out


def robed(px, order, facing, has_skirt=True):
    """`px` with sleeves and robe, his tabard as it was."""
    out = px.copy()
    solid = px[..., 3] > 0
    grid_y = np.mgrid[:CELL, :CELL][0]
    _, top = head_of(px)
    sleeves = is_gray(px) & (grid_y > top + 15)
    for y, x in zip(*np.nonzero(sleeves)):
        out[y, x] = tone((light(px)[y, x] - 160) // 120 + 1, order.robe)
    if not has_skirt:
        return out
    feet = int(np.nonzero(solid.sum(1) >= 3)[0][-1])
    # From the belt down the robe spans both legs, and swings with them.
    belt = max(feet - 19, top + 24)
    waist = np.nonzero(solid[belt])[0]
    legs = solid[feet - 9:feet - 1]
    if len(waist) < 4 or not legs.any():
        return out
    reach = np.nonzero(legs.any(0))[0]
    left, right = waist[0], waist[-1]
    middle = (left + right) / 2
    left, right = max(left, middle - 9), min(right, middle + 9)
    to_left, to_right = min(reach[0] - 1, left), max(reach[-1] + 1, right)
    hem = feet - 3
    for y in range(belt, hem + 1):
        share = ((y - belt) / (hem - belt)) ** 1.3
        first, last = round(left + (to_left - left) * share), round(right + (to_right - right) * share)
        for x in range(first, last + 1):
            across = (x - first) / max(last - first, 1)
            folds = math.sin(across * 11 + y * 0.12) * 0.7
            shade = 2.1 - 1.7 * abs(across - 0.32) + folds
            is_tabard = facing in ("south", "north") and abs(x - (first + last) / 2) < 2.6 and (
                y < hem - 4)
            if is_tabard:
                out[y, x] = (*(c("banner", 2) if folds > 0 else c("banner", 1)), 255)
            else:
                out[y, x] = tone(round(shade), order.robe)
            if y == hem and (x + y) % 4:
                out[y, x] = (*order.hem, 255)
            if x in (first, last) or y == hem and not (x + y) % 4:
                out[y, x] = (*INK, 255)
    return out


def staff(px, order, at, angle, behind):
    """`px` with the staff through his fist at `at`; its head is an iron cage with something in it."""
    layer = np.zeros_like(px)
    a = math.radians(angle)
    dx, dy = math.cos(a), -math.sin(a)
    steps = max(abs(dx), abs(dy))
    # Not through the ground.
    below = BELOW if dy > 0 else min(BELOW, max((78 - at[1]) / max(-dy, 0.2), 4))
    # Nor out of its cell.
    room = [((CELL - 5 - at[0]) if dx > 0 else (at[0] - 4)) / max(abs(dx), 0.01),
            ((86 - at[1]) if dy > 0 else (at[1] - 4)) / max(abs(dy), 0.01)]
    above = max(min(ABOVE, *(space - 3 for space in room)), 6)

    def put(x, y, color):
        x, y = math.floor(x + 0.5), math.floor(y + 0.5)
        if 1 <= x < CELL - 1 and 1 <= y < CELL - 1:
            layer[y, x] = (*color, 255)

    wide = (1, 0) if abs(dy) >= abs(dx) else (0, 1)
    k = -below
    while k <= above:
        x, y = at[0] + dx * k, at[1] + dy * k
        put(x, y, order.wood[1])
        put(x + wide[0], y + wide[1], order.wood[0])
        k += 1 / steps
    tip = at[0] + dx * (above + 3), at[1] + dy * (above + 3)
    rim, body, heart = order.glow
    for j in range(-3, 4):
        for i in range(-3, 4):
            far = math.hypot(i, j)
            if far < 1.3:
                put(tip[0] + i, tip[1] + j, heart)
            elif far < 2.3:
                put(tip[0] + i, tip[1] + j, body if i + j < 1 else rim)
            elif far < 3.3 and (abs(i) > 2 or j > 1):
                put(tip[0] + i, tip[1] + j, order.wood[0])
    solid = layer[..., 3] > 0
    ring = np.zeros_like(solid)
    for y, x in ((0, 1), (0, -1), (1, 0), (-1, 0)):
        ring |= np.roll(solid, (y, x), (0, 1))
    layer[ring & ~solid] = (*INK, 255)
    below_it, above_it = (layer, px) if behind else (px, layer)
    out = below_it.copy()
    shown = above_it[..., 3] > 0
    out[shown] = above_it[shown]
    return out


def fist(px, at):
    """His glove round it."""
    out = px.copy()
    for j, row in enumerate(((7, 6, 5), (6, 5, 4), (5, 4, 3))):
        for i, step in enumerate(row):
            out[at[1] - 1 + j, at[0] - 1 + i] = (*c("ash", step), 255)
    return out


def outlined(px):
    """A dark line round all of it."""
    out = px.copy()
    solid = px[..., 3] > 0
    ring = np.zeros_like(solid)
    for y, x in ((0, 1), (0, -1), (1, 0), (-1, 0)):
        ring |= np.roll(solid, (y, x), (0, 1))
    out[ring & ~solid] = (*INK, 255)
    return out


def dressed(px, order, facing):
    return outlined(hooded(robed(px, order, facing), order, facing))


def frames(who, deaths):
    """Every frame of a mage: {(state, facing, index): picture}. `deaths` are the warrior's."""
    import build as mend
    import kit
    from fighters import warrior as fighter
    order = ORDERS[who]
    out = {}
    for facing in FACINGS:
        is_far = facing in ("north", "west")
        for state in ("idle", "walk"):
            for i, frame in enumerate(mend.clip("warrior", state, facing)):
                at = tuple(int(round(v)) for v in frame.at)
                body = dressed(frame.body, order, facing)
                sway = 3 * math.sin(2 * math.pi * i / 8) if state == "walk" else 0
                tilt = {"south": 97, "east": 70, "north": 83, "west": 110}[facing] + sway
                px = staff(body, order, at, tilt, is_far)
                out[state, facing, i] = px if is_far else fist(px, at)
        for i, (pose, angle) in enumerate(CAST[facing]):
            body, _ = fighter.torso(facing, pose[0])
            shoulder, elbow, hand, *_ = kit.limbs(fighter.FIGHTER, facing, pose, 1.0)
            tones = [order.robe[3], order.robe[2], order.robe[1]]
            sleeve = kit.tube(kit.tube(kit.empty(), elbow, hand, tones, 1.9), shoulder, elbow, tones, 1.8)
            sleeve = fist(staff(outlined(sleeve), order, hand, angle, True), hand)
            torso = dressed(body, order, facing)
            first, last = (sleeve, torso) if is_far else (torso, sleeve)
            px = first.copy()
            shown = last[..., 3] > 0
            px[shown] = last[shown]
            out["cast", facing, i] = px
    for (state, facing, i), px in deaths.items():
        if state == "death":
            body = robed(warrior_without_sword(px), order, facing, has_skirt=False)
            if i < FALLEN_HEADS[0][0]:
                body = hooded(body, order, facing)
            steel = is_gray(body) | is_cloth(body)
            for y, x in zip(*np.nonzero(steel)):
                body[y, x] = tone((light(body)[y, x] - 60) // 130, order.robe)
            for nth, middle, face in FALLEN_HEADS:
                if nth == i:
                    lay_hood(body, order, middle, face)
            out[state, facing, i] = outlined(body)
    return out


# On the last frames of the death his head lies any which way: which frame, its middle, and from there to
# the opening of the hood.
FALLEN_HEADS = [(5, (39, 45), (4, 2)), (6, (23, 67), (4, -1))]


def lay_hood(px, order, middle, face):
    grid_y, grid_x = np.mgrid[:CELL, :CELL]
    away = np.hypot(grid_x - middle[0], (grid_y - middle[1]) * 1.05)
    # The hat under it goes, brim and all.
    px[(away < 11) & (away >= 7.2) & (grid_x < middle[0] + 5) & (grid_y < middle[1] + 6)] = 0
    for y, x in zip(*np.nonzero(away < 7.2)):
        shade = 2.4 - (x - middle[0] + y - middle[1]) * 0.12
        px[y, x] = tone(round(shade), order.robe)
    into = np.hypot(grid_x - middle[0] - face[0], grid_y - middle[1] - face[1])
    px[(into < 3.6) & (away < 7.2)] = (*INK, 255)


def warrior_without_sword(px):
    import warrior
    return warrior.without_sword(px)


__all__ = ["ORDERS", "frames", "replace"]
