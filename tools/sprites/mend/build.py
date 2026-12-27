"""Every finished frame and trail. Used by sheet34.py and draw_fx.py."""
import functools
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import knight  # noqa: E402
import trail  # noqa: E402
import warrior  # noqa: E402
from source import FACINGS  # noqa: E402
from sword import held  # noqa: E402

WHO = {"knight": knight, "warrior": warrior}


@functools.cache
def clip(name, state, facing):
    return WHO[name].CLIPS[state](facing)


def image(name, frame, swallowed=False):
    if frame.at is None:
        return frame.body
    return held(frame.body, WHO[name].SWORD, frame.at, frame.angle, frame.behind,
                blade=not swallowed)


def swallowed(name, whole):
    """Attack frames that show no sword. With `whole`, the smear takes its place on all three
    frames of the cut, and not only on the quickest."""
    first = WHO[name].TRAIL
    return range(first, first + 3) if whole else WHO[name].SWALLOWED


@functools.cache
def frames(name, whole=False):
    """{(state, facing, index): rgba 96x96} for idle, walk and attack."""
    gone = swallowed(name, whole)
    return {(state, facing, i): image(name, frame, state == "attack" and i in gone)
            for state in WHO[name].CLIPS for facing in FACINGS
            for i, frame in enumerate(clip(name, state, facing))}


def trails(name, tones, bigger=0, whole=False):
    who = WHO[name]
    shown = [i for i in range(who.TRAIL, who.TRAIL + trail.CELLS)
             if i not in swallowed(name, whole)]
    return np.concatenate([trail.row(who, facing, clip(name, "attack", facing), tones, bigger,
                                     shown) for facing in FACINGS])
