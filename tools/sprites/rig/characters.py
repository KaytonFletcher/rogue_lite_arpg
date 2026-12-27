"""The knight and the Kingdom warrior: their build, colours, clothes and swords.

Heads are the approved PixelLab ones, pixel for pixel, one per facing (heads_*.png, each where it
sits in the first idle frame). The rig only carries them, so a face can't change between frames.
"""
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "art"))
sys.path.insert(0, HERE)
from palette import c  # noqa: E402

from blade import Sword  # noqa: E402
from figure import CELL, Build, Pose, solve  # noqa: E402
from space import FACINGS, View, unit, v  # noqa: E402

I3 = np.eye(3)


def ramp(name, *steps):
    return [c(name, s) for s in steps]


def material(colours, line, cuts=None, weight=1.0):
    if cuts is None:
        cuts = [[], [0.25], [0.12, 0.62], [0.02, 0.36, 0.78], [-0.05, 0.25, 0.55, 0.85]][
            len(colours) - 1]
    return dict(ramp=colours, cuts=np.array(cuts), line=line, weight=weight)


class Character:
    name = ""
    line = c("ash", 0)
    build = Build()
    rest = Pose()
    head_depth = 3.5
    has_cape = False

    def __init__(self):
        sheet = np.array(Image.open(os.path.join(HERE, f"heads_{self.name}.png")).convert("RGBA"))
        self.heads = {}
        for i, facing in enumerate(FACINGS):
            view = View(facing)
            still = solve(self.rest, self.build, view)
            self.heads[facing] = (sheet[:, i * CELL:(i + 1) * CELL], still.on["neck"])

    def head(self, j, facing):
        art, home = self.heads[facing]
        dx, dy = np.round(j.on["neck"][:2] - home[:2]).astype(int)
        moved = np.roll(art, (dy, dx), (0, 1))
        return moved, np.full((CELL, CELL), j.on["neck"][2] + self.head_depth)

    def foot(self, p, j, side, width):
        """A flat-soled boot that turns with the toe. Returns the plane of its sole."""
        ankle, toe = j.at[f"{side}_ankle"], j.at[f"{side}_toe"]
        ahead = unit(toe - ankle + v(0, 0, 0.5))
        up = unit(np.cross(np.cross(ahead, v(0, 0, 1)), ahead))
        sole = (ankle - up * (self.build.ankle - 0.45), up)
        heel = ankle - ahead * 0.5 - up * 0.3
        p.limb(f"{side}_leg", heel, ankle + ahead * 2.6 - up * 0.5, width, width - 0.15,
               lambda t, q: ("boot", 0.05), sole=sole)
        return sole

    def fist(self, hand):
        """A closed 3x3 hand, lit from the upper left."""
        art = np.zeros((CELL, CELL, 4), np.uint8)
        x, y = int(hand[0]), int(hand[1])
        light, mid, dark, line = self.fist_colours
        rows = [[mid, light, mid], [light, mid, dark], [mid, dark, dark]]
        for dy, row in enumerate(rows):
            for dx, colour in enumerate(row):
                art[y - 1 + dy, x - 1 + dx] = (*colour, 255)
        return art


