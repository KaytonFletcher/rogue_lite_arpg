"""Packs the mock world's props into the game's prop sheets and `assets/config/props.ron`.

python3 tools/art/pack_props.py

Sources are the cut-out props of the approved mock world and its villagers, under `props/`.
Each prop is drawn up to three ways, one sheet each under `assets/props`:

- `home.png`: the village's muted colours (atlas N), and the villagers
- `faded.png`: the same drawings, half drained (atlas M, the same layout)
- `war.png`: gothic redraws for ash ground (atlas C, its own layout)

`shadows.png` holds the ground shadows, which the game merges into one layer under every
character, and `assets/config/props.ron` the rects, foot anchors, colliders, lights and motion.

Shadows follow the Game Bible's rules (Art experiments 10.4): one sun at the upper left, so
shadows run two pixels right for one down. Each prop names the kind of shadow it casts; the
drawing functions below hold one rule each. A flipped prop has its own shadow, because the
sun does not flip.
"""
import argparse
import json
import math
import os

import numpy as np
from PIL import Image

import critters
from palette import rgb

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SOURCE = os.path.join(HERE, "props")

# Shadow colour on grass and earth, and the bluer one on ash.
SHADE = {"home": (8, 30, 14), "war": (30, 42, 54)}
PERSON_SHADE, PERSON_CAST = (6, 10, 18), 77
CAST, CONTACT = 112, 162  # Alpha of the cast shadow and of the dark line where a prop stands.

# Blades that creep over a prop's foot, darkest first, from the ground's ramps (palette.py SETS),
# so they melt into the tiles.
BLADES = {
    "home": ["293f28", "2c4237", "344a33", "3c5136", "40563b", "43583d", "4b6145"],
    "faded": ["2a362c", "30402e", "37433a", "3c4739", "3f4a3b", "424f3c", "4d5a49"],
}
SOURCE_BLADES = {
    "home": [(34, 54, 29), (42, 62, 36), (44, 65, 38), (52, 73, 46), (53, 74, 48), (64, 86, 59), (67, 88, 61)],
    "faded": [(29, 42, 29), (35, 48, 35), (37, 51, 37), (44, 58, 44), (45, 58, 45), (54, 69, 55), (57, 70, 57)],
}

