"""Plays the whole Moor as a careful player would, from the yard to the gate: fights everyone, dodges blades
that are about to come down, cuts spells, lays the dead to rest, and drinks when it has to.

python3 tools/playtest/arena.py H --moor --watched --hour 13
python3 tools/playtest/hero.py H OUT [--blind] [--seed 3] [--seconds 600]

Unlike `bot.py` it doesn't look at the picture. The game tells it where everyone is, so it can play at night.
`--blind` keeps no pictures, to try the player out. Frames go to .playtest/OUT, and what happened to
events.json there. A minute of play takes about ten.
"""

import argparse
import json
import math
import random

import numpy as np

from bot import T, keys
from game import CLICK, FPS, Game, Map

FEET = np.array([0.0, 24.0])
# Rooms in the order of a walk, and how near a fight has to be to belong to one.
ROOMS = [(13, 21), (27, 20.5), (44, 18.5), (53, 29), (47, 23), (56, 17), (66, 17), (76, 19.5), (84, 21.5), (92, 18.5), (99, 13)]
GATE = (100.5, 4.5)
SEES = 300
# From the middle of one to the middle of the other, where a cut of the knight lands.
CUTS = {"Warrior": 46, "Risen": 46, "Leavings": 56, "FireMage": 46, "IceMage": 46, "Bat": 40}
# How much farther than its reach a blow is feared, and from which share of the wind-up on.
FEAR = 26
LATE = {"Warrior": 0.74, "Risen": 0.86, "Leavings": 0.84, "Bat": 0.5}
HURT = 45
DYING = 26
# The page while nobody looks.
SMALL = {"width": 160, "height": 90}


def size(v):
    return max(float(np.hypot(*v)), 1e-6)


class Foe:
    def __init__(self, row, me):
        self.kind, x, y, self.health, self.blow, self.reach, self.is_down = row[0], *row[1]
        self.at = np.array([x, y])
        self.away = self.at - me
        self.far = size(self.away)

    def threatens(self):
        """Its blade comes down now, and would hit."""
        return LATE.get(self.kind, 1) <= self.blow and self.blow != 1 and self.far < self.reach + FEAR

    def winds_up(self):
        return 0.05 < self.blow < 1


