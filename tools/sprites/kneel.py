"""The knight on his knees over someone fallen: hands on him, back bent, sword on the ground.

Made from the drawings of his own death, which kneel, without the sword and with an arm that reaches
out. Three frames: on his way down, hands laid on, and pressing. They stand after the frames of his dodge in
the rows for right and left (sheet34.py).

python3 tools/sprites/kneel.py OUT.png        looks at them, enlarged
"""
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "mend"), os.path.join(HERE, "blows"), os.path.join(HERE, "..", "art")]
import knight  # noqa: E402
from kit import clear, empty, fill, tube  # noqa: E402
from pixels import colours, crumbs, flip, outline, over  # noqa: E402
from sword import drawn  # noqa: E402

FIRST_COLUMN = 5            # after the five of the dodge
SLEEVE = colours("cdc2b8 aea39a 8f857d")
SKIN = colours("b79f8e 8f7367 664b46")
SHIRT, SHADE = colours("aea39a 8f857d")
HOSE, HOSE_DARK = colours("574b4e 3b3237")
GRIP, GUARD = colours("4e2218 726862")
INKS = colours("0c0a0e 160a05 141720 201a21")


def bent(px, press):
    """The kneeling drawing with both hands on what lies before him."""
    body = px.copy()
    clear(body, (52, 54, 66, 72), (48, 64, 54, 70))
    # Where the arm with the sword lay over his side and thigh.
    fill(body, (43, 60, 50, 66), SHIRT, SHADE)
    fill(body, (45, 66, 51, 70), HOSE, HOSE_DARK)
    body = crumbs(outline(body, INKS[0], INKS), 9)
    hand = 63, 70 + press
    far = tube(tube(empty(), (56, 64), (hand[0] + 2, hand[1] - 1), SKIN, 1.05), (52, 58), (56, 64), SLEEVE[1:] + [SHADE], 1.3)
    near = tube(tube(empty(), (54, 65 + press), hand, SKIN, 1.15), (48, 58), (54, 65 + press), SLEEVE, 1.5)
    out = over(over(body, outline(far, INKS[0], INKS)), outline(near, INKS[0], INKS))
    # He has laid it down on this side of him, the point away.
    out = over(out, drawn(knight.SWORD, (39, 80), -14))
    for x, y, tone in ((38, 80, GRIP), (39, 80, GRIP), (40, 80, GRIP), (41, 80, GUARD), (41, 79, GUARD), (41, 81, GUARD),
                       (41, 82, GUARD), (41, 78, GUARD)):
        out[y, x] = (*tone, 255)
    return out


def frames(strips):
    """{("dodge", side, column): picture} from the knight's strips."""
    row = [strips["death", "east", 1], bent(strips["death", "east", 2], 0), bent(strips["death", "east", 3], 1)]
    return {("dodge", side, FIRST_COLUMN + i): flip(px) if side == "west" else px
            for side in ("east", "west") for i, px in enumerate(row)}


def main():
    import sheet34
    strips = sheet34.load_bodies(os.path.join(HERE, "pixellab34", "knight"), sheet34.BODIES["knight"])
    row = np.hstack(list(frames(strips).values()))
    ground = np.full((*row.shape[:2], 3), (66, 84, 60), np.uint8)
    ground[row[..., 3] > 0] = row[row[..., 3] > 0][:, :3]
    Image.fromarray(ground.repeat(5, 0).repeat(5, 1)).save(sys.argv[1])


if __name__ == "__main__":
    main()