class Knight(Character):
    name = "knight"
    has_cape = True
    line = c("earth", 0)
    build = Build(half_shoulders=5.6, half_hips=2.7)
    fist_colours = (c("flesh", 3), c("flesh", 2), c("flesh", 1), c("earth", 0))
    sword = Sword(length=18, edge=c("steel", 5), flat=c("steel", 4), dark=c("steel", 3),
                  line=c("steel", 0), guard=c("steel", 2), grip=c("rust", 1),
                  pommel=c("steel", 4), guard_half=2.0, width=2.9, notch=0.62)
    materials = {
        "shirt": material(ramp("ash", 4, 5, 6, 7), c("ash", 2)),
        "sleeve": material(ramp("ash", 4, 5, 6, 7), c("earth", 1)),
        "skin": material(ramp("flesh", 1, 2, 3), c("flesh", 0)),
        "blood": material(ramp("blood", 1, 2), c("blood", 0), weight=1.2),
        "trousers": material(ramp("ash", 2, 3, 4), c("ash", 0)),
        "boot": material(ramp("earth", 1, 2, 3, 4), c("earth", 0)),
        "belt": material(ramp("rust", 0, 2), c("earth", 0), weight=1.5),
        "buckle": material(ramp("gold", 2, 3), c("earth", 0), weight=2.0),
        "scarf": material(ramp("banner", 1, 2, 3), c("banner", 0)),
        "cape": material(ramp("earth", 1, 2, 3), c("earth", 0), [0.05, 0.6]),
        "lining": material(ramp("earth", 0, 1, 2), c("earth", 0), [0.2, 0.75]),
    }

    def body(self, p, j, facing, cape):
        b, at = self.build, j.at
        # Legs and rag-wrapped feet.
        for side in ("left", "right"):
            hip, knee, ankle = (at[f"{side}_{n}"] for n in ("hip", "knee", "ankle"))
            leg = lambda t, q: ("trousers", 0.0)  # noqa: E731
            shin = lambda t, q: ("trousers" if t < 0.62 else "boot", 0.0)  # noqa: E731
            p.limb(f"{side}_leg", hip, knee, *b.leg_width[:2], leg)
            sole = self.foot(p, j, side, 1.75)
            p.limb(f"{side}_leg", knee, ankle, *b.leg_width[1:], shin, sole=sole)
        self.trunk(p, j)
        for side in ("left", "right"):
            self.arm(p, j, side)
        if cape is not None:
            draw_cape(p, cape)
        # The thrown-back hood, across the shoulders.
        hood = j.at["neck"], j.chest_turn

        def folded(q):
            # A dark V where the hood falls open down the back.
            crease = np.abs(q[:, 2] - (np.abs(q[:, 0]) * 1.25 - 0.62)) < 0.2
            return "cape", np.where(crease, -0.7, 0.1)
        p.solid("hood", hood[0] + hood[1] @ v(0, -3.0, -3.2), hood[1], (5.3, 2.1, 2.9), folded)
        # The scrap of indigo round the neck, knotted over the left shoulder.
        neck = at["neck"]
        turn = j.chest_turn
        p.solid("scarf", neck + turn @ v(0, -0.6, -1.7), turn, (3.6, 3.1, 1.5),
                lambda q: ("scarf", 0.0))
        p.limb("scarf", neck + turn @ v(-3.0, 2.0, -2), neck + turn @ v(-0.6, 3.6, -7.5), 1.3, 0.9,
               lambda t, q: ("scarf", 0.0))

    def trunk(self, p, j):
        no = p.number
        pelvis, turn, hips = j.at["pelvis"], j.chest_turn, j.hip_turn
        rings = [(pelvis + hips @ v(0, 0, -1.4), hips, (4.1, 2.9, 1.6)),
                 (pelvis + hips @ v(0, 0, 1.6), hips, (3.8, 2.7, 1.6)),
                 (pelvis + turn @ v(0, 0, 5.5), turn, (3.9, 2.8, 1.8)),
                 (pelvis + turn @ v(0, 0, 10), turn, (4.6, 3.1, 2.0)),
                 (pelvis + turn @ v(0, 0, 13), turn, (4.4, 2.6, 1.7))]

        def cloth(s, q):
            mats = np.full(len(q), no["shirt"])
            if s < 0.1:
                mats[:] = no["trousers"]
            elif s < 0.27:
                mats[:] = no["belt"]
                mats[(q[:, 1] > 0) & (np.abs(q[:, 0] + 0.05) < 0.22)] = no["buckle"]
            elif s < 0.36:
                mats[:] = no["shirt"]
            # A fold under the arms keeps the big light shape from going flat.
            return mats, np.where(s < 0.45, -0.16, 0.0) * np.ones(len(q))
        p.rings("trunk", rings, cloth)

    def arm(self, p, j, side):
        b = self.build
        shoulder, elbow, hand = (j.at[f"{side}_{n}"] for n in ("shoulder", "elbow", "hand"))
        upper = lambda t, q: ("sleeve", 0.08)  # noqa: E731

        def fore(t, q):
            if t < 0.2:
                return "sleeve", 0.0
            if side == "left" and 0.42 < t < 0.66:
                return "blood", 0.2
            return "skin", 0.05
        p.limb(f"{side}_arm", shoulder, elbow, *b.arm_width[:2], upper)
        p.limb(f"{side}_arm", elbow, hand, *b.arm_width[1:], fore)
        p.solid(f"{side}_arm", hand, I3, (b.fist,) * 3, lambda q: ("skin", 0.05))


