"""A fallen warrior standing up as a Risen, from frames that both already have.

He lies as the warrior fell, on his back, but his face is gone and his hands are dead. He sits bolt
upright, slumps forward, and gets to his feet the way a Risen goes down, backwards. `RISEN_RISE` in
src/tuning.rs has the time of every frame but the last.

python3 tools/sprites/rise.py OUT.png        looks at both rows, enlarged
"""
import os
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "mend"), os.path.join(HERE, "..", "art")]
from palette import c  # noqa: E402
from pixels import flip, shift  # noqa: E402

DARK = c("ash", 0)
HAND = [c("bruise", 1), c("bruise", 2), c("bruise", 3)]
# In the warrior's death: the frame, what of it is face, and what is hand. Boxes x0, y0, x1, y1.
SITTING = (5, (39, 48, 45, 54), (51, 65, 58, 72))
LYING = (6, (28, 64, 33, 72), (29, 77, 37, 82))
SIDES = ["east", "west"]


def dead(px, face, hand):
    """The warrior of one drawing as a Risen: nothing under the helmet, and purple hands."""
    out = px.copy()
    x0, y0, x1, y1 = face
    corners = {(x, y) for x in (x0, x1 - 1) for y in (y0, y1 - 1)}
    for y in range(y0, y1):
        for x in range(x0, x1):
            if out[y, x, 3] and (x, y) not in corners:
                out[y, x] = (*DARK, 255)
    x0, y0, x1, y1 = hand
    part = out[y0:y1, x0:x1]
    light = part[..., :3].astype(int).sum(-1)
    for least, tone in zip((130, 250, 370), HAND):
        part[(part[..., 3] > 0) & (light > least)] = (*tone, 255)
    return out


def frames(warrior, risen):
    """{("rise", side, index): picture} from the strips of both, as sheet34 reads them."""
    (sits, *seat), (lies, *bed) = SITTING, LYING
    lying = dead(warrior["death", "east", lies], *bed)
    sitting = dead(warrior["death", "east", sits], *seat)
    falls = [risen["death", "east", i] for i in range(7)]
    row = [lying, sitting, shift(sitting, 1), falls[3], falls[2], falls[1], falls[0]]
    out = {}
    for side in SIDES:
        for i, px in enumerate(row):
            out["rise", side, i] = flip(px) if side == "west" else px
        out["rise", side, len(row)] = risen["idle", side, 0]
    return out


def main():
    import sheet34
    drawn = {who: sheet34.load_bodies(os.path.join(HERE, "pixellab34", who), sheet34.BODIES[who])
             for who in ("warrior", "risen")}
    every = frames(drawn["warrior"], drawn["risen"])
    board = Image.new("RGBA", (8 * 96, 2 * 96), (66, 84, 60, 255))
    for (_, side, i), px in every.items():
        board.alpha_composite(Image.fromarray(px), (i * 96, SIDES.index(side) * 96))
    board.resize((board.width * 3, board.height * 3), Image.NEAREST).save(sys.argv[1])


if __name__ == "__main__":
    main()
