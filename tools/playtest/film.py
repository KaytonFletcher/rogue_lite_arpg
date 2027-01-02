"""Looks at the frames play.py kept.

python3 tools/playtest/film.py sheet OUT.png RUN 120 123 126 ...   frames side by side, enlarged round
                                                                   the middle (--size 200x150 --zoom 3)
python3 tools/playtest/film.py cut OUT.mp4 RUN:60-300 RUN:400-420x5   clips one after the other at 720p;
                                                                   x5 shows each frame five times

RUN is a folder in .playtest. Frames that the fight takes far from the middle of the screen, at a map's
edge, need a larger --size.
"""

import argparse
import re
import subprocess

import cv2
import numpy as np

from game import FPS, WORK


def frame(run, number):
    return cv2.imread(str(WORK / run / f"{number:05d}.png"))


def sheet(args):
    width, height = map(int, args.size.split("x"))
    cells = []
    for number in args.frames:
        im = frame(args.run, number)
        im = im[max(186 - height // 2, 0) : 186 + height // 2, 320 - width // 2 : 320 + width // 2]
        im = cv2.resize(
            im, (width * args.zoom, height * args.zoom), interpolation=cv2.INTER_NEAREST
        )
        cv2.putText(im, str(number), (4, 14), 0, 0.45, (0, 255, 255), 1)
        cells.append(im)
    cells += [cells[0] * 0] * (-len(cells) % args.columns)
    rows = [np.hstack(cells[i : i + args.columns]) for i in range(0, len(cells), args.columns)]
    cv2.imwrite(args.out, np.vstack(rows))


def cut(args):
    encoder = subprocess.Popen(
        [
            "ffmpeg",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgr24",
            "-s",
            "640x360",
            "-r",
            str(FPS),
            "-i",
            "-",
            "-vf",
            "scale=1280:720:flags=neighbor",
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "22",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            args.out,
        ],
        stdin=subprocess.PIPE,
    )
    last = None
    for clip in args.clips:
        run, first, end, hold = re.fullmatch(r"(.+):(\d+)-(\d+)(?:x(\d+))?", clip).groups()
        for number in range(int(first), int(end)):
            im = frame(run, number)
            if im is None or im.std() < 4:  # past the end, or a black loading screen
                continue
            if number == int(first) and last is not None:
                for step in range(1, 9):
                    encoder.stdin.write(
                        cv2.addWeighted(last, 1 - step / 9, im, step / 9, 0).tobytes()
                    )
            encoder.stdin.write(im.tobytes() * int(hold or 1))
            last = im
    encoder.stdin.close()
    encoder.wait()


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ways = parser.add_subparsers(required=True)
    stills = ways.add_parser("sheet")
    stills.add_argument("out")
    stills.add_argument("run")
    stills.add_argument("frames", type=int, nargs="+")
    stills.add_argument("--size", default="200x150")
    stills.add_argument("--zoom", type=int, default=3)
    stills.add_argument("--columns", type=int, default=4)
    stills.set_defaults(go=sheet)
    film = ways.add_parser("cut")
    film.add_argument("out")
    film.add_argument("clips", nargs="+")
    film.set_defaults(go=cut)
    args = parser.parse_args()
    args.go(args)


if __name__ == "__main__":
    main()
