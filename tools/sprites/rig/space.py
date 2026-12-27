"""The 3/4 camera and the bones. Everything that must not stretch lives here.

A character stands at the origin of its own space: r to its right, f forward, u up, in art pixels.
`View` turns that toward one of the four facings and looks at it from above at PITCH, so one pose
gives all four directions and the sword is in the same hand in each.

Screen vectors are (x right, y down, n toward the camera).
"""
import math

import numpy as np

PITCH = math.radians(30)
SIN, COS = math.sin(PITCH), math.cos(PITCH)
FACINGS = ["south", "east", "north", "west"]
# Where local r and f point in the world (x right, d away from the camera).
AXES = {"south": ((-1, 0), (0, -1)), "east": ((0, -1), (1, 0)),
        "north": ((1, 0), (0, 1)), "west": ((0, 1), (-1, 0))}


def v(*xs):
    return np.array(xs, float)


def unit(a):
    return a / max(np.linalg.norm(a), 1e-9)


def yaw(deg):
    """Turns (r, f, u) about the vertical; positive turns the character to its left."""
    a = math.radians(deg)
    return np.array([[math.cos(a), -math.sin(a), 0], [math.sin(a), math.cos(a), 0], [0, 0, 1]])


def pitch(deg):
    """Leans forward."""
    a = math.radians(deg)
    return np.array([[1, 0, 0], [0, math.cos(a), math.sin(a)], [0, -math.sin(a), math.cos(a)]])


def roll(deg):
    """Leans to the right."""
    a = math.radians(deg)
    return np.array([[math.cos(a), 0, math.sin(a)], [0, 1, 0], [-math.sin(a), 0, math.cos(a)]])


class View:
    def __init__(self, facing, origin=(48.0, 73.0)):
        (rx, rd), (fx, fd) = AXES[facing]
        self.facing = facing
        # Rows are x, y, n; columns r, f, u.
        self.m = np.array([[rx, fx, 0],
                           [-rd * SIN, -fd * SIN, -COS],
                           [-rd * COS, -fd * COS, SIN]], float)
        self.origin = v(*origin, 0)

    def point(self, p):
        return self.m @ p + self.origin

    def dir(self, d):
        return self.m @ d

    def back(self, s):
        """Screen point to character space."""
        return self.m.T @ (s - self.origin)


def snap(s):
    """To the middle of a pixel, so a limb three pixels wide is three pixels wide in every frame."""
    return v(math.floor(s[0]) + 0.5, math.floor(s[1]) + 0.5, s[2])


def two_bones(root, target, upper, lower, pole):
    """The middle joint and the end of a limb whose bones never change length. The end stops
    short of a target out of reach."""
    to = target - root
    far = np.linalg.norm(to)
    reach = min(far, (upper + lower) * 0.998)
    reach = max(reach, abs(upper - lower) * 1.02 + 0.01)
    along = unit(to) if far > 1e-6 else v(0, 0, -1)
    a = (upper ** 2 - lower ** 2 + reach ** 2) / (2 * reach)
    h = math.sqrt(max(upper ** 2 - a ** 2, 0))
    side = pole - along * (pole @ along)
    return root + along * a + unit(side) * h, root + along * reach
