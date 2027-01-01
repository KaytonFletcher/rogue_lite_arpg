"""The Kingdom warrior: one chop, round the bodies of ../../mend/warrior.py. Drawn back, up, held there
with a glint, over, down, and the sword stays where it struck."""
import functools

import numpy as np

import warrior
from kit import STAND, Blow, Fighter, along, clear, empty, fill, standing, tube
from pixels import colours, outline, over
from sword import clean, drawn

TUNIC, TUNIC_DARK, TUNIC_BLACK = colours("383f67 1f2646 141720")


@functools.cache
def torso(facing, pose):
    """Him without his sword arm, and where that arm starts. Bodies: rest, up, lunge, low."""
    index = {"rest": None, "up": 1, "lunge": 4 if facing == "north" else 3, "low": 6}[pose]
    if index == 1 and facing in ("south", "north"):
        index = None
    px = (warrior.body("idle", facing, 0) if index is None
          else warrior.body("attack", facing, index)).copy()
    if facing == "south":
        if index is None:
            clear(px, (30, 50, 43, 68))
            shoulder = (43, 50)
        elif pose == "lunge":
            fill(px, (44, 57, 50, 67), TUNIC, TUNIC_DARK)
            fill(px, (49, 66, 53, 72), TUNIC_DARK, TUNIC_BLACK)
            clear(px, (53, 62, 64, 73))
            shoulder = (45, 58)
        else:
            clear(px, (38, 50, 42, 62))
            fill(px, (42, 53, 47, 60), TUNIC)
            fill(px, (45, 60, 52, 68), TUNIC_DARK)
            shoulder = (43, 53)
    elif facing == "east":
        if index is None:
            fill(px, (43, 49, 49, 64), TUNIC, TUNIC_DARK)
            shoulder = (46, 49)
        elif pose == "up":
            clear(px, (30, 35, 39, 41), (30, 41, 42, 46), (30, 46, 41, 51))
            fill(px, (41, 46, 46, 51), TUNIC_DARK)
            shoulder = (44, 48)
        elif pose == "lunge":
            clear(px, (58, 52, 72, 63))
            fill(px, (55, 52, 58, 62), TUNIC_DARK)
            shoulder = (56, 52)
        else:
            clear(px, (57, 51, 72, 70))
            fill(px, (53, 49, 57, 61), TUNIC_DARK)
            shoulder = (54, 51)
    elif facing == "north":
        if index is None:
            clear(px, (54, 47, 72, 68))
        shoulder = {"rest": (52, 49), "up": (52, 49), "lunge": (50, 47), "low": (52, 48)}[pose]
    else:
        if index is None:
            clear(px, (30, 56, 42, 68))
            fill(px, (42, 58, 48, 66), TUNIC_DARK, TUNIC_BLACK)
            shoulder = (45, 49)
        elif pose == "up":
            clear(px, (57, 33, 68, 41), (55, 41, 68, 48))
            shoulder = (53, 49)
        elif pose == "lunge":
            clear(px, (26, 54, 38, 64))
            shoulder = (39, 54)
        else:
            clear(px, (28, 51, 39, 69), (39, 56, 40, 69))
            shoulder = (41, 51)
    return warrior.finish(px), shoulder


def arm(shoulder, elbow, hand, fore, is_far):
    """Mail from shoulder to wrist."""
    px = tube(empty(), elbow, hand, warrior.MAIL, 1.35)
    return outline(tube(px, shoulder, elbow, warrior.MAIL, 1.7), warrior.INK, [warrior.INK])


def hold(px, hand, angle, shown):
    """His gauntlet over the grip: the art of his sword has no fist of its own."""
    dx, dy = along(clean(angle), 2.4)
    at = hand[0] + dx, hand[1] + dy
    place = round(at[0]), round(at[1])
    fist = warrior.fist(px, at, clean(angle))
    if not shown:
        return fist, place
    glove = np.where((fist != px).any(-1)[..., None], fist, 0).astype(np.uint8)
    return over(over(px, drawn(warrior.SWORD, place, angle)), glove), place


def stand(facing):
    return standing(warrior.SWORD, warrior.body("idle", facing, 0), *warrior.HOLD[facing])