def draw_cape(p, cape):
    """`cape` is (rows, across, 3) points in character space. Each patch lies along the cloth, so
    the light follows the folds and not the patches."""
    rows, across = cape.shape[:2]
    middle = (across - 1) / 2
    down, wide = np.gradient(cape, axis=0), np.gradient(cape, axis=1)

    def mix(net, i, k, t, w):
        return ((net[i, k] * (1 - w) + net[i, k + 1] * w) * (1 - t)
                + (net[i + 1, k] * (1 - w) + net[i + 1, k + 1] * w) * t)
    for r in np.linspace(0, rows - 1, rows * 4):
        for a in np.linspace(0, across - 1, across * 3):
            i, k = min(int(r), rows - 2), min(int(a), across - 2)
            t, w = r - i, a - k
            along, over = mix(down, i, k, t, w), unit(mix(wide, i, k, t, w))
            along = unit(along - over * (along @ over))
            turn = np.stack([over, along, np.cross(over, along)], -1)
            u = (a - middle) / middle
            # Two folds run down the cloth and open toward the hem.
            fold = -0.5 * max(0, 1 - abs(abs(u) - 0.45) / 0.17) * min(1, r / 2.5)
            round_ = -0.25 * u
            p.solid("cape", mix(cape, i, k, t, w), turn, (1.7, 1.7, 0.75),
                    lambda q, light=fold + round_: ("cape", light))


