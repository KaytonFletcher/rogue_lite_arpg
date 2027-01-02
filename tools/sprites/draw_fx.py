"""Draws the effects and pickups that are small enough to draw by rule, in the 81 style colours.

python3 tools/sprites/draw_fx.py assets

- items/coins.png: hammered coins, 4 frames of one glint across; copper, silver and gold down.
- items/health_potion.png: a stoppered flask.
- projectiles/fireball.png and ice_bolt.png: the bodies only; their trails are particles.
- vfx/grounded_ice.png: the ice around a frozen character's feet.
- the older item pictures (ITEMS) in place: their colours moved to the palette, soft edges cut.

Blade smears are in blows/.
"""
import argparse
import math
import os
import sys

import numpy as np
from PIL import Image

sys.path[:0] = [os.path.join(os.path.dirname(__file__), *part) for part in (("..", "art"), ("mend",), ("",))]
from palette import ALL, PAL, c, drawing, srgb_to_oklab  # noqa: E402


# --- pictures drawn by hand --------------------------------------------------------------------


def centred(cell, width, height):
    out = np.zeros((height, width, 4), np.uint8)
    top, left = (height - cell.shape[0]) // 2, (width - cell.shape[1]) // 2
    out[top:top + cell.shape[0], left:left + cell.shape[1]] = cell
    return out


# A worn coin lying on the ground, seen a little from above: o outline, d shade, m metal, l light,
# g glint. The glint walks over the rim.
COIN = [
    ["..oooo..", ".ommmmo.", "olmddmmo", "omdmmdmo", "ommddmdo", ".odmddo.", "..oooo.."],
    ["..oooo..", ".olmmmo.", "ogldmmmo", "olmmmdmo", "ommddmdo", ".odmddo.", "..oooo.."],
    ["..oooo..", ".omlgmo.", "olmdlmmo", "omdmmdmo", "ommddmdo", ".odmddo.", "..oooo.."],
    ["..oooo..", ".ommmlo.", "olmddmgo", "omdmmdlo", "ommddmdo", ".odmddo.", "..oooo.."],
]
METALS = {
    "copper": dict(o=c("earth", 0), d=c("rust", 1), m=c("rust", 3), l=c("rust", 4),
                   g=c("fire", 3)),
    "silver": dict(o=c("earth", 0), d=c("steel", 1), m=c("steel", 3), l=c("steel", 4),
                   g=c("steel", 5)),
    "gold": dict(o=c("earth", 0), d=c("gold", 1), m=c("gold", 2), l=c("gold", 3),
                 g=c("gold", 5)),
}


def coin_sheet():
    return np.concatenate([np.concatenate([centred(drawing(frame, metal), 10, 10)
                                           for frame in COIN], axis=1)
                           for metal in METALS.values()])


POTION = [
    "....oooo....",
    "....okho....",
    "...oooooo...",
    "....ogvo....",
    "....ogvo....",
    "...ogvvso...",
    "..ogvvvvso..",
    ".ogrrrrrrdo.",
    ".owrlrrrrdo.",
    ".orlrrrrrdo.",
    ".orrrrrrddo.",
    ".odrrrrdddo.",
    "..oddddddo..",
    "...oooooo...",
]
POTION_COLOURS = dict(o=c("earth", 0), k=c("earth", 3), h=c("earth", 5), g=c("river", 5),
                      v=c("river", 3), s=c("river", 2), r=c("blood", 2), l=c("blood", 3),
                      d=c("blood", 1), w=c("flesh", 4))


def potion():
    return centred(drawing(POTION, POTION_COLOURS), 32, 32)


# --- spells ------------------------------------------------------------------------------------


def fireball_sheet():
    """5 frames of 64x32, the cell its layout cuts 40x32 out of: a small hot heart in a ragged
    red shell, licking backwards."""
    frames = []
    shell = [c("fire", 0), c("fire", 1), c("fire", 2), c("fire", 3), c("fire", 4)]
    for frame in range(5):
        cell = np.zeros((32, 64, 4), np.uint8)
        for y in range(32):
            for x in range(64):
                dx, dy = x + 0.5 - 45, y + 0.5 - 16
                if dx > 0:
                    reach = math.hypot(dx, dy) / 6.2
                else:
                    # Three tongues that change length with every frame.
                    lick = 9 + 3.5 * math.sin(dy * 1.5 + frame * 2.5) + 2 * math.sin(
                        dy * 2.7 - frame * 3.8)
                    reach = math.hypot(dx / (lick / 6.2), dy * (1 - dx * 0.03)) / 6.2
                if reach < 1:
                    step = 4 if reach < 0.32 else 3 if reach < 0.55 else 2 if reach < 0.8 else 1
                    if dx < -7 and step > 0:
                        step -= 1
                    cell[y, x] = (*shell[step], 255)
        frames.append(cell)
    return np.concatenate(frames, axis=1)


