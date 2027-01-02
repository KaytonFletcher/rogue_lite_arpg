"""The Moor, laid out by rule: rooms to fight in, a road that links them, and everything solid kept between
them. Writes the structure "Moor" into assets/config/map_recipes.ron.

python3 tools/maps/moor.py                    checks the layout and writes it
python3 tools/maps/moor.py --look OUT.png     draws it as well, whole, with the rooms and the enemies marked

- A room (`ROOMS`) is an oval with nothing solid in it. What tells its story stands round it.
- Solid things come in clusters (`CLUSTERS`): inside one they touch, and from one to the next there is room
  for the knight and a warrior side by side (`GAP`). So nobody gets caught between two stumps.
- What doesn't block lies thick at the foot of solid things and at the edges, and thin in the rooms.

All places are in tiles of 32 pixels from the top left corner, y down; `at` may be a fraction of one.
"""
import argparse
import math
import random
import re
from pathlib import Path

import numpy as np
from scipy import ndimage

REPO = Path(__file__).resolve().parents[2]
RECIPES = REPO / "assets/config/map_recipes.ron"
PROPS = REPO / "assets/config/props.ron"
TILE = 32
WIDE, HIGH = 108, 46
GAP = 2.0               # tiles

# name: middle, half width, half height
ROOMS = {
    "yard": ((9, 21), 7.0, 5.0),
    "picket": ((27, 21), 8.0, 5.5),
    "burnt wood": ((44, 18), 8.0, 6.0),
    "kill site": ((54, 30.5), 7.5, 4.2),
    "camp": ((66, 17), 7.5, 5.2),
    "battlefield": ((84, 22), 10.0, 7.0),
    "gate": ((99, 13.2), 5.8, 5.2),
}
ROAD = [(3, 21), (12, 21.5), (20, 20), (28, 21.5), (36, 20), (44, 18.5), (55, 17), (66, 17.5), (76, 19.5),
        (86, 21), (94, 17.5), (100, 12), (100.5, 4)]
TRAIL = [(45, 20), (47.5, 25), (53, 30)]

ENEMIES = [
    ("One picket on the road out of the village.", [("Enemy(Warrior)", (27, 20))]),
    ("Two who look for wood that still burns.", [("Enemy(Warrior)", (42, 17)), ("Enemy(Warrior)", (46, 19))]),
    ("Off the road, by the river: what hunters left to rot.", [("Enemy(Leavings)", (54, 30))]),
    ("The camp, and the mage who keeps the brazier lit.",
     [("Enemy(Warrior)", (63, 15)), ("Enemy(Warrior)", (69, 19)), ("Enemy(FireMage)", (67, 13))]),
    ("The battlefield, where two of the bodies are up again and bats feed on the rest.",
     [("Enemy(Risen)", (81, 20)), ("Enemy(Risen)", (87, 25)), ("Enemy(Bat)", (84, 17)), ("Enemy(Bat)", (90, 21))]),
    ("The last stand, before the gap in the palisade.",
     [("Enemy(Warrior)", (96, 14)), ("Enemy(Warrior)", (102, 15)), ("Enemy(IceMage)", (102, 11)),
      ("Enemy(Risen)", (97, 9.6))]),
]
START, EXIT = (5, 21), (100, 5)

# Clusters that stand between the rooms: where, and of what. Offsets inside them are in pixels.
COPSE = [("oak", 0, 0), ("slim_tree", 52, 12), ("bush_round", -34, 8), ("fern", 24, 14), ("fern", -18, 16),
         ("bush", 76, 14)]
COPSE_TWO = [("pine", 0, 0), ("oak", 44, 10), ("bush_berry", -26, 10), ("fern", 20, 18), ("mushrooms", 74, 16)]
HEDGE = [("thicket", 0, 0), ("bush", 58, 8), ("bush_flower", -56, 8), ("grass_tall", 34, 12), ("grass_tall", -30, 12)]
FELLED = [("stump_big", 0, 0), ("stump", 38, 8), ("log", -46, 6), ("wood_chips", 18, 20), ("twigs", -14, 22),
          ("grass_brown", 58, 12)]
BURNT = [("dead_tree", 0, 0), ("stump_burnt", 26, 10), ("ember_tree", -28, 8), ("bush_burnt", 48, 14),
         ("burnt_sticks", -10, 20), ("ash_heap", 14, 22)]
