"""The Risen: a slow, wide cut, and the drill he had when he lived, misremembered. His bodies are the generated ones, sword and all, so here the sword
goes with the arm that held it."""
import functools

import rearmed
from kit import Blow, Drawn, Fighter, clear, empty, fill, tube
from pixels import colours, crumbs, outline
from source import drawn_frames
from sword import Sword, held

INK = colours("0c0a0e")[0]
INKS = colours("0c0a0e 141720 201a21")
TUNIC, TUNIC_DARK, TUNIC_BLACK = colours("383f67 1f2646 141720")
SLEEVE = colours("aea39a 8f857d 574b4e")
FAR_SLEEVE = colours("8f857d 726862 3b3237")
# The one he had when he lived; worn.py dulls it with the rest of him.
SWORD = Sword(length=20, width=2.0, tones=tuple(colours("dfe5eb aeb5bd")), line=INK,
              guard=tuple(colours("726862 3b3237")), grip=colours("2f1d14")[0], fist=tuple(colours("795e7f 573d5d 33223e")),
              cuff=INK, start=2.6)

# What of each drawing is arm and sword, and goes; what they hid, and is painted over; the shoulder.
BODIES = {
    ("south", "rest"): ([(24, 51, 42, 80)], [], (42, 51)),
    ("south", "up"): ([(26, 10, 40, 45), (26, 45, 42, 52)], [], (43, 48)),
    ("south", "lunge"): ([(57, 64, 84, 74)], [((48, 62, 58, 71), TUNIC_DARK, TUNIC_BLACK)], (47, 61)),
    ("south", "low"): ([(54, 64, 72, 76)], [((46, 59, 54, 68), TUNIC_DARK, TUNIC_BLACK)], (44, 52)),
    ("east", "rest"): ([(51, 65, 68, 71), (52, 71, 68, 80)], [((46, 47, 53, 66), TUNIC, TUNIC_DARK)],
                       (50, 49)),
    ("east", "up"): ([(24, 26, 44, 60)], [((44, 47, 50, 58), TUNIC, TUNIC_DARK)], (46, 49)),
    ("east", "lunge"): ([(62, 55, 96, 96)], [((59, 53, 62, 60), TUNIC_DARK)], (60, 54)),
    ("east", "low"): ([(56, 56, 96, 70)], [((50, 48, 57, 64), TUNIC, TUNIC_DARK)], (54, 50)),
    ("north", "rest"): ([(54, 47, 76, 76)], [], (54, 48)),
    ("north", "up"): ([(61, 22, 72, 60), (55, 47, 61, 60)], [], (54, 49)),
    ("north", "lunge"): ([(0, 50, 38, 72)], [], (50, 46)),
    ("north", "low"): ([(54, 46, 78, 66)], [], (54, 48)),
    ("west", "rest"): ([(0, 62, 42, 90)], [], (41, 50)),
    ("west", "up"): ([(52, 26, 72, 62)], [], (44, 48)),
    ("west", "lunge"): ([(0, 57, 38, 90)], [], (38, 52)),
    ("west", "low"): ([(0, 58, 40, 74)], [], (41, 51)),
}


@functools.cache
def torso(facing, pose):
    state, index = {"rest": ("idle", 0), "up": ("attack", 2), "lunge": ("attack", 6),
                    "low": ("attack", 7)}[pose]
    if pose == "up" and facing != "south":
        index = 0
    gone, hidden, shoulder = BODIES[facing, pose]
    px = drawn_frames("risen")[state, facing, index].copy()
    clear(px, *gone)
    for bounds, *tones in hidden:
        fill(px, bounds, *tones)
    return crumbs(outline(px, INK, INKS), 12), shoulder


def arm(shoulder, elbow, hand, fore, is_far):
    """What is left of a sleeve, thin as he is."""
    tones = FAR_SLEEVE if is_far else SLEEVE
    px = tube(empty(), elbow, hand, tones[1:] + [INK], 1.15)
    return outline(tube(px, shoulder, elbow, tones, 1.5), INK, [INK])


def stand(facing):
    frame = rearmed.risen("idle", facing)[0]
    px = held(frame.body, SWORD, frame.at, frame.angle, frame.behind)
    return Drawn(px, frame.body, frame.at, frame.angle)


# He hunches, throws himself back, is wrenched forward and back again, and hangs there with an arm that
# has grown too long, before all of him goes into the cut. Between frames src/vfx/flesh.wesl makes him
# writhe.
CUT = {
    "east": [("low", 226, 242), ("up", 112, 140), ("rest", 62, 92), ("up", 118, 150),
             ("up", 84, 112), ("up", 106, 136),
             ("lunge", 0, 4), ("lunge", -40, -34), ("lunge", -66, -58), ("low", -72, -62)],
    "south": [("low", 236, 222), ("up", 140, 112), ("rest", 206, 178), ("up", 122, 94),
              ("up", 168, 142), ("up", 140, 112),
              ("lunge", 292, 290), ("lunge", 306, 330), ("lunge", 318, 350), ("low", 312, 338)],
    "north": [("low", -56, -42), ("up", 40, 68), ("rest", -26, 2), ("up", 58, 86),
              ("up", 12, 38), ("up", 40, 68),
              ("lunge", 78, 90), ("lunge", 150, 160), ("lunge", 196, 186), ("low", 204, 196)],
}
CUT["west"] = [*CUT["east"][:8], ("lunge", -60, -52), ("low", -52, -44)]
LEAN = (7, -8, 9, -7, 4, -9, 8, 9, 3, 0)
LONG = (1.0, 1.15, 1.35, 1.2, 1.35, 1.3, 1.5, 1.4, 1.2, 1.0)

