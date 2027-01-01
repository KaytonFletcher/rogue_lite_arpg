"""Films one scene of a fight at a time in the deployed build, each in its own small meadow.

GFPS=30 python3 tools/playtest/scenes.py SCENE OUT [--look N]

    tend      cuts a warrior down, kneels by him and gives him rest
    rise      cuts a warrior down, steps back, lets him stand up and strike
    moves     thrust out of a dodge, the scythe, and the row of three, in the air and on a warrior
    clash     waits for a warrior's chop and swings into it, then gives it back
    bats      fights a bat: slips past one dive, cuts into the next
    mage      cuts the spells of a fire mage in two, then goes for him; ice the same with frost
    risen     fights a Risen, dodging what is too close
    leavings  wakes the heap of bones, fights it, and lays it to rest

`--look` presses L that many times first (what the dead come back with). Frames and marks.json land in
.playtest/OUT; `swings_cut.py` and `film.py` make clips of them. A few minutes each.
"""

import argparse
import subprocess
import sys

import cv2
import numpy as np

from bot import keys, windup
from game import FPS, REPO, health
from swings import begin, finish, foe, frames

ARENAS = {
    "tend": ("Warrior", "(19,11)"),
    "rise": ("Warrior", "(19,11)"),
    "moves": ("Warrior", "(22,11)"),
    "clash": ("Warrior", "(19,11)"),
    "bats": ("Bat", "(19,9)"),
    "mage": ("FireMage", "(22,12)"),
    "ice": ("IceMage", "(22,12)"),
    "risen": ("Risen", "(20,11)"),
    "leavings": ("Leavings", "(21,11)"),
}


class Hand:
    """The knight's hands: finds the nearest soldier and does one thing at a time."""

    def __init__(self, game):
        self.game, self.marks = game, {"start": game.n}
        self.away, self.gone = np.array([90.0, 0.0]), 0
        # What to look for, if it isn't the navy of a warrior.
        self.tones = ()

    def step(self, walk=(), press=False, also=()):
        game = self.game
        game.hold([*walk, *also])
        game.mouse(press)
        game.step()
        seen = nearest(game, self.tones, 10) if self.tones else foe(game)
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

    def lunge(self):
        """A dodge toward him and the thrust out of it."""
        self.aim()
        way = keys(self.away)
        for i in range(frames(0.75)):
            self.aim()
            self.step(way if i < frames(0.12) or i > frames(0.5) else (),
                      press=frames(0.16) <= i < frames(0.22), also=[" "] if 1 < i < 4 else [])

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
            if self.far > 62:
                self.lunge()
                continue
            if self.far > 44:
                self.come(limit=0.5)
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


# Tones that only they have on them: a bat, a fire mage, an ice mage, and the heart of a fire bolt.
BAT = ("574b4e", "644b3a", "795e7f")
FIRE_MAGE = ("67362b", "472019")
ICE_MAGE = ("486c6e", "2d4953", "142933")
BOLT = ("ffecba", "f8b872")
RISEN = ("1f2646",)
BONES = ("cdc2b8", "8f857d")


def nearest(game, tones, least, beyond=0, widest=640):
    """From the knight to the middle of the nearest patch of `tones` on screen, or None."""
    rgb = [np.array([int(tone[i:i + 2], 16) for i in (4, 2, 0)]) for tone in tones]
    mask = np.zeros(game.im.shape[:2], np.uint8)
    for tone in rgb:
        mask |= (np.abs(game.im.astype(int) - tone).sum(-1) < 12).astype(np.uint8)
    mask[:40, :150] = 0
    mask[325:] = 0
    whole = cv2.morphologyEx(mask, cv2.MORPH_CLOSE, np.ones((7, 7), np.uint8))
    count, _, stats, middles = cv2.connectedComponentsWithStats(whole, 8)
    found = [middles[i] - (320, 180) for i in range(1, count)
             if stats[i][4] >= least and stats[i][2] <= widest]
    found = [at for at in found if np.hypot(*at) > beyond]
    return min(found, key=lambda at: np.hypot(*at), default=None)


def bats(hand):
    """Turns to the nearest, swings when it is near, and slips past every other dive."""
    game, before, dives = hand.game, None, 0
    i = 0
    while i < frames(24):
        bat = nearest(game, BAT, 12, beyond=27)
        if bat is None:
            hand.step()
            i, before = i + 1, None
            continue
        far = np.hypot(*bat)
        game.aim_at(bat / max(far, 1) * 60)
        closing = 0 if before is None else before - far
        before = far
        if far < 120 and closing > 7 * 30 / FPS:
            dives += 1
            hand.marks[f"dive{dives}"] = game.n
            if dives % 3:
                while far > 74 and closing > 0:
                    hand.step()
                    i += 1
                    bat = nearest(game, BAT, 12, beyond=27)
                    closing, far = (0, 0) if bat is None else (far - np.hypot(*bat), np.hypot(*bat))
                way = keys(bat if bat is not None else np.array([1.0, 0.0]))
                for k in range(frames(0.36)):
                    hand.step(way, also=[" "] if k < 2 else [])
                # It flaps on the ground behind him.
                for k in range(frames(1.0)):
                    bat = nearest(game, BAT, 12, beyond=27)
                    if bat is not None:
                        game.aim_at(bat)
                    hand.step(keys(bat) if bat is not None and np.hypot(*bat) > 34 else (),
                              press=k % frames(0.4) == frames(0.1))
                i += frames(1.4)
                before = None
                continue
            while far > 84 and closing > 0:
                hand.step()
                i += 1
                bat = nearest(game, BAT, 12, beyond=27)
                closing, far = (0, 0) if bat is None else (far - np.hypot(*bat), np.hypot(*bat))
            for k in range(frames(0.4)):
                hand.step(press=k < 2)
            i += frames(0.4)
            before = None
            continue
        hand.step(press=far < 46 and i % frames(0.4) == 0)
        i += 1


