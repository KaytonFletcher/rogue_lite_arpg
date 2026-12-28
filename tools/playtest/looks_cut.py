"""Cuts the films of looks.py into clips that follow the knight, 4 screen pixels to one of the art.

python3 tools/playtest/looks_cut.py one NAME RUN OUT.mp4        everything of one look
python3 tools/playtest/looks_cut.py all OUT.mp4 NAME=RUN ...    the same moments side by side

RUN is the OUT that looks.py was given. Films are at 60 frames a second.
"""

import argparse
import functools
import json
import subprocess

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

from game import REPO, WORK

SIDES = ["south", "east", "north", "west"]
FPS = 60
WIDE, HIGH = 1280, 720
FONT = str(REPO / "assets/ui/pixelify_sans_grid.ttf")


class Film:
    def __init__(self, run):
        self.folder = WORK / run
        self.marks = json.loads((self.folder / "marks.json").read_text())
        path = np.array(self.marks["path"], float)
        # The camera follows smoothly, or every jolt of his would shake the picture.
        soft = np.ones(25) / 25
        padded = np.pad(path, ((12, 12), (0, 0)), mode="edge")
        self.path = np.stack([np.convolve(padded[:, i], soft, "valid") for i in (0, 1)], 1)

    def view(self, number, width, height, scale):
        """The part of a frame round the knight, enlarged."""
        number = int(np.clip(number, 0, len(self.path) - 1))
        image = cv2.imread(str(self.folder / f"{number:05d}.png"))
        x, y = self.path[number]
        left = int(np.clip(round(x) - width // 2, 0, 640 - width))
        top = int(np.clip(round(y) - height // 2, 0, 360 - height))
        part = image[top : top + height, left : left + width]
        return cv2.resize(part, None, fx=scale, fy=scale, interpolation=cv2.INTER_NEAREST)


@functools.cache
def label(text, size, color=(223, 229, 235)):
    """Text with a dark edge, as BGR and a mask."""
    font = ImageFont.truetype(FONT, size)
    box = font.getbbox(text)
    image = Image.new("RGBA", (box[2] + 12, box[3] + 12))
    draw = ImageDraw.Draw(image)
    draw.text((6, 4), text, font=font, fill=(*color, 255), stroke_width=4, stroke_fill=(12, 10, 14))
    pixels = np.array(image)
    return pixels[..., 2::-1], pixels[..., 3:] / 255


def write(image, text, x, y, size, color=(223, 229, 235)):
    pixels, mask = label(text, size, color)
    height, width = pixels.shape[:2]
    part = image[y : y + height, x : x + width]
    part[:] = (part * (1 - mask) + pixels * mask).astype(np.uint8)


def encoder(out):
    return subprocess.Popen(
        f"ffmpeg -loglevel error -y -f rawvideo -pix_fmt bgr24 -s {WIDE}x{HIGH} -r {FPS} -i - "
        f"-c:v libx264 -preset medium -crf 21 -pix_fmt yuv420p -movflags +faststart".split()
        + [out],
        stdin=subprocess.PIPE,
    )


def one(args):
    films = {part: Film(f"{args.run}_{part}") for part in ["air", *SIDES]}
    # Film, first and last frame, how often each shows, and what it says.
    shots = []
    air = films["air"].marks
    ends = [air[side] for side in SIDES[1:]] + [air["end"]]
    for side, end in zip(SIDES, ends):
        shots.append((films["air"], air[side] - 6, end - 16, 1, f"Three in a row, {side}"))
    for side in SIDES:
        film, marks = films[side], films[side].marks
        if marks["first"] != marks.get("first_answer"):
            start = marks["first"]
            shots.append((film, start - 12, start + 40, 1, f"Knight strikes, {side}"))
        if "taken" in marks:
            words = f"Warrior strikes from the {side}"
            shots.append((film, marks["taken"] - 40, marks["answer"], 1, words))
        last = min(marks["end"], marks["answer"] + 190)
        shots.append((film, marks["answer"], last, 1, f"Knight strikes back, {side}"))
    for side in ("east", "south"):
        film, marks = films[side], films[side].marks
        shots.append((film, marks["first"] + 2, marks["first"] + 36, 5, "Knight strikes, 5x slower"))
        if "taken" in marks:
            shots.append((film, marks["taken"] - 28, marks["taken"] + 26, 5, "Warrior strikes, 5x slower"))
    pipe = encoder(args.out)
    for film, first, end, hold, words in shots:
        for number in range(first, end):
            image = film.view(number, 320, 180, 4)
            write(image, args.name, 28, 20, 44)
            write(image, words, 28, 76, 33, (205, 194, 184))
            pipe.stdin.write(image.tobytes() * hold)
    pipe.stdin.close()
    pipe.wait()


def all_of_them(args):
    runs = [entry.split("=") for entry in args.runs]
    pipe = encoder(args.out)
    for mark, before, after, whose, where in (
        ("first", 4, 44, "The knight's blow", "to the"),
        ("taken", 32, 30, "The warrior's blow", "from the"),
    ):
        for side in SIDES:
            films = [(name, Film(f"{run}_{side}")) for name, run in runs]
            for step in range(-before, after):
                board = np.full((HIGH, WIDE, 3), (20, 12, 12), np.uint8)
                for k, (name, film) in enumerate(films):
                    x, y = 2 + k % 3 * 426, k // 3 * 360
                    if mark in film.marks:
                        number = film.marks[mark] + step
                        board[y : y + 358, x : x + 424] = film.view(number, 212, 179, 2)
                    write(board, name, x + 12, y + 8, 33)
                x, y = 2 + len(films) % 3 * 426, len(films) // 3 * 360
                write(board, whose, x + 30, y + 120, 33)
                write(board, f"{where} {side}", x + 30, y + 164, 33, (205, 194, 184))
                write(board, "3x slower", x + 30, y + 208, 33, (143, 133, 125))
                pipe.stdin.write(board.tobytes() * 3)
    pipe.stdin.close()
    pipe.wait()


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ways = parser.add_subparsers(required=True)
    single = ways.add_parser("one")
    for name in ("name", "run", "out"):
        single.add_argument(name)
    single.set_defaults(go=one)
    every = ways.add_parser("all")
    every.add_argument("out")
    every.add_argument("runs", nargs="+")
    every.set_defaults(go=all_of_them)
    args = parser.parse_args()
    args.go(args)


if __name__ == "__main__":
    main()