BURNT_TWO = [("dead_tree", 0, 0), ("dead_tree", 34, 12), ("bush_burnt", -24, 10), ("twigs", 12, 24),
             ("grass_dead", 54, 16)]
ROCKS = [("boulders", 0, 0), ("rock_grey", 48, 10), ("rock_grey", -44, 6), ("grass_dead", 30, 14),
         ("pebbles", -20, 20), ("grass_dead", -58, 10)]
CLUSTERS = [
    # the village's last trees, and the hedge that ends its fields
    (COPSE, (19.5, 10.6)), (COPSE_TWO, (16.5, 31.5)), (COPSE_TWO, (25, 11.4)),
    (HEDGE, (30.8, 12.4)), (COPSE, (28, 31.5)), (FELLED, (34, 27.5)), (FELLED, (36.6, 12.8)),
    # burnt wood
    (BURNT, (41, 9.5)), (BURNT_TWO, (48, 9.2)), (BURNT, (39, 29)), (BURNT_TWO, (42.5, 32.5)), (ROCKS, (53.6, 23.2)),
    (BURNT, (53.6, 10)),
    # round the camp and down to the river
    (ROCKS, (66, 28.5)), (BURNT_TWO, (70, 32.5)), (BURNT, (79.3, 10.6)), (ROCKS, (77.5, 30)),
    # the far side of the battlefield
    (BURNT_TWO, (91, 32.5)), (ROCKS, (97, 27)), (BURNT, (103.5, 23.5)), (BURNT_TWO, (102, 31)), (ROCKS, (105.5, 18.2)),
]

# What each room is about. Pixels from a place in tiles.
SCENES = [
    # A farm at the edge of the village, its back to the wood, its boats at the water.
    ((7, 13.2), [("longhouse", 0, 0), ("log_pile", -126, 6), ("baskets", 112, 4), ("blanket", 60, 24), ("faggot", 86, 14)]),
    ((15.6, 15), [("garden", 0, 0), ("wattle_low", 2, 14), ("herb_stake", 40, -4), ("herb_stake", -38, -2)]),
    ((3.5, 29.4), [("hut", 0, 0), ("baskets_full", 78, 4), ("pots", 74, -16), ("bench", -64, 12), ("hide_frame", 128, 4)]),
    ((11.2, 33.4), [("canoe", 0, 60), ("net", -36, 10), ("fish_rack", 30, 4), ("mooring", 84, 30)]),
    ((16.9, 18.2), [("signpost", 0, 0), ("lantern", 12, 5), ("flowers_yellow", 24, 8), ("grass_green", -14, 4)]),
    ((19.5, 16.4), [("crop", 0, 0), ("crop", 84, 0), ("crop", 0, 46), ("crop_thin", 84, 46)]),
    ((20.5, 26.5), [("crop_thin", 0, 0), ("crop_sparse", 84, 2), ("crop_sparse", 0, 48)]),
    ((21.5, 15.2), [("spring", 0, 0), ("flowers_blue", 34, 8), ("flowers_white", -34, 4)]),
    # The picket's fire, by the road he watches.
    ((26, 14.9), [("cook_fire", 0, 0), ("log", 62, 12), ("faggot", -46, 8)]),
    # Where the Kingdom has cut, and then burnt.
    ((34.4, 16.8), [("cart_broken", 0, 0), ("crate_broken", 40, 8), ("sack", -36, 8)]),
    # Game shot and left: a skull big as a shield, ribs, and the crows that are at it.
    ((54, 27.2), [("old_remains", -70, 20), ("bones", -10, 8), ("bones", 92, 30), ("crow", 20, 26), ("crow", -96, 34),
                  ("arrows", 52, 4), ("bones", -130, 44), ("old_remains", 142, 52), ("scraps", 30, 74)]),
    ((62.6, 32.6), [("chest_shut", 0, 0), ("crate", 26, 4), ("cloth", -24, 12)]),
    ((50, 34.6), [("dock_short", 0, 92), ("barrel", -34, 4), ("crate", 32, 6), ("lantern", 48, 8)]),
    # The camp: tents to the north, a wall of carts and crates to the east, the gate to the west open.
    ((62.4, 11.4), [("tent", 0, 0), ("banner", 60, -8), ("tent", 118, 0), ("brazier", 177, 10), ("ash_heap", 180, 26),
                    ("tent", 236, 0), ("crate_row", 308, 6)]),
    ((58.1, 13.8), [("barricade", 0, 0), ("arrows", 30, 18)]),
    ((59.4, 22.9), [("barricade", 0, 0), ("barricade", 58, 8), ("crates", 114, 10), ("barrel", 150, 12)]),
    ((75.6, 14.7), [("barricade", 0, 0), ("crates", -50, 2), ("barrel", 40, 4)]),
    ((71.4, 24.6), [("cart", 0, 0), ("crate", 36, 6), ("cloth", -36, 14), ("lantern", -52, 2)]),
    # The old spring the war went over, its stones, and the dead in three heaps where they stood together.
    ((85, 13.1), [("well_ring", 0, 0), ("standing_stone", -78, 12), ("standing_stone", 80, 10), ("low_stone", -112, 26),
                  ("standing_stone", 118, 34), ("gravel_heap", 56, 24), ("pebbles", -50, 22)]),
    ((79, 24), [("fallen", 0, 0), ("shield", 30, 10), ("arrows", -24, 14), ("armour", 44, -14)]),
    ((88, 20), [("fallen", 0, 0), ("helm", -28, 10), ("arrows", 34, 2), ("fallen", 50, 22)]),
    ((86, 28.2), [("fallen", 0, 0), ("arrows", -36, 4), ("scraps", 26, 12), ("bones", -66, 12), ("crow", 52, 2)]),
    # The gate.
    ((93, 7.5), [("crates", 0, 0), ("barrel", -36, 2), ("banner", 42, 4), ("brazier", 84, 10)]),
    ((106.2, 11.4), [("barricade", 0, 0), ("barrel", 2, 24), ("arrows", -34, 10), ("brazier", 4, -34)]),
    # Someone came back for the dead, and left a light with them.
    ((79, 24), [("lantern", -14, -8)]),
    ((88, 20), [("lantern", 22, 30)]),
    ((91.8, 12.4), [("barricade", 0, 0), ("gravel_heap", 28, 14)]),
]
# The palisade runs along the wood from the camp to the far corner, and is broken where the way out is.
PALISADE = (58, 106, 7.0, EXIT[0] + 0.5)