# name: (source sprite, shadow rule, options)
#   shadow rules: push (solid), lay (open frames), fence (close-set stakes), round (huts), block (houses), lying,
#                 tree, tent, none
#   high/low = (width, height) of the collider, sitting on the foot line. High ones stop
#     projectiles too. `rise` lifts a collider above the foot line.
#   tall: fades while it covers the player. grass: blades over the foot on grass ground.
#   layer: stand (sorted by foot), flat (on the ground), deck (boards over the shadows)
#   smoke = height above the foot where hearth smoke leaves the roof
#   smolder = the same for a burnt thing on ash ground
#   kindling = where charred wood may still burn: how far to each side, how high above the foot
#   npc = the shop or trade a villager runs; stroll = (reach, speed, hops per second)
#   sway: a second frame leans with the wind. bob: floats. blossom: in flower
#   sheds = petals dropped per second; a tree drops leaves too
#   light = (height above the foot, radius); fps = frames per second of `name~0..n`
PROPS = {
    # Buildings
    "hut": ("buildings/0", "round", dict(high=(84, 36), tall=1, smoke=98)),
    "longhouse": ("longhouse", "block", dict(high=(174, 40), tall=1, smoke=100)),
    "elder_house": ("elderhouse", "block", dict(high=(116, 40), tall=1)),
    "store": ("store", "block", dict(high=(118, 26), tall=1)),
    "well_ring": ("setpieces/3", "push", dict(high=(100, 44), tall=1)),
    "tent": ("tent", "tent", dict(high=(66, 24), tall=1)),
    "dock_long": ("dock0", "deck", dict(layer="deck")),
    "dock_short": ("dock1", "deck", dict(layer="deck")),
    # Trees
    "pine": ("pine", "tree", dict(high=(18, 10), tall=1, sway=1)),
    "oak": ("oak", "tree", dict(high=(48, 14), tall=1, sheds=0.25, sway=1)),
    "slim_tree": ("slim", "tree", dict(high=(18, 9), tall=1, sheds=0.4, sway=1)),
    "blossom_tree": ("slim", "tree", dict(high=(18, 9), tall=1, sheds=4.5, sway=1, blossom=1)),
    "dead_tree": ("large/10", "tree", dict(high=(18, 9), tall=1)),
    "ember_tree": ("large/11", "tree", dict(high=(22, 9), tall=1, light=(24, 28), smolder=40)),
    "thicket": ("thicket", "push", dict(high=(92, 26), tall=1, grass=1)),
    # Rock and wood
    "boulders": ("large/13", "push", dict(high=(66, 24), tall=1, grass=1)),
    "boulder": ("village/12", "push", dict(high=(42, 18), grass=1)),
    "standing_stone": ("menhir1", "push", dict(high=(20, 9), grass=1)),
    "low_stone": ("menhir2", "push", dict(high=(22, 9), grass=1)),
    "rock_grey": ("rock_grey", "push", dict(low=(18, 8), grass=1)),
    "rock_moss": ("rock_moss", "push", dict(low=(20, 8), grass=1)),
    "cairn": ("village/5", "push", dict(low=(38, 12), grass=1)),
    "hollow_log": ("wild/13", "push", dict(low=(48, 20), grass=1, kindling=(12, 30))),
    "log": ("battlefield/9", "push", dict(low=(46, 20), grass=1, kindling=(16, 24))),
    "burrow": ("wild/9", "push", dict(low=(50, 20), grass=1)),
    "stump": ("stump", "push", dict(low=(20, 9), grass=1)),
    "stump_burnt": ("stump_char", "push", dict(low=(20, 9), grass=1, kindling=(5, 15))),
    "stump_big": ("battlefield/7", "push", dict(high=(40, 16), grass=1, kindling=(14, 32))),
    "coppice": ("coppice", "push", dict(low=(18, 8), grass=1)),
    "chopping_block": ("choppingblock", "push", dict(low=(20, 9), grass=1)),
    "log_pile": ("village/10", "push", dict(low=(52, 16), grass=1, kindling=(16, 30))),
    "reed_stack": ("reedstack", "push", dict(low=(46, 18), grass=1)),
    "ash_heap": ("battlefield/13", "push", dict(smolder=20, kindling=(14, 14))),
    # Fences and frames
    "wattle": ("wattle", "fence", dict(low=(56, 8), grass=1)),
    "wattle_low": ("village/7", "fence", dict(low=(56, 8), grass=1)),
    "barricade": ("barricade", "fence", dict(low=(58, 10), grass=1, kindling=(18, 24))),
    "palisade": ("large/5", "fence", dict(high=(78, 12), tall=1, grass=1)),
    "gate_broken": ("gate_open", "lay", dict(tall=1, grass=1, kindling=(20, 36))),
    "stake": ("stake", "lay", dict()),
    "fish_rack": ("fishrack", "lay", dict(low=(54, 8))),
    "fish_rack_full": ("village/2", "lay", dict(low=(54, 8), tall=1)),
    "drying_frame": ("village/1", "lay", dict(low=(52, 8), tall=1)),
    "hide_frame": ("village/8", "lay", dict(low=(48, 8), tall=1)),
    "oar_rack": ("village/11", "push", dict(low=(24, 8))),
    "signpost": ("wild/15", "push", dict(low=(14, 8))),
    "banner": ("banner", "lay", dict(low=(8, 6), tall=1, sway=1)),
    "herb_stake": ("herbstake", "lay", dict()),
    # Village goods
    "spring": ("wild/8", "push", dict(low=(54, 30))),
    "garden": ("garden", "none", dict(low=(56, 30))),
    "pots": ("pots", "push", dict(low=(52, 20), grass=1)),
    "pot": ("items2/10", "push", dict(low=(16, 8))),
    "baskets": ("village/3", "push", dict(low=(46, 16))),
    "baskets_full": ("village/4", "push", dict(low=(50, 16))),
    "crates": ("crates", "push", dict(low=(46, 16), grass=1)),
    "crate_row": ("cratesrow", "push", dict(low=(80, 14), grass=1)),
    "barrel": ("barrel", "push", dict(low=(18, 9), grass=1)),
    "crate": ("crate", "push", dict(low=(20, 9), grass=1)),
    "crate_broken": ("crate_broken", "push", dict(low=(20, 9), grass=1, kindling=(6, 16))),
    "sacks": ("sacks", "push", dict(low=(22, 9))),
    "bench": ("bench", "push", dict(low=(50, 8))),
    "cart": ("cart", "push", dict(low=(46, 16), grass=1)),
    "cart_broken": ("cart_broken", "push", dict(low=(48, 18), grass=1, kindling=(16, 34))),
    "canoe": ("large/0", "push", dict(layer="deck", bob=1)),
    "bucket": ("bucket", "push", dict()),
    "sack": ("sack", "push", dict()),
    "chest_shut": ("chest", "push", dict(low=(22, 9))),
    "chest_looted": ("chest_open", "push", dict(low=(22, 9))),
    "basket": ("bask_empty", "push", dict()),
    "basket_fish": ("bask_fish", "push", dict()),
    "basket_roots": ("bask_roots", "push", dict()),
    "fish_trap": ("fishtrap", "push", dict()),
    "net": ("net", "push", dict()),
    "mooring": ("mooring", "push", dict(low=(12, 7))),
    "lantern": ("items2/14", "push", dict(light=(6, 24))),
    "faggot": ("faggot", "push", dict(grass=1)),
    "wood_chips": ("woodchips", "push", dict()),
    "bowls": ("bowls", "lying", dict()),
    "mortar": ("mortar", "lying", dict()),
    "grindstone": ("grindstone", "lying", dict()),
    "toy_boat": ("toyboat", "lying", dict()),
    "blanket": ("blanket", "lying", dict(layer="flat")),
    "cloth": ("cloth", "lying", dict(layer="flat")),
    # Fires
    "hearth": ("village/0", "push", dict(low=(48, 24), light=(14, 90), fps=7)),
    "cook_fire": ("village/9", "lay", dict(low=(48, 10), light=(8, 46), fps=7)),
    "brazier": ("battlefield/5", "push", dict(low=(20, 9), light=(44, 74), fps=7)),
    # Plants
    "bush": ("bush1", "push", dict(grass=1)),
    "bush_round": ("bush2", "push", dict(grass=1)),
    "bush_berry": ("bush_berry", "push", dict(grass=1)),
    "bush_flower": ("bush_flower", "push", dict(grass=1, sheds=0.3)),
    "bush_dry": ("bush_dry", "push", dict()),
    "bush_burnt": ("bush_burnt", "push", dict(kindling=(5, 8))),
    "shrub_flower": ("wild/3", "push", dict(low=(44, 14), grass=1, sheds=0.5)),
    "reeds": ("village/13", "none", dict(sway=1)),
    "cattail": ("cattail", "none", dict(sway=1)),
    "flowers_blue": ("fl_blue", "push", dict(sway=1)),
    "flowers_yellow": ("fl_yellow", "push", dict(sway=1)),
    "flowers_white": ("items2/17", "none", dict(sway=1, sheds=0.15)),
    "grass_green": ("grass_green", "none", dict(sway=1)),
    "grass_dry": ("grass_dry", "none", dict(sway=1)),
    "grass_dead": ("grass_dead", "none", dict(sway=1)),
    "grass_tall": ("items2/16", "none", dict(sway=1)),
    "grass_brown": ("items2/15", "none", dict(sway=1)),
    "fern": ("items2/18", "none", dict(sway=1)),
    "ground_leaf": ("items2/23", "none", dict(layer="flat")),
    "lily": ("items2/25", "none", dict(layer="deck", bob=1)),
    "mushrooms": ("items2/19", "push", dict()),
    "crop_sparse": ("patch0", "none", dict(layer="flat")),
    "crop_thin": ("patch1", "none", dict(layer="flat")),
    "crop": ("patch3", "none", dict(layer="flat")),
    # Litter
    "pebbles": ("items2/20", "none", dict(layer="flat")),
    "pebble": ("items2/24", "none", dict(layer="flat")),
    "river_stones": ("items2/26", "none", dict(layer="flat")),
    "gravel_heap": ("items2/27", "push", dict()),
    "twigs": ("items2/21", "lying", dict(layer="flat")),
    "burnt_sticks": ("items2/28", "lying", dict(layer="flat", kindling=(5, 8))),
    "scraps": ("items2/29", "none", dict(layer="flat")),
    # War
    "helm": ("helm", "lying", dict()),
    "shield": ("shield", "lying", dict()),
    "arrows": ("arrows", "lay", dict()),
    "armour": ("battlefield/11", "push", dict(grass=1)),
    "fallen": ("fallen", "lying", dict(grass=1)),
    "old_remains": ("oldremains", "lying", dict(grass=1)),
    "bones": ("battlefield/15", "lying", dict()),
}
# The villagers, by what they are doing: (source, options). A standing one breathes in two
# frames: the upper half sinks by a pixel. The walkers bob as they stroll, as in the mock.
VILLAGERS = {
    "elder": ("v15", dict(npc="Helper")),
    "grinder": ("v9", dict(npc="Shopkeeper")),
    "woodcutter": ("v14", dict(npc="StatTrainer", still=1)),
    "tender": ("v1", {}), "sitter": ("v3", {}), "mender": ("v2", {}), "spinner": ("v4", {}),
    "child_sitting": ("v5", {}), "ferryman": ("v0", {}), "basket_weaver": ("v10", {}),
    "gardener": ("v11", dict(still=1)), "net_boy": ("v12", {}), "matron": ("v13", {}),
    "child_running": ("v6", dict(stroll=(56, 0.4, 8))),
    "carrier": ("v7", dict(stroll=(74, 0.13, 4))),
    "boy_with_basket": ("v8", dict(stroll=(66, 0.13, 4))),
}