class Hero:
    def __init__(self, game, field, seed, blind, rises):
        self.game, self.map, self.blind = game, field, blind
        self.chance = random.Random(seed)
        self.events = []
        self.path, self.goal, self.old = None, None, 0
        # Places of bodies he gives up on, and how many more he lets rise, to have seen it.
        self.left_lying = []
        self.lets_rise = rises
        self.click = self.rest = self.turned = 0
        self.last_spells = []
        self.spell_ways = []
        self.step()

    # ---- what there is
    def step(self, walk=(), press=False, also=()):
        game = self.game
        before = self.health if game.state and hasattr(self, "health") else None
        game.hold([*walk, *also])
        game.mouse(press)
        game.step(save=not self.blind, look=not self.blind)
        self.click -= 1
        self.rest -= 1
        state = game.state
        x, y, self.health, dodges, tends, swings = state["me"]
        self.me = np.array([x, y])
        self.dodges, self.tends, self.swings = bool(dodges), bool(tends), bool(swings)
        self.foes = sorted((Foe(row, self.me) for row in state["enemies"]), key=lambda foe: foe.far)
        self.spell_ways = []
        for _, place in state["spells"]:
            at = np.array(place)
            old = min((o for o in self.last_spells), key=lambda o: size(at - o), default=None)
            if old is not None and 0.5 < size(at - old) < 20:
                self.spell_ways.append((at, (at - old) * FPS))
        self.last_spells = [np.array(place) for _, place in state["spells"]]
        if before is not None and self.health < before - 0.5:
            self.note("hurt", by=round(before - self.health), left=round(self.health))
        if game.n % (5 * FPS) == 0:
            near = [(foe.kind, round(foe.far), round(foe.health)) for foe in self.foes[:3]]
            print(game.n, f"{state['hour']:.1f}h", (self.me / 32).round(1).tolist(), "health", round(self.health),
                  "potions", state["potions"], near, flush=True)
        return self.health > 0

    def note(self, what, **more):
        self.events.append({"frame": self.game.n, "what": what, "hour": self.game.state["hour"], **more})
        if what != "hurt":
            print("  ", self.game.n, what, more, flush=True)

    @property
    def near(self):
        return [foe for foe in self.foes if foe.far < SEES and not foe.is_down]

    def aim(self, way):
        wanted = way / size(way) * 62
        self.game.aim_at(self.game.aim + (wanted - self.game.aim) * 0.5)

    def aim_now(self, way):
        self.game.aim_at(way / size(way) * 62)

    # ---- moving
    def toward(self, goal, near=14):
        """The keys that lead there, round whatever is in the way; none once he is there."""
        feet = self.me + FEET
        if size(goal - feet) < near:
            return ()
        if self.path is None or self.goal is None or size(goal - self.goal) > 24 or self.game.n - self.old > 25:
            self.path, self.goal, self.old = self.map.path(feet, goal) or [feet, goal], goal, self.game.n
        at = int(np.argmin([size(place - feet) for place in self.path]))
        return keys(self.path[min(at + 3, len(self.path) - 1)] - feet)

    def room(self, way, far=72):
        """How much of the ground that way is free, from 0 to 1."""
        feet = self.me + FEET
        steps = range(12, far + 1, 12)
        free = 0
        for step in steps:
            if not self.map.free(feet + way * step):
                break
            free += 1
        return free / len(steps)

    def best_way(self, fear):
        """Out of reach of whatever `fear` lists, with room, and not into anyone else."""
        best, way = -1e9, None
        for k in range(8):
            u = np.array([math.cos(k * math.pi / 4), math.sin(k * math.pi / 4)])
            to = self.me + u * 66
            score = 2.2 * self.room(u) + self.chance.random() * 0.3
            for foe in self.near:
                score += 0.9 * min(size(foe.at - to) / (foe.reach + FEAR if foe in fear else 60), 1.4)
            for at, speed in self.spell_ways:
                score -= 1.5 * (abs(np.dot(u, speed / size(speed))) > 0.8)
            if score > best:
                best, way = score, u
        return way

    def dodge(self, way):
        walk = keys(way)
        self.step(walk)
        self.step(walk, also=[" "])
        self.step(walk, also=[" "])
        self.rest = round(0.68 * FPS)
        for _ in range(round(0.16 * FPS)):
            if not self.step(walk):
                return

    # ---- fighting
    def spell_at_me(self, within):
        for at, speed in self.spell_ways:
            away = self.me - at
            if size(away) < within and np.dot(away, speed) > 0:
                side = abs(away[0] * speed[1] - away[1] * speed[0]) / size(speed)
                if side < 22:
                    return at
        return None

    def fight(self):
        """One moment of it."""
        foes = self.near
        fear = [foe for foe in foes if foe.threatens()]
        spell = self.spell_at_me(66)
        if fear and self.rest <= 0 and not self.dodges:
            self.dodge(self.best_way(fear))
            return
        if spell is not None and self.click <= 0:
            self.aim_now(spell - self.me)
            self.click = round(0.34 * FPS)
            self.step(press=True)
            self.step(press=True)
            return
        # Whoever is near and open; a mage before a warrior who is as near.
        foe = min(foes, key=lambda foe: foe.far + 40 * foe.winds_up() - 30 * (foe.kind in ("FireMage", "IceMage"))
                  + (0 if foe.kind != "Bat" else 20))
        self.aim(foe.away)
        reach = CUTS[foe.kind]
        others = [other for other in foes if other is not foe and other.far < 130]
        coming = [other for other in foes if other.winds_up() and other.far < other.reach + FEAR + 12]
        if self.rest > 0 and coming:            # can't dodge: walk out of it
            self.step(keys(self.best_way(coming)))
        elif foe.far < reach and not (coming and min(other.blow for other in coming) > 0.3 and foe.health > 11):
            press = self.click <= 0
            if press:
                self.aim_now(foe.away)
                self.click = round(0.36 * FPS)
            self.step(keys(foe.away) if foe.far > reach - 12 else (), press=self.click > round(0.28 * FPS))
        elif coming and foe.far < 110:
            # Waits at the edge of it for the blade to come down.
            if min(other.far - other.reach for other in coming) < FEAR:
                self.step(keys(self.best_way(coming)))
            else:
                self.step()
        elif len(others) >= 2 and self.chance.random() < 0.02:
            self.step(keys(self.best_way(foes[:3])))
        else:
            self.step(self.toward(foe.at + FEET, near=8) or keys(foe.away))

    def drink(self):
        """Opens the pack, drinks, and closes it, as anyone has to."""
        game = self.game
        potions = game.state["potions"]
        self.note("drinks", health=round(self.health))
        game.mouse(False)
        game.hold(())
        drink_from_pack(game, self.blind)
        self.step()
        self.note("drank", health=round(self.health), left=game.state["potions"], had=potions)

    def getting_up(self):
        """Who stands up near him now, or will once he comes near."""
        return next((foe for foe in self.foes if foe.is_down and foe.far < 230), None)

    def watch(self, place, far=92):
        """Keeps that far from it, ready, and steps back from whoever stands up there."""
        away = place - self.me
        self.aim(away)
        if size(away) > far + 16:
            self.step(self.toward(place + FEET, near=8))
        elif size(away) < far - 14:
            self.step(keys(self.best_way(self.foes[:1])))
        else:
            self.step()

    def body(self):
        """The nearest one that can still be laid to rest in peace."""
        bodies = [(np.array([x, y]), share) for x, y, share in self.game.state["bodies"]]
        left = [(size(at - self.me), at) for at, share in bodies
                if share > 0.14 and (self.lets_rise or (0.97 - share) * 8 > size(at - self.me) / 100 + 0.3) and size(at - self.me) < 260
                and not any(size(at - lying) < 12 for lying in self.left_lying)]
        return min(left, key=lambda one: one[0])[1] if left else None

    def tend(self, trunk):
        side = -1 if self.me[0] < trunk[0] else 1
        place = trunk + np.array([side * 22.0, 0.0])
        for _ in range(4 * FPS):
            if any(foe.far < 120 for foe in self.near):
                return
            walk = self.toward(place, near=9)
            self.aim(trunk - self.me)
            self.step(walk)
            if not walk:
                break
        began = self.health
        knelt = 0
        for i in range(round(2.6 * FPS)):
            if any(foe.threatens() for foe in self.near):
                break
            self.step(also=["e"])
            knelt += self.tends
            if i > FPS // 2 and not self.tends:
                break
        bodies = [(round(size(np.array([x, y]) - self.me)), share) for x, y, share in self.game.state["bodies"]]
        if bodies and min(far for far, _ in bodies) < 60 and knelt < 30:
            self.left_lying.append(trunk)
        self.note("tended", gave=round(self.health - began), frames=i, knelt=knelt, bodies=bodies)

    def pick_up(self):
        drops = [(size(np.array(at) - self.me), np.array(at)) for kind, at in self.game.state["drops"] if kind == "Potion"]
        drops = [drop for drop in drops if drop[0] < 220]
        if not drops:
            return False
        at = min(drops, key=lambda one: one[0])[1]
        for _ in range(4 * FPS):
            walk = self.toward(at, near=12)
            if not walk or any(foe.far < 150 for foe in self.near):
                break
            self.aim(at - self.me)
            self.step(walk)
        had = self.game.state["potions"]
        for i in range(round(0.5 * FPS)):
            self.step(also=["e"] if i % 8 < 4 else [])
            if self.game.state["potions"] > had:
                self.note("picked up a potion")
                return True
        return False

    def moment(self):
        """Whatever matters most now; whether that was anything but walking on."""
        foes = self.near
        if self.game.state["potions"] and (self.health < DYING or self.health < HURT and not any(foe.far < 130 for foe in foes)):
            self.drink()
            return True
        awake = [foe for foe in foes if foe.far < 235]
        if awake:
            self.fight()
            return True
        foe = self.getting_up()
        if foe is not None:
            self.watch(foe.at, far=78)
            return True
        trunk = self.body()
        if trunk is not None and self.lets_rise:
            self.watch(trunk, far=80)
            if any(foe.is_down and foe.far < 200 for foe in self.foes):
                self.lets_rise -= 1
                self.note("let one rise")
            return True
        if trunk is not None:
            self.tend(trunk)
            return True
        return False

    def go(self, goal, seconds=60):
        """There, and through whoever is on the way."""
        begun = self.game.n
        seen, stuck = self.me, 0
        while self.health > 0 and self.game.n - begun < seconds * FPS:
            if self.moment():
                continue
            walk = self.toward(goal, near=26)
            if not walk:
                return True
            feet = self.me + FEET
            ahead = self.path[min(int(np.argmin([size(p - feet) for p in self.path])) + 14, len(self.path) - 1)] - feet
            if size(ahead) > 8:
                wanted = ahead / size(ahead) * 80
                self.game.aim_at(self.game.aim + (wanted - self.game.aim) * 0.2)
            self.step(walk)
            if self.game.n % 20 == 0:
                stuck = stuck + 1 if size(self.me - seen) < 10 else 0
                if stuck > 1:
                    way = self.best_way([])
                    for _ in range(10):
                        self.step(keys(way))
                    self.path = None
                seen = self.me
        return False


