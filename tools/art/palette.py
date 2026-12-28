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

# The infection's: purple and green, bright and deep. Loud on purpose, so that it looks like nothing
# else in the world. Only what is infected may use them, and they are not among the 81. The shader
# src/vfx/flesh.wesl has the same.
INFECTION = [rgb(h) for h in "b624ff 3cff5c 6a0fb4 b6ff3c".split()]


def c(name, step):
    """Colour `step` of ramp `name`."""
    return PAL[name][step]


def drawing(rows, colours):
    """Rows of letters as RGBA pixels, each letter a key of `colours`; `.` is clear."""
    import numpy as np

    image = np.zeros((len(rows), len(rows[0]), 4), np.uint8)
    for y, row in enumerate(rows):
        for x, letter in enumerate(row):
            if letter != ".":
                image[y, x] = (*colours[letter], 255)
    return image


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
# The ground of each zone has its own colours, at most SET_SIZE of them, sampled from the
# approved mock world (option NC). Every set has the same ramps with the same step counts, so
# one drawing serves them all.

SET_SIZE = 96

VILLAGE = {
    "grass": "3c5136 3e5338 40563b 43583d 455b40 485d42 4b6145",
    "tuft": "293f28 2c4237 344a33",
    "flower": "5f7347 8a9147 a8ab52",
    "dirt": "241610 2b1c14 312117 34251a 37281d 3b2b20 3e2e23 413124 46352a",
    "loam": "33281f 392e25 3f342b",
    "straw": "543a2b 6f5645 8f7a69",
    "mud": "1d1310 25180f 2d1e15 332318 3f3a38 524f4e",
    "silt": "332c26 3f3830 463f37 4b453e 514b44 565048 5a534c 5f5954 67615b 736d67",
    "bank": "1f120d 2b1811 38211a 452a20",
    "water": "0c1615 0e1817 111c1b 141f1e 172221 1b2524 1e2826 212b2a 252d2b 29302f",
    "shallow": "2c3230 303431 363732",
    "foam": "384342 424846 4f6063 6b8086",
    "stone": "211d1a 2d2926 38342f 403b36 48433d 504b45 5a554f 67625c",
    "rift": "000000 070b10 0e131a 171d25 232a32 45563a 5c6e46",
}

# The moor by the river, sampled further along the same mock: the green has tired, the earth
# is the village's.
MOOR = VILLAGE | {
    "grass": "3b4a37 3f4f3a 42533c 44553e 475840 4a5a43 4f6049",
    "tuft": "2a362c 30402e 37433a",
    "flower": "5a6847 7a8050 98985a",
    "stone": "202325 2c3032 383d3f 42484a 4b5153 545a5c 60676a 6d7477",
}

# War ground: ash over everything. Where a zone's ash rises, the painter moves from the zone's
# own colours to these.
ASH = MOOR | {
    "grass": "585d60 5e6365 6b7172 707677 757b7c 787e7f 7d8384",
    "tuft": "30382f 3f4a3b 495447",
    "flower": "4b5356 7a8081 8a9091",
    "dirt": "454647 494a4b 4b4d4e 4f5151 515354 535556 555758 595c5d 5f6263",
    "loam": "4d4e4f 525354 575859",
    "straw": "42474a 6b7172 7a8081",
    "mud": "27292b 2f3133 383a3b 414344 4d5255 636a6e",
    "silt": "2b3032 3f4647 4b5253 62686a 5f6567 666c6d 6b7172 707677 7a8081 7d8384",
    "bank": "1c2125 262c30 31373b 3f464a",
    "water": "060d0a 09120e 0d1612 111a16 131c17 18211d 1c2521 212a27 242d2a 28312e",
    "shallow": "2d3434 353c3c 3e4546",
    "foam": "3c4644 4a5354 5a6466 727c7e",
}

def _ramps(ramps):
    return {name: [rgb(h) for h in ramp.split()] for name, ramp in ramps.items()}


SETS = {"village": _ramps(VILLAGE), "moor": _ramps(MOOR), "ash": _ramps(ASH)}
for _name, _set in SETS.items():
    assert [len(r) for r in _set.values()] == [len(r) for r in SETS["village"].values()], (
        f"{_name} must have the village's ramps, step for step")
    assert sum(len(r) for r in _set.values()) <= SET_SIZE, f"{_name} set is over {SET_SIZE}"


def set_colours(name):
    """Every colour of ground set `name`, in ramp order."""
    return [colour for ramp in SETS[name].values() for colour in ramp]
