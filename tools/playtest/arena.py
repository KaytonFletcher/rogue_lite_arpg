"""Copies of the deployed build that start somewhere else, without compiling anything.

python3 tools/playtest/arena.py NAME --moor             starts on the Moor
python3 tools/playtest/arena.py NAME --moor --start "(66,17)"   at a tile of it, here the camp
python3 tools/playtest/arena.py NAME "(20,11) (14,6)"   a small meadow with a warrior at each tile
                                                        (the knight stands at 16,11 of 34 by 24)
python3 tools/playtest/arena.py NAME "(20,11)" --enemy Risen

`--hour 22` begins at that hour of the day, `--haste 40` makes the days go by that much faster, and `--watched` has the game write down where everyone is,
for a bot that plays in the dark (`game.py`: `Game.state`).

The map recipes lie in the wasm as text, so the hub's is overwritten with another of the same length, and
so are the settings of a playtest.
"""

import argparse
import re
import shutil

from game import REPO, WORK

ASSETS = REPO / "assets/config"

MOOR = (
    'hub:(name:"HubTown",zone:Moor,next:"Moor",size_x_range:(108,108),size_y_range:(46,46),'
    'floor:Grass,structures:[(kind:Structure("Moor"),at:Center)],start_clearance:8,presets:[],'
    "spawns:[]),"
)
MEADOW = (
    'hub:(name:"HubTown",zone:Moor,next:"Moor",size_x_range:(34,34),size_y_range:(24,24),'
    "floor:Grass,structures:[],start_clearance:3,presets:[],spawns:["
    "(what:PlayerStart,at:MapMin((16,11))),(what:Exit,at:MapMin((32,22))),%s],),"
)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("name")
    parser.add_argument("tiles", nargs="?", default="(20,11)")
    parser.add_argument("--enemy", default="Warrior")
    parser.add_argument("--moor", action="store_true")
    parser.add_argument("--start", help="tile of the Moor to start at")
    parser.add_argument("--hour", type=float)
    parser.add_argument("--haste", type=float, default=1)
    parser.add_argument("--watched", action="store_true")
    parser.add_argument("--build", default="V", help="folder in .playtest to copy")
    args = parser.parse_args()
    shutil.rmtree(WORK / args.name, ignore_errors=True)
    shutil.copytree(WORK / args.build, WORK / args.name)
    wasm = next((WORK / args.name / "build").glob("*_bg.wasm"))
    code = wasm.read_bytes()
    start = code.find(b'    hub: (\n        name: "HubTown"')
    end = code.find(b"    dungeons: [", start)
    spawns = ",".join(
        f"(what:Enemy({kind or args.enemy}),at:MapMin({tile}))"
        for tile, kind in re.findall(r"(\(\d+,\s*\d+\))(\w*)", args.tiles)
    )
    recipe = MOOR if args.moor else MEADOW % spawns
    recipe = recipe.encode()
    if start < 0 or len(recipe) > end - start:
        raise SystemExit(
            "the hub's recipe isn't where it was, or is too short: see "
            "assets/config/map_recipes.ron"
        )
    code = code[:start] + recipe.ljust(end - start) + code[end:]
    if args.start:
        # Enemies may be near it, which the recipes wouldn't allow.
        code = re.sub(rb"start_clearance:( ?)\d\b", rb"start_clearance:\g<1>0", code)
        moor = code.index(b'"Moor": (')
        place = re.compile(rb"\(PlayerStart, (\(\d+, \d+\))\)").search(code, moor)
        wanted = args.start.replace(" ", "").encode()
        first, last = place.span(1)
        if len(wanted) > last - first:
            raise SystemExit(f"--start has to be as short as {place[1].decode()}, without its space")
        code = code[:first] + wanted.ljust(last - first) + code[last:]
    settings = (ASSETS / "playtest.ron").read_bytes()
    wanted = "(watched: %s, hour: %s, haste: %g)" % (
        str(args.watched).lower(),
        "None" if args.hour is None else f"Some({args.hour:.2f})",
        args.haste,
    )
    if code.count(settings) != 1:
        raise SystemExit("the settings of a playtest aren't in this build as they are in assets/config")
    code = code.replace(settings, wanted.encode().ljust(len(settings)))
    wasm.write_bytes(code)
    print(WORK / args.name)


if __name__ == "__main__":
    main()
