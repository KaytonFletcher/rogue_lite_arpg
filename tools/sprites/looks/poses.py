"""The attack frames of every sword look: which drawn body each uses, where the hand is, the angle of
the sword and whether it shows at all.

A look is a way to show the same blow. The bodies are the mended ones of ../mend; only the sword and
the order of the poses change. Degrees go counterclockwise on screen from the right.
"""
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.join(HERE, "..", "mend"), os.path.join(HERE, "..", "..", "art")]

import build as mend  # noqa: E402
import knight  # noqa: E402
import warrior  # noqa: E402
from pixels import crumbs, flip, lifted, outline, shift  # noqa: E402
from source import FACINGS, Frame  # noqa: E402

LOOKS = ["drifter", "penitent", "ribbon", "headsman"]
FRAMES = {"knight": 8, "warrior": 10}


def hit_frame(who, look):
    """The first frame that hurts, the same in every direction. `src/combat/looks.rs` has it too."""
    return 4 if (who, look) == ("warrior", "headsman") else 3


AHEAD = {"south": -90, "east": 0, "north": 90, "west": 180}

# Knight: (drawn frame, row to squash at, fist, angle, sword shown). None is the standing body.
# Going west he is east turned round, as in knight.py.
RAISED = {"south": [(0, 0, (40, 41), 124), (1, 0, (41, 35), 104)],
          "east": [(0, 0, (39, 39), 124), (0, 0, (39, 39), 180)],
          "north": [(0, 0, (55, 41), 63), (0, 0, (55, 41), 34)]}
LUNGE = {"south": (3, (56, 66)), "east": (3, (65, 54)), "north": (3, (36, 56))}
LOW = {"south": (6, (48, 63)), "east": (6, (51, 60)), "north": (6, (40, 61))}
STAND = {"south": (None, 0, (41, 59), 256), "east": (None, 0, (50, 59), -34),
         "north": (None, 0, (55, 59), -45)}


def turned(facing, past):
    """The angle `past` degrees on from straight ahead, the way the forehand goes."""
    return AHEAD[facing] + past * (-1 if facing == "east" else 1)


def forehand(facing, wind, cut, end, shown=(True, True, True)):
    """Over the right shoulder and through. `wind` are the angles of the wind-up, `cut` those of the
    three lunging frames in degrees past straight ahead."""
    up, (lunge, at) = RAISED[facing], LUNGE[facing]
    low, low_at = LOW[facing]
    a, b = up
    out = [(*a[:3], wind[0], True), (*b[:3], wind[1], True), (*b[:3], wind[2], True)]
    out += [(lunge, {"south": 59, "east": 59, "north": 60}[facing] if i == 0 else 0, at,
             turned(facing, past), shown[i]) for i, past in enumerate(cut)]
    return out + [(low, 0, low_at, end, True), (*STAND[facing], True)]


def backhand(facing, coil, cut, shown=(True, True, True)):
    """Back again from where the forehand ended: low on the left, across, up to the right."""
    lunge, at = LUNGE[facing]
    low, low_at = LOW[facing]
    b = RAISED[facing][0]
    out = [(low, 0, low_at, turned(facing, past), True) for past in coil]
    out += [(lunge, {"south": 59, "east": 59, "north": 60}[facing] if i == 0 else 0, at,
             turned(facing, past), shown[i]) for i, past in enumerate(cut)]
    return out + [(*b[:4], True), (*STAND[facing], True)]


WIND = {"south": (124, 104, 118), "east": (124, 180, 194), "north": (63, 45, 27)}
HIDDEN = (False, False, False)


def knight_cut(look, facing, back):
    if look == "drifter":
        shown = (False, False, True)
        if back:
            return backhand(facing, (75, 100, 112), (0, -40, -88), shown)
        return forehand(facing, WIND[facing], (0, 40, 82), turned(facing, 62), shown)
    if look == "penitent":
        # The sword itself is seen going round: straight ahead on the first frame that hurts.
        if back:
            return backhand(facing, (70, 95, 108), (0, -45, -78))
        return forehand(facing, WIND[facing], (0, 45, 72), turned(facing, 58))
    if look == "ribbon":
        if back:
            return backhand(facing, (70, 95, 112), (0, -40, -75), HIDDEN)
        return forehand(facing, WIND[facing], (0, 40, 70), turned(facing, 58), HIDDEN)
    # The headsman's chop comes straight down and stops dead ahead.
    up = {"south": (90, 90, 80), "east": (108, 150, 166), "north": (90, 90, 100)}[facing]
    cut = forehand(facing, up, (0, 0, 0), turned(facing, 0), (False, True, True))
    low, low_at = LOW[facing]
    cut[6] = (low, 0, low_at, turned(facing, 14), True)
    return cut


def knight_frames(look, facing, back):
    """As knight.attack, for any list of poses."""
    side = "east" if facing == "west" else facing
    out = []
    for i, (index, belt, at, angle, shown) in enumerate(knight_cut(look, side, back)):
        if index is None:
            px = knight.body("idle", side, 0)
        else:
            px = knight.west(index) if facing == "west" else knight.body("attack", facing, index)
        if belt:
            px = crumbs(lifted(px, belt, 1), 9)
        across = facing == "north" and index == 6
        if across:
            x0, y0, x1, y1 = knight.RIGHT_ARM
            px = px.copy()
            px[y0:y1, x0:x1] = 0
            px = outline(px, knight.INK, knight.INKS)
            px[58:63, 37:41] = np.where(px[58:63, 37:41, 3:] > 0, px[58:63, 37:41],
                                        (*knight.INK, 255))
            L, M, D = knight.LIGHT, knight.MID, knight.DARK
            px[59:62, 38:41] = [[(*tone, 255) for tone in line] for line in
                                ((L, L, M), (L, M, D), (M, D, D))]
        # Facing away, what he does ahead of himself is on the far side of him.
        behind = across or (facing == "north" and index == 3 and (angle % 360) < 125)
        if facing == "west":
            hands = {0: (56, 39), 3: (30, 54), 6: (41, 61), None: (41, 60)}
            px, (x, y) = flip(px), hands[index]
            if index == 3:
                px[y - 1:y + 2, x + 1] = [(*tone, 255) for tone in
                                          (knight.LIGHT, knight.MID, knight.DARK)]
            out.append((Frame(px, (x, y), 180 - angle, behind=True), shown))
        else:
            out.append((Frame(px, at, angle, behind=behind), shown))
    return out