ICE_BOLT = [
    ["......................o.....",
     "..............oooooooogoo...",
     ".......ooooooosllllllggllo..",
     "..ooooosssmmmmmmllllllggglo.",
     "oosssmmmmmmmmmmmmmllllllgggo",
     "..oooodddsssssmmmmmmmmllloo.",
     ".......oooooodddsssssmoo....",
     ".............ooooooooo......"],
    ["....................o.......",
     "............ooooooooloooo...",
     ".......ooooosllllllgggllloo.",
     "..ooooosssmmmmmlllllgggglllo",
     "oosssmmmmmmmmmmmmmlllllgggoo",
     "..oooodddsssssmmmmmmmmlloo..",
     ".......oooooodddsssssmoo....",
     ".............oooooooo......."],
    ["........................o...",
     "..............ooooooooooloo.",
     ".......ooooooosllllllllggllo",
     "..ooooosssmmmmmmmlllllllgggo",
     "oosssmmmmmmmmmmmmmmllllllgoo",
     "..oooodddsssssmmmmmmmllloo..",
     ".......oooooodddsssssmoo....",
     ".............oooooooooo....."],
]
ICE = dict(o=c("river", 1), d=c("river", 2), s=c("river", 3), m=c("river", 4), l=c("river", 5),
           g=c("steel", 5))


def ice_bolt_sheet():
    return np.concatenate([centred(drawing(frame, ICE), 64, 32) for frame in ICE_BOLT], axis=1)


GROUNDED_ICE = [
    "..............o...........",
    ".............olo..........",
    ".............olo..........",
    "............ollmo.....o...",
    ".....o......olmmo....olo..",
    "....olo.....olmso....olo..",
    "....olmo...ogmmso...olmo..",
    "..o.olmo...olmmso...olso..",
    ".olooglmo..olmmso..ogmso..",
    ".ollmolmo.oglmmdo..olmsooo",
    "..olmoglmoollmmsdoolmsoolo",
    "..ollmolmoolmmssdooommdlso",
    "...olmsllmolmmssdolmmsdso.",
    "...odmmmlmmlmmmsdmlmsddo..",
    "....oodddmmsddmmssdddoo...",
    "......oooooooooooooo......",
]


# --- older pictures brought into the palette ----------------------------------------------------

ITEMS = ["axe", "fire_staff", "ice_staff", "knight_shield", "magic_shield",
         "tome_of_healing"]


def in_palette(path):
    """Every pixel in the nearest style colour. Cyan steel turns to the gray steel of the 3/4
    sheets by its lightness alone. Running
    it again changes nothing."""
    pixels = np.array(Image.open(path).convert("RGBA"))
    solid = pixels[..., 3] > 127
    out = np.zeros_like(pixels)
    # Bright brass would land on the palest moss green.
    colours = np.array([colour for colour in ALL if colour != c("blight", 5)])
    lab, palette = srgb_to_oklab(pixels[..., :3]), srgb_to_oklab(colours)
    nearest = colours[np.linalg.norm(lab[:, :, None] - palette, axis=-1).argmin(-1)]
    steel = np.array(PAL["steel"])
    by_light = steel[np.abs(lab[..., :1] - srgb_to_oklab(steel)[:, 0]).argmin(-1)]
    chroma, dull = np.hypot(lab[..., 1], lab[..., 2]), 0.13
    cold = (lab[..., 2] < -0.005) & (chroma < dull)
    done = np.linalg.norm(lab[:, :, None] - palette, axis=-1).min(-1) < 1e-6
    out[..., :3] = np.where((cold & ~done)[..., None], by_light, nearest)
    out[..., 3] = 255
    out[~solid] = 0
    return out


def sword_item():
    """The knight's sword, lying there for him to pick up: the one he swings."""
    import knight
    from sword import drawn as held_up
    return held_up(knight.SWORD, (48, 48), 90)[48 - 26:48 + 6, 48 - 16:48 + 16]


def save(array, path):
    Image.fromarray(array).save(path, optimize=True)
    print(path, array.shape[1], "x", array.shape[0])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets")
    args = parser.parse_args()
    for array, path in [
        (coin_sheet(), "items/coins.png"),
        (potion(), "items/health_potion.png"),
        (fireball_sheet(), "projectiles/fireball.png"),
        (ice_bolt_sheet(), "projectiles/ice_bolt.png"),
        (drawing(GROUNDED_ICE, ICE), "vfx/grounded_ice.png"),
        (sword_item(), "items/sword.png"),
        *[(in_palette(os.path.join(args.assets, f"items/{name}.png")), f"items/{name}.png")
          for name in ITEMS],
    ]:
        save(array, os.path.join(args.assets, path))


if __name__ == "__main__":
    main()
