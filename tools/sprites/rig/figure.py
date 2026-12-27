"""A body on the skeleton: solves a pose for one facing and draws it.

`Pose` says where the joints should go, never how long anything is; lengths come from the `Build`.
Hands are given from their own shoulder, feet from the ground under the body.
"""
from dataclasses import dataclass, field, replace

import numpy as np

import blade as blades
from raster import Buffer, outline, pixels
from space import COS, SIN, View, pitch, roll, snap, two_bones, unit, v, yaw

CELL = 96


@dataclass(frozen=True)
class Pose:
    root: tuple = (0, 0, 0)        # the whole body, art pixels
    hip: tuple = (0, 0, 0)         # pelvis from its rest height
    hip_yaw: float = 0
    lean: float = 0                # forward, degrees
    side: float = 0                # toward the right
    twist: float = 0               # chest, positive to the left
    head: tuple = (0, 0, 0)
    right_hand: tuple = (1.5, 2.5, -12.5)
    left_hand: tuple = (-1.5, 1.0, -13)
    right_foot: tuple = (3.1, 0, 0)
    left_foot: tuple = (-3.1, 0, 0)
    right_toe: float = 0           # degrees, positive points the toe down
    left_toe: float = 0
    right_elbow: tuple = (0.7, -1, -0.1)
    left_elbow: tuple = (-0.7, -1, -0.1)
    blade: float = -40             # degrees on screen, counterclockwise from the right
    shift: tuple = (0, 0)          # screen nudge of the sword hand for this facing

    def but(self, **changes):
        return replace(self, **changes)


@dataclass
class Build:
    """Bones in art pixels, seen from the side."""
    hip: float = 16.0
    waist: float = 3.0
    chest: float = 9.5
    shoulder: float = 13.0
    neck: float = 15.5
    half_shoulders: float = 6.0
    half_hips: float = 2.3
    ankle: float = 1.6
    thigh: float = 7.6
    shin: float = 7.6
    upper_arm: float = 6.9
    forearm: float = 6.9
    leg_width: tuple = (2.0, 1.7, 1.6)
    arm_width: tuple = (1.65, 1.5, 1.45)
    fist: float = 1.75


@dataclass
class Joints:
    """Solved joints: `at` in character space, `on` on screen."""
    at: dict = field(default_factory=dict)
    on: dict = field(default_factory=dict)
    chest_turn: np.ndarray = None
    hip_turn: np.ndarray = None
    blade: float = 0


def solve(pose, build, view, snapped=True):
    j = Joints()
    root = v(*pose.root)
    pelvis = root + v(0, 0, build.hip) + v(*pose.hip)
    turn = roll(pose.side) @ pitch(pose.lean) @ yaw(pose.twist)
    hips = yaw(pose.hip_yaw)
    if snapped:
        # The trunk moves in whole pixels, so its shading and the head on it never shimmer.
        s = view.point(pelvis)
        pelvis = view.back(snap(s))
    at = {"pelvis": pelvis, "neck": pelvis + turn @ v(0, 0, build.neck),
          "chest": pelvis + turn @ v(0, 0, build.chest)}
    at["neck"] = at["neck"] + v(*pose.head)
    for side, sign, hand, elbow, foot, toe in (
            ("right", 1, pose.right_hand, pose.right_elbow, pose.right_foot, pose.right_toe),
            ("left", -1, pose.left_hand, pose.left_elbow, pose.left_foot, pose.left_toe)):
        shoulder = pelvis + turn @ v(sign * build.half_shoulders, 0, build.shoulder)
        target = shoulder + v(*hand)
        if side == "right":
            target = target + view.m.T @ v(pose.shift[0], pose.shift[1], 0)
        at[f"{side}_shoulder"] = shoulder
        at[f"{side}_elbow"], at[f"{side}_hand"] = two_bones(
            shoulder, target, build.upper_arm, build.forearm, v(*elbow))
        hip = pelvis + hips @ v(sign * build.half_hips, 0, -0.5)
        ankle = root + v(*foot) + v(0, 0, build.ankle)
        at[f"{side}_hip"] = hip
        at[f"{side}_knee"], at[f"{side}_ankle"] = two_bones(
            hip, ankle, build.thigh, build.shin, v(sign * 0.25, 1, 0.1))
        at[f"{side}_toe"] = at[f"{side}_ankle"] + pitch(toe) @ v(sign * 0.5, 3.0, -0.5)
    if snapped:
        for name in at:
            if name.split("_")[-1] in ("hand", "elbow", "knee", "ankle", "shoulder"):
                at[name] = view.back(snap(view.point(at[name])))
    j.at = at
    j.on = {name: view.point(p) for name, p in at.items()}
    j.chest_turn, j.hip_turn = turn, hips
    j.blade = pose.blade
    return j