def spec(text=PROPS.read_text()):
    """{prop: (solid size or None, is flat)}"""
    out = {}
    for name, body in re.findall(r'\n        "(\w+)": \((.*?)\n        \),', text, re.S):
        solid = re.search(r"solid: \w+\(\((\d+), (\d+)\)\)", body)
        out[name] = tuple(map(int, solid.groups())) if solid else None
    return out


SOLID = spec()


def noise(seed):
    rng = np.random.default_rng(seed)
    knots = rng.uniform(-1, 1, 64)
    return lambda x: float(np.interp(x % 64, range(64), knots))


EDGE, BANK = noise(3), noise(8)


def forest_edge(x):
    """The row the wood in the north reaches down to: farther wherever no room is under it."""
    return 6.3 + 0.8 * EDGE(x / 3)


def bank(x):
    return 36.2 + 1.1 * BANK(x / 6) + 0.5 * BANK(x / 2.2 + 20)


def along(points):
    """Points a tenth of a tile apart on a smooth way through `points`."""
    points = np.array(points, float)
    ends = np.vstack([2 * points[0] - points[1], points, 2 * points[-1] - points[-2]])
    out = []
    for a, b, c_, d in zip(ends, ends[1:], ends[2:], ends[3:]):
        for t in np.linspace(0, 1, 60, endpoint=False):
            out.append(0.5 * (2 * b + (c_ - a) * t + (2 * a - 5 * b + 4 * c_ - d) * t * t
                              + (3 * b - a - 3 * c_ + d) * t ** 3))
    return np.array(out)


WAY, SIDEWAY = along(ROAD), along(TRAIL)


def from_road(x, y):
    return min(np.hypot(*(WAY - (x, y)).T).min() - 1.3, np.hypot(*(SIDEWAY - (x, y)).T).min() - 0.6)


