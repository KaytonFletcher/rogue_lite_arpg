"""The Risen: one slow, wide cut. His bodies are the generated ones, sword and all, so here the sword
goes with the arm that held it."""
import functools

from kit import Blow, Drawn, Fighter, clear, empty, fill, tube
from palette import INFECTION
from pixels import colours, crumbs, outline
from source import drawn_frames
from sword import Sword

INK = colours("0c0a0e")[0]
INKS = colours("0c0a0e 141720 201a21")
TUNIC, TUNIC_DARK, TUNIC_BLACK = colours("383f67 1f2646 141720")
SLEEVE = colours("aea39a 8f857d 574b4e")
FAR_SLEEVE = colours("8f857d 726862 3b3237")
SWORD = Sword(length=19, rows=2, tones=tuple(colours("dfe5eb aeb5bd 808790")), line=INK,
              guard=tuple(colours("726862 3b3237")), fist=tuple(colours("795e7f 573d5d 33223e")),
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
    px = drawn_frames("risen")["idle", facing, 0]
    return Drawn(px, px, None, 0)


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
LEAN = (7, -8, 9, -7, 4, -9, 8, 9, 5, 0)
LONG = (1.0, 1.15, 1.35, 1.2, 1.35, 1.3, 1.5, 1.4, 1.2, 1.0)

FIGHTER = Fighter(
    name="risen", string="RISEN_SWORD", sword=SWORD, torso=torso, arm=arm, stand=stand,
    tint=(INFECTION[0], INFECTION[1], INFECTION[0]), glint=0,
    blows={"cut": Blow("across", "RISEN_BLOW", 6, (6, 7), CUT, reach=46, width=23, lean=LEAN,
                       long=LONG)})
