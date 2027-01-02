"""Holds every blow against the rules, in a few seconds and without the game. Fails if one breaks.

python3 tools/sprites/blows/check.py

- an elbow bends the way an elbow can, and no more than a swing needs
- sword and forearm lie in one line, the sword at most a little behind
- each blow starts in the pose the one before it ended in
- nothing is cut off by the edge of its cell, and nothing floats: a bit of an old sword that was not
  cut out whole
- on the frame that hurts the smear reaches straight ahead as far as the blow does; a swipe's middle
  is there
- in every frame of every sheet, the falls and the kneel too, a fighter has his one sword: as long, as
  thick and as bright as `mend/sword.py` has it at that angle, and no other steel beside it
- the art and src/ agree: number of frames, which one hurts, the order of the blows, and where the
  rows are
"""
import sys

import numpy as np
from scipy import ndimage

import kit
import rules
import smears
import worn
from kit import AHEAD, DRAFTS, FACINGS, ROSTER, STAND
from pixels import AROUND
from sword import CELL, clean, pattern, tip

MOST_LAG = 20        # degrees, of which the slopes the sword snaps to take up to 8
MOST_JUMP = 30       # of the sword from the end of a blow to the start of the next
MOST_ASIDE = 25      # degrees the middle of a swipe's smear may be off straight ahead
LEAST_COVER = 0.85   # of the reach in tuning.rs that the smear must cover, straight ahead
CHEST = np.array(smears.CHEST) + smears.INSET


def turn(a, b):
    return (b - a + 180) % 360 - 180


def room(px):
    """Empty pixels between what is drawn and the nearest edge of its cell."""
    ys, xs = np.nonzero(px[..., 3])
    size = px.shape[0]
    return min(xs.min(), ys.min(), size - 1 - xs.max(), size - 1 - ys.max()) if len(xs) else size


def loose(px):
    """Pixels that don't hang together with the biggest part."""
    parts, count = ndimage.label(px[..., 3] > 0, AROUND)
    sizes = np.bincount(parts.ravel())[1:]
    return int(sizes.sum() - sizes.max()) if count else 0


def posed(who, name, blow, notes):
    """The rules for arm and sword."""
    for facing in FACINGS:
        for i, (pose, drawn) in enumerate(zip(blow.poses[facing],
                                              kit.frames(who.name, name, facing))):
            place = f"{who.name} {name} {facing} {i}"
            ends = tip(who.sword, drawn.at, drawn.angle) if i not in blow.hidden else [48]
            notes["room"].append(room(drawn.px))
            # What lies outside a cell isn't drawn at all, so the sword's end is worked out too.
            if room(drawn.px) < 1 or min(ends) < 2 or max(ends) > kit.CELL - 2:
                yield f"{place}: cut off by its cell"
            if loose(drawn.naked):
                yield f"{place}: {loose(drawn.naked)} loose pixels"
            if pose == STAND:
                continue
            _, upper, fore, *lag = pose
            bend = turn(upper, fore)
            notes["bend"].append(abs(bend))
            # Seen from his side an elbow bends one way only, the forearm forward and up.
            if abs(bend) > blow.bends or (facing in ("east", "west") and bend < 0):
                yield f"{place}: elbow at {bend:.0f} degrees"
            if i not in blow.hidden:
                off = abs(turn(fore, clean(fore + (lag[0] if lag else 0))))
                notes["lag"].append(off)
                if off > MOST_LAG:
                    yield f"{place}: sword {off:.0f} degrees off the forearm"


def in_a_row(who, notes):
    """Whether each blow goes on from the last, on the frame it may be cut short from."""
    names = [name for name, blow in who.blows.items() if blow.in_a_row]
    for before, after in zip(names, names[1:]):
        last = int(rules.spec(who.blows[before].spec)["chain"]) - 1
        for facing in FACINGS:
            jump = abs(turn(kit.frames(who.name, before, facing)[last].angle,
                            kit.frames(who.name, after, facing)[0].angle))
            notes["jump"].append(jump)
            if jump > MOST_JUMP:
                yield f"{who.name} {facing}: {jump:.0f} degrees from {before} to {after}"


def smeared(name, blow, facing, row, notes):
    for i, px in enumerate(row):
        notes["room"].append(room(px))
        if room(px) < 1:
            yield f"smear of {name} {blow} {facing} {i}: cut off by its cell"
    this = kit.fighter(name).blows[blow]
    ys, xs = np.nonzero(row[this.hit][..., 3])
    dx, dy = xs + 0.5 - CHEST[0], ys + 0.5 - CHEST[1]
    aside = turn(np.degrees(np.arctan2(-dy, dx)), AHEAD[facing])
    ahead = np.hypot(dx, dy)[np.abs(aside) < 6]
    cover = ahead.max(initial=0) / rules.spec(this.spec)["reach"]
    notes["cover"].append(cover)
    if cover < LEAST_COVER:
        yield f"smear of {name} {blow} {facing}: covers {cover:.0%} of the reach straight ahead"
    if this.way in ("across", "back"):
        off = abs(turn(np.degrees(np.arctan2(-dy.mean(), dx.mean())), AHEAD[facing]))
        notes["aside"].append(off)
        if off > MOST_ASIDE:
            yield f"smear of {name} {blow} {facing}: {off:.0f} degrees off straight ahead"


