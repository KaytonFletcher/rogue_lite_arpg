"""How long a build takes to draw the camp on the Moor at noon and at night, for comparing two builds.

python3 tools/playtest/speed.py V [V_old ...]      folders in .playtest, which setup.sh makes

Everything is drawn by the processor here, so this says how the amount of work changes, not how fast a
real graphics card is. Keeps a picture of each in .playtest/speed.
"""

import argparse
import statistics
import subprocess
import sys
import time
from pathlib import Path

import cv2
from game import WORK, Game

CAMP = "(66,17)"
FRAMES = 40


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("builds", nargs="+")
    args = parser.parse_args()
    (WORK / "speed").mkdir(exist_ok=True)
    arena = Path(__file__).with_name("arena.py")
    for build in args.builds:
        for hour in (12, 22):
            name = f"speed_{build}"
            subprocess.run(
                [sys.executable, str(arena), name, "--moor", "--start", CAMP]
                + ["--hour", str(hour), "--build", build],
                check=True,
                stdout=subprocess.DEVNULL,
            )
            game = Game(name, f"{name}_frames")
            game.play()
            for _ in range(10):
                game.step(save=False)
            cv2.imwrite(str(WORK / "speed" / f"{build}_{hour}.png"), game.im)
            took = []
            for _ in range(FRAMES):
                begun = time.time()
                game.step(look=False)
                took.append((time.time() - begun) * 1000)
            print(f"{build} at {hour}: {statistics.median(took):.0f} ms a frame", flush=True)
            game.b.close()
            game.pw.stop()


if __name__ == "__main__":
    main()