def mage(hand, tones=FIRE_MAGE, spell=BOLT):
    """Cuts the first spells in two, then goes for him."""
    game, cuts = hand.game, 0
    i = 0
    while i < frames(17):
        at = nearest(game, tones, 60)
        if at is None:
            hand.step(("d",))
            i += 1
            continue
        far = np.hypot(*at)
        game.aim_at(at / max(far, 1) * 60)
        bolt = nearest(game, spell, 14, beyond=42)
        comes = bolt is not None and np.hypot(*(bolt - at)) > 40 and np.dot(bolt, at) > 0
        if comes and np.hypot(*bolt) < 95 and cuts < 4:
            cuts += 1
            hand.marks[f"cut{cuts}"] = game.n
            for k in range(frames(0.5)):
                hand.step(press=k < 2)
            i += frames(0.5)
            continue
        goes = cuts >= 3 or i > frames(8)
        if goes and far > 90 and i % frames(1.0) == 0:
            hand.away = at
            for k in range(frames(0.75)):
                hand.step(keys(at) if k < frames(0.12) else (),
                          press=frames(0.16) <= k < frames(0.22), also=[" "] if 1 < k < 4 else [])
            i += frames(0.75)
            continue
        near = keys(at) if (goes and far > 36) or far > 150 else ()
        hand.step(near, press=goes and far < 50 and i % frames(0.4) == 0)
        i += 1


def ice(hand):
    mage(hand, ICE_MAGE, ("dfe5eb", "b8dacd"))


def risen(hand):
    hand.tones = RISEN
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
        # It has just struck, and takes a while to lift it again.
        hand.lunge()
        for _ in range(3):
            hand.come(near=40, limit=0.6)
            hand.cut()
        for i in range(frames(0.5)):
            hand.step(keys(-hand.away), also=[" "] if i < 2 else [])
    hand.wait(1.0)


def is_heap(game, away):
    """Whether what lies there is flat: no bones as high as its back."""
    x, y = (np.array([320, 180]) + away).astype(int)
    tones = [np.array([int(tone[i:i + 2], 16) for i in (4, 2, 0)]) for tone in BONES]
    part = game.im[max(y - 90, 0):y + 60, max(x - 60, 0):x + 60].astype(int)
    rows = np.flatnonzero(sum(np.abs(part - tone).sum(-1) < 12 for tone in tones).sum(1) > 1)
    return len(rows) > 0 and np.ptp(rows) < 34


def leavings(hand):
    """Wakes it, slips past what it does, strikes while it is busy, and kneels by what is left."""
    game = hand.game
    missing = flat = 0  # frames since it was seen, and for which it has been no more than a heap

    def look():
        nonlocal missing, flat
        seen = nearest(game, BONES, 130, widest=120)      # not the wall of the meadow
        missing = 0 if seen is not None else missing + 1
        hand.away = hand.away if seen is None else seen
        flat = flat + 1 if is_heap(game, hand.away) else 0
        game.aim_at(hand.away / hand.far * 60)

    for _ in range(frames(1.5)):
        hand.step(("d",))
        look()
        if hand.far < 78:
            break
    hand.marks["wakes"] = game.n
    for i in range(frames(2.5)):
        look()
        hand.step(("a",) if i < frames(0.5) else ())
    hand.marks["fights"] = game.n
    for nth in range(40):
        if nth > 2:         # enough seen of what it does: at it
            for i in range(frames(0.4)):
                look()
                hand.step(keys(hand.away) if hand.far > 38 else (), press=hand.far < 66 and i < 3)
            if missing > frames(1.5) or flat > frames(0.7):
                break
            continue
        full = health(game.im)
        # It warns for most of a second; out of its way just before it comes.
        for i in range(frames(1.5)):
            look()
            walk = keys(hand.away) if hand.far > 92 else keys(-hand.away) if hand.far < 58 else ()
            hand.step(walk)
            if health(game.im) < full - 3:
                break
        way = keys(np.array([-hand.away[1], hand.away[0]]))
        for i in range(frames(0.34)):
            hand.step(way, also=[" "] if i < 2 else [])
        for _ in range(3):
            for i in range(frames(0.4)):
                look()
                hand.step(keys(hand.away) if hand.far > 40 else (), press=hand.far < 62 and i < 3)
        if missing > frames(1.5) or flat > frames(0.7):
            break
    hand.marks["fell"] = game.n
    for _ in range(frames(1.5)):
        look()
        hand.step(keys(hand.away) if hand.far > 22 else ())
    hand.marks["kneels"] = game.n
    for _ in range(frames(2.4)):
        hand.step(also=["e"])
    hand.wait(3)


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
    globals()[args.scene](hand)
    hand.marks["end"] = game.n
    finish(game, hand.marks)


if __name__ == "__main__":
    main()
