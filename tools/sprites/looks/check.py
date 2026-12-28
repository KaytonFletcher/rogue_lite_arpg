"""Fails if an arm bends where no elbow does, a sword leaves the line of its forearm, the string of
three jumps, or anything is cut off by the edge of its cell. python3 tools/sprites/looks/check.py"""
import sys

import numpy as np

import arms
import sheets
import smears
from sword import tip

MOST_LAG = 12        # degrees the sword may trail the forearm, and the pixel grid 8 more
MOST_BEND = 60       # of an elbow in these poses; a real one stops at about 145
MOST_JUMP = 30       # of the sword from the end of a blow to the start of the next


def turn(a, b):
    return (b - a + 180) % 360 - 180


def room(px):
    """Empty pixels between what is drawn and the nearest edge of its cell."""
    ys, xs = np.nonzero(px[..., 3])
    size = px.shape[0]
    return min(xs.min(), ys.min(), size - 1 - xs.max(), size - 1 - ys.max()) if len(xs) else size


def cut_off():
    """What touches the edge of its cell or would reach past it, and the least room there is."""
    found, rooms = [], []
    for who, blows in sheets.BLOWS.items():
        sword = {"knight": arms.knight.SWORD, "warrior": arms.warrior.SWORD}[who]
        for blow in blows:
            hidden = arms.hidden(blow) if who == "knight" else arms.WARRIOR_HIDDEN
            for facing in arms.FACINGS:
                for i, (px, _, at, angle) in enumerate(sheets.frames(who, blow, facing)):
                    # Drawing leaves out what lies outside, so the sword's end is worked out too.
                    ends = [v for v in tip(sword, at, angle)] if i not in hidden else [48]
                    rooms.append(room(px))
                    if rooms[-1] < 1 or min(ends) < 2 or max(ends) > arms.CELL - 2:
                        found.append(f"{who} {blow} {facing} {i}: cut off by its cell")
    for look in smears.LOOKS:
        for row, cells in enumerate(smears.rows(look)):
            for i, px in enumerate(cells):
                rooms.append(room(px))
                if rooms[-1] < 1:
                    found.append(f"smear {look}, row {row} {i}: cut off by its cell")
    return found, min(rooms)


def main():
    broken, bends, lags, jumps = [], [], [], []
    sets = [(f"knight {kind} {facing}", facing, poses, arms.hidden(kind))
            for facing, kinds in arms.KNIGHT.items() for kind, poses in kinds.items()]
    sets += [(f"warrior {facing}", facing, poses, arms.WARRIOR_HIDDEN)
             for facing, poses in arms.WARRIOR.items()]
    for name, facing, poses, hidden in sets:
        for i, (_, upper, fore, *lag) in enumerate(poses):
            bend = turn(upper, fore)
            bends.append(abs(bend))
            # Seen from his side an elbow bends one way only, the forearm forward and up.
            if abs(bend) > MOST_BEND or (facing in ("east", "west") and bend < 0):
                broken.append(f"{name} {i}: elbow at {bend:.0f}")
            if i not in hidden:
                angle = fore + (lag[0] if lag else 0)
                off = abs(turn(fore, arms.clean(angle)))
                lags.append(off)
                if off > MOST_LAG + 8:
                    broken.append(f"{name} {i}: sword {off:.0f} off the forearm")
    for facing, kinds in arms.KNIGHT.items():
        for before, after in (("first", "second"), ("second", "third")):
            # He may swing again when the next to last frame is over.
            jump = abs(turn(kinds[before][6][2], kinds[after][0][2]))
            jumps.append(jump)
            if jump > MOST_JUMP:
                broken.append(f"{facing}: {jump:.0f} from {before} to {after}")
    found, least = cut_off()
    broken += found
    print(f"at least {least} px of room round everything in its cell")
    print(f"elbows bend {max(bends):.0f} at most, swords lie within {max(lags):.0f} of the forearm, "
          f"{max(jumps):.0f} at most from blow to blow")
    print("\n".join(broken) or "all rules hold")
    sys.exit(bool(broken))


if __name__ == "__main__":
    main()
