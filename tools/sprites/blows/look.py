"""Look at blows without the game, in seconds.

python3 tools/sprites/blows/look.py sheet OUT.png WHO [BLOW ...]     every frame with its smear, enlarged
python3 tools/sprites/blows/look.py film OUT.mp4 WHO                 the blows in a row from all four
                                                                     sides, then 4x slower
python3 tools/sprites/blows/look.py grid OUT.png WHO STATE FACING N ...   drawn frames of the strips
                                                                     with a ruler, to read places off

sheet marks shoulder, elbow, hand and the line of forearm and sword, and on the frames that hurt the
area that does (src/tuning.rs). --plain leaves the marks out. film goes by the times in tuning.rs, and
goes on to the next blow on the frame the game does.
"""
import argparse
import math
import subprocess

import numpy as np
from PIL import Image, ImageDraw

import kit
import rules
import smears
from kit import AHEAD, FACINGS, STAND
from sword import tip

GROUND = (66, 84, 60)
SIZE, INSET = smears.SIZE, smears.INSET
SLOWER = 4


def staged(name, blow, facing, i, cells):
    """A frame on the ground, body and smear one over the other as in the game."""
    out = np.full((SIZE, SIZE, 3), GROUND, np.uint8)
    body = np.zeros((SIZE, SIZE, 4), np.uint8)
    body[INSET:-INSET, INSET:-INSET] = kit.frames(name, blow, facing)[i].px
    for layer in (body, cells[i]) if facing == "south" else (cells[i], body):
        solid = layer[..., 3] > 0
        out[solid] = layer[solid][:, :3]
    return out


def marked(image, zoom, who, blow, facing, i):
    """The joints, the line from the elbow to the point, and the area that hurts."""
    draw = ImageDraw.Draw(image)

    def on(point):
        return tuple((v + INSET + 0.5) * zoom for v in point)
    this, spec = who.blows[blow], rules.spec(who.blows[blow].spec)
    first, last = spec["strike"][FACINGS.index(facing)]
    if first <= i <= last:
        x, y = on(smears.CHEST)
        r, a = spec["reach"] * zoom, -AHEAD[facing]
        draw.pieslice((x - r, y - r, x + r, y + r), a - spec["half_angle"], a + spec["half_angle"],
                      outline=(255, 70, 60), width=2)
    pose = this.poses[facing][i]
    if pose == STAND:
        return
    drop = kit.SINK if i == this.hit else 0
    lean = (this.lean[i] if this.lean else 0) * kit.ONWARD[facing]
    shoulder, elbow, *_ = kit.limbs(who, facing, pose, this.long[i] if this.long else 1.0)
    drawn = kit.frames(who.name, blow, facing)[i]
    points = [on((x + kit.leant(y, lean), y + drop)) for x, y in (shoulder, elbow)] + [on(drawn.at)]
    if i not in this.hidden:
        end = tip(who.sword, drawn.at, drawn.angle)
        points.append(tuple((v + INSET) * zoom for v in end))
    draw.line(points, fill=(255, 220, 60), width=1)
    for point, tone in zip(points, ((80, 220, 255), (255, 80, 220), (255, 255, 255))):
        draw.ellipse([v + d for d in (-3, 3) for v in point], outline=tone, width=2)


def sheet(args):
    who, zoom = kit.fighter(args.who), args.zoom
    names = args.blows or list(who.blows)
    trim = 12
    side = (SIZE - 2 * trim) * zoom
    count = max(len(who.blows[name].poses["south"]) for name in names)
    board = Image.new("RGB", (count * side, len(names) * 4 * side), GROUND)
    for row, (name, facing) in enumerate((n, f) for n in names for f in FACINGS):
        cells = smears.cells(args.who, name, facing)
        for i in range(len(cells)):
            image = Image.fromarray(staged(args.who, name, facing, i, cells))
            image = image.resize((SIZE * zoom, SIZE * zoom), Image.NEAREST)
            if not args.plain:
                marked(image, zoom, who, name, facing, i)
            cut = trim * zoom
            image = image.crop((cut, cut, cut + side, cut + side))
            words = f"{name} {facing} {i}" + (" HITS" if i == who.blows[name].hit else "")
            ImageDraw.Draw(image).text((5, 4), words, fill=(255, 255, 150))
            board.paste(image, (i * side, row * side))
    board.save(args.out)
    print(args.out, board.size)


