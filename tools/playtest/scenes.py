"""Films one scene of a fight at a time in the deployed build, each in its own small meadow.

GFPS=30 python3 tools/playtest/scenes.py SCENE OUT [--look N]

    tend      cuts a warrior down, kneels by him and gives him rest
    rise      cuts a warrior down, steps back, lets him stand up and strike
    moves     thrust out of a dodge, the scythe, and the row of three, in the air and on a warrior
    knees     tends one warrior while another comes, and comes up swinging
    clash     waits for a warrior's chop and swings into it, then gives it back
    bats      fights two bats
    mage      walks up to a fire mage and breaks a cast
    risen     fights a Risen, dodging what is too close
    haul      cuts a warrior down with a Risen near, and lets him haul the body up

`--look` presses L that many times first (what the dead come back with). Frames and marks.json land in
.playtest/OUT; `swings_cut.py` and `film.py` make clips of them. A few minutes each.
"""

import argparse
import subprocess
import sys

import numpy as np

from bot import keys, windup
from game import REPO, health
from swings import begin, finish, foe, frames

ARENAS = {
    "tend": ("Warrior", "(19,11)"),
    "rise": ("Warrior", "(19,11)"),
    "moves": ("Warrior", "(22,11)"),
    "knees": ("Warrior", "(19,11) (24,13)"),
    "clash": ("Warrior", "(19,11)"),
    "bats": ("Bat", "(21,13) (12,13)"),
    "mage": ("FireMage", "(22,12)"),
    "ice": ("IceMage", "(22,12)"),
    "risen": ("Risen", "(20,11)"),
    "haul": ("Warrior", "(19,11) (24,8)Risen"),
}


class Hand:
    """The knight's hands: finds the nearest soldier and does one thing at a time."""

    def __init__(self, game):
        self.game, self.marks = game, {"start": game.n}
        self.away, self.gone = np.array([90.0, 0.0]), 0
        self.click = 0

    def step(self, walk=(), press=False, also=()):
        game = self.game
        game.hold([*walk, *also])
        game.mouse(press)
        game.step()
        seen = foe(game)
        self.gone = 0 if seen is not None else self.gone + 1
        if seen is not None:
            self.away = seen

    @property
    def far(self):
        return max(np.hypot(*self.away), 1.0)

    def aim(self):
        self.game.aim_at(self.away / self.far * 60)

    def wait(self, seconds):
        for _ in range(frames(seconds)):
            self.aim()
            self.step()

    def come(self, near=34, limit=6.0):
        for _ in range(frames(limit)):
            self.aim()
            if self.far <= near:
                return
            self.step(keys(self.away))

    def cut(self):
        """One click, and as long as a blow of the row takes."""
        self.aim()
        for i in range(frames(0.38)):
            self.step(press=i < 3)

    def dodge(self, way):
        for i in range(frames(0.3)):
            self.step(keys(way), also=[" "] if i < 2 else [])

    def hunt(self, seconds=2.5):
        """After one who ran out of sight to drink. Whether he is there."""
        way = keys(self.away)
        for _ in range(frames(seconds)):
            self.step(way)
            if self.gone == 0:
                return True
        return False

    def cut_down(self, limit=30):
        """Until nobody stands there any more."""
        for _ in range(limit):
            if self.gone > frames(0.5):
                if self.far < 80 or not self.hunt():
                    break
            if self.far > 44:
                self.come(limit=1.2)
            self.cut()
        self.marks["fell"] = self.game.n


def tend(hand):
    hand.come()
    hand.cut_down()
    hand.wait(0.9)
    kneel(hand)
    hand.wait(4.5)


def kneel(hand, seconds=2.6, limit=1.6):
    """Walks onto the body and holds interact."""
    game = hand.game
    hand.marks["kneels"] = game.n
    way = hand.away.copy()
    for i in range(frames(seconds)):
        walk = keys(way) if np.hypot(*way) > 16 and i < frames(limit) else ()
        before = way
        if walk:
            way = way - way / np.hypot(*way) * 115 / (frames(1.0))
        del before
        hand.step(walk, also=["e"])


def rise(hand):
    hand.come()
    hand.cut_down()
    away = hand.away.copy()
    for _ in range(frames(0.7)):
        hand.step(keys(-away))
    hand.marks["waits"] = hand.game.n
    full = health(hand.game.im)
    for _ in range(frames(15)):
        hand.aim()
        hand.step()
        if health(hand.game.im) < full - 3:
            break
    hand.marks["struck"] = hand.game.n
    hand.wait(1.6)