def in_room(x, y, grown=0.0):
    return any(((x - mx) / (w + grown)) ** 2 + ((y - my) / (h + grown)) ** 2 < 1 for (mx, my), w, h in ROOMS.values())


def ash_at(x, y):
    return float(np.clip((x - 33 - 1.5 * EDGE(y / 2 + 9)) / 13, 0, 1))


def tiles():
    rows = []
    for y in range(HIGH):
        row = ""
        for x in range(WIDE):
            mx, my = x + 0.5, y + 0.5
            kind = ","
            far_bank = bank(x + 31) + 6.4
            if my < forest_edge(mx) - 0.5 or y == HIGH - 1:
                kind = "%"
            elif bank(mx) < my < far_bank:
                kind = "~"
            elif from_road(mx, my) < 0:
                kind = "."
            elif ROOMS["camp"][0][0] - 6 < mx < ROOMS["camp"][0][0] + 6.5 and abs(my - 17) < 3.5 - 0.5 * EDGE(mx):
                kind = "."
            elif math.hypot((mx - 9.5) / 6, (my - 20) / 2.8) < 1:
                kind = "."
            elif bank(mx) - 1.1 < my < bank(mx) and 46 < mx < 60:
                kind = "m"
            row += kind
        rows.append(row)
    grid = [list(row) for row in rows]
    for x0, y0, w, h in ((80, 26, 3, 2), (91, 24, 2, 1), (38, 23, 3, 1), (71, 27, 2, 1), (26, 28, 2, 1), (87, 31, 3, 1)):
        for y in range(y0, y0 + h):
            for x in range(x0, x0 + w):
                grid[y][x] = "m"
    for x0, y0, w in ((95, 21, 4), (74, 27, 3)):        # where something has dug
        for y in range(y0, y0 + 2):
            for x in range(x0 + (y - y0), x0 + w):
                grid[y][x] = "o"
    for x in (49, 50):                                   # under the dock
        for y in range(int(bank(50)), 38):
            grid[y][x] = "="
    for x in (100, 101):                                 # the way out
        for y in range(3, 8):
            grid[y][x] = "."
    return ["".join(row) for row in grid]


def layout():
    """[(prop, x, y in pixels, flipped, cluster)]"""
    rng = random.Random(11)
    out = []
    for number, (things, (x, y)) in enumerate([(things, at) for at, things in SCENES] + CLUSTERS):
        for prop, dx, dy in things:
            out.append((prop, round(x * TILE) + dx, round(y * TILE) + dy, False, number))
    number = 100
    first, last, row, gap = PALISADE
    x = first * TILE
    while x < last * TILE:
        broken = abs(x - gap * TILE) < 60
        if not broken:
            out.append(("palisade", x, round(row * TILE), False, number))
        x += 77
    for side in (-1, 1):
        out.append(("gate_broken", round(gap * TILE) + side * 62, round(row * TILE), side > 0, number))
    # The wood: rows of trees, each in the gaps of the one before.
    for depth, (up, step) in enumerate(((0.2, 92), (1.6, 86), (3.1, 82))):
        x = -40 + depth * 41
        while x < WIDE * TILE + 40:
            tile = x / TILE
            y = (min(forest_edge(tile), 6.1) - up) * TILE + rng.randint(-10, 10)
            if not (EXIT[0] - 2.2 < tile < EXIT[0] + 3.2):
                ash = ash_at(tile, 4)
                trees = ("oak", "oak", "pine", "slim_tree", "thicket") if ash < 0.45 else \
                    ("dead_tree", "dead_tree", "ember_tree", "dead_tree", "stump_burnt" if depth == 0 else "dead_tree")
                out.append((rng.choice(trees), x + rng.randint(-14, 14), round(y), rng.random() < 0.5, 101))
            x += step if ash_at(tile, 4) < 0.45 else step * 0.72
            x = round(x)
    # The far bank ends in crowns that reach in from below.
    x = -30
    while x < WIDE * TILE + 40:
        ash = ash_at(x / TILE, 44)
        out.append((rng.choice(("oak", "pine", "slim_tree") if ash < 0.45 else ("dead_tree",)), x,
                    HIGH * TILE + rng.randint(28, 52), rng.random() < 0.5, 102))
        x += rng.randint(44, 74)
    return out


def footprint(prop, x, y):
    wide, deep = SOLID[prop]
    return x - wide / 2, y - deep, x + wide / 2, y


