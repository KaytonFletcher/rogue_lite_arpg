"""Copies of the deployed build that start somewhere else, without compiling anything.

python3 tools/playtest/arena.py NAME --moor             starts on the Moor
python3 tools/playtest/arena.py NAME "(20,11) (14,6)"   a small meadow with a warrior at each tile
                                                        (the knight stands at 16,11 of 34 by 24)
python3 tools/playtest/arena.py NAME "(20,11)" --enemy Risen

The map recipes lie in the wasm as text, so the hub's is overwritten with another of the same length.
"""

import argparse
import re
import shutil

from game import WORK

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
    args = parser.parse_args()
    shutil.rmtree(WORK / args.name, ignore_errors=True)
    shutil.copytree(WORK / "V", WORK / args.name)
    wasm = next((WORK / args.name / "build").glob("*_bg.wasm"))
    code = wasm.read_bytes()
    start = code.find(b'    hub: (\n        name: "HubTown"')
    end = code.find(b"    dungeons: [", start)
    spawns = ",".join(
        f"(what:Enemy({kind or args.enemy}),at:MapMin({tile}))"
        for tile, kind in re.findall(r"(\(\d+,\s*\d+\))(\w*)", args.tiles)
    )
    recipe = (MOOR if args.moor else MEADOW % spawns).encode()
    if start < 0 or len(recipe) > end - start:
        raise SystemExit(
            "the hub's recipe isn't where it was, or is too short: see "
            "assets/config/map_recipes.ron"
        )
    wasm.write_bytes(code[:start] + recipe.ljust(end - start) + code[end:])
    print(WORK / args.name)


if __name__ == "__main__":
    main()
