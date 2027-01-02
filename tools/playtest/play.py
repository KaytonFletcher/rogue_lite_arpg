"""Plays the game and keeps every frame.

python3 tools/playtest/play.py duel BUILD OUT [--dodge mix] [--react 0.17] [--seconds 16]
    Fights in a meadow made by arena.py. `--dodge` through, side, back, mix or none: what to do
    `--react` seconds after a warrior starts to raise its blade. Prints every tell, dodge and hurt.
python3 tools/playtest/play.py moor OUT
    Walks and fights over the whole Moor. Takes a quarter of an hour; run it in the background.

Frames go to .playtest/OUT as 00000.png and on. Then look at them with film.py.
"""

import argparse

import numpy as np

from bot import Bot, T, keys, navy_at, windup
from game import FPS, Game, Map, health, reticle

WAY = [
    (12, 21.5),
    (20, 20.5),
    (27, 21),
    (36, 20.5),
    (44, 18.5),
    (47, 24),
    (53, 30),
    (47, 24),
    (55, 17.5),
    (66, 17),
    (76, 19.5),
    (84, 21.5),
    (88, 21),
    (94, 18),
    (99, 13),
    (100.5, 9),
    (100.5, 5.5),
]


def duel(args):
    g = Game(args.build, args.out)
    g.play()
    rest = 0
    swing = 0
    flip = 1
    plan = None
    last = health(g.im)
    n0 = g.n
    hits = dodges = 0
    me = np.array([320.0, 180.0])
    after = 0
    way = np.zeros(2)
    order = ["through", "side", "back", "side"]
    turn = 0
    react = max(round(args.react * FPS), 1)
    while g.n - n0 < args.seconds * FPS:
        pos, sc = reticle(g.im)
        if sc < 1500:
            me = pos - g.aim
        h = health(g.im)
        if h < last - 1:
            hits += 1
            print("HURT", g.n, last, "->", h)
        last = h
        foes = navy_at(g.im, me)
        v = foes[0] - me if foes else None
        press = False
        click = False
        ks = ()
        if plan is None and rest <= 0:
            s, p, w = windup(g.im, me)
            if s < 900 and np.hypot(*(p - me)) < 80:
                plan = [react, p - me, w, order[turn % 4] if args.dodge == "mix" else args.dodge]
                print("tell", g.n, "at", (p - me).round().tolist(), w, int(s))
        if plan:
            plan[0] -= 1
            to = plan[1] / max(np.hypot(*plan[1]), 1)
            ks = ()
            if plan[0] <= 0:
                m = plan[3]
                flip = -flip
                way = {
                    "through": to,
                    "back": -to,
                    "side": np.array([-to[1], to[0]]) * flip,
                    "none": to * 0,
                }[m]
                if m != "none":
                    press = True
                    dodges += 1
                    print("dodge", g.n, m)
                turn += 1
                plan = None
                rest = 18 * FPS // 30
                after = 9 * FPS // 30
        elif after > 0:
            after -= 1
            ks = keys(way) if way.any() and after > 3 * FPS // 30 else ()
        elif v is not None:
            d = np.hypot(*v)
            if swing > 0:
                swing -= 1
            if d > 46:
                ks = keys(v)
            elif swing <= 0 and rest > -8:
                click = True
                swing = 13 * FPS // 30
        rest -= 1
        if v is not None:
            a = v / max(np.hypot(*v), 1) * 60
            g.aim_at(g.aim + (a - g.aim) * 0.45 if np.hypot(*(a - g.aim)) < 140 else a)
        g.hold(keys(way) if press else ks)
        if press:
            g.p.keyboard.down(" ")
        g.mouse(click or swing > 10 * FPS // 30)
        g.step()
        if press:
            g.p.keyboard.up(" ")
    print("frames", g.n, "hurt", hits, "times, dodged", dodges, "times, health", last)
    g.b.close()


def moor(args):
    g = Game("M", args.out)
    g.play()
    bot = Bot(g, Map("Moor"), T(5, 21))
    for c, r in WAY:
        there = bot.walk(T(c, r), limit=1500)
        print(
            "->",
            (c, r),
            there,
            "frame",
            g.n,
            "health",
            bot.hp,
            "dodges",
            len(bot.dodges),
            flush=True,
        )
        if not there and bot.lost > 5:  # dead, or the map is over
            break
    print("dodged at frames", bot.dodges)
    g.b.close()


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ways = parser.add_subparsers(required=True)
    one = ways.add_parser("duel")
    one.add_argument("build")
    one.add_argument("out")
    one.add_argument("--dodge", default="mix", choices=["through", "side", "back", "mix", "none"])
    one.add_argument("--react", type=float, default=0.17)
    one.add_argument("--seconds", type=float, default=16)
    one.set_defaults(run=duel)
    all_of_it = ways.add_parser("moor")
    all_of_it.add_argument("out")
    all_of_it.set_defaults(run=moor)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