def outline(mask):
    """Per column: (x, top row, bottom row) of the opaque pixels."""
    for x in range(mask.shape[1]):
        rows = np.flatnonzero(mask[:, x])
        if len(rows):
            yield x, rows[0], rows[-1]


class Canvas:
    """A shadow drawn in sprite coordinates, with room around the sprite."""

    PAD = 80

    def __init__(self, shape):
        self.shape = shape
        self.cells = np.zeros((shape[0] + 2 * self.PAD, shape[1] + 2 * self.PAD), np.uint8)

    def put(self, x, y, value=CAST):
        row, column = int(y) + self.PAD, int(x) + self.PAD
        if 0 <= row < self.cells.shape[0] and 0 <= column < self.cells.shape[1]:
            self.cells[row, column] = max(self.cells[row, column], value)

    def span(self, x0, x1, y, value=CAST):
        for x in range(int(round(x0)), int(round(x1)) + 1):
            self.put(x, y, value)

    def ellipse(self, cx, cy, rx, ry, value=CAST):
        for y in range(math.floor(cy - ry), math.ceil(cy + ry) + 1):
            inside = 1 - ((y - cy) / ry) ** 2
            if inside > 0:
                half = rx * math.sqrt(inside)
                self.span(cx - half, cx + half, y, value)