def in_a_row(who):
    """(blow, frame, seconds) of all blows after one another, each cut short where the next starts."""
    names = list(who.blows)
    for name in names:
        spec = rules.spec(who.blows[name].spec)
        stop = len(spec["frames"]) if name == names[-1] else int(spec["chain"])
        for i in range(stop):
            yield name, i, spec["frames"][i]


def film(args):
    who, zoom, fps = kit.fighter(args.who), 4, 60
    trim, side = 20, (SIZE - 40) * 4
    still = {facing: np.full((SIZE, SIZE, 3), GROUND, np.uint8) for facing in FACINGS}
    for facing, image in still.items():
        px, inner = kit.frame(who, facing, STAND).px, np.s_[INSET:-INSET, INSET:-INSET]
        image[inner] = np.where(px[..., 3:] > 0, px[..., :3], image[inner])
    shots = [(None, 0, 0.4), *in_a_row(who), (None, 0, 0.5)]
    pipe = subprocess.Popen(
        f"ffmpeg -loglevel error -y -f rawvideo -pix_fmt rgb24 -s {side * 2}x{side * 2} -r {fps} -i - "
        "-c:v libx264 -crf 20 -pix_fmt yuv420p -movflags +faststart".split() + [args.out],
        stdin=subprocess.PIPE)
    for slower in (1, 1, SLOWER):
        due = 0.0
        for name, i, seconds in shots:
            views = [still[f] if name is None
                     else staged(args.who, name, f, i, smears.cells(args.who, name, f))
                     for f in ("south", "east", "north", "west")]
            views = [v[trim:-trim, trim:-trim].repeat(zoom, 0).repeat(zoom, 1) for v in views]
            image = np.vstack([np.hstack(views[:2]), np.hstack(views[2:])])
            due += seconds * slower * fps
            pipe.stdin.write(image.tobytes() * round(due))
            due -= round(due)
    pipe.stdin.close()
    pipe.wait()
    print(args.out)


def grid(args):
    """Drawn frames 10 times as large, numbered every five pixels."""
    import sheet34
    from pathlib import Path
    strips = Path(__file__).resolve().parents[1] / "pixellab34"
    drawn = sheet34.approved(args.who, str(strips))
    x0, y0, x1, y1 = args.box
    zoom, pages = args.zoom, []
    for i in args.frames:
        px = drawn[args.state, args.facing, i][y0:y1, x0:x1]
        base = np.where(px[..., 3:] > 0, px[..., :3], np.uint8(GROUND))
        image = Image.fromarray(base.repeat(zoom, 0).repeat(zoom, 1))
        draw = ImageDraw.Draw(image)
        for k in range(x0, x1):
            strong = k % 5 == 0
            draw.line([((k - x0) * zoom, 0), ((k - x0) * zoom, image.height)],
                      fill=(150, 150, 150) if strong else (84, 100, 78))
            if strong:
                draw.text(((k - x0) * zoom + 2, 1), str(k), fill=(255, 255, 120))
        for k in range(y0, y1):
            strong = k % 5 == 0
            draw.line([(0, (k - y0) * zoom), (image.width, (k - y0) * zoom)],
                      fill=(150, 150, 150) if strong else (84, 100, 78))
            if strong:
                draw.text((2, (k - y0) * zoom + 1), str(k), fill=(255, 255, 120))
        draw.text((4, image.height - 14), f"{args.state} {args.facing} {i}", fill=(255, 160, 160))
        pages.append(image)
    across = min(len(pages), 3)
    down = math.ceil(len(pages) / across)
    board = Image.new("RGB", (across * (pages[0].width + 8), down * (pages[0].height + 8)))
    for k, page in enumerate(pages):
        board.paste(page, (k % across * (page.width + 8), k // across * (page.height + 8)))
    board.save(args.out)
    print(args.out, board.size)


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    ways = parser.add_subparsers(required=True)
    for go in (sheet, film, grid):
        way = ways.add_parser(go.__name__)
        way.add_argument("out")
        way.add_argument("who")
        way.set_defaults(go=go)
        if go is sheet:
            way.add_argument("blows", nargs="*")
            way.add_argument("--zoom", type=int, default=3)
            way.add_argument("--plain", action="store_true")
        if go is grid:
            way.add_argument("state")
            way.add_argument("facing", choices=FACINGS)
            way.add_argument("frames", type=int, nargs="+")
            way.add_argument("--zoom", type=int, default=12)
            way.add_argument("--box", type=int, nargs=4, default=(16, 20, 84, 84),
                             metavar=("X0", "Y0", "X1", "Y1"))
    args = parser.parse_args()
    args.go(args)


if __name__ == "__main__":
    main()
