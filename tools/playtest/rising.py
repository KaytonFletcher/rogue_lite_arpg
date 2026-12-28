"""Films a warrior who comes back: the knight cuts him down, steps away, waits until he stands up as a
Risen, takes one blow from him to show it, and fights him.

GFPS=60 python3 tools/playtest/rising.py OUT

Frames and marks.json (when he fell, rose, hit and was put down) land in .playtest/OUT. Takes about
ten minutes: run it in the background.
"""

import argparse
import subprocess
import sys

import numpy as np

from bot import keys
from game import REPO, health
from swings import begin, finish, foe, frames


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("out")
    args = parser.parse_args()
    arena = [sys.executable, str(REPO / "tools/playtest/arena.py"), "arena_rise", "(19,11)"]
    subprocess.run(arena, check=True, stdout=subprocess.DEVNULL)
    game = begin("arena_rise", args.out)
    marks, stage = {"start": game.n}, "cut"
    away, gone, click, strikes, back = np.array([90.0, 0.0]), 0, 0, 0, 0
    full, waited = health(game.im), 0
    while game.n < frames(60):
        seen = foe(game)
        gone = 0 if seen is not None else gone + 1
        away = seen if seen is not None else away
        far = max(np.hypot(*away), 1)
        # A flash or blood can hide him for a moment.
        is_there = gone < frames(0.3)
        walk, clicks = (), False
        click, back, waited = click - 1, back - 1, waited + 1
        if stage in ("cut", "fight"):
            game.aim_at(away / far * 60)
            if gone > frames(0.7) and strikes:
                stage = "watch" if stage == "cut" else "done"
                marks["fell" if stage == "watch" else "down"] = game.n - gone
                waited = 0
            elif back > 0:
                walk = keys(-away)
            elif is_there and far > (30 if stage == "cut" else 42):
                walk = keys(away)
            if back <= 0 and is_there and far < 46 and click <= 0:
                clicks, click, strikes = True, frames(0.4), strikes + 1
                # Out of his reach again after every third.
                if stage == "fight" and strikes % 3 == 0:
                    back, click = frames(1.5), frames(1.9)
        elif stage == "watch":
            walk = keys(-away) if waited < frames(0.55) else ()
            game.aim_at(away / far * 60)
            if seen is not None and waited > frames(5):
                stage, strikes, waited = "stand", 0, 0
                marks["rose"], full = game.n, health(game.im)
        elif stage == "stand":
            game.aim_at(away / far * 60)
            if health(game.im) < full - 3:
                marks["taken"] = game.n
                stage, back = "fight", frames(0.4)
            elif waited > frames(9):
                stage = "fight"
        if stage == "done" and gone > frames(2.2):
            break
        # A click must not carry over the frame he stops in.
        game.hold(walk)
        game.mouse(clicks or click > frames(0.4) - 4 and stage in ("cut", "fight") and back <= 0)
        game.step()
    marks["end"] = game.n
    finish(game, marks)


if __name__ == "__main__":
    main()