def agreeing(who):
    """The rules between the art and the game."""
    specs = [blow.spec for blow in who.blows.values()]
    if rules.string(who.string) != specs:
        yield f"{who.string} in tuning.rs is {rules.string(who.string)}, the art has {specs}"
    for name, blow in who.blows.items():
        spec = rules.spec(blow.spec)
        for facing, strike in zip(FACINGS, spec["strike"]):
            count = len(blow.poses[facing])
            if count != len(spec["frames"]):
                yield f"{who.name} {name} {facing}: {count} frames, {blow.spec} times " \
                      f"{len(spec['frames'])}"
            if bool(spec.get("in_a_row", True)) != blow.in_a_row:
                yield f"{who.name} {name}: only one of the art and {blow.spec} has it in the row"
            if strike[0] != blow.hit:
                yield f"{who.name} {name} {facing}: drawn to hurt on {blow.hit}, {blow.spec} on " \
                      f"{strike[0]}"


def rows_agree():
    import sheet34
    count, first = 0, {}
    for name in ROSTER:
        first[name] = count
        count += len(kit.fighter(name).blows)
    for name, blow in first.items():
        if rules.smear_row(name) != blow:
            yield f"{name.upper()}_SMEARS in animation.rs is {rules.smear_row(name)}, not {blow}"
    down = -(-count // smears.ACROSS) * 4
    if rules.layout("swings") != (smears.SIZE, smears.COLUMNS * smears.ACROSS, down):
        yield f"swings in assets.rs is {rules.layout('swings')}, the sheet has {down} rows"
    for name, field, last in (("knight", "knight_sword", "dodge"), ("warrior", "three_quarter", "stopped"),
                              ("risen", "risen", "stopped")):
        count = sheet34.row_of(name, last, "west") + 1
        if rules.layout(field) != (sheet34.CELL, sheet34.COLUMNS, count):
            yield f"{field} in assets.rs is {rules.layout(field)}, {name}'s sheet has {count} rows"


# How much of the blade must show when his body is in front of it; and pixels of steel that may be elsewhere.
LEAST_SEEN = 0.45
MOST_STRAY = 7


def one_sword(name, notes):
    """Whether the sword in each finished frame is his, whoever drew the frame."""
    import sheet34
    sword = kit.fighter(name).sword
    drawn = sheet34.approved(name)
    frames, held = sheet34.finished(name, drawn), sheet34.swords(name)
    bodies = sheet34.finished(name, drawn, naked=True)
    shown = set(sword.tones)
    if name == "risen":         # worn.py dulls it
        shown = {tuple(int(c) for c in worn.worn(np.full((CELL, CELL, 4), (*tone, 255), np.uint8), True)[0, 0, :3])
                 for tone in sword.tones}
    for key, px in frames.items():
        state, facing, _ = key
        if state == "rise" or (state == "dodge" and facing == "west" and key not in held):
            continue            # made of other frames
        if key not in held:
            yield f"{name} {key}: nobody says where his sword is"
            continue
        steel = np.zeros((CELL, CELL), bool)
        for tone in shown:
            steel |= (px[..., :3] == tone).all(-1) & (px[..., 3] > 0)
        # Helmets and mail are as bright, but never as thin.
        trunk = ndimage.binary_opening(px[..., 3] > 0, np.ones((6, 6)))
        beside = ~ndimage.binary_dilation(trunk, np.ones((3, 3)), iterations=2)
        if held[key]:
            at, angle = held[key]
            own = np.zeros((CELL, CELL), bool)
            for (x, y), tone in pattern(sword, clean(angle)).items():
                if tone[:3] in sword.tones:
                    own[y + at[1], x + at[0]] = True
            seen = (steel & own).sum() / own.sum()
            notes["seen"].append(seen)
            if seen < LEAST_SEEN:
                yield f"{name} {key}: only {seen:.0%} of his sword is there"
            missing = int((own & ~steel & (bodies[key][..., 3] == 0)).sum())
            if missing:
                yield f"{name} {key}: {missing} pixels of his sword are missing, and nothing is in front of them"
            steel &= ~ndimage.binary_dilation(own, np.ones((3, 3)))
        stray = int((steel & beside).sum())
        notes["stray"].append(stray)
        if stray > MOST_STRAY:
            yield f"{name} {key}: {stray} pixels of some other sword"


def every_row():
    yield from smears.rows()
    for name in DRAFTS:
        for blow in kit.fighter(name).blows:
            for facing in FACINGS:
                yield name, blow, facing, smears.cells(name, blow, facing)


def main():
    notes = {key: [] for key in ("room", "bend", "lag", "jump", "aside", "cover", "seen", "stray")}
    broken = []
    for who in map(kit.fighter, ROSTER + DRAFTS):
        for name, blow in who.blows.items():
            broken += posed(who, name, blow, notes)
        broken += in_a_row(who, notes)
        broken += agreeing(who)
    for name in ROSTER:
        broken += one_sword(name, notes)
    for name, blow, facing, row in every_row():
        broken += smeared(name, blow, facing, row, notes)
    broken += rows_agree()
    print(f"room in every cell: {min(notes['room'])} px or more; elbows bend {max(notes['bend']):.0f} "
          f"degrees at most; swords within {max(notes['lag']):.0f} of the forearm")
    print(f"{max(notes['jump']):.0f} degrees at most from blow to blow; swipes within "
          f"{max(notes['aside']):.0f} of straight ahead; smears cover {min(notes['cover']):.0%} of the "
          "reach or more")
    print(f"one sword in {len(notes['seen'])} frames: {min(notes['seen']):.0%} of it seen or more")
    for line in broken:
        print("BROKEN", line)
    print("all rules hold" if not broken else f"{len(broken)} broken")
    sys.exit(bool(broken))


if __name__ == "__main__":
    main()