def moves(hand):
    game = hand.game
    for way in ((60, 0), (0, 60), (0, -60), (-60, 0)):
        game.aim_at(way)
        hand.step()
        for i in range(frames(1.1)):
            hand.step(keys(np.array(way, float)) if i < frames(0.12) else (),
                      press=frames(0.16) <= i < frames(0.22), also=[" "] if 1 < i < 4 else [])
        for i in range(frames(2.1)):
            hand.step(press=i < frames(1.15))
    hand.marks["fight"] = game.n
    hand.come(near=100)
    for _ in range(3):
        hand.aim()
        away = hand.away.copy()
        for i in range(frames(0.9)):
            hand.step(keys(away) if i < frames(0.12) else (),
                      press=frames(0.16) <= i < frames(0.22), also=[" "] if 1 < i < 4 else [])
        if hand.gone > frames(0.6):
            break
        for _ in range(frames(0.7)):
            hand.aim()
            hand.step(keys(-hand.away))
    hand.come()
    hand.aim()
    for i in range(frames(1.9)):
        hand.step(press=i < frames(1.0))
    hand.cut_down()
    hand.wait(1.0)


def knees(hand):
    hand.come()
    hand.cut_down()
    hand.wait(0.3)
    kneel(hand, 1.1)
    # The other one is there by now.
    for _ in range(frames(2.0)):
        hand.aim()
        if hand.gone == 0 and hand.far < 48:
            break
        hand.step(also=["e"])
    hand.marks["rises"] = hand.game.n
    hand.aim()
    for i in range(frames(0.6)):
        hand.step(press=i < 3)
    hand.cut_down()
    hand.wait(1.5)


def clash(hand):
    game = hand.game
    hand.come(near=46)
    tries = 0
    for _ in range(frames(25)):
        hand.aim()
        badly, _, which = windup(game.im, np.array([320.0, 180.0]))
        if badly < 3000 and which and which[1] == 1 and hand.far < 64:
            tries += 1
            hand.marks[f"meets{tries}"] = game.n
            for _ in range(frames(0.07)):
                hand.step()
            for i in range(frames(0.42)):
                hand.step(press=i < 3)
            for i in range(frames(0.8)):
                hand.aim()
                hand.step(press=i < 3)
            if hand.gone > frames(0.5) or tries > 4:
                break
        way = keys(-hand.away) if hand.far < 30 else keys(hand.away) if hand.far > 58 else ()
        hand.step(way if hand.gone == 0 else ())
    hand.wait(1.0)


def haul(hand):
    hand.come()
    hand.cut_down()
    fallen = hand.away.copy()
    for _ in range(frames(0.9)):
        hand.step(keys(-fallen) if np.hypot(*fallen) > 1 else ())
    hand.marks["waits"] = hand.game.n
    hand.wait(9)


def bats(hand):
    """They are not navy, so he only turns to and fro and swings when hurt or when they are near."""
    game = hand.game
    for turn in range(16):
        side = np.array([[60, 0], [40, -40], [-60, 0], [-40, -40]][turn % 4], float)
        game.aim_at(side)
        for i in range(frames(0.9)):
            hand.step(press=i in (frames(0.5), frames(0.5) + 1))


def mage(hand):
    game = hand.game
    for _ in range(frames(2.2)):
        game.aim_at((60, -10))
        hand.step()
    for i in range(frames(9)):
        game.aim_at((60, -8))
        beat = i % frames(1.0)
        hand.step(("d",) if i < frames(5) else (), press=beat < 3 and i > frames(1.5),
                  also=[" "] if i % frames(1.6) in (4, 5) and i < frames(5) else [])


def risen(hand):
    hand.come(near=70)
    for _ in range(7):
        if hand.gone > frames(0.6):
            break
        full = health(hand.game.im)
        for _ in range(frames(2.6)):
            hand.aim()
            walk = keys(-hand.away) if hand.far < 44 else keys(hand.away) if hand.far > 74 else ()
            hand.step(walk)
            if health(hand.game.im) < full - 3:
                break
        hand.come(near=40, limit=1.2)
        hand.cut()
        hand.cut()
    hand.wait(1.0)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("scene", choices=ARENAS)
    parser.add_argument("out")
    parser.add_argument("--look", type=int, default=0)
    args = parser.parse_args()
    enemy, tiles = ARENAS[args.scene]
    arena = [sys.executable, str(REPO / "tools/playtest/arena.py"), f"arena_{args.out}", tiles]
    subprocess.run([*arena, "--enemy", enemy], check=True, stdout=subprocess.DEVNULL)
    game = begin(f"arena_{args.out}", args.out)
    hand = Hand(game)
    for _ in range(args.look):
        for i in range(4):
            hand.step(also=["l"] if i < 2 else [])
    # "ice" is the same walk up to another mage.
    act = {"ice": mage}.get(args.scene) or globals()[args.scene]
    act(hand)
    hand.marks["end"] = game.n
    finish(game, hand.marks)


if __name__ == "__main__":
    main()
