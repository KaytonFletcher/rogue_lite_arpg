"""Packs the mock world's props into the game's prop atlases and `assets/config/props.ron`.

python3 tools/art/pack_props.py

Sources are the cut-out props of the approved mock world (`props/atlas_N.png` for the
village, `props/atlas_M.png` for the moor, one layout for both) and its villagers. Outputs:

- `assets/props/village.png` and `assets/props/moor.png`: one sheet per zone, same layout
- `assets/props/shadows.png`: ground shadows, drawn by the game under every character
- `assets/config/props.ron`: rects, foot anchors, colliders, lights and animation frames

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

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SOURCE = os.path.join(HERE, "props")

SHADE = (5, 23, 13)
CAST, CONTACT = 112, 162  # Alpha of the cast shadow and of the dark line where a prop stands.

# Grass blades that creep over a prop's foot, darkest first, from the ground's grass ramps
# (palette.py SETS), so they melt into the tiles.
BLADES = {
    "village": ["293f28", "2c4237", "344a33", "3c5136", "40563b", "43583d", "4b6145"],
    "moor": ["393b21", "3d3e2a", "44462c", "4c4c2f", "515134", "535336", "5c5c3e"],
}
SOURCE_BLADES = {
    "N": [(34, 54, 29), (42, 62, 36), (44, 65, 38), (52, 73, 46), (53, 74, 48), (64, 86, 59), (67, 88, 61)],
    "M": [(29, 42, 29), (35, 48, 35), (37, 51, 37), (44, 58, 44), (45, 58, 45), (54, 69, 55), (57, 70, 57)],
}

# name: (source sprite, shadow rule, options)
#   shadow rules: push (solid), lay (open frames), round (huts), block (houses), lying,
#                 tree, tent, none
#   high/low = (width, height) of the collider, sitting on the foot line. High ones stop
#     projectiles too. `rise` lifts a collider above the foot line.
#   tall: fades while it covers the player. grass: blades over the foot on grass ground.
#   layer: stand (sorted by foot), flat (on the ground), deck (boards over the shadows)
#   smoke = height above the foot where hearth smoke leaves the roof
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
    "pine": ("pine", "tree", dict(high=(18, 10), tall=1)),
    "oak": ("oak", "tree", dict(high=(48, 14), tall=1)),
    "slim_tree": ("slim", "tree", dict(high=(18, 9), tall=1)),
    "dead_tree": ("large/10", "tree", dict(high=(18, 9), tall=1)),
    "ember_tree": ("large/11", "tree", dict(high=(22, 9), tall=1, light=(24, 90))),
    "thicket": ("thicket", "push", dict(high=(92, 26), tall=1, grass=1)),
    # Rock and wood
    "boulders": ("large/13", "push", dict(high=(66, 24), tall=1, grass=1)),
    "boulder": ("village/12", "push", dict(high=(42, 18), grass=1)),
    "standing_stone": ("menhir1", "push", dict(high=(20, 9), grass=1)),
    "low_stone": ("menhir2", "push", dict(high=(22, 9), grass=1)),
    "rock_grey": ("rock_grey", "push", dict(low=(18, 8), grass=1)),
    "rock_moss": ("rock_moss", "push", dict(low=(20, 8), grass=1)),
    "cairn": ("village/5", "push", dict(low=(38, 12), grass=1)),
    "hollow_log": ("wild/13", "push", dict(low=(48, 20), grass=1)),
    "log": ("battlefield/9", "push", dict(low=(46, 20), grass=1)),
    "burrow": ("wild/9", "push", dict(low=(50, 20), grass=1)),
    "stump": ("stump", "push", dict(low=(20, 9), grass=1)),
    "stump_burnt": ("stump_char", "push", dict(low=(20, 9), grass=1)),
    "stump_big": ("battlefield/7", "push", dict(high=(40, 16), grass=1)),
    "coppice": ("coppice", "push", dict(low=(18, 8), grass=1)),
    "chopping_block": ("choppingblock", "push", dict(low=(20, 9), grass=1)),
    "log_pile": ("village/10", "push", dict(low=(52, 16), grass=1)),
    "reed_stack": ("reedstack", "push", dict(low=(46, 18), grass=1)),
    "ash_heap": ("battlefield/13", "push", dict()),
    # Fences and frames
    "wattle": ("wattle", "lay", dict(low=(56, 8), grass=1)),
    "wattle_low": ("village/7", "lay", dict(low=(56, 8), grass=1)),
    "barricade": ("barricade", "lay", dict(low=(58, 10), grass=1)),
    "palisade": ("large/5", "lay", dict(high=(78, 12), tall=1, grass=1)),
    "gate_broken": ("gate_open", "lay", dict(tall=1, grass=1)),
    "stake": ("stake", "lay", dict()),
    "fish_rack": ("fishrack", "lay", dict(low=(54, 8))),
    "fish_rack_full": ("village/2", "lay", dict(low=(54, 8), tall=1)),
    "drying_frame": ("village/1", "lay", dict(low=(52, 8), tall=1)),
    "hide_frame": ("village/8", "lay", dict(low=(48, 8), tall=1)),
    "oar_rack": ("village/11", "push", dict(low=(24, 8))),
    "signpost": ("wild/15", "push", dict(low=(14, 8))),
    "banner": ("banner", "lay", dict(low=(8, 6), tall=1)),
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
    "crate_broken": ("crate_broken", "push", dict(low=(20, 9), grass=1)),
    "sacks": ("sacks", "push", dict(low=(22, 9))),
    "bench": ("bench", "push", dict(low=(50, 8))),
    "cart": ("cart", "push", dict(low=(46, 16), grass=1)),
    "cart_broken": ("cart_broken", "push", dict(low=(48, 18), grass=1)),
    "canoe": ("large/0", "push", dict(layer="deck")),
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
    "lantern": ("items2/14", "push", dict(light=(6, 70))),
    "faggot": ("faggot", "push", dict(grass=1)),
    "wood_chips": ("woodchips", "push", dict()),
    "bowls": ("bowls", "lying", dict()),
    "mortar": ("mortar", "lying", dict()),
    "grindstone": ("grindstone", "lying", dict()),
    "toy_boat": ("toyboat", "lying", dict()),
    "blanket": ("blanket", "lying", dict(layer="flat")),
    "cloth": ("cloth", "lying", dict(layer="flat")),
    # Fires
    "hearth": ("village/0", "push", dict(low=(48, 24), light=(14, 190), fps=7)),
    "cook_fire": ("village/9", "lay", dict(low=(48, 10), light=(8, 110), fps=7)),
    "brazier": ("battlefield/5", "push", dict(low=(20, 9), light=(44, 170), fps=7)),
    # Plants
    "bush": ("bush1", "push", dict(grass=1)),
    "bush_round": ("bush2", "push", dict(grass=1)),
    "bush_berry": ("bush_berry", "push", dict(grass=1)),
    "bush_flower": ("bush_flower", "push", dict(grass=1)),
    "bush_dry": ("bush_dry", "push", dict()),
    "bush_burnt": ("bush_burnt", "push", dict()),
    "shrub_flower": ("wild/3", "push", dict(low=(44, 14), grass=1)),
    "reeds": ("village/13", "none", dict()),
    "cattail": ("cattail", "none", dict()),
    "flowers_blue": ("fl_blue", "push", dict()),
    "flowers_yellow": ("fl_yellow", "push", dict()),
    "flowers_white": ("items2/17", "none", dict()),
    "grass_green": ("grass_green", "none", dict()),
    "grass_dry": ("grass_dry", "none", dict()),
    "grass_dead": ("grass_dead", "none", dict()),
    "grass_tall": ("items2/16", "none", dict()),
    "grass_brown": ("items2/15", "none", dict()),
    "fern": ("items2/18", "none", dict()),
    "ground_leaf": ("items2/23", "none", dict(layer="flat")),
    "lily": ("items2/25", "none", dict(layer="deck")),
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
    "burnt_sticks": ("items2/28", "lying", dict(layer="flat")),
    "scraps": ("items2/29", "none", dict(layer="flat")),
    # War
    "helm": ("helm", "lying", dict()),
    "shield": ("shield", "lying", dict()),
    "arrows": ("arrows", "lay", dict()),
    "armour": ("battlefield/11", "push", dict(grass=1)),
    "fallen": ("fallen", "lying", dict(grass=1)),
    "old_remains": ("oldremains", "lying", dict(grass=1)),
    "bones": ("battlefield/15", "lying", dict()),
    "crow": ("crow", "lying", dict()),
}
# The villagers, by what they are doing. The two frames are a breath: the upper half sinks.
VILLAGERS = {
    "elder": "v15", "tender": "v1", "sitter": "v3", "mender": "v2", "spinner": "v4",
    "child_sitting": "v5", "ferryman": "v0", "child_running": "v6", "carrier": "v7",
    "boy_with_basket": "v8", "grinder": "v9", "basket_weaver": "v10", "gardener": "v11",
    "net_boy": "v12", "matron": "v13", "woodcutter": "v14",
}
STILL = {"woodcutter", "gardener"}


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


RULES = {
    "push": shadow_push, "lay": shadow_lay, "round": shadow_round, "block": shadow_block,
    "tent": shadow_tent, "tree": shadow_tree, "lying": shadow_lying, "deck": shadow_deck,
}


def cast(rule, sprite, foot_x):
    """The shadow as (image, offset of its top-left corner from the prop's foot)."""
    mask = sprite[..., 3] > 0
    canvas = Canvas(mask.shape)
    RULES[rule](canvas, mask)
    rows = np.flatnonzero(canvas.cells.any(axis=1))
    columns = np.flatnonzero(canvas.cells.any(axis=0))
    cut = canvas.cells[rows[0] : rows[-1] + 1, columns[0] : columns[-1] + 1]
    image = np.zeros((*cut.shape, 4), np.uint8)
    image[cut > 0, :3] = SHADE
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


def hexes(ramp):
    return [tuple(int(colour[i : i + 2], 16) for i in (0, 2, 4)) for colour in ramp]


def build():
    layout = json.load(open(os.path.join(SOURCE, "atlas.json")))
    people = json.load(open(os.path.join(SOURCE, "villagers.json")))
    sources = {"village": ("N", load("atlas_N.png")), "moor": ("M", load("atlas_M.png"))}
    villagers = load("villagers.png")
    sheet, shade = Shelf(1024), Shelf(1024)
    art = {zone: {} for zone in sources}
    shadows, entries = {}, []

    def add(key, images):
        for zone, image in images.items():
            art[zone][key] = image
        sheet.add(key, images["village"].shape[:2])

    def add_shadow(name, rule, sprite, foot_x):
        placed = []
        for suffix, picture, anchor in (
            ("", sprite, foot_x),
            ("|flip", sprite[:, ::-1], sprite.shape[1] - 1 - foot_x),
        ):
            image, offset = cast(rule, picture, anchor)
            shadows[name + suffix] = image
            shade.add(name + suffix, image.shape[:2])
            placed.append((name + suffix, offset))
        return placed

    for index, (name, (source, rule, options)) in enumerate(PROPS.items()):
        frames = [f"{source}~{i}" for i in range(4) if f"{source}~{i}" in layout] or [source]
        for i, frame in enumerate(frames):
            add(f"{name}~{i}", {zone: cut(image, layout[frame]) for zone, (_, image) in sources.items()})
        sprite = art["village"][f"{name}~0"]
        height, width = sprite.shape[:2]
        if options.get("grass"):
            drawn = layout.get(f"sk|{source}|g")
            index_map = np.zeros((height + 2, width), np.uint8)
            for zone, (letter, image) in sources.items():
                if drawn:
                    skirt = cut(image, drawn)
                    top = height + 2 - skirt.shape[0]
                    for i, colour in enumerate(SOURCE_BLADES[letter]):
                        hit = (skirt[..., 3] > 0) & (skirt[..., :3] == colour).all(axis=-1)
                        index_map[top:][hit] = i + 1
                else:
                    index_map = grow_blades(sprite, index)
                    if zone == "moor":
                        index_map = art["blades"]
                    art["blades"] = index_map
            add(f"{name}|grass", {
                zone: with_blades(art[zone][f"{name}~0"], index_map, hexes(BLADES[zone])) for zone in sources
            })
        foot = (width >> 1, height - 1)
        shadow = add_shadow(name, rule, sprite, foot[0]) if rule != "none" else None
        entries.append((name, len(frames), foot, shadow, options))

    for name, source in VILLAGERS.items():
        sprite = cut(villagers, people[source])
        height, width = sprite.shape[:2]
        waist = round(height * 0.52)
        breath = sprite.copy()
        breath[1:waist] = sprite[: waist - 1]
        breath[0] = 0
        frames = [sprite] if name in STILL else [sprite, breath]
        for i, frame in enumerate(frames):
            add(f"{name}~{i}", {zone: frame for zone in sources})
        shadow = add_shadow(name, "push", sprite, width >> 1)
        options = dict(low=(16, 8), fps=0.9 if len(frames) > 1 else None)
        entries.append((name, len(frames), (width >> 1, height - 1), shadow, options))

    rects, sheet_height = sheet.pack()
    shade_rects, shade_height = shade.pack()
    out = os.path.join(ROOT, "assets", "props")
    os.makedirs(out, exist_ok=True)
    for zone in sources:
        page = np.zeros((sheet_height, sheet.width, 4), np.uint8)
        for key, (x, y, w, h) in rects.items():
            page[y : y + h, x : x + w] = art[zone][key]
        page[page[..., 3] == 0] = 0
        Image.fromarray(page).save(os.path.join(out, f"{zone}.png"), optimize=True)
    page = np.zeros((shade_height, shade.width, 4), np.uint8)
    for key, (x, y, w, h) in shade_rects.items():
        page[y : y + h, x : x + w] = shadows[key]
    Image.fromarray(page).save(os.path.join(out, "shadows.png"), optimize=True)
    write_ron(entries, rects, shade_rects)
    print(f"{len(entries)} props, sheet {sheet.width}x{sheet_height}, shadows {shade.width}x{shade_height}")


def write_ron(entries, rects, shade_rects):
    """One prop per line, leaving out fields at their default."""
    lines = [
        "// Generated by tools/art/pack_props.py: edit the table there, not this file.",
        "// Rects are (x, y, width, height) in the sheets under assets/props; feet are measured",
        "// from the sprite's top-left corner, shadow offsets from the foot, y down.",
        "(",
        "    props: {",
    ]
    for name, count, foot, shadow, options in entries:
        fields = [f"frames: [{', '.join(str(rects[f'{name}~{i}']) for i in range(count))}]"]
        if options.get("grass"):
            fields.append(f"on_grass: {rects[f'{name}|grass']}")
        fields.append(f"foot: {foot}")
        layer = options.get("layer", "stand")
        if layer != "stand":
            fields.append(f"layer: {layer.capitalize()}")
        if options.get("fps") and count > 1:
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
        if shadow:
            for field, (key, offset) in zip(("shadow", "shadow_flipped"), shadow):
                fields.append(f"{field}: (rect: {shade_rects[key]}, offset: {offset})")
        lines.append(f'        "{name}": ({", ".join(fields)}),')
    lines += ["    },", ")", ""]
    with open(os.path.join(ROOT, "assets", "config", "props.ron"), "w") as file:
        file.write("\n".join(lines))


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__.splitlines()[0]).parse_args()
    build()
