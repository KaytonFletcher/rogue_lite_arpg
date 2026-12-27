"""Renders every clip of a rigged character. Used by sheet34.py (bodies) and draw_fx.py (trails)."""
import functools
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import cloth  # noqa: E402
import smear  # noqa: E402
from characters import CHARACTERS  # noqa: E402
from clips import CLIPS, FACINGS  # noqa: E402
from figure import draw, solve  # noqa: E402
from space import View  # noqa: E402


@functools.cache
def character(name):
    """The character and its clips."""
    _, clips = CLIPS[name]()
    kind = CHARACTERS[name]
    kind.rest = clips["idle"].frames["south"][0]
    return kind(), clips


def capes(who, clips, clip, facing):
    if not who.has_cape:
        return [None] * len(clip.seconds)
    view = View(facing)
    joints = lambda c: [solve(p, who.build, view) for p in c.frames[facing]]  # noqa: E731
    start = None
    if not clip.loop:
        # A cut starts from the cape at rest.
        idle = clips["idle"]
        _, start = cloth.simulate(joints(idle), idle.seconds, who.build, idle.wind, True)
    return cloth.simulate(joints(clip), clip.seconds, who.build, clip.wind, clip.loop, start)[0]


@functools.cache
def frames(name):
    """{(state, facing, index): (rgba 96x96, joints)} for idle, walk and attack."""
    who, clips = character(name)
    out = {}
    for state, clip in clips.items():
        for facing in FACINGS:
            nets = capes(who, clips, clip, facing)
            for i, pose in enumerate(clip.frames[facing]):
                out[state, facing, i] = draw(who, pose, facing, nets[i])
    return out


def trails(name, tones, bigger=0.0):
    who, clips = character(name)
    return smear.rows(who, clips["attack"], FACINGS, tones, bigger)
