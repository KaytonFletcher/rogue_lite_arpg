"""Every finished frame and trail. Used by sheet34.py and draw_fx.py."""
import functools
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import knight  # noqa: E402
import trail  # noqa: E402
import warrior  # noqa: E402
from source import FACINGS  # noqa: E402
from sword import held  # noqa: E402

WHO = {"knight": knight, "warrior": warrior}


@functools.cache
def clip(name, state, facing):
    return WHO[name].CLIPS[state](facing)


def image(name, frame):
    if frame.at is None:
        return frame.body
    return held(frame.body, WHO[name].SWORD, frame.at, frame.angle, frame.behind)


@functools.cache
def frames(name):
    """{(state, facing, index): rgba 96x96} for idle, walk and attack."""
    return {(state, facing, i): image(name, frame)
            for state in WHO[name].CLIPS for facing in FACINGS
            for i, frame in enumerate(clip(name, state, facing))}


def trails(name, tones, bigger=0.0):
    return np.concatenate([trail.row(WHO[name], facing, clip(name, "attack", facing), tones,
                                     bigger) for facing in FACINGS])