def contact(canvas, mask, reach):
    """The dark line where the prop meets the ground, along the underside near the foot."""
    foot = mask.shape[0] - 1
    for x, _, bottom in outline(mask):
        if foot - bottom <= reach:
            canvas.put(x, bottom + 1, CONTACT)
            canvas.put(x + 1, bottom + 1, CONTACT)


def shadow_push(canvas, mask, slope=0.42, longest=15):
    """Solid things: the underside slides along the light, further where the prop is taller."""
    foot = mask.shape[0] - 1
    columns = list(outline(mask))
    for x, top, bottom in columns:
        reach = min(longest, max(3, slope * (bottom - top + 1)))
        if foot - bottom > 0.62 * mask.shape[0]:
            continue  # An overhang, such as a leaf at the side: it touches nothing.
        for step in range(int(reach) + 1):
            for y in range(-2, step // 2 + 1):
                canvas.put(x + step * 0.8, bottom + y)
    contact(canvas, mask, 0.45 * mask.shape[0])


def shadow_lay(canvas, mask):
    """Flat standing things: the whole outline lies on the ground, joined at the feet."""
    height, width = mask.shape
    foot = height - 1
    drop = 0.26
    for row in range(int(height * drop) + 1):
        up = row / drop
        for source in {int(up), int(up + 1), int(up + 2)}:
            y = foot - source
            if y < 0:
                continue
            for x in np.flatnonzero(mask[y]):
                canvas.put(x + source * 0.52, foot + row)
    # Light that falls through a net or a hide's lacing is too fine to draw.
    for reach in (3, 2, 1):
        shaded = canvas.cells > 0
        between = shaded[:, : -reach - 1] & shaded[:, reach + 1 :]
        for step in range(1, reach + 1):
            gap = canvas.cells[:, step : step - reach - 1]
            gap[between & (gap == 0)] = CAST
    contact(canvas, mask, 3)


def shadow_fence(canvas, mask):
    """Close-set stakes: one band below the foot that slides along the light."""
    foot = mask.shape[0] - 1
    base = np.flatnonzero(mask[foot - 6 : foot + 1].any(axis=0))
    for row in range(10):
        canvas.span(base[0] + 3 + row, base[-1] + min(14, 4 + 2 * row) - max(0, row - 7), foot - 1 + row)
    contact(canvas, mask, 3)


def shadow_round(canvas, mask):
    """Round huts: the footprint ellipse slides along the light and narrows to the roof."""
    height, width = mask.shape
    base = np.flatnonzero(mask[int(height * 0.86)])
    left, right = base[0], base[-1]
    cx, rx = (left + right) / 2, (right - left) / 2 + 1
    ry = rx * 0.33
    cy = height - 1 - ry + 2
    for step in range(0, 27):
        shrink = 1 - 0.012 * step
        canvas.ellipse(cx + step * 0.95, cy + step * 0.42, rx * shrink, ry * shrink)
    contact(canvas, mask, 0.16 * height)


def shadow_block(canvas, mask):
    """Straight houses: the footprint strip slides along the light, cut off at both ends."""
    height, width = mask.shape
    base = np.flatnonzero(mask[height - 4])
    left, right = base[0], base[-1]
    foot = height - 1
    for step in range(0, 31):
        t = step / 30
        canvas.span(left + 24 * t**1.6 + 3, right + 18 * min(1, 1.6 * t), foot + 1 + step // 2)
    for up in range(0, 24):  # The strip beside the right wall.
        canvas.span(right - 1, right + max(0, 18 - 0.75 * up), foot - up)
    contact(canvas, mask, 5)


def shadow_tent(canvas, mask):
    foot = mask.shape[0] - 1
    base = np.flatnonzero(mask[foot - 3 : foot + 1].any(axis=0))
    left, right = base[0] + 7, base[-1] - 7
    for step in range(0, 19):
        t = step / 18
        canvas.span(left + 34 * t, right + 10 - 18 * t, foot + step // 2)
    contact(canvas, mask, 6)


def shadow_tree(canvas, mask):
    """Trees: the crown is a wide flat ellipse at the foot, with a tongue away from the sun."""
    height, width = mask.shape
    foot = height - 1
    roots = np.flatnonzero(mask[foot - 6 : foot + 1].any(axis=0))
    cx = (roots[0] + roots[-1]) / 2
    rx = 0.40 * width
    canvas.ellipse(cx + 0.10 * width, foot - 2, rx, rx * 0.36)
    canvas.ellipse(cx + 0.50 * width, foot + 0.05 * width, rx * 0.95, rx * 0.22)
    contact(canvas, mask, 5)


def shadow_lying(canvas, mask):
    """Things that lie down: a thin even edge."""
    for y, x in zip(*np.nonzero(mask)):
        for dx, dy in ((1, 0), (1, 1), (2, 1), (3, 1)):
            canvas.put(x + dx, y + dy)


def shadow_deck(canvas, mask):
    """Boards on posts: an even band on the water along the right side."""
    for y, x in zip(*np.nonzero(mask)):
        for step in range(1, 9):
            canvas.put(x + step, y + step // 2)


def shadow_person(canvas, mask):
    """People: a small footprint slides along the light and shrinks to the head."""
    foot, middle = mask.shape[0] - 1, mask.shape[1] >> 1
    for step in range(12):
        shrink = 1 - step * 0.025
        for y in range(-2, 3):
            for x in range(-7, 8):
                if (x / 7.4 / shrink) ** 2 + (y / 2.5 / shrink) ** 2 < 1:
                    canvas.put(middle + x + step, foot + y - 1 + (step >> 1), PERSON_CAST)


RULES = {
    "person": shadow_person,
    "push": shadow_push, "lay": shadow_lay, "fence": shadow_fence, "round": shadow_round, "block": shadow_block,
    "tent": shadow_tent, "tree": shadow_tree, "lying": shadow_lying, "deck": shadow_deck,
}


def cast(rule, sprite, foot_x, shade, flat):
    """The shadow as (image, offset of its top-left corner from the prop's foot)."""
    mask = sprite[..., 3] > 0
    canvas = Canvas(mask.shape)
    RULES[rule](canvas, mask)
    if flat:  # It lies under the shadow layer, and must not be in its own shadow.
        pad = canvas.PAD
        canvas.cells[pad : pad + mask.shape[0], pad : pad + mask.shape[1]][mask] = 0
    rows = np.flatnonzero(canvas.cells.any(axis=1))
    columns = np.flatnonzero(canvas.cells.any(axis=0))
    cut = canvas.cells[rows[0] : rows[-1] + 1, columns[0] : columns[-1] + 1]
    image = np.zeros((*cut.shape, 4), np.uint8)
    image[cut > 0, :3] = PERSON_SHADE if rule == "person" else shade
    image[..., 3] = cut
    offset = (int(columns[0]) - canvas.PAD - foot_x, int(rows[0]) - canvas.PAD - (mask.shape[0] - 1))
    return image, offset


def grow_blades(sprite, seed):
    """Blades over the underside of a prop, as an index map into BLADES (0 = none)."""
    height, width = sprite.shape[:2]
    mask = sprite[..., 3] > 0
    random = np.random.default_rng(seed)
    blades = np.zeros((height + 2, width), np.uint8)
    foot = height - 1
    tall = 0
    for x, _, bottom in outline(mask):
        if foot - bottom > 0.4 * height:
            continue
        if random.random() < 0.55:
            tall = int(random.choice([0, 1, 1, 2, 2, 3, 4, 5], p=[0.2, 0.15, 0.15, 0.15, 0.1, 0.12, 0.08, 0.05]))
        if tall == 0:
            continue
        shade = int(random.integers(1, 5))
        for y in range(bottom - tall + 1, bottom + 2):
            blades[y, x] = shade
        if tall > 2:
            blades[bottom - tall + 1, x] = 6
    return blades


def with_blades(sprite, index_map, ramp):
    height, width = sprite.shape[:2]
    image = np.zeros((height + 2, width, 4), np.uint8)
    image[:height] = sprite
    for index in range(1, 8):
        image[index_map == index] = (*ramp[index - 1], 255)
    return image


class Shelf:
    """Shelf packing: tallest first, one pixel apart."""

    def __init__(self, width):
        self.width = width
        self.items = []

    def add(self, key, size):
        self.items.append((key, size))

    def pack(self):
        rects, x, y, row = {}, 0, 0, 0
        for key, (height, width) in sorted(self.items, key=lambda item: (-item[1][0], -item[1][1], item[0])):
            if x + width > self.width:
                x, y, row = 0, y + row + 1, 0
            rects[key] = (x, y, width, height)
            x += width + 1
            row = max(row, height)
        return rects, y + row


def cut(image, rect):
    x, y, w, h = rect
    return image[y : y + h, x : x + w]


def load(name):
    return np.array(Image.open(os.path.join(SOURCE, name)).convert("RGBA"))


class Page:
    """One sheet layout, shared by every style that uses the same drawings."""

    def __init__(self, styles):
        self.styles = {style: {} for style in styles}
        self.shelf = Shelf(1024)
        self.rects = {}

    def add(self, key, images):
        for style, image in images.items():
            self.styles[style][key] = image
        self.shelf.add(key, next(iter(images.values())).shape[:2])

    def save(self, out):
        self.rects, height = self.shelf.pack()
        for style, images in self.styles.items():
            page = np.zeros((height, self.shelf.width, 4), np.uint8)
            for key, (x, y, w, h) in self.rects.items():
                if key in images:
                    page[y : y + h, x : x + w] = images[key]
            page[page[..., 3] == 0] = 0
            Image.fromarray(page).save(os.path.join(out, f"{style}.png"), optimize=True)
        return height


class Looks:
    """Gathers what each prop looks like and the shadows those looks cast."""

    def __init__(self):
        self.shadows = Page(["shadows"])

    def look(self, page, name, frames, blades, rule, shade, flat=False):
        """Adds one look: `frames` and `blades` map each of the page's styles to its images."""
        first = next(iter(frames.values()))
        height, width = first[0].shape[:2]
        for i in range(len(first)):
            page.add(f"{name}~{i}", {style: images[i] for style, images in frames.items()})
        if blades:
            page.add(f"{name}|grass", blades)
        foot = (width >> 1, height - 1)
        cast_keys = []
        if rule != "none":
            sprite = first[0]
            for suffix, picture, anchor in (
                ("", sprite, foot[0]), ("|flip", sprite[:, ::-1], width - 1 - foot[0]),
            ):
                image, offset = cast(rule, picture, anchor, shade, flat)
                key = f"{name}{suffix}"
                self.shadows.add(key, {"shadows": image})
                cast_keys.append((key, offset))
        return page, name, len(first), foot, bool(blades), cast_keys


def drawn_blades(skirt, height, width, colours):
    """The mock's own blades as an index map: which of `colours` each pixel has."""
    index_map = np.zeros((height + 2, width), np.uint8)
    top = height + 2 - skirt.shape[0]
    for i, colour in enumerate(colours):
        hit = (skirt[..., 3] > 0) & (skirt[..., :3] == colour).all(axis=-1)
        index_map[top:][hit] = i + 1
    return index_map


def lean(sprite):
    """A plant in a gust: all but its lower part moves a pixel to the right."""
    bent = sprite.copy()
    top = round(sprite.shape[0] * 0.6)
    bent[:top, 1:] = sprite[:top, :-1]
    bent[:top, 0] = 0
    return bent


# Blossom from its shaded side to the light, for leaves of these brightnesses.
BLOSSOM = [(48, "5b4147"), (62, "8a6266"), (80, "b98d8c"), (100, "d9b6ae"), (118, "ecdacd")]


def in_blossom(sprite):
    """A tree in flower: its leaves, by how light they are, turned to petals. The darkest stay."""
    flowering = sprite.copy()
    red, green, blue = (sprite[..., i].astype(int) for i in range(3))
    light = (red * 3 + green * 6 + blue) // 10
    leaves = (sprite[..., 3] > 0) & (green > red + 5) & (green > blue)
    leaves[round(sprite.shape[0] * 0.65) :] = False
    for least, colour in BLOSSOM:
        flowering[leaves & (light >= least), :3] = rgb(colour)
    return flowering


def home_look(looks, page, layout, sources, index, name, source, rule, options):
    keys = [f"{source}~{i}" for i in range(4) if f"{source}~{i}" in layout] or [source]
    frames = {style: [cut(image, layout[key]) for key in keys] for style, image in sources.items()}
    if options.get("blossom"):
        frames = {style: [in_blossom(image) for image in images] for style, images in frames.items()}
    if options.get("sway"):
        frames = {style: [*images, lean(images[0])] for style, images in frames.items()}
    blades = None
    if options.get("grass"):
        height, width = frames["home"][0].shape[:2]
        drawn = layout.get(f"sk|{source}|g")
        grown = None if drawn else grow_blades(frames["home"][0], index)
        blades = {}
        for style, image in sources.items():
            index_map = grown if grown is not None else drawn_blades(
                cut(image, drawn), height, width, SOURCE_BLADES[style])
            ramp = [rgb(blade) for blade in BLADES[style]]
            blades[style] = with_blades(frames[style][0], index_map, ramp)
    return looks.look(page, name, frames, blades, rule, SHADE["home"],
                      options.get("layer") == "flat")


def war_look(looks, page, layout, image, name, source, rule, options):
    keys = [f"{source}~{i}" for i in range(4) if f"{source}~{i}" in layout] or [source]
    frames = [cut(image, layout[key]) for key in keys]
    if options.get("sway"):
        frames.append(lean(frames[0]))
    blades = None
    # Only what the mock drew: grown blades look like teeth on bare ash.
    drawn = options.get("grass") and layout.get(f"sk|{source}|a")
    if drawn:
        height, width = frames[0].shape[:2]
        blade = np.zeros((height + 2, width, 4), np.uint8)
        blade[:height] = frames[0]
        skirt = cut(image, drawn)
        part = blade[height + 2 - skirt.shape[0] :]
        part[skirt[..., 3] > 0] = skirt[skirt[..., 3] > 0]
        blades = {"war": blade}
    return looks.look(page, f"{name}@war", {"war": frames}, blades, rule, SHADE["war"],
                      options.get("layer") == "flat")


def build():
    layout = json.load(open(os.path.join(SOURCE, "atlas.json")))
    war_layout = json.load(open(os.path.join(SOURCE, "atlas_C.json")))
    people = json.load(open(os.path.join(SOURCE, "villagers.json")))
    sources = {"home": load("atlas_N.png"), "faded": load("atlas_M.png")}
    war_source, villagers = load("atlas_C.png"), load("villagers.png")
    looks, home, war = Looks(), Page(["home", "faded"]), Page(["war"])
    entries = []
    for index, (name, (source, rule, options)) in enumerate(PROPS.items()):
        look = home_look(looks, home, layout, sources, index, name, source, rule, options)
        war_too = source in war_layout or f"{source}~0" in war_layout
        if "smoke" in options or not war_too:
            redraw = None
        else:
            redraw = war_look(looks, war, war_layout, war_source, name, source, rule, options)
        entries.append((name, look, redraw, options))
    for name, (source, options) in VILLAGERS.items():
        sprite = cut(villagers, people[source])
        waist = round(sprite.shape[0] * 0.52)
        breath = sprite.copy()
        breath[1:waist] = sprite[: waist - 1]
        breath[0] = 0
        moves = options.get("still") or options.get("stroll")
        frames = {"home": [sprite] if moves else [sprite, breath]}
        look = looks.look(home, name, frames, None, "person", None)
        solid = {} if options.get("stroll") else dict(low=(16, 8), fps=0.9)
        entries.append((name, look, None, {**options, **solid}))

    wings = [cut(villagers, people[f"bat{i}"]) for i in range(2)]
    # Pad the folded wings to the open ones, so both frames share a foot.
    flat = np.zeros_like(wings[0])
    top = (flat.shape[0] - wings[1].shape[0]) // 2
    flat[top : top + wings[1].shape[0], : wings[1].shape[1]] = wings[1]
    look = looks.look(home, "bat", {"home": [wings[0], flat]}, None, "person", None)
    entries.append(("bat", look, None, dict(fps=9, flutter=36)))

    crow = critters.crow(cut(sources["home"], layout["crow"]))
    faded_crow = critters.crow(cut(sources["faded"], layout["crow"]))
    war_crow = critters.crow(cut(war_source, war_layout["crow"]))
    look = looks.look(home, "crow", {"home": crow, "faded": faded_crow}, None, "none", None)
    redraw = looks.look(war, "crow@war", {"war": war_crow}, None, "none", None)
    entries.append(("crow", look, redraw, dict(critter="Crow")))
    for name in critters.HEN_COLOURS:
        look = looks.look(home, name, {"home": critters.hen(name)}, None, "none", None)
        entries.append((name, look, None, dict(critter="Hen")))

    out = os.path.join(ROOT, "assets", "props")
    os.makedirs(out, exist_ok=True)
    heights = [home.save(out), war.save(out), looks.shadows.save(out)]
    write_ron(entries, looks.shadows.rects)
    print(f"{len(entries)} props; sheets 1024 wide, {heights} high")


def look_fields(look, shade_rects):
    page, name, count, foot, blades, cast_keys = look
    fields = [f"frames: [{', '.join(str(page.rects[f'{name}~{i}']) for i in range(count))}]"]
    if blades:
        fields.append(f"on_grass: {page.rects[f'{name}|grass']}")
    fields.append(f"foot: {foot}")
    for field, (key, offset) in zip(("shadow", "shadow_flipped"), cast_keys):
        fields.append(f"{field}: (rect: {shade_rects[key]}, offset: {offset})")
    return ", ".join(fields)


def write_ron(entries, shade_rects):
    """A few lines per prop, leaving out fields at their default."""
    lines = [
        "// Generated by tools/art/pack_props.py: edit the table there, not this file.",
        "// Rects are (x, y, width, height) in the sheets under assets/props; feet are measured",
        "// from the sprite's top-left corner, shadow offsets from the foot, y down.",
        "(",
        "    props: {",
    ]
    for name, look, redraw, options in entries:
        lines.append(f'        "{name}": (')
        lines.append(f"            look: ({look_fields(look, shade_rects)}),")
        if redraw:
            lines.append(f"            war: ({look_fields(redraw, shade_rects)}),")
        fields = []
        layer = options.get("layer", "stand")
        if layer != "stand":
            fields.append(f"layer: {layer.capitalize()}")
        if options.get("fps") and look[2] > 1:
            fields.append(f"fps: {float(options['fps'])}")
        if options.get("tall"):
            fields.append("tall: true")
        for kind in ("high", "low"):
            if kind in options:
                width, height = options[kind]
                fields.append(f"solid: {kind.capitalize()}(({width}, {height}))")
        if "light" in options:
            height, radius = options["light"]
            fields.append(f"light: (height: {float(height)}, radius: {float(radius)})")
        if "smoke" in options:
            fields.append(f"smoke: {float(options['smoke'])}")
        if "smolder" in options:
            fields.append(f"smolder: {float(options['smolder'])}")
        if "kindling" in options:
            spread, height = options["kindling"]
            fields.append(f"kindling: ({float(spread)}, {float(height)})")
        if options.get("sway"):
            fields.append("sways: true")
        if "sheds" in options:
            fields.append(f"sheds: {float(options['sheds'])}")
        if "critter" in options:
            fields.append(f"critter: {options['critter']}")
        if options.get("bob"):
            fields.append("motion: Bob")
        if "npc" in options:
            fields.append(f"npc: {options['npc']}")
        if "stroll" in options:
            reach, speed, hops = options["stroll"]
            fields.append(f"motion: Stroll(reach: {float(reach)}, speed: {speed}, hops: {float(hops)})")
        if "flutter" in options:
            fields.append(f"motion: Flutter(height: {float(options['flutter'])})")
        if fields:
            lines.append(f"            {', '.join(fields)},")
        lines.append("        ),")
    lines += ["    },", ")", ""]
    with open(os.path.join(ROOT, "assets", "config", "props.ron"), "w") as file:
        file.write("\n".join(lines))


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__.splitlines()[0]).parse_args()
    build()