def blocked(props, grown=0.0):
    """Mask of map pixels, a quarter of the size, that solid things, water and wood take up."""
    mask = np.zeros((HIGH * 8, WIDE * 8), bool)
    for y, row in enumerate(tiles()):
        for x, glyph in enumerate(row):
            if glyph in "~%o":
                mask[y * 8:y * 8 + 8, x * 8:x * 8 + 8] = True
    for prop, x, y, *_ in props:
        if SOLID[prop]:
            x0, y0, x1, y1 = footprint(prop, x, y)
            mask[max(round(y0 / 4), 0):max(round(y1 / 4), 0), max(round(x0 / 4), 0):max(round(x1 / 4), 0)] = True
    return mask


def check(props):
    """What breaks the rules at the top of this file."""
    solid = [(p, x, y, n) for p, x, y, _, n in props if SOLID[p]]
    for prop, x, y, _ in solid:
        x0, y0, x1, y1 = footprint(prop, x, y)
        if any(in_room(px / TILE, py / TILE) for px in (x0, x, x1) for py in (y0, y1)):
            yield f"{prop} at {x / TILE:.1f}, {y / TILE:.1f} stands in a room"
        if min(from_road(px / TILE, py / TILE) for px in (x0, x, x1) for py in (y0, y1)) < 0.3:
            yield f"{prop} at {x / TILE:.1f}, {y / TILE:.1f} stands on the road"
    def apart(one, other):
        a, b = footprint(*one[:3]), footprint(*other[:3])
        return math.hypot(max(a[0] - b[2], b[0] - a[2], 0), max(a[1] - b[3], b[1] - a[3], 0)) / TILE

    # Whatever touches is one cluster, and so is everything along one wall.
    joined = {number: number for *_, number in solid}

    def whole(number):
        while joined[number] != number:
            number = joined[number]
        return number
    pairs = [(one, other, apart(one, other)) for i, one in enumerate(solid) for other in solid[i + 1:]]
    for one, other, far in pairs:
        if far <= 0.35 or min(one[3], other[3]) >= 100:
            joined[whole(one[3])] = whole(other[3])
    for one, other, far in pairs:
        if far < GAP and whole(one[3]) != whole(other[3]):
            yield (f"{one[0]} at {one[1] / TILE:.1f}, {one[2] / TILE:.1f} and {other[0]} at {other[1] / TILE:.1f}, "
                   f"{other[2] / TILE:.1f} leave {far:.1f} tiles")
    # From the start, everywhere that matters, by a way this wide.
    wide = ndimage.distance_transform_edt(~blocked(props)) > GAP / 2 * 8
    parts, _ = ndimage.label(wide)
    here = parts[START[1] * 8, START[0] * 8]
    for name, ((x, y), *_) in ROOMS.items():
        if here == 0 or parts[round(y * 8), round(x * 8)] != here:
            yield f"no way {GAP} tiles wide from the start to the {name}"
    for _, group in ENEMIES:
        for who, (x, y) in group:
            if blocked(props)[round((y + 1) * 8), round((x + 0.5) * 8)]:
                yield f"{who} at {x}, {y} stands in something"


GREEN = (("grass_green", 5), ("grass_tall", 4), ("fern", 2), ("flowers_white", 2), ("flowers_yellow", 2),
         ("flowers_blue", 2), ("bush_flower", 1), ("ground_leaf", 2), ("pebble", 1))
DRY = (("grass_brown", 5), ("grass_dry", 4), ("twigs", 2), ("bush_dry", 2), ("pebbles", 1), ("grass_tall", 2))
DEAD = (("grass_dead", 8), ("bush_burnt", 2), ("burnt_sticks", 2), ("bush_dry", 2), ("pebbles", 2), ("twigs", 1))
BY_WATER = (("cattail", 5), ("reeds", 3), ("river_stones", 3))


