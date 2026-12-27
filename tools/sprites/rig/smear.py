"""The trail a cut leaves, drawn from where the blade really went.

The pose is solved between the drawn frames, so the trail starts where the sword was, ends on the
sword that is drawn, and bends the way the arm swung it. The game plays it over or behind the body
(vfx/sword_swing.png, 128px cells centred on the 96px body cell).
"""
import math

import numpy as np

from blade import clean
from figure import CELL, solve
from space import View

SIZE = 128
SS = 4
BAYER = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16 + 1 / 32
# Per column: how many frames back the trail reaches, its width, and the share that crumbles away.
FULL, REST, LAST = (1.0, 1.0, 0.22), (1.25, 0.72, 0.5), (1.5, 0.4, 0.95)


def between(a, b, t):
    """The pose a share `t` of the way from `a` to `b`."""
    changes = {}
    for name, x in vars(a).items():
        y = getattr(b, name)
        changes[name] = (tuple(p + (q - p) * t for p, q in zip(x, y)) if isinstance(x, tuple)
                         else x + (y - x) * t)
    return a.but(**changes)


def straightened(pose):
    return pose.but(blade=pose.blade + (clean(pose.blade) - pose.blade + 180) % 360 - 180)


def trail(character, poses, facing, frame, shape, tones, bigger=0.0):
    """One 128px cell: the trail behind the sword of `frame`, or nothing."""
    if shape is None:
        return np.zeros((SIZE, SIZE, 4), np.uint8)
    back, wide, crumble = shape
    view = View(facing)
    n = SIZE * SS
    newest = np.full((n, n), -1.0)
    depth = np.zeros((n, n))
    length = character.sword.length + 2.5
    poses = [straightened(p) for p in poses]
    for a in np.linspace(0, 1, 260):
        at = max(frame - back * (1 - a), 0)
        i = min(int(at), len(poses) - 2)
        # The blade is quickest just before it lands.
        t = at - i
        pose = between(poses[i], poses[i + 1], t)
        hand = solve(pose, character.build, view, snapped=False).on["right_hand"]
        if i + 1 >= frame and t > 0.999:
            hand = solve(poses[frame], character.build, view).on["right_hand"]
        turn = math.radians(pose.blade)
        # It bulges past the tip on the way and comes home to it.
        outer = length + 0.5 + (3.0 + bigger) * math.sin(math.pi * a) ** 0.7
        width = (length * 0.66 + bigger) * wide * a ** 0.75
        rho = np.linspace(max(outer - width, 3.0), outer, 90)
        x = (hand[0] + math.cos(turn) * rho + (SIZE - CELL) / 2) * SS
        y = (hand[1] - math.sin(turn) * rho + (SIZE - CELL) / 2) * SS
        ok = (x >= 0) & (x < n) & (y >= 0) & (y < n)
        xi, yi = x[ok].astype(int), y[ok].astype(int)
        newest[yi, xi] = a
        depth[yi, xi] = ((outer - rho) / max(width, 0.01))[ok]
    blocks = lambda q: q.reshape(SIZE, SS, SIZE, SS).transpose(0, 2, 1, 3).reshape(  # noqa: E731
        SIZE, SIZE, -1)
    newest, depth = blocks(newest), blocks(depth)
    hit = newest >= 0
    count = hit.sum(-1)
    inside = count >= SS * SS * 0.4
    along = np.where(inside, (newest * hit).sum(-1) / np.maximum(count, 1), 0)
    deep = np.where(inside, (depth * hit).sum(-1) / np.maximum(count, 1), 0)
    kept = np.clip(along / crumble, 0, 1) if crumble else 1
    inside &= np.tile(BAYER, (SIZE // 4, SIZE // 4)) < kept * (1 if crumble < 0.9 else 0.75)
    tone = np.where(deep < 0.24, 0, np.where(deep < 0.62, 1, 2))
    tone = np.minimum(tone + (along < 0.5) + (crumble > 0.9), 2)
    cell = np.zeros((SIZE, SIZE, 4), np.uint8)
    for index, colour in enumerate(tones):
        cell[inside & (tone == index)] = (*colour, 255)
    return cell


def rows(character, clip, facings, tones, bigger=0.0):
    """Four rows of three cells: one per facing (down, right, up, left)."""
    first, shapes = clip.smear
    return np.concatenate([
        np.concatenate([trail(character, clip.frames[facing], facing, first + k, shape, tones, bigger)
                        for k, shape in enumerate(shapes)], axis=1) for facing in facings])
