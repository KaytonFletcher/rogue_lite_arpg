"""Draws the effects and pickups that are small enough to draw by rule, in the 81 style colours.

python3 tools/sprites/draw_fx.py assets [--preview OUT.png]

- vfx/sword_swing.png: the smear a blade leaves. 128px cells centred on the body's cell of the 3/4
  sheets; 3 frames across, 4 directions (down, right, up, left) per fighter down: knight, warrior,
  Risen, and the knight's heavy blow. Every arc runs from the blade of the last wind-up frame to the blade of the strike.
- items/coins.png: hammered coins, 4 frames of one glint across; copper, silver and gold down.
- items/health_potion.png: a stoppered flask.
- projectiles/fireball.png and ice_bolt.png: the bodies only; their trails are particles.
- vfx/grounded_ice.png: the ice around a frozen character's feet.
- the older item pictures (ITEMS) in place: their colours moved to the palette, soft edges cut.

`--preview` writes the smears over the attack frames they belong to, 3x.
"""
import argparse
import math
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "art"))
from palette import ALL, PAL, c, drawing, srgb_to_oklab  # noqa: E402

BAYER = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16 + 1 / 32
CELL = 128
BODY = 96
FRAMES = 3
DIRECTIONS = ["down", "right", "up", "left"]

# --- blade smears ------------------------------------------------------------------------------

# Edge, middle and inner tone. The player's blade is the only one that catches the light.
TONES = {
    "knight": [c("steel", 5), c("steel", 4), c("steel", 3)],
    "warrior": [c("steel", 4), c("steel", 3), c("steel", 2)],
    "risen": [c("ash", 6), c("ash", 4), c("ash", 3)],
    "heavy": [c("gold", 5), c("steel", 5), c("steel", 4)],
}


def arc(pivot, start, end, radii, width, squash=1.0, fade=0.45, thin=1.0):
    """One frame of a smear. Angles in degrees, clockwise on screen from the right; the sweep goes
    from `start` (the tail) to `end` (the blade). `radii` are the blade tip's at both ends, `fade`
    is the share of the sweep that dithers away behind it, `thin` how much of all is left."""
    return dict(pivot=pivot, start=start, end=end, radii=radii, width=width, squash=squash,
                fade=fade, thin=thin)


def heavy(spec):
    """The same sweep from a blade with more behind it: longer, twice as thick, and it stays."""
    grown = tuple(radius + 5 for radius in spec["radii"])
    return dict(spec, radii=grown, width=spec["width"] * 1.9, fade=spec["fade"] * 0.6,
                thin=min(spec["thin"] * 1.3, 1.0))


def swing(pivot, start, end, radii, width, squash=1.0):
    """The usual three frames of a knight or Risen: the whole sweep, a thin rest, a last trace."""
    at = lambda share: start + (end - start) * share  # noqa: E731
    radius = lambda share: radii[0] + (radii[1] - radii[0]) * share  # noqa: E731
    return [
        arc(pivot, start, end, radii, width, squash),
        arc(pivot, at(0.25), end, (radius(0.25), radii[1]), width * 0.7, squash, 0.8, 0.9),
        arc(pivot, at(0.5), end, (radius(0.5), radii[1]), width * 0.45, squash, 1.0, 0.6),
    ]


SMEARS = {
    "knight": {
        "down": swing((65, 70), -100, -350, (35, 28), 8, 0.92),
        "right": swing((64, 66), -178, 0, (30, 35), 8),
        "up": swing((66, 68), -78, -192, (30, 22), 7),
        "left": swing((63, 66), -2, -180, (30, 35), 8),
    },
    # Frames 2, 3 and 4 of the warrior: the blade comes over, lands, and leaves a trace.
    "warrior": {
        "down": [arc((62, 66), -112, -215, (43, 36), 5), arc((63, 68), -150, -300, (40, 44), 6),
                 arc((63, 68), -230, -300, (42, 44), 3, 1.0, 1.0, 0.5)],
        "right": [arc((68, 66), -140, -55, (39, 34), 5), arc((68, 68), -120, 0, (36, 34), 6),
                  arc((68, 68), -40, 48, (36, 41), 5, 1.0, 0.6)],
        "up": [arc((64, 66), -92, -160, (38, 30), 5), arc((64, 68), -100, -218, (36, 34), 6),
               arc((64, 68), -170, -218, (32, 34), 3, 1.0, 1.0, 0.5)],
        "left": [arc((59, 66), -40, -125, (39, 34), 5), arc((59, 68), -60, -180, (36, 34), 6),
                 arc((59, 68), -140, -228, (36, 41), 5, 1.0, 0.6)],
    },
    "risen": {
        "down": swing((66, 72), -120, -330, (36, 31), 6, 0.95),
        "right": swing((66, 72), -132, 28, (34, 40), 6),
        "up": swing((63, 70), -55, -200, (30, 32), 6),
        "left": swing((62, 72), -48, -208, (34, 40), 6),
    },
}

