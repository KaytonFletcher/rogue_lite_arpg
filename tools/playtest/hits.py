"""Whether blows hit where they are drawn: every smear with the area that hurts, from src/tuning.rs.

python3 tools/playtest/hits.py FOLDER     writes hits_knight.png and hits_warrior.png

One row for each facing, one column for each frame of the smear. Red: this frame hurts whoever stands
in the area. The crescent's middle belongs in the middle of the red.
"""

import math
import re
import sys

from PIL import Image, ImageDraw

from game import REPO

sys.path[:0] = [str(REPO / "tools/sprites/mend"), str(REPO / "tools/art")]
import build  # noqa: E402
from palette import c  # noqa: E402

TUNING = {"knight": "KNIGHT_SWORD", "warrior": "WARRIOR_SWORD"}


def swing(name):
    """Reach, half the arc and the frames that hurt, by facing."""
    spec = (REPO / "src/tuning.rs").read_text().split(f"static {name}: SwingSpec", 1)[1]
    number = lambda field: float(re.search(field + r": ([\d.]+)", spec).group(1))
    strike = re.search(r"strike: \[(.*?)\],", spec, re.S).group(1)
    frames = [tuple(map(int, pair)) for pair in re.findall(r"\((\d+), (\d+)\)", strike)]
    return dict(
        reach=number("reach"), half=number("half_angle"), strike=frames * (4 // len(frames))
    )


z = 3
S = 128
P = 40
C = S + 2 * P
F = ["south", "east", "north", "west"]
FV = {"south": (0, 1), "east": (1, 0), "north": (0, -1), "west": (-1, 0)}
for who in TUNING:
    t = build.trails(who, c("steel", 5), 0, False)
    fr = build.frames(who)
    first = build.WHO[who].TRAIL
    sp = swing(TUNING[who])
    W = Image.new("RGB", (4 * C * z, 4 * C * z), (66, 84, 60))
    for r, f in enumerate(F):
        for k in range(4):
            i = first + k
            im = Image.new("RGBA", (C, C), (66, 84, 60, 255))
            b = Image.new("RGBA", (C, C))
            b.paste(Image.fromarray(fr["attack", f, i]), (P + 16, P + 16))
            e = Image.new("RGBA", (C, C))
            e.paste(Image.fromarray(t[r * S : (r + 1) * S, k * S : (k + 1) * S]), (P, P))
            im = Image.alpha_composite(
                Image.alpha_composite(im, e if f == "north" else b), b if f == "north" else e
            ).resize((C * z, C * z), 0)
            D = ImageDraw.Draw(im)
            cx, cy = (P + 64) * z, (P + 64 + 8) * z
            R = sp["reach"] * z
            a = math.degrees(math.atan2(FV[f][1], FV[f][0]))
            lo, hi = sp["strike"][r]
            hot = lo <= i <= hi
            D.pieslice(
                (cx - R, cy - R, cx + R, cy + R),
                a - sp["half"],
                a + sp["half"],
                outline=(255, 60, 60) if hot else (255, 200, 80),
                width=2 if not hot else 4,
            )
            D.text((6, 6), f"{who} {f} frame {i}" + (" HITS" if hot else ""), fill=(255, 255, 120))
            W.paste(im.convert("RGB"), (k * C * z, r * C * z))
    W.resize((W.width * 2 // 3, W.height * 2 // 3), Image.LANCZOS).save(
        f"{sys.argv[1]}/hits_{who}.png"
    )