class Warrior(Character):
    name = "warrior"
    line = c("ash", 0)
    build = Build(half_shoulders=6.0, half_hips=2.6, shoulder=13.8, arm_width=(1.9, 1.65, 1.55),
                  fist=1.8)
    fist_colours = (c("steel", 4), c("steel", 3), c("steel", 2), c("steel", 0))
    sword = Sword(length=23, edge=c("steel", 5), flat=c("steel", 5), dark=c("steel", 4),
                  line=c("ash", 0), guard=c("steel", 2), grip=c("earth", 1),
                  pommel=c("steel", 4), guard_half=2.0, width=1.95)
    materials = {
        "tabard": material(ramp("banner", 1, 2), c("banner", 0), [0.34]),
        "skirt": material(ramp("banner", 1, 2), c("banner", 0), [0.3]),
        "mail": material(ramp("ash", 3, 4, 6) + [c("steel", 4)], c("ash", 1)),
        "collar": material(ramp("ash", 3, 4, 6), c("ash", 1)),
        "split": material(ramp("ash", 1), c("ash", 0), weight=1.2),
        "belt": material(ramp("earth", 1, 3), c("ash", 0), weight=1.4),
        "flame": material([c("fire", 1)], c("banner", 0), weight=1.4),
        "sigil": material([c("rust", 5)], c("banner", 0), weight=1.4),
        "gate": material([c("ash", 5)], c("banner", 0), weight=1.2),
        "steel": material(ramp("steel", 2, 3, 4), c("steel", 0)),
        "trousers": material(ramp("ash", 1, 2), c("ash", 0)),
        "boot": material(ramp("earth", 1, 2, 3), c("ash", 0)),
    }

    def body(self, p, j, facing, cape):
        b, at = self.build, j.at
        for side in ("left", "right"):
            hip, knee, ankle = (at[f"{side}_{n}"] for n in ("hip", "knee", "ankle"))
            # The skirt lies over the thighs, so a lunge never bares one.
            p.limb("skirt", hip, knee + (knee - hip) * 0.06, 2.7, 2.5,
                   lambda t, q: ("skirt", 0.0))
            sole = self.foot(p, j, side, 1.85)
            p.limb(f"{side}_leg", knee, ankle, 1.75, 1.7,
                   lambda t, q: ("trousers" if t < 0.3 else "boot", 0.0), sole=sole)
        self.trunk(p, j)
        for side in ("left", "right"):
            self.arm(p, j, side)

    def trunk(self, p, j):
        no = p.number
        at, turn, hips = j.at, j.chest_turn, j.hip_turn
        pelvis = at["pelvis"]
        knees = [at["left_knee"], at["right_knee"]]
        mid = (knees[0] + knees[1]) / 2
        # The skirt hangs from the hips and is pushed out by whichever knee is lifted.
        spread_f = abs(knees[0][1] - knees[1][1]) / 2
        spread_r = abs(knees[0][0] - knees[1][0]) / 2
        hem = v(mid[0] * 0.8 + pelvis[0] * 0.2, mid[1] * 0.7 + pelvis[1] * 0.3,
                pelvis[2] - 8.2)
        rings = [(hem, hips, (max(4.9, spread_r + 2.2), 3.0 + spread_f * 0.75, 1.3)),
                 (pelvis * 0.6 + hem * 0.4 + v(0, 0, 0.4), hips, (4.8, 3.0 + spread_f * 0.4, 2)),
                 (pelvis + hips @ v(0, 0, 0.6), hips, (4.3, 2.9, 1.8))]

        def skirt(s, q):
            mats = np.full(len(q), no["skirt"])
            mats[(np.abs(q[:, 0]) < 0.2) & (s < 0.8)] = no["split"]
            fold = np.where(np.abs(np.abs(q[:, 0]) - 0.75) < 0.12, -0.3, 0.0)
            return mats, fold
        p.rings("skirt", rings, skirt, steps=16)
        chest = [(pelvis + hips @ v(0, 0, 0.8), hips, (4.4, 3.0, 1.6)),
                 (pelvis + turn @ v(0, 0, 4.5), turn, (4.3, 2.9, 1.8)),
                 (pelvis + turn @ v(0, 0, 9.5), turn, (4.9, 3.2, 2.0)),
                 (pelvis + turn @ v(0, 0, 13.9), turn, (5.2, 2.8, 1.6))]

        def cloth(s, q):
            mats = np.full(len(q), no["tabard"])
            r, f = q[:, 0], q[:, 1]
            if s < 0.2:
                mats[:] = no["belt"]
            front = f > 0.1
            up = s + q[:, 2] * 0.1
            # Gate and flame: two posts under a small fire.
            mats[front & (np.abs(r) < 0.2) & (up > 0.56) & (up < 0.72)] = no["sigil"]
            mats[front & (np.abs(r) < 0.2) & (up > 0.72) & (up < 0.82)] = no["flame"]
            mats[front & (np.abs(np.abs(r) - 0.36) < 0.13) & (up > 0.46) & (up < 0.7)] = no["gate"]
            return mats, np.zeros(len(q))
        p.rings("trunk", chest, cloth)
        neck = at["neck"]
        p.solid("collar", neck + turn @ v(0, 0, -0.9), turn, (3.3, 2.9, 1.2),
                lambda q: ("collar", 0.0))

    def arm(self, p, j, side):
        b = self.build
        shoulder, elbow, hand = (j.at[f"{side}_{n}"] for n in ("shoulder", "elbow", "hand"))
        p.limb(f"{side}_arm", shoulder, elbow, *b.arm_width[:2], lambda t, q: ("tabard" if t < 0.2 else "mail", 0.05))
        p.limb(f"{side}_arm", elbow, hand, *b.arm_width[1:],
               lambda t, q: ("mail" if t < 0.5 else "steel", 0.0))
        p.solid(f"{side}_arm", hand, I3, (b.fist,) * 3, lambda q: ("steel", 0.05))


CHARACTERS = {"knight": Knight, "warrior": Warrior}
