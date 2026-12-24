"""The art palettes: the 81-colour style guide for sprites, and one 96-colour set per zone
for the ground. Index 0 of every ramp is its darkest step."""
RAMPS = {
    "ash": "0c0a0e 201a21 3b3237 574b4e 726862 8f857d aea39a cdc2b8",
    "earth": "160a05 2f1d14 493326 644b3a 7e654f 988166 b39d81 cdbb9e",
    "rust": "34160c 4e2218 6f3625 8d502d aa6c3d c48a54",
    "cedar": "270d0a 472019 67362b 864f3b a56b4f c28a66",
    "gold": "44250b 704418 9b6830 bf924f e2bf7b fff4cd",
    "reed": "0a1508 212f17 3d4a29 636438 88804f af9d6c",
    "river": "030c15 142933 2d4953 486c6e 69908d 8fb5ac b8dacd",
    "steel": "141720 2f333b 555b64 808790 aeb5bd dfe5eb",
    "banner": "0b1023 1f2646 383f67 525a85",
    "fire": "861309 b94324 e37845 f8b872 ffecba",
    "blight": "06180e 1b3519 3b5d2e 6b853f 99b05c cadc7f",
    "bruise": "130b1c 33223e 573d5d 795e7f",
    "flesh": "3c2826 664b46 8f7367 b79f8e decebc",
    "blood": "320006 6c000d a60011 d61e22",
}

def rgb(hexstr):
    return tuple(int(hexstr[i:i + 2], 16) for i in (0, 2, 4))

PAL = {name: [rgb(h) for h in ramp.split()] for name, ramp in RAMPS.items()}
ALL = [c for ramp in PAL.values() for c in ramp]
assert len(ALL) == 81, "style guide palette has 81 colours"

def c(name, step):
    """Colour `step` of ramp `name`."""
    return PAL[name][step]


def srgb_to_oklab(rgb):
    """(..., 3) uint8 sRGB to (..., 3) float OKLab, for perceptual colour distance."""
    import numpy as np

    x = np.asarray(rgb, float) / 255.0
    lin = np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)
    m1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929],
                   [0.2119034982, 0.6806995451, 0.1073969566],
                   [0.0883024619, 0.2817188376, 0.6299787005]])
    m2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468],
                   [1.9779984951, -2.4285922050, 0.4505937099],
                   [0.0259040371, 0.7827717662, -0.8086757660]])
    lms = np.cbrt(lin @ m1.T)
    return lms @ m2.T


# --- ground sets --------------------------------------------------------------------------
#
# The ground of each zone has its own colours, at most SET_SIZE of them. The village ramps
# were sampled from the approved mock world (option NC, village end). Other zones are the
# same ramps turned to a new hue at the same lightness and matched saturation, so a zone
# never reads as the village with the lights down.

SET_SIZE = 96

VILLAGE = {
    "grass": "3c5136 3e5338 40563b 43583d 455b40 485d42 4b6145",
    "tuft": "293f28 2c4237 344a33",
    "flower": "5f7347 8a9147 a8ab52",
    "dirt": "241610 2b1c14 312117 34251a 37281d 3b2b20 3e2e23 413124 46352a",
    "loam": "33281f 392e25 3f342b",
    "straw": "543a2b 6f5645 8f7a69",
    "mud": "1d1613 231b18 29201c 2f2622 3f3a38 524f4e",
    "silt": "332c26 3f3830 463f37 4b453e 514b44 565048 5a534c 5f5954 67615b 736d67",
    "bank": "1f120d 2b1811 38211a 452a20",
    "water": "0c1615 0e1817 111c1b 141f1e 172221 1b2524 1e2826 212b2a 252d2b 29302f",
    "shallow": "2c3230 303431 363732",
    "foam": "384342 424846 4f6063 6b8086",
    "stone": "231f1c 2f2b28 3b3734 454039 4e4943 57524c 625d57 6f6a64",
    "ink": "000000",
}

# Ramp: (hue in degrees, chroma scale) in OKLCh; hue None keeps the ramp as it is.
MOOR_TURN = {
    "grass": (109, 1.0),
    "tuft": (112, 1.0),
    "flower": (330, 0.6),
    "dirt": (77, 1.0),
    "loam": (70, 1.0),
    "straw": (84, 1.0),
    "mud": (70, 1.2),
    "silt": (88, 1.0),
    "bank": (72, 0.9),
    "water": (212, 1.0),
    "shallow": (100, 1.0),
    "foam": (220, 1.0),
    "stone": (252, 1.25),
    "ink": (None, 1.0),
}


def oklab_to_srgb(lab):
    """(..., 3) float OKLab to (..., 3) float sRGB in 0..1, unclipped."""
    import numpy as np

    m2 = np.array([[1.0, 0.3963377774, 0.2158037573],
                   [1.0, -0.1055613458, -0.0638541728],
                   [1.0, -0.0894841775, -1.2914855480]])
    m1 = np.array([[4.0767416621, -3.3077115913, 0.2309699292],
                   [-1.2684380046, 2.6097574011, -0.3413193965],
                   [-0.0041960863, -0.7034186147, 1.7076147010]])
    lin = ((np.asarray(lab, float) @ m2.T) ** 3) @ m1.T
    lin = np.maximum(lin, 0)
    return np.where(lin <= 0.0031308, lin * 12.92, 1.055 * lin ** (1 / 2.4) - 0.055)


def hsv_saturation(rgb01):
    """HSV saturation of one sRGB colour."""
    high = max(rgb01)
    return (high - min(rgb01)) / high if high > 0 else 0.0


def turn_hue(colour, hue, scale):
    """`colour` at the same lightness with a new OKLCh hue. Its chroma lands half way between
    keeping OKLab chroma and keeping HSV saturation: the first alone looks flat in greens,
    the second alone makes red earth far too strong."""
    import math

    lightness, a, b = srgb_to_oklab(colour)
    chroma = math.hypot(a, b) * scale
    want = hsv_saturation([v / 255 for v in colour]) * scale
    direction = (math.cos(math.radians(hue)), math.sin(math.radians(hue)))

    def at(value):
        return oklab_to_srgb([lightness, direction[0] * value, direction[1] * value])

    low, high = 0.0, 0.2
    for _ in range(40):
        middle = (low + high) / 2
        if hsv_saturation(at(middle)) < want:
            low = middle
        else:
            high = middle
    rgb01 = at((chroma + low) / 2)
    return tuple(int(round(min(max(v, 0), 1) * 255)) for v in rgb01)


def _village():
    return {name: [rgb(h) for h in ramp.split()] for name, ramp in VILLAGE.items()}


def _turned(turns):
    ramps = {}
    for name, ramp in _village().items():
        hue, scale = turns[name]
        ramps[name] = ramp if hue is None else [turn_hue(col, hue, scale) for col in ramp]
    return ramps


SETS = {"village": _village(), "moor": _turned(MOOR_TURN)}
for _name, _ramps in SETS.items():
    assert sum(len(r) for r in _ramps.values()) <= SET_SIZE, f"{_name} set is over {SET_SIZE}"


def set_colours(name):
    """Every colour of ground set `name`, in ramp order."""
    return [colour for ramp in SETS[name].values() for colour in ramp]
