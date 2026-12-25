"""Builds the interface art in assets/ui/: bars, slots, icons, boards and buttons, and the coin and
potion that lie in the world.

Run from the repo root:  python3 tools/ui/build_ui.py [--preview OUT.png]

Everything is drawn at 1x and shown at 2x, from the materials of the village and the moor:
weathered wood, twisted cord, hammered iron and bone, with a dark outline and light from the
upper left. Sizes that the game relies on are mirrored in `src/ui/art.rs`.
"""
import os
import random
import sys

import numpy as np
from PIL import Image

ROOT = os.path.join(os.path.dirname(__file__), "..", "..")
sys.path.insert(0, os.path.join(ROOT, "tools", "art"))
from palette import c  # noqa: E402

OUT = os.path.join(ROOT, "assets", "ui")

OUTLINE = c("earth", 0)
WOOD = [c("earth", step) for step in range(6)]  # darkest to lightest
IRON = [c("steel", step) for step in range(6)]
CORD = [c("earth", 2), c("earth", 4), c("earth", 5), c("earth", 6)]
BONE = [c("earth", 3), c("earth", 5), c("earth", 6), c("earth", 7), c("ash", 7)]
HOLLOW, HOLLOW_SHADE = c("ash", 1), c("ash", 0)


class Canvas:
    def __init__(self, width, height):
        self.width, self.height = width, height
        self.pixels = np.zeros((height, width, 4), np.uint8)

    def put(self, x, y, colour):
        if 0 <= x < self.width and 0 <= y < self.height:
            self.pixels[y, x] = (0, 0, 0, 0) if colour is None else (*colour, 255)

    def box(self, x, y, width, height, colour):
        for row in range(y, y + height):
            for column in range(x, x + width):
                self.put(column, row, colour)

    def filled(self, x, y):
        return 0 <= x < self.width and 0 <= y < self.height and self.pixels[y, x, 3] > 0

    def rows(self, x, y, rows, colours):
        """Draws rows of characters, each a key of `colours`; `.` leaves the pixel alone."""
        for dy, row in enumerate(rows):
            for dx, key in enumerate(row):
                if key != ".":
                    self.put(x + dx, y + dy, colours[key])

    def outline(self, colour=OUTLINE):
        """Surrounds what is drawn so far with a 1 px outline."""
        edge = [(x, y) for y in range(self.height) for x in range(self.width)
                if not self.filled(x, y)
                and any(self.filled(x + dx, y + dy) for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))]
        for x, y in edge:
            self.put(x, y, colour)

    def paste(self, other, x, y):
        for dy in range(other.height):
            for dx in range(other.width):
                if other.filled(dx, dy):
                    self.put(x + dx, y + dy, tuple(int(v) for v in other.pixels[dy, dx, :3]))

    def save(self, name):
        Image.fromarray(self.pixels).save(os.path.join(OUT, name))


def grain(canvas, x, y, width, height, steps, seed, share=0.10):
    """Long horizontal streaks of wood grain that wrap around, so the boards repeat."""
    pick = random.Random(seed)
    for row in range(y, y + height):
        column = pick.randrange(10)
        while column < width:
            length = pick.randrange(5, 17)
            if pick.random() < share * 4:
                colour = steps[pick.randrange(len(steps))]
                for step in range(length):
                    canvas.put(x + (column + step) % width, row, colour)
            column += length + pick.randrange(3, 12)


