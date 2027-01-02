"""Every finished frame of standing, walking and dodging. Attacks are in ../blows."""
import functools
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import knight  # noqa: E402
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
    """{(state, facing, index): rgba 96x96} for every state in CLIPS."""
    return {(state, facing, i): image(name, frame)
            for state in WHO[name].CLIPS for facing in FACINGS
            for i, frame in enumerate(clip(name, state, facing))}
