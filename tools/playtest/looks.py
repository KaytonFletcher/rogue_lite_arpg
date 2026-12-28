"""Films one sword look: swings in the air in all four directions, then a warrior from each side, who
strikes first and is then cut down.

GFPS=60 python3 tools/playtest/looks.py LOOK OUT [--only air,east]

LOOK is its number in SwordLook::ALL (src/combat/looks.rs), 0 for the plain one. Each part lands in
.playtest/OUT_<part>, with marks.json: the frames at which a blow was dealt and taken.
"""

import argparse
import json
import subprocess
import sys

from game import FPS, REPO, Game, health

# Where the warrior comes from, and which way that is on screen.
SIDES = {
    "south": ("(16,15)", (0, 60)),
    "east": ("(20,11)", (60, 0)),
    "north": ("(16,7)", (0, -60)),
    "west": ("(12,11)", (-60, 0)),
}


def frames(seconds):
    return round(seconds * FPS)


def begin(build, out, look):
    game = Game(build, out)
    game.play()
    for _ in range(look):
        game.p.keyboard.down("l")
        game.step()
        game.p.keyboard.up("l")
        game.step()
    return game


def combo(game, blows, pause=0.0):
    """As many clicks as `blows`, each as early as it counts."""
    for _ in range(blows):
        for i in range(frames(0.4)):
            game.mouse(i < 3)
            game.step()
    for _ in range(frames(pause)):
        game.step()


def air(args):
    game = begin("arena_air", f"{args.out}_air", args.look)
    marks = {}
    for side, (_, aim) in SIDES.items():
        game.aim_at(aim)
        for _ in range(frames(0.35)):
            game.step()
        marks[side] = game.n
        combo(game, 3, 0.45)
    marks["end"] = game.n
    finish(game, marks)


def fight(args, side):
    _, aim = SIDES[side]
    game = begin(f"arena_{side}", f"{args.out}_{side}", args.look)
    game.aim_at(aim)
    marks = {"start": game.n}
    full = health(game.im)
    for _ in range(frames(5)):
        game.step()
        if health(game.im) < full - 3:
            marks["taken"] = game.n
            break
    for _ in range(frames(0.45)):
        game.step()
    marks["answer"] = game.n
    combo(game, 6, 0.8)
    marks["end"] = game.n
    finish(game, marks)


def finish(game, marks):
    (game.out / "marks.json").write_text(json.dumps(marks))
    print(game.out.name, marks, flush=True)
    game.b.close()
    game.pw.stop()


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("look", type=int)
    parser.add_argument("out")
    parser.add_argument("--only", default="air,south,east,north,west")
    args = parser.parse_args()
    for part in args.only.split(","):
        tiles = SIDES[part][0] if part in SIDES else ""
        arena = [sys.executable, str(REPO / "tools/playtest/arena.py"), f"arena_{part}", tiles]
        subprocess.run(arena, check=True, stdout=subprocess.DEVNULL)
        if part == "air":
            air(args)
        else:
            fight(args, part)


if __name__ == "__main__":
    main()