SMEARS["heavy"] = {direction: [heavy(spec) for spec in specs]
                   for direction, specs in SMEARS["knight"].items()}


def draw_arc(spec, tones):
    cell = np.zeros((CELL, CELL, 4), np.uint8)
    sweep = spec["end"] - spec["start"]
    ys, xs = np.mgrid[0:CELL, 0:CELL]
    dx, dy = xs + 0.5 - spec["pivot"][0], (ys + 0.5 - spec["pivot"][1]) / spec["squash"]
    radius = np.hypot(dx, dy)
    turned = np.degrees(np.arctan2(dy, dx)) - spec["start"]
    along = np.mod(turned * np.sign(sweep), 360) / abs(sweep)
    outer = spec["radii"][0] + (spec["radii"][1] - spec["radii"][0]) * along
    # Nothing at the tail, widest near the blade, a point at the blade.
    width = spec["width"] * np.minimum(np.clip(along, 0, 1) ** 0.8,
                                       np.clip((1.02 - along) * 9, 0, 1) ** 0.6)
    inside = (along <= 1) & (radius <= outer) & (radius > outer - width)
    kept = np.clip(along / spec["fade"], 0, 1) * spec["thin"]
    inside &= np.tile(BAYER, (CELL // 4, CELL // 4)) < kept
    depth = (outer - radius) / np.maximum(width, 0.01)
    tone = np.where(depth < 0.3, 0, np.where(depth < 0.68, 1, 2))
    tone = np.where(along < 0.45, np.maximum(tone, 1), tone)
    if spec["thin"] < 1:
        tone = np.minimum(tone + 1, 2)
    for index, colour in enumerate(tones):
        cell[inside & (tone == index)] = (*colour, 255)
    return cell


def smear_sheet():
    rows = [np.concatenate([draw_arc(spec, TONES[who]) for spec in SMEARS[who][direction]], axis=1)
            for who in SMEARS for direction in DIRECTIONS]
    return np.concatenate(rows)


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

ITEMS = ["sword", "axe", "fire_staff", "ice_staff", "knight_shield", "magic_shield",
         "tome_of_healing"]


def in_palette(path):
    """Every pixel in the nearest style colour. Cyan steel turns to the gray steel of the 3/4
    sheets by its lightness alone, so a dropped sword looks like the one that was swung. Running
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


def save(array, path):
    Image.fromarray(array).save(path, optimize=True)
    print(path, array.shape[1], "x", array.shape[0])


def preview(assets, sheet, out):
    """Every smear over the frames it plays on, the way the game stacks them."""
    fighters = [("player/knight_sword_34.png", 3), ("enemies/warrior_34.png", 2),
                ("enemies/risen_34.png", 4), ("player/knight_sword_34.png", 3)]
    board = Image.new("RGBA", (CELL * (FRAMES + 1) * 4, CELL * 4), (66, 56, 48, 255))
    for who, (path, first) in enumerate(fighters):
        body = Image.open(os.path.join(assets, path)).convert("RGBA")
        for facing in range(4):
            for column in range(-1, FRAMES):
                left, top = (who * (FRAMES + 1) + column + 1) * CELL, facing * CELL
                x, y = (first + column) * BODY, (8 + facing) * BODY
                layers = [(body.crop((x, y, x + BODY, y + BODY)), (CELL - BODY) // 2)]
                if column >= 0:
                    row = (who * 4 + facing) * CELL
                    smear = Image.fromarray(sheet[row:row + CELL,
                                                  column * CELL:(column + 1) * CELL])
                    layers.insert(0 if facing == 2 else 1, (smear, 0))
                for layer, inset in layers:
                    board.alpha_composite(layer, (left + inset, top + inset))
    board.resize((board.width * 3 // 2, board.height * 3 // 2), Image.NEAREST).save(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets")
    parser.add_argument("--preview")
    args = parser.parse_args()
    sheet = smear_sheet()
    for array, path in [
        (sheet, "vfx/sword_swing.png"),
        (coin_sheet(), "items/coins.png"),
        (potion(), "items/health_potion.png"),
        (fireball_sheet(), "projectiles/fireball.png"),
        (ice_bolt_sheet(), "projectiles/ice_bolt.png"),
        (drawing(GROUNDED_ICE, ICE), "vfx/grounded_ice.png"),
        *[(in_palette(os.path.join(args.assets, f"items/{name}.png")), f"items/{name}.png")
          for name in ITEMS],
    ]:
        save(array, os.path.join(args.assets, path))
    if args.preview:
        preview(args.assets, sheet, args.preview)


if __name__ == "__main__":
    main()
