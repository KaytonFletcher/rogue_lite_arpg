"""Fails if the committed sheets are not what the tools draw: someone changed a tool and forgot
rebuild.sh, or touched up a sheet by hand, which the next rebuild would undo.

tools/sprites/rebuild.sh && python3 tools/sprites/same.py

Compares pixels, because the same picture can be packed into different bytes.
"""
import io
import subprocess
import sys

import numpy as np
from PIL import Image


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, check=True).stdout


def content(data, name):
    return np.array(Image.open(io.BytesIO(data)).convert("RGBA")) if name.endswith(".png") else data


def main():
    found = git("status", "--porcelain", "--no-renames", "assets", "src/vfx/wounds").decode()
    different = []
    for line in found.splitlines():
        state, name = line[:2], line[3:]
        if "?" in state or "D" in state:
            different.append(name)
            continue
        with open(name, "rb") as file:
            now = content(file.read(), name)
        if not np.array_equal(now, content(git("show", f"HEAD:{name}"), name)):
            different.append(name)
    for name in different:
        print(f"::error file={name}::not what tools/sprites/rebuild.sh draws")
    print("the committed art is what the tools draw" if not different else f"{len(different)} differ")
    sys.exit(bool(different))


if __name__ == "__main__":
    main()