def potion_on_screen(im):
    """Its row in the open pack: the one whose picture is a red flask."""
    picture = im[70:310, 100:118].astype(int)
    red = (picture[..., 2] > 110) & (picture[..., 1] < 60) & (picture[..., 0] < 70)
    rows = [red[i * 24 : i * 24 + 24].sum() for i in range(10)]
    # A staff of flames has a red gem, much smaller than a flask.
    row = int(np.argmax(rows))
    return (180, 86 + 24 * row) if rows[row] > 20 else None


def drink_from_pack(game, blind):
    """`i`, a click on the potion, `i`."""

    def frames(count, held=()):
        game.hold(held)
        for _ in range(count):
            game.step(save=not blind)

    if blind:
        game.p.set_viewport_size({"width": 640, "height": 360})
    frames(2, ["i"])
    frames(FPS // 3)
    place = potion_on_screen(game.im)
    if place is None:
        print("no potion to be seen", flush=True)
    else:
        for what, count in (("pointermove", FPS // 4), ("pointerdown", 2), ("pointerup", FPS // 3)):
            game.p.evaluate(CLICK, [place[0] * 2, place[1] * 2, what])
            frames(count)
    frames(2, ["i"])
    frames(4)
    if blind:
        game.p.set_viewport_size(SMALL)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("build")
    parser.add_argument("out")
    parser.add_argument("--blind", action="store_true")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--seconds", type=float, default=600)
    parser.add_argument("--rises", type=int, default=1, help="bodies he lets stand up, to show it")
    args = parser.parse_args()
    game = Game(args.build, args.out)
    game.play()
    if args.blind:
        game.p.set_viewport_size(SMALL)
    hero = Hero(game, Map("Moor"), args.seed, args.blind, args.rises)
    end = game.n + args.seconds * FPS
    ok = True
    for place in ROOMS:
        ok = hero.go(T(*place)) and hero.health > 0
        hero.note("reached" if ok else "did not reach", place=place, health=round(hero.health))
        while hero.health > 0 and game.n < end and (hero.near or hero.pick_up()):
            if not hero.moment():
                break
        # Nobody is left behind.
        for foe in [foe for foe in hero.foes if foe.at[0] < place[0] * 32 + 60 and foe.far < 900]:
            hero.go(foe.at + FEET, seconds=20)
            while hero.health > 0 and hero.near and hero.moment():
                pass
        if hero.health <= 0 or game.n > end:
            break
    left = [foe.kind for foe in hero.foes]
    hero.note("left standing", foes=left)
    if hero.health > 0:
        hero.go(T(99, 9))
        for _ in range(12 * FPS):
            if not hero.moment():
                hero.step(hero.toward(T(*GATE), near=4) or ("w",))
            if size(hero.me / 32 - np.array(GATE)) > 40:
                hero.note("through the gate")
                break
    for _ in range(FPS * 2):
        hero.step()
    (game.out / "events.json").write_text(json.dumps(hero.events))
    game.b.close()


if __name__ == "__main__":
    main()