class Painter:
    """Draws solids given in character space into the buffer of one view."""

    def __init__(self, view, materials):
        self.view, self.buffer = view, Buffer(CELL)
        self.names = list(materials)
        self.number = {name: i for i, name in enumerate(materials)}
        self.parts = {}

    def part(self, name):
        return self.parts.setdefault(name, len(self.parts))

    def solid(self, part, centre, turn, half, paint, sole=None):
        """`paint(local)` returns a material name or array of names' numbers, and light offset."""
        axes = self.view.m @ turn @ np.diag(half)

        def numbers(local):
            mats, offset = paint(local)
            if isinstance(mats, str):
                mats = self.number[mats]
            return mats, offset
        if sole is not None:
            sole = self.view.point(sole[0]), self.view.dir(sole[1])
        self.buffer.ellipsoid(self.view.point(centre), axes, self.part(part), numbers, sole)

    def limb(self, part, a, b, ra, rb, paint, steps=14, sole=None):
        for i in range(steps + 1):
            t = i / steps
            radius = ra + (rb - ra) * t
            self.solid(part, a + (b - a) * t, np.eye(3), (radius, radius, radius),
                       lambda q, t=t: paint(t, q), sole)

    def rings(self, part, rings, paint, steps=22):
        """A trunk through (centre, turn, half r, half f, half u) rings."""
        for i in range(steps + 1):
            t = i / steps * (len(rings) - 1)
            k = min(int(t), len(rings) - 2)
            w = t - k
            a, b = rings[k], rings[k + 1]
            turn = a[1] * (1 - w) + b[1] * w
            turn = np.linalg.qr(turn)
            q = turn[0] * np.sign(np.diag(turn[1]))
            half = [a[2][n] * (1 - w) + b[2][n] * w for n in range(3)]
            self.solid(part, a[0] * (1 - w) + b[0] * w, q, half, lambda p, s=i / steps: paint(s, p))


def blit(dst, dst_depth, src, src_depth, inked=None):
    over = (src[..., 3] > 0) & ((dst[..., 3] == 0) | (src_depth >= dst_depth))
    dst[over] = src[over]
    dst_depth[over] = src_depth[over]
    if inked is not None:
        inked[over] = True


def draw(character, pose, facing, cape=None, sword=True, origin=(48.0, 73.0)):
    """One finished frame and its joints."""
    view = View(facing, origin)
    j = solve(pose, character.build, view)
    painter = Painter(view, character.materials)
    character.body(painter, j, facing, cape)
    painter.buffer.shadows()
    mats = [character.materials[name] for name in painter.names]
    image, depth, _ = pixels(painter.buffer, mats)
    # Heads and swords bring their own outline.
    inked = np.zeros(depth.shape, bool)
    head, head_depth = character.head(j, facing)
    blit(image, depth, head, head_depth, inked)
    if sword:
        hand = j.on["right_hand"]
        steel = blades.sprite(character.sword, hand, pose.blade)
        flat = np.full(depth.shape, hand[2] + character.sword.lift)
        blit(image, depth, steel, flat, inked)
        # The fist closes over the grip, whatever is behind it.
        fist = character.fist(hand)
        blit(image, depth, fist, np.full(depth.shape, hand[2] + character.build.fist + 0.3))
    image = outline(image, character.line, inked)
    return image, j


__all__ = ["Pose", "Build", "draw", "solve", "unit", "COS", "SIN", "CELL"]