# The arm goes first: it points, keeps still, and is there. He is dragged after it.
ARM_FIRST = {
    "east": [("low", 236, 250), ("rest", -60, -30), ("rest", -20, -4), ("rest", -6, 0),
             ("rest", 0, 0), ("rest", 0, 0), ("lunge", -34, -28), ("lunge", -44, -38),
             ("low", -60, -50), ("low", -72, -62)],
    "south": [("low", 236, 222), ("rest", 236, 256), ("rest", 262, 272), ("rest", 276, 270),
              ("rest", 280, 270), ("rest", 280, 270), ("lunge", 296, 304), ("lunge", 298, 310),
              ("low", 306, 322), ("low", 312, 338)],
    "north": [("low", -56, -42), ("rest", 10, 40), ("rest", 50, 74), ("rest", 72, 88),
              ("rest", 76, 90), ("rest", 76, 90), ("lunge", 78, 90), ("lunge", 96, 104),
              ("low", 180, 180), ("low", 204, 196)],
}
ARM_FIRST["west"] = [*ARM_FIRST["east"][:8], ("low", -56, -46), ("low", -52, -44)]
# The warrior's own chop, begun, forgotten, and done after all.
DRILL = {
    "east": [("rest", 214, 226), ("up", 104, 122), ("up", 108, 134), ("rest", -66, -50),
             ("up", 100, 120), ("up", 122, 152), ("lunge", 0, 0), ("lunge", -28, -24),
             ("lunge", -34, -30), ("low", -72, -62)],
    "south": [("rest", 226, 216), ("up", 132, 106), ("up", 124, 92), ("rest", 252, 246),
              ("up", 140, 112), ("up", 158, 128), ("lunge", 296, 270), ("low", 288, 268),
              ("low", 286, 272), ("low", 312, 338)],
    "north": [("rest", -44, -34), ("up", 46, 74), ("up", 54, 90), ("rest", -34, -28),
              ("up", 40, 68), ("up", 24, 52), ("lunge", 100, 90), ("lunge", 100, 92),
              ("lunge", 104, 96), ("low", 204, 196)],
}
DRILL["west"] = [("rest", 214, 226), ("up", 118, 130), ("up", 122, 140), *DRILL["east"][3:9],
                 ("low", -52, -44)]
# The sword has dragged behind him all the way here. It stops, and comes up through the earth.
FURROW = {
    "east": [("low", 222, 232), ("low", 216, 226), ("low", 212, 222), ("lunge", -24, -18),
             ("lunge", 40, 46), ("up", 110, 130), ("low", -72, -62)],
    "south": [("low", 306, 324), ("low", 316, 344), ("low", 320, 350), ("lunge", 280, 270),
              ("lunge", 236, 214), ("up", 176, 150), ("low", 312, 338)],
    "north": [("low", 200, 188), ("low", 208, 204), ("low", 212, 210), ("lunge", 84, 90),
              ("lunge", 30, 34), ("up", 10, 36), ("low", 204, 196)],
}
FURROW["west"] = [*FURROW["east"][:6], ("low", -52, -44)]

# Stopped he comes apart a little: the arm is flung far behind him and he hangs off it.
STOPPED = {
    "east": [("up", 118, 168), ("up", 156, 200), ("rest", 200, 232), ("low", -84, -66), ("low", -78, -62)],
    "south": [("up", 166, 150), ("up", 190, 178), ("rest", 222, 214), ("low", 262, 272), ("low", 270, 278)],
    "north": [("up", 20, 24), ("up", 0, -2), ("rest", -38, -34), ("low", -62, -70), ("low", -58, -64)],
}
STOPPED["west"] = [*STOPPED["east"][:3], ("low", -66, -54), ("low", -62, -52)]

FIGHTER = Fighter(
    name="risen", string="RISEN_SWORD", sword=SWORD, torso=torso, arm=arm, stand=stand,
    glint=0, stopped=STOPPED,
    blows={"cut": Blow("across", "RISEN_BLOW", 6, (6, 7), CUT, reach=46, width=23, lean=LEAN,
                       long=LONG),
           "arm first": Blow("thrust", "RISEN_ARM_FIRST", 4, (4, 5), ARM_FIRST, reach=77, width=15,
                             in_a_row=False, lean=(6, 0, -3, -6, -6, -4, 2, 3, 4, 2),
                             long=(1.0, 1.0, 1.1, 1.1, 1.9, 1.9, 1.0, 1.0, 1.0, 1.0)),
           "drill": Blow("chop", "RISEN_DRILL", 6, (6,), DRILL, reach=58, width=16, in_a_row=False,
                         lean=(0, 0, 0, 9, -4, -10, 9, 1, 1, 2),
                         long=(1.0, 1.0, 1.0, 1.2, 1.3, 1.35, 1.5, 1.0, 1.0, 1.0)),
           "furrow": Blow("back", "RISEN_FURROW", 3, (3, 4), FURROW, reach=58, width=24,
                          in_a_row=False, lean=(5, 9, 10, -4, -7, -4, 3),
                          long=(1.2, 1.3, 1.35, 1.6, 1.5, 1.05, 1.0))})
