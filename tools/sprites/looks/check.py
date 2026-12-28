"""Fails if an arm bends where no elbow does, a sword leaves the line of its forearm, or the string
of three jumps. python3 tools/sprites/looks/check.py"""
import sys

import arms

MOST_LAG = 12        # degrees the sword may trail the forearm, and the pixel grid 8 more
MOST_BEND = 60       # of an elbow in these poses; a real one stops at about 145
MOST_JUMP = 30       # of the sword from the end of a blow to the start of the next


def turn(a, b):
    return (b - a + 180) % 360 - 180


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
    print(f"elbows bend {max(bends):.0f} at most, swords lie within {max(lags):.0f} of the forearm, "
          f"{max(jumps):.0f} at most from blow to blow")
    print("\n".join(broken) or "all rules hold")
    sys.exit(bool(broken))


if __name__ == "__main__":
    main()