def cord_wrap(canvas, x, y, width, height):
    """Cord wound around a beam: slanted strands, lit on top."""
    for row in range(height):
        for column in range(width):
            strand = (column + row) % 3
            shade = 1 if row in (0, height - 1) else 2
            canvas.put(x + column, y + row, CORD[0] if strand == 0 else CORD[shade + (strand == 1 and row < height // 2)])
    for row in range(height):
        canvas.put(x - 1, y + row, OUTLINE)
        canvas.put(x + width, y + row, OUTLINE)


def iron_disc(canvas, x, y, size):
    """A hammered iron boss with a dark dished middle."""
    middle, radius = (size - 1) / 2, size / 2
    for dy in range(size):
        for dx in range(size):
            distance = ((dx - middle) ** 2 + (dy - middle) ** 2) ** 0.5
            if distance > radius - 0.1:
                continue
            light = (middle - dx) + (middle - dy)
            if distance > radius - 1.1:
                colour = OUTLINE
            elif distance > radius - 2.3:
                colour = IRON[4] if light > size * 0.55 else IRON[3] if light > 0 else IRON[2] if light > -size * 0.5 else IRON[1]
            else:
                colour = HOLLOW_SHADE if light > size * 0.2 else HOLLOW
            canvas.put(x + dx, y + dy, colour)


# --- bars -------------------------------------------------------------------------------------

# Image borders of the bar frames: what is left and right of the hollow the fill runs in.
BAR_LEFT, BAR_MIDDLE, BAR_RIGHT = 18, 24, 8


def bar_frame(name, above, hollow, below, boss, emblem, colours, seed):
    """A split branch with a hollow for the fill: iron boss, cord, wood, cord, iron ferrule.

    `above` and `below` are the wood's rows from the top; the outline closes both sides.
    """
    height = 2 + len(above) + hollow + len(below)
    canvas, margin = Canvas(BAR_LEFT + BAR_MIDDLE + BAR_RIGHT, height), (boss - height) // 2
    first, last = boss // 2, canvas.width - 2
    canvas.box(first, 0, last - first + 1, height, OUTLINE)
    top, bottom = 1 + len(above), 1 + len(above) + hollow
    pick = random.Random(seed)
    for offset, step in enumerate(above):
        canvas.box(first, 1 + offset, last - first + 1, 1, step)
    for offset, step in enumerate(below):
        canvas.box(first, bottom + offset, last - first + 1, 1, step)
    # Grain and knots, only in the part that repeats so its ends always meet.
    for row in list(range(1, top - 1)) + list(range(bottom, height - 1)):
        for _ in range(3):
            column = BAR_LEFT + pick.randrange(BAR_MIDDLE - 5)
            darker = pick.random() < 0.6
            canvas.box(column, row, pick.randrange(2, 5), 1, WOOD[2] if darker else WOOD[4] if row < top else WOOD[3])
    # The hollow, open to the right cap's inner edge.
    canvas.box(BAR_LEFT - 1, top, BAR_MIDDLE + 2, hollow, HOLLOW)
    canvas.box(BAR_LEFT - 1, top, BAR_MIDDLE + 2, 1, HOLLOW_SHADE)
    canvas.box(BAR_LEFT - 1, top - 1, BAR_MIDDLE + 2, 1, OUTLINE)
    canvas.box(BAR_LEFT - 1, top, 1, hollow, OUTLINE)
    canvas.box(BAR_LEFT + BAR_MIDDLE, top, 1, hollow, OUTLINE)
    # Right end: a cord lashing and the iron ferrule.
    ferrule = canvas.width - 3
    canvas.box(ferrule - 3, 0, 5, height, OUTLINE)
    for row in range(1, height - 1):
        shade = 4 if row == 1 else 3 if row < height * 0.4 else 2 if row < height * 0.75 else 1
        canvas.box(ferrule - 2, row, 3, 1, IRON[shade])
        canvas.put(ferrule, row, IRON[max(1, shade - 1)])
    canvas.put(ferrule - 1, height // 2, IRON[1])
    canvas.put(ferrule - 1, height // 2 - 1, IRON[5])
    for corner in (0, height - 1):
        canvas.put(ferrule + 1, corner, None)
    # Left end: boss with the emblem, then a lashing.
    cord_wrap(canvas, boss, 1, BAR_LEFT - boss - 2, height - 2)
    if margin:
        beam, canvas = canvas, Canvas(canvas.width, boss)
        canvas.paste(beam, 0, margin)
    iron_disc(canvas, 0, 0, boss)
    canvas.rows((boss - len(emblem[0])) // 2, (boss - len(emblem)) // 2, emblem, colours)
    canvas.save(name)
    return canvas


def health_frame():
    blood = {"h": c("fire", 1), "b": c("fire", 0), "s": c("blood", 1), "w": c("fire", 3)}
    drop = ["..b.",
            ".hb.",
            ".hb.",
            "hbbs",
            "hwbs",
            ".bs."]
    return bar_frame("health_frame.png", [WOOD[4], WOOD[3], OUTLINE], 6, [WOOD[3], WOOD[2], WOOD[1]],
                     14, drop, blood, 3)


def breath_frame():
    river = {"h": c("river", 5), "b": c("river", 4), "s": c("river", 3)}
    curl = ["..hh..",
            ".h..h.",
            "....b.",
            "bbbb..",
            "......",
            ".sss.."]
    return bar_frame("breath_frame.png", [WOOD[4], OUTLINE], 4, [WOOD[3], WOOD[1]], 12, curl, river, 8)


def fills():
    """One column per fill, stretched along its bar, and beside it the column that ends it.

    Pairs from the left: health, Breath, lost health, lost Breath, experience.
    """
    ramps = [
        [c("fire", 1), c("fire", 0), c("fire", 0), c("fire", 0), c("blood", 1), c("blood", 0)],
        [c("river", 4), c("river", 3), c("river", 3), c("river", 2)],
        [c("earth", 7), c("earth", 6), c("earth", 6), c("earth", 6), c("earth", 5), c("earth", 4)],
        [c("earth", 7), c("earth", 6), c("earth", 6), c("earth", 4)],
        [c("gold", 4), c("gold", 3), c("gold", 2)],
    ]
    tips = [
        [c("fire", 0), c("fire", 1), c("fire", 1), c("fire", 1), c("fire", 0), c("blood", 0)],
        [c("river", 3), c("river", 5), c("river", 4), c("river", 2)],
        [c("earth", 6), c("earth", 7), c("earth", 7), c("earth", 7), c("earth", 6), c("earth", 4)],
        [c("earth", 6), c("earth", 7), c("earth", 7), c("earth", 4)],
        [c("gold", 3), c("gold", 4), c("gold", 2)],
    ]
    canvas = Canvas(2 * len(ramps), 6)
    for index, (ramp, tip) in enumerate(zip(ramps, tips)):
        for row, (body, end) in enumerate(zip(ramp, tip)):
            canvas.put(2 * index, row, body)
            canvas.put(2 * index + 1, row, end)
    canvas.save("fills.png")
    return canvas


def experience_frame():
    """A bone tally stick: a hollow for the fill and a notch at every tenth."""
    knuckle = 7
    canvas = Canvas(100 + 2 * knuckle, 11)
    canvas.box(knuckle - 2, 2, 104, 7, BONE[2])
    canvas.box(knuckle - 2, 2, 104, 1, BONE[3])
    canvas.box(knuckle - 2, 8, 104, 1, BONE[1])
    left = [".33..",
            "3432.",
            "34322",
            ".3322",
            "..222",
            "..222",
            ".3221",
            "33221",
            "32211",
            ".11.."]
    shades = {str(step): BONE[step] for step in range(5)}
    canvas.rows(1, 0, left, shades)
    canvas.rows(canvas.width - 6, 0, [row[::-1] for row in left], shades)
    pick = random.Random(5)
    for _ in range(16):
        canvas.box(knuckle + pick.randrange(98), pick.choice((2, 8)), 2, 1, BONE[pick.choice((1, 2, 4))])
    canvas.box(knuckle - 1, 3, 102, 5, OUTLINE)
    canvas.box(knuckle, 4, 100, 3, HOLLOW)
    canvas.box(knuckle, 4, 100, 1, HOLLOW_SHADE)
    for tenth in range(1, 10):
        x = knuckle + tenth * 10 - 1
        deep = tenth == 5
        canvas.put(x, 2, OUTLINE)
        canvas.put(x, 8, OUTLINE)
        canvas.put(x + 1, 8, BONE[3])
        if deep:
            canvas.put(x - 1, 2, BONE[0])
            canvas.put(x - 1, 8, BONE[0])
    canvas.outline()
    canvas.save("experience_frame.png")
    return canvas


# --- slots and icons --------------------------------------------------------------------------

SLOT, SLOT_BORDER, ICON = 26, 3, 20


def corner_iron(canvas, size, right, bottom, reach, thick):
    """An L-shaped iron bracket with a rivet on one corner of a square frame."""
    for along in range(reach):
        for deep in range(thick):
            for x, y in ((along, deep), (deep, along)):
                edge = along == reach - 1
                lit = (deep == 0) and not (right and bottom)
                colour = IRON[1] if edge else IRON[4] if lit and not right and not bottom else IRON[3] if lit else IRON[2]
                canvas.put(size[0] - 1 - x if right else x, size[1] - 1 - y if bottom else y, colour)
    canvas.put(size[0] - 2 if right else 1, size[1] - 2 if bottom else 1, IRON[5])


def slot():
    canvas = Canvas(SLOT, SLOT)
    canvas.box(0, 0, SLOT, SLOT, OUTLINE)
    canvas.box(1, 1, SLOT - 2, 1, WOOD[4])
    canvas.box(1, 1, 1, SLOT - 2, WOOD[3])
    canvas.box(1, SLOT - 2, SLOT - 2, 1, WOOD[2])
    canvas.box(SLOT - 2, 1, 1, SLOT - 2, WOOD[2])
    for x, y, width in ((9, 1, 3), (15, 1, 2), (8, 24, 3), (14, 24, 4)):
        canvas.box(x, y, width, 1, WOOD[3])
    canvas.box(SLOT_BORDER, SLOT_BORDER, ICON, ICON, HOLLOW)
    canvas.box(SLOT_BORDER, SLOT_BORDER, ICON, 1, HOLLOW_SHADE)
    canvas.box(SLOT_BORDER, SLOT_BORDER, 1, ICON, HOLLOW_SHADE)
    for right in (False, True):
        for bottom in (False, True):
            iron = Canvas(SLOT - 2, SLOT - 2)
            corner_iron(iron, (SLOT - 2, SLOT - 2), right, bottom, 6, 1)
            canvas.paste(iron, 1, 1)
    for x in (0, SLOT - 1):
        for y in (0, SLOT - 1):
            canvas.put(x, y, None)
    canvas.save("slot.png")
    return canvas


def diagonal(canvas, start, length, colours):
    """A band running up and to the right, one colour per parallel line from upper left."""
    x, y = start
    for step in range(length):
        for offset, colour in enumerate(colours):
            canvas.put(x + step + (offset + 1) // 2, y - step + offset // 2, colour)


def sword_icon():
    canvas = Canvas(ICON, ICON)
    diagonal(canvas, (6, 12), 11, [IRON[5], IRON[4], IRON[3], IRON[2]])
    canvas.rows(16, 1, [".55", "543", "43."], {str(step): IRON[step] for step in range(6)})
    diagonal(canvas, (2, 16), 3, [WOOD[4], WOOD[3], WOOD[2]])
    for step, colour in enumerate((IRON[4], IRON[4], IRON[3], IRON[3], IRON[2], IRON[2])):
        canvas.put(4 + step, 10 + step, colour)
        canvas.put(4 + step, 11 + step, IRON[max(1, 3 - step // 2)])
    canvas.box(1, 17, 2, 2, c("gold", 3))
    canvas.put(2, 18, c("gold", 1))
    return canvas


def axe_icon():
    canvas = Canvas(ICON, ICON)
    diagonal(canvas, (2, 17), 14, [WOOD[5], WOOD[4], WOOD[2]])
    head = ["......5...",
            "....554...",
            "..55443...",
            ".5444433..",
            ".54443333.",
            "5444433332",
            "544443332.",
            "54443332..",
            "5443222...",
            ".442......",
            "..4......."]
    canvas.rows(2, 1, head, {str(step): IRON[step] for step in range(6)})
    canvas.rows(10, 5, [".cd.", "cdce", ".ec."], {"c": CORD[2], "d": CORD[3], "e": CORD[1]})
    return canvas


def staff_icon(stone, spark):
    canvas = Canvas(ICON, ICON)
    diagonal(canvas, (2, 17), 11, [WOOD[5], WOOD[3], WOOD[2]])
    fork = [".45....",
            "43...3.",
            "4.....3",
            "4.....3",
            "43...33",
            ".44332.",
            "..33..."]
    canvas.rows(11, 2, fork, {str(step): WOOD[step] for step in range(6)})
    gem = [".ab.", "abbc", "bbcc", ".cd."]
    canvas.rows(12, 2, gem, dict(zip("abcd", stone)))
    canvas.put(13, 2, spark)
    for step in (4, 6):
        canvas.rows(2 + step, 16 - step, ["d.", "cd", ".b"], {"b": CORD[0], "c": CORD[2], "d": CORD[3]})
    return canvas


def shield_icon(face, emblem_colour, boss):
    canvas = Canvas(ICON, ICON)
    rows = [(4, 12), (3, 14), (3, 14), (3, 14), (3, 14), (3, 14), (3, 14), (4, 12), (4, 12), (5, 10),
            (5, 10), (6, 8), (7, 6), (8, 4)]
    for index, (x, width) in enumerate(rows):
        y = index + 3
        for column in range(x, x + width):
            rim = column in (x, x + width - 1) or index in (0, len(rows) - 1)
            if rim:
                colour = IRON[4] if column < 10 and index < 7 else IRON[3] if index < 7 else IRON[2]
            else:
                colour = face[0] if column < 7 and index < 5 else face[1] if column < 13 else face[2]
            canvas.put(column, y, colour)
    if boss:
        canvas.rows(8, 7, [".54.", "5443", "4432", ".32."], {str(step): IRON[step] for step in range(6)})
        for x, y in ((6, 6), (13, 6), (7, 12), (12, 12)):
            canvas.put(x, y, emblem_colour)
    else:
        canvas.rows(6, 6, ["...ab...", "..a..b..", ".a.ab.b.", ".b.ba.a.", "..b..a..", "...ba..."],
                    {"a": emblem_colour, "b": face[0]})
    return canvas


def tome_icon():
    canvas = Canvas(ICON, ICON)
    cover = [c("reed", step) for step in range(6)]
    canvas.box(4, 3, 12, 14, cover[2])
    canvas.box(4, 3, 12, 1, cover[3])
    canvas.box(4, 3, 2, 14, cover[1])
    canvas.box(6, 4, 1, 12, cover[3])
    canvas.box(5, 14, 11, 2, BONE[2])
    canvas.box(6, 15, 10, 1, BONE[1])
    canvas.box(4, 16, 12, 1, cover[1])
    canvas.rows(8, 5, ["..a..", ".aba.", "abcba", ".aba.", "..a..", "..a.."],
                {"a": c("gold", 3), "b": c("gold", 4), "c": cover[1]})
    for x, y in ((15, 3), (15, 13)):
        canvas.put(x, y, IRON[4])
    return canvas


def potion_icon():
    canvas = Canvas(ICON, ICON)
    glass = {"o": IRON[4], "l": IRON[3], "d": IRON[2], "r": c("fire", 0), "h": c("fire", 1),
             "s": c("blood", 1), "w": IRON[5], "k": CORD[2], "m": CORD[3], "n": CORD[0]}
    canvas.rows(5, 1, ["...mkn....",
                       "...kkn....",
                       "..olllld..",
                       "...mkmn...",
                       "...oldd...",
                       "..o....d..",
                       ".o......d.",
                       "o.hhhrrr.d",
                       "ohwhrrrssd",
                       "ohhrrrrssd",
                       "lhrrrrsssd",
                       "lrrrrrsssd",
                       ".drrrsssd.",
                       "..dddddd.."], glass)
    canvas.box(8, 6, 4, 1, HOLLOW)
    canvas.box(7, 7, 6, 1, HOLLOW)
    canvas.put(7, 8, HOLLOW)
    canvas.put(13, 8, HOLLOW)
    return canvas


def equipped_icon():
    """A bone toggle on a loop of cord: marks what is equipped."""
    canvas = Canvas(ICON, ICON)
    canvas.rows(4, 5, ["..dccb......",
                       ".d....b.....",
                       "d......b....",
                       "c..44333322.",
                       "c.4433333221",
                       ".b.332222211",
                       "..bccb......"],
                {"b": CORD[1], "c": CORD[2], "d": CORD[3], **{str(step): BONE[step] for step in range(5)}})
    return canvas


def icons():
    """The item icons in a row, in the order of `Icon` in `src/ui/art.rs`."""
    fire = [c("fire", 3), c("fire", 2), c("fire", 1), c("fire", 0)]
    ice = [c("river", 6), c("river", 5), c("river", 4), c("river", 3)]
    drawn = [
        sword_icon(),
        axe_icon(),
        staff_icon(fire, c("fire", 4)),
        staff_icon(ice, IRON[5]),
        shield_icon([WOOD[4], WOOD[3], WOOD[2]], IRON[4], True),
        shield_icon([c("banner", 3), c("banner", 2), c("banner", 1)], c("river", 5), False),
        tome_icon(),
        potion_icon(),
        equipped_icon(),
    ]
    canvas = Canvas(ICON * len(drawn), ICON)
    for index, icon in enumerate(drawn):
        icon.outline()
        canvas.paste(icon, index * ICON, 0)
    canvas.save("icons.png")
    return canvas


def pickups():
    """The coin and the potion as they lie in the world, in 32x32 frames."""
    coin = Canvas(32, 32)
    gold = {str(step): c("gold", step) for step in range(6)}
    coin.rows(11, 11, ["..4443..",
                       ".433332.",
                       "43322332",
                       "43244232",
                       "43244232",
                       "33222322",
                       ".333222.",
                       "..2221.."], gold)
    coin.outline()
    potion, bottle = Canvas(32, 32), potion_icon()
    bottle.outline()
    potion.paste(bottle, 6, 7)
    coin.save("../coin.png")
    potion.save("../items/health_potion.png")
    return coin


# --- menus ------------------------------------------------------------------------------------


def boards(canvas, x, y, width, height, board, tones, seed, share=0.10, joints=True):
    """Horizontal boards with a dark seam, a lit upper edge and grain."""
    base, dark, light = tones
    canvas.box(x, y, width, height, base)
    for top in range(y, y + height, board):
        depth = min(board, y + height - top)
        grain(canvas, x, top + 2, width, depth - 3, [dark, dark, light], seed + top, share)
        canvas.box(x, top, width, 1, light)
        canvas.box(x, top + depth - 1, width, 1, OUTLINE)
        if not joints:
            continue
        joint = x + (seed * 7 + top * 5) % width
        canvas.box(joint, top, 1, depth, OUTLINE)
        for side in (-2, 2):
            nail = x + (joint - x + side) % width
            canvas.put(nail, top + depth // 2, IRON[2])


PANEL_WIDTH, PANEL_HEIGHT, PANEL_BORDER = 112, 64, 12


def panel():
    """Dark boards framed with beams and iron corners, cut in nine."""
    canvas = Canvas(PANEL_WIDTH, PANEL_HEIGHT)
    right, bottom = PANEL_WIDTH - 1, PANEL_HEIGHT - 1
    inner_width, inner_height = PANEL_WIDTH - 2 * PANEL_BORDER, PANEL_HEIGHT - 2 * PANEL_BORDER
    canvas.box(0, 0, PANEL_WIDTH, PANEL_HEIGHT, OUTLINE)
    # The middle repeats both ways.
    middle = Canvas(inner_width, inner_height)
    boards(middle, 0, 0, inner_width, inner_height, 20, (c("ash", 1), c("ash", 0), WOOD[1]), 4, 0.05, joints=False)
    for y in range(6, bottom - 5):
        for x in range(6, right - 5):
            pixel = middle.pixels[(y - PANEL_BORDER) % inner_height, (x - PANEL_BORDER) % inner_width, :3]
            canvas.put(x, y, tuple(int(v) for v in pixel))
    for deep, step in ((1, 4), (2, 3), (3, 3), (4, 2)):
        shaded = WOOD[max(1, step - 1)]
        canvas.box(deep, deep, PANEL_WIDTH - 2 * deep, 1, WOOD[step])
        canvas.box(deep, deep, 1, PANEL_HEIGHT - 2 * deep, WOOD[step])
        canvas.box(deep, bottom - deep, PANEL_WIDTH - 2 * deep, 1, shaded)
        canvas.box(right - deep, deep, 1, PANEL_HEIGHT - 2 * deep, shaded)
    pick = random.Random(11)
    for _ in range(40):
        side, deep, length = pick.randrange(4), pick.randrange(1, 5), pick.randrange(3, 8)
        along = PANEL_BORDER + pick.randrange((inner_width if side < 2 else inner_height) - length)
        spot = [(along, deep, length, 1), (along, bottom - deep, length, 1),
                (deep, along, 1, length), (right - deep, along, 1, length)][side]
        canvas.box(*spot, WOOD[pick.choice((2, 2, 4))])
    canvas.box(5, 5, PANEL_WIDTH - 10, 1, OUTLINE)
    canvas.box(5, 5, 1, PANEL_HEIGHT - 10, OUTLINE)
    canvas.box(5, bottom - 5, PANEL_WIDTH - 10, 1, OUTLINE)
    canvas.box(right - 5, 5, 1, PANEL_HEIGHT - 10, OUTLINE)
    canvas.box(6, 6, PANEL_WIDTH - 12, 1, HOLLOW_SHADE)
    for at_right in (False, True):
        for at_bottom in (False, True):
            corner_plate(canvas, at_right, at_bottom)
    for x in (0, right):
        for y in (0, bottom):
            canvas.put(x, y, None)
    canvas.save("panel.png")
    return canvas


def corner_plate(canvas, at_right, at_bottom):
    """An L of riveted iron, 11 px long and 5 px deep, over one corner of the canvas."""
    for y in range(11):
        for x in range(11):
            if min(x, y) > 4:
                continue
            if max(x, y) == 10 or (min(x, y) == 4 and max(x, y) > 4):
                shade = 1
            elif x == 0 or y == 0:
                shade = 4 if not (at_right or at_bottom) else 1 if at_right and at_bottom else 3
            else:
                shade = 3 if (x + y) % 5 == 0 and min(x, y) < 3 else 2
            if (x, y) in ((2, 2), (8, 2), (2, 8)):
                shade = 5
            elif (x, y) in ((3, 3), (9, 3), (3, 9)):
                shade = 0
            canvas.put(canvas.width - 2 - x if at_right else 1 + x,
                       canvas.height - 2 - y if at_bottom else 1 + y, IRON[shade])


def beam():
    """The beam across the top of a menu. Repeats sideways."""
    width, height = 320, 32
    canvas = Canvas(width, height)
    boards(canvas, 0, 1, width, height - 2, 15, (WOOD[2], WOOD[1], WOOD[3]), 9)
    for row in (0, height - 1):
        canvas.box(0, row, width, 1, OUTLINE)
    canvas.box(0, 1, width, 1, WOOD[4])
    canvas.box(0, height - 2, width, 1, WOOD[1])
    # An iron strap with rivets once per repeat, right of where titles end.
    strap = 288
    canvas.box(strap - 1, 0, 9, height, OUTLINE)
    for row in range(1, height - 1):
        for column, shade in enumerate((4, 3, 2, 2, 2, 2, 1)):
            canvas.put(strap + column, row, IRON[shade if row > 1 else min(5, shade + 1)])
    for row in (5, 15, 25):
        canvas.box(strap + 2, row, 2, 2, IRON[4])
        canvas.put(strap + 2, row, IRON[5])
        canvas.box(strap + 3, row + 2, 2, 1, IRON[1])
    canvas.save("beam.png")
    return canvas


def ledge():
    """The board across the bottom of a menu, calm enough to read text on. Repeats sideways."""
    width, height = 160, 24
    canvas = Canvas(width, height)
    canvas.box(0, 0, width, height, OUTLINE)
    canvas.box(0, 1, width, height - 2, WOOD[1])
    grain(canvas, 0, 4, width, height - 6, [WOOD[0], WOOD[2], WOOD[2]], 6, 0.06)
    canvas.box(0, 1, width, 1, WOOD[4])
    canvas.box(0, 2, width, 1, WOOD[2])
    canvas.save("ledge.png")
    return canvas


def reticle():
    """Where the player aims: four slivers of bone around the spot."""
    canvas = Canvas(13, 13)
    for reach in (2, 3):
        shade = BONE[4] if reach == 3 else BONE[3]
        for x, y in ((6, 6 - reach - 1), (6 - reach - 1, 6), (6, 6 + reach + 1), (6 + reach + 1, 6)):
            canvas.put(x, y, shade)
    canvas.outline()
    canvas.put(6, 6, BONE[4])
    canvas.save("reticle.png")
    return canvas


def button(name, width, height, border, nails):
    """A plank's edge with a see-through middle; the button's own color fills it."""
    canvas = Canvas(width, height)
    canvas.box(0, 0, width, height, OUTLINE)
    canvas.box(2, 2, width - 4, height - 4, None)
    canvas.box(1, 1, width - 2, 1, WOOD[5])
    canvas.box(1, 1, 1, height - 2, WOOD[4])
    canvas.box(1, height - 2, width - 2, 1, WOOD[1])
    canvas.box(width - 2, 1, 1, height - 2, WOOD[1])
    if nails:
        pick = random.Random(2)
        for row in range(4, height - 4, 2):
            column = border + pick.randrange(width - 2 * border - 8)
            canvas.box(column, row, pick.randrange(3, 8), 1, WOOD[1])
        for x in (4, width - 6):
            for y in (height // 2 - 1,):
                canvas.box(x, y, 2, 2, IRON[3])
                canvas.put(x, y, IRON[5])
                canvas.put(x + 1, y + 1, IRON[1])
                canvas.box(x, y + 2, 2, 1, OUTLINE)
    for x in (0, width - 1):
        for y in (0, height - 1):
            canvas.put(x, y, None)
    canvas.save(name)
    return canvas


def cord():
    """Twisted cord, laid flat as a divider. Repeats sideways."""
    canvas = Canvas(6, 5)
    canvas.rows(0, 0, ["oooooo",
                       "dcbodc",
                       "codcbo",
                       "obaoba",
                       "oooooo"],
                {"o": OUTLINE, "a": CORD[0], "b": CORD[1], "c": CORD[2], "d": CORD[3]})
    canvas.save("cord.png")
    return canvas


def reeds():
    """Cattails against the night, for screens without a world behind them. Repeats sideways."""
    width, height = 320, 72
    canvas = Canvas(width, height)
    pick = random.Random(21)

    def stem(x, top, lean, colour, head):
        for y in range(top, height):
            rise = (height - y) / (height - top)
            canvas.put((x + round(lean * rise * rise)) % width, y, colour)
        if head:
            tip = x + round(lean)
            for y in range(top + 3, top + 11):
                canvas.put(tip % width, y, head)
                canvas.put((tip + 1) % width, y, head)

    def blade(x, tall, lean, colour):
        for step in range(tall):
            rise = step / tall
            at = x + round(lean * rise * rise)
            canvas.put(at % width, height - 1 - step, colour)
            if rise < 0.45:
                canvas.put((at + 1) % width, height - 1 - step, colour)

    def clump(middle, spread, tall, colour, head):
        for _ in range(spread):
            blade(middle + pick.randrange(-spread, spread + 1), pick.randrange(tall // 2, tall), pick.randrange(-14, 15), colour)
        for _ in range(max(1, spread // 4)):
            stem(middle + pick.randrange(-spread // 2, spread // 2 + 1), height - tall - pick.randrange(0, 10), pick.randrange(-5, 6), colour, head)

    back, front = c("river", 1), c("ash", 1)
    for middle, spread, tall in ((22, 14, 34), (70, 8, 24), (118, 16, 40), (176, 9, 26), (214, 13, 36), (268, 17, 42), (306, 8, 22)):
        clump(middle, spread, tall, back, c("earth", 1))
    canvas.box(0, height - 7, width, 7, back)
    for _ in range(26):
        canvas.box(pick.randrange(width - 14), height - 7 + pick.randrange(1, 7), pick.randrange(4, 14), 1, c("river", 2))
    for middle, spread, tall in ((44, 12, 26), (146, 14, 30), (240, 10, 22), (292, 13, 28)):
        clump(middle, spread, tall, front, c("earth", 2))
    canvas.save("reeds.png")
    return canvas


def main():
    os.makedirs(OUT, exist_ok=True)
    drawn = [health_frame(), breath_frame(), experience_frame(), slot(), fills(), icons(), pickups(), panel(), beam(), ledge(), reticle(),
             button("button.png", 64, 24, 8, True), button("button_small.png", 13, 13, 4, False), cord(), reeds()]
    if len(sys.argv) > 2 and sys.argv[1] == "--preview":
        scale = 4
        sheet = Image.new("RGB", (330, sum(canvas.height + 4 for canvas in drawn)), (70, 92, 66))
        y = 2
        for canvas in drawn:
            image = Image.fromarray(canvas.pixels)
            sheet.paste(image, (4, y), image)
            y += canvas.height + 4
        sheet.resize((sheet.width * scale, sheet.height * scale), Image.NEAREST).save(sys.argv[2])


if __name__ == "__main__":
    main()
