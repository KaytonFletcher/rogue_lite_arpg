"""The knight: across, back again, and straight down, round the bodies of ../../mend/knight.py."""
import functools

import numpy as np

import knight
from kit import Blow, Fighter, clear, empty, fill, standing, tube
from palette import c
from pixels import CELL, colours, crumbs, flip, outline

SLEEVE = colours("cdc2b8 aea39a 8f857d")
FAR_SLEEVE = colours("aea39a 8f857d 726862")
SKIN = colours("b79f8e 8f7367 664b46")
CUFF = colours("80000c")[0]
SHIRT, SHADE = colours("aea39a 8f857d")
HOSE, HOSE_DARK = colours("574b4e 3b3237")


@functools.cache
def torso(facing, pose):
    """Him without his sword arm, and where that arm starts. Bodies: up, lunge, low."""
    index = {"up": 0, "lunge": 3, "low": 6}[pose]
    side = "east" if facing == "west" else facing
    px = (knight.west(index) if facing == "west" and index != 3 else knight.body("attack", side, index)
          ).copy()
    if side == "south":
        if pose == "up":
            clear(px, (30, 36, 43, 47))
        elif pose == "low":
            fill(px, (43, 53, 49, 60), SHIRT, SHADE)
            fill(px, (43, 60, 49, 66), HOSE, HOSE_DARK)
        else:
            clear(px, (47, 62, 62, 71))
            for row in range(62, 72):      # the arm hid the thigh of the leg in front
                left = 48 + round((row - 62) * 0.45)
                px[row, left:left + 4] = [(*tone, 255) for tone in knight.TROUSERS]
        shoulder = {"up": (43, 47), "lunge": (46, 57), "low": (43, 51)}[pose]
    elif side == "east":
        if pose == "up":
            clear(px, (30, 30, 42, 47), (30, 47, 41, 48), (30, 48, 40, 49))
        elif pose == "low":
            if facing == "east":
                fill(px, (45, 48, 49, 58), SHIRT, SHADE)
                fill(px, (46, 58, 52, 62), HOSE, HOSE_DARK)
        else:
            clear(px, (57, 49, 72, 60))
        shoulder = {"up": (44, 49), "lunge": (54, 53), "low": (47, 49)}[pose]
        if facing == "west" and pose == "lunge":
            px = knight.left_arm(px, 50, 50, -0.35, 11)
    else:
        if pose == "up":
            clear(px, (52, 34, 66, 43), (53, 43, 66, 49))
        elif pose == "low":
            clear(px, (54, 44, 68, 68))
        else:
            clear(px, (30, 51, 42, 60), (38, 34, 42, 35))
        shoulder = {"up": (52, 48), "lunge": (53, 48), "low": (52, 48)}[pose]
    px = crumbs(outline(px, knight.INK, knight.INKS), 9)
    if facing == "west":
        px, shoulder = flip(px), (CELL - 1 - shoulder[0], shoulder[1])
    return px, shoulder


def arm(shoulder, elbow, hand, fore, is_far):
    """A linen sleeve, a bare forearm and a red cuff."""
    px = tube(empty(), elbow, hand, SKIN, 1.25)
    ys, xs = np.mgrid[:CELL, :CELL]
    a = np.radians(fore)
    from_hand = (hand[0] - xs) * np.cos(a) - (hand[1] - ys) * np.sin(a)
    px[(px[..., 3] > 0) & (from_hand > 1.9) & (from_hand < 3.1)] = (*CUFF, 255)
    px = tube(px, shoulder, elbow, FAR_SLEEVE if is_far else SLEEVE, 1.6)
    return outline(px, knight.INK, knight.INKS)


def stand(facing):
    return standing(knight.SWORD, knight.standing(facing), *knight.HOLD[facing])


# A string of three. Each starts in the pose the last one ended in and goes on the way a real arm
# would, so nothing jumps between them.
FIRST = {
    "east": [("up", 238, 248, -10), ("up", 178, 190, -8), ("up", 140, 158),
             ("lunge", 0, 4), ("lunge", -38, -32), ("lunge", -62, -54),
             ("lunge", -68, -62), ("low", -72, -64)],
    "south": [("up", 222, 212, 8), ("up", 176, 160, 8), ("up", 150, 128),
              ("lunge", 292, 290), ("lunge", 306, 330), ("lunge", 316, 346),
              ("lunge", 318, 350), ("low", 312, 340)],
    "north": [("up", -42, -32, -8), ("up", 4, 20, -8), ("up", 30, 54),
              ("lunge", 78, 90), ("lunge", 150, 160), ("lunge", 190, 184),
              ("lunge", 196, 186), ("low", 204, 196)],
}
SECOND = {
    "east": [("low", -76, -68), ("low", -84, -76), ("low", -84, -79),
             ("lunge", -4, 0), ("lunge", 44, 56), ("lunge", 84, 98),
             ("lunge", 98, 112), ("low", 104, 120)],
    "south": [("low", 316, 350), ("low", 322, 364), ("low", 322, 368),
              ("lunge", 280, 270), ("lunge", 236, 214), ("lunge", 208, 186),
              ("lunge", 200, 180), ("low", 186, 164)],
    "north": [("low", 206, 200), ("low", 210, 208), ("low", 210, 212),
              ("lunge", 84, 90), ("lunge", 30, 34), ("lunge", 6, 4),
              ("lunge", 2, -2), ("low", -2, 8)],
}
THIRD = {
    "east": [("up", 106, 126), ("up", 112, 142), ("up", 116, 152),
             ("lunge", 0, 0), ("lunge", 0, 0), ("lunge", -2, 0),
             ("lunge", -6, -2), ("low", -50, -34)],
    "south": [("up", 172, 158), ("up", 142, 114), ("up", 122, 92),
              ("lunge", 296, 270), ("lunge", 296, 270), ("lunge", 296, 270),
              ("lunge", 294, 270), ("low", 270, 262)],
    "north": [("up", 8, 22), ("up", 38, 66), ("up", 54, 90),
              ("lunge", 104, 90), ("lunge", 104, 90), ("lunge", 104, 90),
              ("lunge", 104, 90), ("low", -40, -45)],
}
# Going west that arm is the far one, so it keeps clear of his legs and head.
FIRST["west"] = FIRST["east"][:6] + [("lunge", -64, -58), ("low", -56, -50)]
SECOND["west"] = [("low", -58, -52), ("low", -62, -56), ("low", -62, -58),
                  ("lunge", -4, 0), ("lunge", 44, 56), ("lunge", 110, 122),
                  ("lunge", 118, 128), ("low", 124, 134)]
THIRD["west"] = [("up", 126, 138), ("up", 130, 148), ("up", 132, 156),
                 *THIRD["east"][3:7], ("low", -40, -32)]

FIGHTER = Fighter(
    name="knight", string="KNIGHT_SWORD", sword=knight.SWORD, torso=torso, arm=arm, stand=stand,
    tint=(c("river", 6), c("river", 5), c("river", 4)), glint=4,
    blows={
        "first": Blow("across", "KNIGHT_SWIPE", 3, (3, 4, 5), FIRST, reach=50, width=23),
        "second": Blow("back", "KNIGHT_SWIPE", 3, (3, 4, 5), SECOND, reach=50, width=23),
        "third": Blow("chop", "KNIGHT_CHOP", 3, (3, 4), THIRD, reach=57, width=20),
    })
