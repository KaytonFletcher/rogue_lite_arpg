"""What the game's source says about blows, so that the art can be held against it: src/tuning.rs, the
rows in src/character/animation.rs and the layouts in src/configuration/assets.rs."""
import functools
import re
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
FACINGS = ["south", "east", "north", "west"]


def source(name):
    return (REPO / "src" / name).read_text()


def block(text, start):
    """From the brace at or after `start` to the one that closes it."""
    first = text.index("{", start)
    depth = 0
    for i in range(first, len(text)):
        depth += (text[i] == "{") - (text[i] == "}")
        if depth == 0:
            return text[first + 1:i]
    raise ValueError("a brace is never closed")


@functools.cache
def spec(name):
    """The fields of a SwingSpec that concern its drawing, with those it takes over from another."""
    text = source("tuning.rs")
    body = block(text, text.index("=", text.index(f"{name}: SwingSpec")))
    other = re.search(r"^    \.\.(\w+),?$", body, re.M)
    out = dict(spec(other.group(1))) if other else {}

    def numbers(pattern):
        found = re.search(pattern, body, re.S)
        return found and [float(n) for n in re.findall(r"[\d.]+", found.group(1))]
    for field in ("commit", "move_cancel", "chain", "reach", "half_angle", "row_grace"):
        if value := numbers(rf"\n    {field}: ([\d.]+)"):
            out[field] = value[0]
    if row := re.search(r"\n    in_a_row: (true|false)", body):
        out["in_a_row"] = row.group(1) == "true"
    if frames := re.search(r"\n    frames: &\[(.*?)\]", body, re.S):
        every = re.fullmatch(r"([\d.]+); (\d+)", frames.group(1))
        out["frames"] = ([float(every.group(1))] * int(every.group(2)) if every
                         else [float(n) for n in re.findall(r"[\d.]+", frames.group(1))])
    if strike := re.search(r"\n    strike: \[(.*?)\]", body, re.S):
        pairs = [tuple(map(int, pair)) for pair in re.findall(r"\((\d+), (\d+)\)", strike.group(1))]
        out["strike"] = pairs * (4 // len(pairs))
    return out


def string(name):
    """The names of the specs in a weapon's list of blows."""
    found = re.search(rf"{name}: \[SwingSpec; \d+\] =\s*\[(.*?)\];", source("tuning.rs"), re.S)
    return re.findall(r"\w+", found.group(1))


def smear_row(name):
    """Which blow in assets/vfx/swings.png is a fighter's first."""
    return int(re.search(rf"const {name.upper()}_SMEARS: usize = (\d+);",
                         source("character/animation.rs")).group(1))


def layout(field):
    """(cell, columns, rows) of a sheet in assets.rs."""
    found = re.search(r"tile_size_x = (\d+), tile_size_y = \d+, columns = (\d+), rows = (\d+)\)\)\]"
                      rf"\s+pub {field}:", source("configuration/assets.rs"))
    return tuple(map(int, found.groups()))
