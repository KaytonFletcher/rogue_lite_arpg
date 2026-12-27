"""The approved frames as PixelLab drew them, and the shape of a finished clip."""
import os
import sys
from dataclasses import dataclass

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

FACINGS = ["south", "east", "north", "west"]
# Rise of the upper body over eight walk frames, and over the four of a breath.
STEP = [0, -1, -1, 0, 0, -1, -1, 0]
BREATH = [0, -1, -1, 0]


@dataclass
class Frame:
    body: np.ndarray       # without the sword
    at: tuple              # where the sword is held; None when a body hides it
    angle: float           # on screen, counterclockwise from the right
    behind: bool = False
    path: tuple = None     # hand and angle for the trail when the sword isn't drawn


def drawn_frames(who):
    import sheet34
    folder = os.path.join(HERE, "..", "pixellab34", who)
    return sheet34.load_bodies(folder, sheet34.BODIES[who])