CHOP = {
    "south": [("rest", 226, 216, 8), ("up", 132, 106), ("up", 124, 92), ("up", 120, 92),
              ("lunge", 310, 270), ("lunge", 310, 270), ("lunge", 310, 270),
              ("low", 290, 272), ("rest", 252, 246), STAND],
    "east": [("rest", 214, 226, -8), ("up", 104, 122), ("up", 108, 134), ("up", 84, 98),
             ("lunge", -2, 0), ("lunge", -2, 0), ("lunge", -6, -2),
             ("low", -44, -36), ("rest", -66, -50), STAND],
    "north": [("rest", -44, -34, -8), ("up", 46, 74), ("up", 54, 90), ("up", 56, 90),
              ("lunge", 100, 90), ("lunge", 100, 90), ("lunge", 100, 90),
              ("low", 24, 8), ("rest", -34, -28), STAND],
}
CHOP["west"] = [("rest", 214, 226, -8), ("up", 118, 130), ("up", 122, 140), *CHOP["east"][3:]]

# From farther away: the blade level at his hip, the free hand aiming, dead still, and he is there.
THRUST = {
    "south": [("rest", 200, 262), ("up", 196, 280), ("up", 192, 278),
              ("lunge", 310, 270), ("lunge", 310, 270), ("lunge", 308, 270), ("low", 290, 272),
              ("rest", 252, 246)],
    "east": [("rest", 236, 340), ("up", 222, 356), ("up", 218, 360),
             ("lunge", 0, 0), ("lunge", 0, 0), ("lunge", -4, -2), ("low", -44, -36),
             ("rest", -66, -50)],
    "north": [("rest", -24, 60), ("up", -18, 78), ("up", -12, 80),
              ("lunge", 100, 90), ("lunge", 100, 90), ("lunge", 100, 90), ("low", 24, 8),
              ("rest", -34, -28)],
}
# Going left his body hides that hand, so it stays farther ahead and the blade can be seen.
THRUST["west"] = [THRUST["east"][0], ("up", 262, 350), ("up", 258, 350), *THRUST["east"][3:]]
# On from the chop, when it didn't settle things: he stays down there a moment, and comes back up.
AGAIN = {
    "south": [("low", 296, 286), ("low", 308, 338), ("low", 310, 342),
              ("lunge", 280, 270), ("lunge", 236, 214), ("lunge", 208, 186), ("low", 200, 180),
              ("rest", 252, 246)],
    "east": [("low", -60, -50), ("low", -72, -60), ("low", -74, -62),
             ("lunge", -4, 0), ("lunge", 44, 56), ("lunge", 84, 98), ("low", 70, 96),
             ("rest", -66, -50)],
    "north": [("low", 196, 184), ("low", 206, 200), ("low", 208, 206),
              ("lunge", 84, 90), ("lunge", 30, 34), ("lunge", 6, 4), ("low", 2, -2),
              ("rest", -34, -28)],
}
AGAIN["west"] = [("low", -52, -44), ("low", -58, -50), ("low", -60, -52), *AGAIN["east"][3:]]

# Somebody's blade was there: up and back with it, farther than he likes, around, and down on its point.
STOPPED = {
    "east": [("up", 118, 164), ("up", 150, 196), ("rest", 196, 226), ("low", -84, -62), ("low", -76, -58)],
    "south": [("up", 166, 150), ("up", 186, 172), ("rest", 220, 214), ("low", 262, 272), ("low", 268, 272)],
    "north": [("up", 20, 24), ("up", 2, 2), ("rest", -34, -30), ("low", -62, -70), ("low", -58, -66)],
}
STOPPED["west"] = STOPPED["east"]

FIGHTER = Fighter(
    name="warrior", string="WARRIOR_SWORD", sword=warrior.SWORD, torso=torso, arm=arm, stand=stand,
    hold=hold, finish=warrior.finish, warns=True, stopped=STOPPED,
    glint=6,
    blows={"chop": Blow("chop", "WARRIOR_CHOP", 4, (3, 4, 5), CHOP, reach=48, width=14),
           "thrust": Blow("thrust", "WARRIOR_THRUST", 3, (3, 4), THRUST, reach=72, width=11, bends=145,
                          in_a_row=False, lean=(0, -2, -4, 3, 3, 2, 0, 0)),
           "again": Blow("back", "WARRIOR_AGAIN", 3, (3, 4), AGAIN, reach=46, width=19,
                         in_a_row=False, lean=(0, 3, 3, 2, 2, 0, 0, 0))})