# Warrior: (drawn frame, dy, row to squash at, hand, angle, shown), after warrior.CUT. The lunging
# frame of the hit is 3 looking down, 4 looking up or sideways; the hand and angle of the rest
# are the approved ones.
W_WIND = {"south": [(0, 0, 0, (37, 59), 135), (1, 0, 0, (40, 26), 104)],
          "east": [(0, 0, 0, (48, 57), 56), (1, 0, 0, (34, 37), 124)],
          "north": [(0, 0, 0, (61, 60), 56), (1, 0, 0, (56, 32), 56)],
          "west": [(0, 0, 0, (41, 61), 124), (1, 0, 0, (61, 36), 56)]}
W_OVER = {"south": (2, 0, 0, (45, 62), 250), "east": (2, 0, 0, (65, 42), 72),
          "north": (2, 0, 0, None, 0), "west": (2, 0, 0, (29, 40), 108)}
W_AHEAD = {"south": (3, (57, 70)), "east": (3, (68, 59)), "north": (4, (34, 62)),
           "west": (3, (28, 59))}
W_BENT = {"south": (3, (57, 70)), "east": (4, (69, 66)), "north": (4, (34, 62)),
          "west": (4, (27, 67))}
W_BACK = {"south": [(6, 0, 0, (51, 68), 297), (7, 0, 0, (44, 64), 270)],
          "east": [(6, 0, 0, (62, 66), -50), (7, 0, 0, (60, 66), -27)],
          "north": [(6, 0, 0, (37, 63), 236), (2, 0, 0, (46, 62), 270)],
          "west": [(6, 0, 0, (33, 66), 230), (7, 0, 0, (36, 63), 207)]}
W_SQUASH = {"south": 58, "east": 58, "north": 56, "west": 58}


def warrior_cut(look, facing):
    """Two frames of wind-up, one over the top, then the blow on frame 3 in every direction."""
    wind, over = W_WIND[facing], W_OVER[facing]
    ahead, at = W_AHEAD[facing]
    bent, bent_at = W_BENT[facing]
    dy = -1 if facing != "north" else 0
    rest = [(*pose, True) for pose in W_BACK[facing]]
    stand = [(None, 0, 0, *warrior.HOLD[facing], True)] * 2
    squash = W_SQUASH[facing]
    if look == "headsman":
        up = {"south": 90, "east": 108, "north": 90, "west": 72}[facing]
        first = (*wind[0][:4], wind[0][4], True)
        raised = (*wind[1][:4], up, True)
        # Raised to the full and held there, then down in one frame.
        return [first, raised, raised, (*over[:3], None, 0, False),
                (ahead, dy, squash, at, turned(facing, 0), False),
                (ahead, dy, 0, at, turned(facing, 0), True),
                (ahead, dy, 0, at, turned(facing, 0), True), *rest, stand[0]]
    cut = {"drifter": (0, 40, 78), "penitent": (0, 42, 66), "ribbon": (0, 40, 66)}[look]
    shown = {"drifter": (False, False, True), "penitent": (True, True, True),
             "ribbon": HIDDEN}[look]
    second = {"penitent": True}.get(look, False)
    over_at = over[3] if second else None
    return [(*wind[0], True), (*wind[1], True), (*over[:3], over_at, over[4], second),
            (ahead, dy, squash, at, turned(facing, cut[0]), shown[0]),
            (bent, dy, 0, bent_at, turned(facing, cut[1]), shown[1]),
            (bent, dy, 0, bent_at, turned(facing, cut[2]), shown[2]), *rest, *stand]


def warrior_frames(look, facing):
    out = []
    for i, (index, dy, belt, at, angle, shown) in enumerate(warrior_cut(look, facing)):
        px = (warrior.body("idle", facing, 0) if index is None
              else shift(warrior.body("attack", facing, index), dy))
        if (facing, index) == ("south", 7):
            px, still = px.copy(), warrior.body("idle", facing, 0)
            px[66:, :58] = still[66:, :58]
            px[66:, :41] = 0
            px[62:, 45:58] = still[62:, 45:58]
        if belt:
            px = lifted(px, belt, 1)
        if (facing, index) == ("south", 2) and at:
            px = warrior.fist(px, at, angle)
        behind = facing == "north" and (i >= 7 or (index == 4 and (angle % 360) < 125))
        out.append((Frame(warrior.finish(px), at, angle, behind=behind), shown and at is not None))
    return out


def frames(who, look, facing, back=False):
    """[(frame, whether the sword shows)] of one attack."""
    return knight_frames(look, facing, back) if who == "knight" else warrior_frames(look, facing)


def image(who, frame, shown):
    if frame.at is None:
        return frame.body
    return mend.held(frame.body, mend.WHO[who].SWORD, frame.at, frame.angle, frame.behind,
                     blade=shown)


__all__ = ["LOOKS", "FRAMES", "FACINGS", "hit_frame", "AHEAD", "frames", "image", "turned"]
