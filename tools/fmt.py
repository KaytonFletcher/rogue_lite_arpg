#!/usr/bin/env python3
"""Formats changed Rust files the way CI's nightly rustfmt does, which can't be installed in a cloud
session: the stable one, then comments wrapped at 100 columns, which only the nightly one does.

python3 tools/fmt.py            every .rs file that differs from the last commit
python3 tools/fmt.py FILE ...
"""

import os
import re
import subprocess
import sys

WIDTH = 100
COMMENT = re.compile(r"^(\s*(?:///|//!|//) )(.*)$")
# A line that starts one of these doesn't take up what is left over from the line before.
OWN_LINE = re.compile(r"^([-*|#>]|\d+\.|```| )")


def wrapped(lines):
    """Moves what sticks out of a comment line to the start of the next, as rustfmt does."""
    out, i = [], 0
    lines = list(lines)
    while i < len(lines):
        line = lines[i]
        found = COMMENT.match(line)
        if len(line) <= WIDTH or not found or "](" in line or " " not in found.group(2):
            out.append(line)
            i += 1
            continue
        start, text = found.groups()
        cut = text.rfind(" ", 0, WIDTH - len(start) + 1)
        if cut <= 0 or text.startswith("|"):
            out.append(line)
            i += 1
            continue
        out.append(start + text[:cut])
        rest = text[cut + 1 :]
        after = COMMENT.match(lines[i + 1]) if i + 1 < len(lines) else None
        if after and after.group(1) == start and not OWN_LINE.match(after.group(2)):
            lines[i + 1] = start + rest + " " + after.group(2)
        else:
            indent = "  " if re.match(r"[-*] ", text) else ""
            lines.insert(i + 1, start + indent + rest)
        i += 1
    return out


def changed():
    found = subprocess.run(
        ["git", "status", "--porcelain", "--no-renames"], capture_output=True, text=True, check=True
    ).stdout
    names = [line[3:] for line in found.splitlines()]
    return [name for name in names if name.endswith(".rs") and os.path.exists(name)]


def main():
    os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    files = sys.argv[1:] or changed()
    if not files:
        return
    subprocess.run(
        ["rustfmt", "--edition", "2024", *files],
        env={**os.environ, "RUSTUP_TOOLCHAIN": "stable"},
        stderr=subprocess.DEVNULL,
        check=True,
    )
    for name in files:
        with open(name) as file:
            before = file.read()
        after = "\n".join(wrapped(before.split("\n")))
        if after != before:
            print("wrapped comments in", name)
            with open(name, "w") as file:
                file.write(after)


if __name__ == "__main__":
    main()
