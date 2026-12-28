"""Films one sword look: swings in the air in all four directions, then a warrior from each side, who
strikes first and is then cut down.

GFPS=60 python3 tools/playtest/looks.py LOOK OUT [--only air,east]

LOOK is its number in SwordLook::ALL (src/combat/looks.rs), 0 for the one it starts with. Each part lands in
.playtest/OUT_<part>, with marks.json: the frames at which a blow was dealt and taken.
"""

import argparse
import json
import subprocess
import sys

import numpy as np

from bot import keys, navy_at
from game import FPS, REPO, Game, health, navy, reticle

# The tile the warrior starts on, counted up from the lower edge, and the side he fights from. He looks
# down at first: for the two sides he starts where he sees the knight, who then draws him across.
SIDES = {
    "south": ("(16,7)", (0, 60)),
    "east": ("(17,14)", (60, 0)),
    "north": ("(16,15)", (0, -60)),
    "west": ("(15,14)", (-60, 0)),
}


def frames(seconds):
    return round(seconds * FPS)


class Watched(Game):
    """Notes where the knight is on every frame, for the camera of the finished clip."""

    def __init__(self, build, out):
        super().__init__(build, out)
        self.path = []

    def step(self, save=True):
        image = super().step(save)
        if save:
            place, score = reticle(image)
            last = self.path[-1] if self.path else [320, 180]
            here = (place - self.aim).round(1).tolist()
            is_near = np.hypot(*np.subtract(here, last)) < 40 or not self.path
            self.path.append(here if score < 1500 and is_near else last)
        return image


def begin(build, out, look):
    game = Watched(build, out)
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


def foe(game):
    """Where the nearest warrior is, from the knight, who stands in the middle of the picture."""
    place, score = reticle(game.im)
    me = place - game.aim if score < 1500 else np.array([320.0, 180.0])
    for place in navy_at(game.im, me):
        if np.hypot(*(place - me)) < 170 and is_standing(game.im, place):
            return place - me
    return None


def is_standing(image, place):
    """Whether the blue at `place` is taller than wide, as on anyone alive."""
    x, y = place.astype(int)
    left, top = max(x - 30, 0), max(y - 30, 0)
    ys, xs = np.nonzero(navy(image[top : y + 30, left : x + 30]))
    return len(ys) > 0 and xs.std() < ys.std() * 1.6


def fight(args, side):
    """Wakes the warrior with a blow, or draws him to one side, stands still for one of his, then cuts
    him down."""
    _, aim = SIDES[side]
    game = begin(f"arena_{side}", f"{args.out}_{side}", args.look)
    game.aim_at(aim)
    for _ in range(3):
        game.step()
    marks = {"start": game.n}
    full = health(game.im)
    stage, wait, click, gone, away = "wake", 0, 0, 0, None
    if side in ("east", "west"):
        stage = "draw"
    while game.n < frames(14):
        seen = foe(game)
        gone = 0 if seen is not None else gone + 1
        # A flash or blood can hide him for a moment.
        away = seen if seen is not None or gone > frames(0.6) else away
        far = np.hypot(*away) if away is not None else 999
        walk = ()
        if stage == "done":
            wait -= 1
            if wait <= 0:
                break
        elif stage == "draw":
            # Away to the other side, level with him.
            game.aim_at(aim)
            level = away is not None and abs(away[1] + 4) < 7
            is_beside = away is not None and away[0] * aim[0] > 45 * 60
            up = 0 if level or away is None else np.sign(away[1])
            walk = keys(np.array([0 if is_beside and not level else -np.sign(aim[0]), up]))
            if level and is_beside or game.n > frames(4):
                stage, wait = "stand", frames(4)
        elif stage == "back":
            # Room for him to come at the knight and swing: pressed together he only shoves.
            game.aim_at(away / max(far, 1) * 60 if away is not None else aim)
            walk = keys(-np.array(aim)) if game.n > marks["first"] + frames(0.5) else ()
            if far > 66 or game.n > marks["first"] + frames(1.6):
                stage, wait = "stand", frames(4)
        elif far < 160:
            game.aim_at(away / max(far, 1) * 60)
            across = 1 if side in ("east", "west") else 0
            is_level = abs(away[across] + (4 if across else 0)) < 8
            waited = game.n - marks.get("answer", game.n)
            if stage == "answer" and not is_level and "first_answer" not in marks and waited < FPS:
                walk = keys(away * [1 - across, across])
            elif far > (44 if stage != "stand" else 90):
                walk = keys(away)
            elif stage == "wake" and click <= 0:
                click, stage = frames(0.5), "back"
                marks["first"] = game.n
            elif stage == "answer" and click <= 0:
                click = frames(0.4)
                marks.setdefault("first_answer", game.n)
        elif stage == "wake":
            walk = keys(np.array(aim))
        elif stage == "answer":
            stage, wait = "done", frames(0.4)
        if "answer" in marks and game.n > marks["answer"] + frames(4.5):
            break
        if stage == "stand":
            wait -= 1
            if health(game.im) < full - 3:
                marks.setdefault("taken", game.n)
                wait = min(wait, frames(0.45))
                full = 0
            if wait <= 0:
                stage = "answer"
                marks["answer"] = game.n
        click -= 1
        game.hold(walk)
        game.mouse(click > frames(0.4) - 4 and stage == "answer" or click > frames(0.5) - 4)
        game.step()
    marks.setdefault("first", marks.get("first_answer", game.n))
    marks["end"] = game.n
    finish(game, marks)


def finish(game, marks):
    marks["path"] = game.path
    (game.out / "marks.json").write_text(json.dumps(marks))
    print(game.out.name, {k: v for k, v in marks.items() if k != "path"}, flush=True)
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