def cover(props):
    """Grass, flowers and small stones: in tufts, thick at the foot of things and thin where people fight."""
    rng = random.Random(5)
    mask = blocked(props)
    away = ndimage.distance_transform_edt(~mask) / 8
    glyphs = tiles()
    tufts = []
    for _ in range(2600):
        x, y = rng.uniform(0.5, WIDE - 0.5), rng.uniform(5.5, HIGH - 1.5)
        glyph = glyphs[int(y)][int(x)]
        near = away[int(y * 8), int(x * 8)]
        if glyph != "," or near < 0.35:
            continue
        chance = 0.06 if in_room(x, y) else 0.75 * math.exp(-near / 1.6) + 0.09
        if rng.random() > chance or any(math.hypot(x - a, y - b) < 1.15 for a, b in tufts):
            continue
        tufts.append((x, y))
        ash = ash_at(x, y)
        kinds = GREEN if ash < 0.25 else DRY if ash < 0.6 else DEAD
        if y > bank(x) - 1.2 and y < bank(x) + 0.2 and ash < 0.9:
            kinds = BY_WATER
        names, weights = zip(*kinds)
        main = rng.choices(names, weights)[0]
        for i in range(1 if in_room(x, y) else rng.choice((1, 2, 2, 3))):
            prop = main if i < 2 else rng.choices(names, weights)[0]
            yield prop, round(x * TILE) + i * rng.randint(12, 20) - 10, round(y * TILE) + rng.randint(-7, 7), rng.random() < 0.5, 200
    for _ in range(46):
        x, y = rng.uniform(1, WIDE - 1), rng.uniform(37, 42)
        if glyphs[int(y)][int(x)] == "~" and ash_at(x, y) < 0.7:
            yield "lily", round(x * TILE), round(y * TILE), False, 200


def art_at(x):
    ash = ash_at(x / TILE, 20)
    return "Home" if ash < 0.28 else "Faded" if ash < 0.72 else "War"


def recipe(props):
    """The structure as RON."""
    groups = {}
    for prop, x, y, flipped, _ in props:
        groups.setdefault((art_at(x), flipped), {}).setdefault(prop, []).append((x, y))
    out = ['"Moor": (', "    floor: Grass,", "    glyphs: ["]
    out += [f'        "{row}",' for row in tiles()] + ["    ],", "    ash: ["]
    for y in range(HIGH):
        out.append('        "' + "".join(str(round(ash_at(x + 0.5, y + 0.5) * 9)) for x in range(WIDE)) + '",')
    out += ["    ],", "    // Fights grow toward the exit. The groups stand farther apart than anyone sees",
            "    // (`ENEMY_SIGHT_RANGE`, 7.5 tiles), so each is its own fight.", "    spots: [",
            f"        (Exit, {EXIT}),", f"        (PlayerStart, {START}),"]
    for why, group in ENEMIES:
        out.append(f"        // {why}")
        out += [f"        ({who}, ({round(x)}, {round(y)}))," for who, (x, y) in group]
    out += ["    ],", "    props: ["]
    for (art, flipped), feet in sorted(groups.items()):
        out += ["        (", f"            art: {art},"] + (["            flipped: true,"] if flipped else []) + ["            feet: {"]
        for prop, places in sorted(feet.items()):
            out.append(f'                "{prop}": [')
            line = "                   "
            for x, y in sorted(places, key=lambda place: (place[1], place[0])):
                if len(line) > 80:
                    out.append(line)
                    line = "                   "
                line += f" ({x}, {y}),"
            out += [line, "                ],"]
        out += ["            },", "        ),"]
    return "\n".join("        " + line for line in [*out, "    ],", "),"])


def write(props):
    text = RECIPES.read_text()
    start = text.index('        "Moor": (')
    end = text.index("\n        ),", start) + len("\n        ),")
    text = text[:start] + recipe(props) + text[end:]
    text = re.sub(r'(name: "Moor",.*?size_x_range: )\(\d+, \d+\)(,\s+size_y_range: )\(\d+, \d+\)',
                  rf"\g<1>({WIDE}, {WIDE})\g<2>({HIGH}, {HIGH})", text, count=1, flags=re.S)
    RECIPES.write_text(text)


