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


@functools.cache
def frames(name, whole=False):
    """{(state, facing, index): rgba 96x96} for idle, walk and attack. With `whole`, the smear
    takes the sword's place on all three frames of the cut, and not only on the quickest."""
    first = WHO[name].TRAIL
    swallowed = range(first, first + 3) if whole else WHO[name].SWALLOWED
    return {(state, facing, i): image(name, frame, state == "attack" and i in swallowed)
            for state in WHO[name].CLIPS for facing in FACINGS
            for i, frame in enumerate(clip(name, state, facing))}


def trails(name, tones, bigger=0):
    return np.concatenate([trail.row(WHO[name], facing, clip(name, "attack", facing), tones,
                                     bigger) for facing in FACINGS])