def look(props, path, marks=True):
    from PIL import Image, ImageDraw
    sheets = {name: Image.open(REPO / f"assets/props/{name}.png").convert("RGBA")
              for name in ("home", "faded", "war", "shadows")}
    text = PROPS.read_text()
    looks = {}
    for name, body in re.findall(r'\n        "(\w+)": \((.*?)\n        \),', text, re.S):
        war = re.search(r"war: \((.*)", body)
        for art, part in (("home", body), ("war", war.group(1) if war else body)):
            rect = tuple(map(int, re.search(r"frames: \[\((\d+), (\d+), (\d+), (\d+)\)", part).groups()))
            foot = tuple(map(int, re.search(r"foot: \((\d+), (\d+)\)", part).groups()))
            shade = re.search(r"shadow: \(rect: \((\d+), (\d+), (\d+), (\d+)\), offset: \((-?\d+), (-?\d+)\)", part)
            looks[name, art] = rect, foot, shade and tuple(map(int, shade.groups()))
    ground = {zone: {glyph: np.array(Image.open(REPO / f"assets/tilesets/ground/{zone}/{fill}.png").convert("RGB"))
                     for glyph, fill in ((",", "grass"), (".", "dirt"), ("~", "water1"), ("m", "mud"), ("o", "pit"),
                                         ("%", "grass"), ("=", "silt"))} for zone in ("moor", "ash")}
    out = np.zeros((HIGH * TILE, WIDE * TILE, 3), np.uint8)
    for y, row in enumerate(tiles()):
        for x, glyph in enumerate(row):
            zone = "ash" if ash_at(x, y) > 0.5 else "moor"
            fill = ground[zone][glyph]
            ys, xs = np.ix_(np.arange(y * 32, y * 32 + 32) % fill.shape[0], np.arange(x * 32, x * 32 + 32) % fill.shape[1])
            out[y * 32:y * 32 + 32, x * 32:x * 32 + 32] = fill[ys, xs]
    board = Image.fromarray(out).convert("RGBA")
    for shadows in (True, False):
        for prop, x, y, flipped, _ in sorted(props, key=lambda prop: prop[2]):
            art = art_at(x).lower()
            rect, foot, shade = looks[prop, "war" if art == "war" else "home"]
            if shadows:
                if shade:
                    sx, sy, w, h, ox, oy = shade
                    board.alpha_composite(sheets["shadows"].crop((sx, sy, sx + w, sy + h)),
                                          (max(x + ox, 0), max(y + oy, 0))) if x + ox + w < board.width and y + oy + h < board.height else None
                continue
            px = sheets[art].crop((rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]))
            left = x - foot[0] if not flipped else x - (rect[2] - 1 - foot[0])
            px = px.transpose(Image.FLIP_LEFT_RIGHT) if flipped else px
            whole = Image.new("RGBA", board.size) if left < 0 or y < foot[1] else None
            if whole:
                whole.paste(px, (left, y - foot[1]))
                board = Image.alpha_composite(board, whole)
            else:
                board.alpha_composite(px, (left, y - foot[1]))
    if marks:
        pen = ImageDraw.Draw(board)
        for (x, y), w, h in ROOMS.values():
            pen.ellipse([(x - w) * 32, (y - h) * 32, (x + w) * 32, (y + h) * 32], outline=(255, 240, 120, 255), width=3)
        for _, group in ENEMIES:
            for who, (x, y) in group:
                tone = {"W": (70, 90, 220), "R": (20, 20, 20), "B": (120, 70, 40), "F": (230, 120, 40), "I": (120, 200, 220),
                        "L": (230, 220, 200)}[who[6]]
                pen.ellipse([x * 32 + 2, y * 32, x * 32 + 30, y * 32 + 28], fill=(*tone, 255), outline=(255, 255, 255, 255), width=2)
        for (x, y), tone in ((START, (80, 220, 90)), (EXIT, (240, 220, 60))):
            pen.rectangle([x * 32, y * 32, x * 32 + 32, y * 32 + 32], fill=(*tone, 255))
        pen.rectangle([20 * 32, 16 * 32, 20 * 32 + 640, 16 * 32 + 360], outline=(255, 255, 255, 255), width=3)
    board.convert("RGB").save(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--look")
    parser.add_argument("--plain", action="store_true", help="without the marks")
    args = parser.parse_args()
    props = layout()
    broken = list(check(props))
    props += cover(props)
    if args.look:
        look(props, args.look, not args.plain)
    for line in broken:
        print("BROKEN", line)
    if broken:
        raise SystemExit(f"{len(broken)} broken; nothing written")
    write(props)
    print(f"{len(props)} props, all rules hold")


if __name__ == "__main__":
    main()
