"""A stage to try looks and moves on without building the game: real sheets, the real body shader, the
real smears, and the bursts of particles with the numbers that stand in `src/vfx`.

A scene is a python function that is asked for every frame:

    from stage import Stage
    stage = Stage(160, 120)
    def scene(at, stage):          # `at` is the time in seconds
        stage.body("enemies/warrior_34.png", 0, 6, (80, 70), infection=...)
        if stage.now(1.0): stage.throw("POP", (80, 60))
    stage.film(scene, 4.0, "out.mp4")

Places are in pixels with y up, and a body stands on its place. Bursts are read from the Rust files, so
trying other numbers means changing them there. It draws no light and no weather.
"""

import math
import pathlib
import random
import re
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from flesh import film as write_film  # noqa: E402
from flesh import look, render  # noqa: E402
from game import REPO  # noqa: E402

CELL, FEET = 96, 79  # of the 3/4 sheets: the row the soles stand on
SMEARS = {"knight": 0, "warrior": 12, "risen": 16}
ROWS = {"down": 0, "right": 1, "up": 2, "left": 3}
KEY = (255, 0, 255)


def rgb(number):
    return (number >> 16 & 255, number >> 8 & 255, number & 255)


# --- what stands in the Rust files -------------------------------------------------------------------
def _pictures():
    source = (REPO / "src/vfx/specks.rs").read_text()
    names = re.search(r"pub enum Shape \{(.*?)\n\}", source, re.S)[1]
    names = re.findall(r"^\s+(\w+),", names, re.M)
    rows = source.split("const PICTURES")[1].split("];\nconst UPRIGHT")[0].split("= [", 1)[1]
    pictures = [re.findall(r'"([#+.]+)"', one) for one in re.findall(r"&\[(.*?)\]", rows, re.S)]
    return dict(zip(names, pictures)), pictures[len(names) :]


SHAPES, STREAKS = _pictures()
NUMBER = re.compile(r"-?[\d_]+\.\d*|-?\d+")


def _bursts():
    files = {path.stem: path.read_text() for path in sorted((REPO / "src/vfx").glob("*.rs"))}
    text = "\n".join(files.values())
    lists = {}
    for name, body in re.findall(r"const (\w+): &\[Color\] = &\[(.*?)\];", text, re.S):
        lists[name] = [int(h.replace("_", ""), 16) for h in re.findall(r"0x([0-9A-F_]+)", body)]
    single = {n: int(h.replace("_", ""), 16)
              for n, h in re.findall(r"const (\w+): Color = Color::srgb_u32\(0x([0-9A-F_]+)\)", text)}
    # By name, and by file and name for those that two files have.
    raw = {}
    for stem, source in files.items():
        for name, body in re.findall(r"(?:static|const) (\w+): Burst = Burst \{(.*?)\};", source, re.S):
            raw.setdefault(name, (stem, body))
            raw[f"{stem}.{name}"] = (stem, body)
    done = {"NONE": dict(count=0, shapes=["Dot"], colors=[0xFFFFFF], seconds=(0.3, 0.3), speed=(0, 0),
                         spread=0, rise=(0, 0), height=(0, 0), scatter=0, start=0, gravity=0, drag=0,
                         bounce=0)}

    def solve(name):
        if name in done:
            return done[name]
        stem, body = raw[name]
        base = re.search(r"\.\.(?:Burst::)?(\w+)", body)[1]
        burst = dict(solve(f"{stem}.{base}" if f"{stem}.{base}" in raw else base))
        for field, value in re.findall(r"^\s+(\w+): (&\[.*?\]|[^\n]*?),\n", body + "\n", re.S | re.M):
            if field == "shapes":
                burst[field] = re.findall(r"Shape::(\w+)", value)
            elif field == "colors":
                named = re.fullmatch(r"\w+", value.strip())
                found = re.findall(r"0x([0-9A-F_]+)|\b([A-Z][A-Z_]+)\b", value)
                burst[field] = lists[value.strip()] if named else [
                    int(h.replace("_", ""), 16) if h else single[n] for h, n in found if h or n in single]
            elif field in ("seconds", "speed", "rise", "height"):
                numbers = [float(n.replace("_", "")) for n in NUMBER.findall(value)]
                burst[field] = (numbers[0], numbers[-1])
            elif field != "leaves" and NUMBER.search(value):
                burst[field] = float(NUMBER.search(value)[0].replace("_", ""))
        done[name] = burst
        return burst

    for name in raw:
        try:
            solve(name)
        except (KeyError, TypeError):
            pass  # one built from something this can't read
    return done


BURSTS = _bursts()


class Speck:
    """One particle, as `Particle` in src/vfx/particles.rs moves it."""

    def __init__(self, burst, at, height, toward, force, colors, rng):
        roll = lambda key: rng.uniform(*burst[key])  # noqa: E731
        angle = rng.uniform(0, math.tau)
        way = (math.cos(angle), 0.6 * math.sin(angle))
        if toward:
            turn = math.atan2(toward[1], toward[0]) + math.radians(rng.uniform(-1, 1) * burst["spread"])
            way = (math.cos(turn), math.sin(turn))
        angle, far = rng.uniform(0, math.tau), rng.random() * burst["scatter"]
        speed = roll("speed") * force
        self.burst, self.colors = burst, colors or burst["colors"]
        self.x = at[0] + math.cos(angle) * far + way[0] * burst["start"]
        self.y = at[1] + 0.6 * math.sin(angle) * far + way[1] * burst["start"]
        self.vx, self.vy = way[0] * speed, way[1] * speed
        self.height, self.rise = height + roll("height"), roll("rise") * force
        self.age, self.seconds = 0.0, roll("seconds")

    def advance(self, dt):
        burst = self.burst
        self.age += dt
        self.rise -= burst["gravity"] * dt
        self.height += self.rise * dt
        self.x += self.vx * dt
        self.y += self.vy * dt
        slower = math.exp(-burst["drag"] * dt)
        self.vx, self.vy = self.vx * slower, self.vy * slower
        if self.height < 0:
            self.height, bounced = 0.0, -self.rise * burst["bounce"]
            keep = 0.0 if bounced < 24 else burst["bounce"]
            self.rise = bounced if keep else 0.0
            self.vx, self.vy = self.vx * keep, self.vy * keep
        return self.age < self.seconds

    def step(self, items):
        return items[min(int(self.age / self.seconds * len(items)), len(items) - 1)]

    def rows(self):
        name = self.step(self.burst["shapes"])
        if name == "Streak":
            eighth = round(math.atan2(self.vy + self.rise, self.vx) * 4 / math.pi) & 3
            return SHAPES[name] if eighth == 0 else STREAKS[{1: 1, 2: 0, 3: 2}[eighth]]
        return SHAPES[name]


class Stage:
    def __init__(self, width, height, ground=(66, 84, 60), fps=30, seed=3, backdrop=None):
        self.width, self.height, self.fps = width, height, fps
        self.backdrop = np.zeros((height, width, 3), np.uint8)
        self.backdrop[:] = ground
        if backdrop is not None:
            self.backdrop[:] = backdrop[:height, :width]
        self.rng = random.Random(seed)
        self.specks, self.frame, self.sheets = [], [], []
        self.at = self.previous = 0.0

    # --- what a scene may call ---
    def now(self, seconds):
        """Whether that moment falls into this frame."""
        return self.previous < seconds <= self.at or seconds == 0.0 == self.at

    def every(self, rate):
        """Whether something that happens `rate` times a second does in this frame."""
        return self.rng.random() < rate / self.fps

    def body(self, sheet, column, row, feet, behind=False, shift=(0, 0), white=False, **shown):
        """A frame of a sheet with 96 px cells. `shown` goes to the shader: see `look` in flesh.py."""
        if sheet not in self.sheets:
            self.sheets.append(sheet)
        shown.setdefault("clock", self.at)
        self.frame.append(("body", feet[1], self.sheets.index(sheet), column * CELL, row * CELL,
                           (feet[0] + shift[0], feet[1] + shift[1]), look(**shown), white))

    def smear(self, who, column, row, feet, over):
        self.frame.append(("smear", feet[1] + (-0.1 if over else 0.1), column, row, feet))

    def throw(self, burst, at, height=0.0, toward=None, amount=1.0, force=1.0, colors=None):
        burst = BURSTS[burst] if isinstance(burst, str) else {**BURSTS["NONE"], **burst}
        for _ in range(round(burst["count"] * amount)):
            self.specks.append(Speck(burst, at, height, toward, force, colors, self.rng))

    def dots(self, places, color, over=True):
        """Single pixels: [(x, y)] with y up."""
        self.frame.append(("dots", -1e6 if over else 1e6, list(places), color))

    def stain(self, at, reach, run=1.0, seed=0.3, tones=(0x270D0A, 0x320006, 0x6C000D, 0xA60011)):
        """Blood on the ground, as src/vfx/stains.wesl draws a settled mark; `run` is how far it has run
        out, from 0 to 1."""
        if run <= 0.02:
            return

        def draw(out, stage):
            wide, high = int(reach[0] * 1.5) + 3, int(reach[1] * 1.5) + 3
            ys, xs = np.mgrid[-high : high + 1, -wide : wide + 1]
            around = np.arctan2(ys / reach[1], xs / reach[0])
            roll, uneven = seed * math.tau, min(max(reach[0] / 10, 0.15), 1)
            arms = (np.sin(around * 2 + roll) * 0.06
                    + np.sin(around * (3 + int(seed * 2.99)) + roll * 3) * 0.12
                    + np.sin(around * (6 + int(seed * 7 % 1 * 3.99)) + roll * 5) * 0.09)
            grain = np.random.default_rng(int(seed * 999)).random(xs.shape) - 0.5
            depth = np.hypot(xs / reach[0], ys / reach[1]) + grain * 0.16 * uneven
            wet = depth < run * (0.9 + arms * uneven * (0.5 + run * 0.5))
            side = lambda x, y: np.roll(wet, (y, x), (0, 1))  # noqa: E731
            tone = np.where(~side(0, 1) | ~side(-1, 0), 0, 1)
            rim = side(0, -1) & side(1, 0) & (~side(0, -2) | ~side(2, 0)) & (grain < 0.1)
            tone[rim & (tone == 1)] = 2
            for y, x in zip(*np.nonzero(wet)):
                stage._dot(out, at[0] + x - wide, at[1] + y - high, rgb(tones[tone[y, x]]))

        self.frame.append(("paint", 2e6, draw))

    def paint(self, draw, over=False):
        """`draw(picture, stage)` paints on the frame itself, under or over everyone."""
        self.frame.append(("paint", -1e6 if over else 1e6, draw))

    # --- drawing ---
    def film(self, scene, seconds, out, zoom=4, stills=None):
        """Films `scene`; `stills=(path, [seconds])` also saves those moments one above another."""
        pictures = self.pictures(scene, seconds)
        write_film(pictures, out, zoom=zoom, fps=self.fps)
        if stills:
            save_stills(pictures, self.fps, *stills)
        return pictures

    def pictures(self, scene, seconds):
        frames, draws, slots = [], [], 1
        for number in range(int(seconds * self.fps)):
            self.previous, self.at, self.frame = self.at, number / self.fps, []
            scene(self.at, self)
            dt = 1 / self.fps
            self.specks = [one for one in self.specks if one.advance(dt)]
            specks = [(one.y, one.x, one.y + one.height, one.rows(), one.step(one.colors))
                      for one in self.specks]
            frames.append((self.frame, specks))
            slots = max(slots, sum(1 for item in self.frame if item[0] == "body"))
        for frame, _ in frames:
            row = [(item[2], item[3], item[4], 0.0, item[6]) for item in frame if item[0] == "body"]
            nothing = (0, 0, 0, 0.0, look())
            draws.append(row + [nothing] * (slots - len(row)))
        sprites = render(self.sheets, draws, slots, key=KEY) if self.sheets else [None] * len(frames)
        smears = np.array(Image.open(REPO / "assets/vfx/swings.png").convert("RGBA"))
        return [self._compose(frame, specks, cells, smears) for (frame, specks), cells
                in zip(frames, sprites)]

    def _compose(self, frame, specks, cells, smears):
        out = self.backdrop.copy()
        things, slot = [], 0
        for item in frame:
            if item[0] == "body":
                pixels = cells[:, slot * CELL : slot * CELL + CELL]
                slot += 1
                mask = (pixels != KEY).any(-1)
                if item[7]:
                    pixels = np.full_like(pixels, 255)
                x, y = item[5]
                things.append((item[1], pixels, mask, x - CELL / 2, y + FEET))
            elif item[0] == "smear":
                _, depth, column, row, (x, y) = item
                cell = smears[row * 160 : row * 160 + 160, column * 160 : column * 160 + 160]
                things.append((depth, cell[..., :3], cell[..., 3] > 0, x - 80, y + FEET + 32))
            elif item[0] == "dots":
                things.append((item[1], item[2], item[3]))
            else:
                things.append((item[1], item[2]))
        for depth, x, y, rows, color in specks:
            things.append((depth, rows, x, y, rgb(color)))
        # The farther up the map, the farther back.
        for thing in sorted(things, key=lambda thing: -thing[0]):
            if len(thing) == 2:
                thing[1](out, self)
            elif len(thing) == 3:
                for x, y in thing[1]:
                    self._dot(out, x, y, thing[2])
            elif isinstance(thing[1], list):
                self._shape(out, *thing[1:])
            else:
                self._stamp(out, *thing[1:])
        return out

    def _dot(self, out, x, y, color):
        column, row = int(math.floor(x)), self.height - 1 - int(math.floor(y))
        if 0 <= column < self.width and 0 <= row < self.height:
            out[row, column] = color

    def _shape(self, out, rows, x, y, color):
        left, top = round(x - len(rows[0]) / 2), round(y + len(rows) / 2)
        for down, line in enumerate(rows):
            for along, mark in enumerate(line):
                if mark != ".":
                    share = 1.0 if mark == "#" else 0.69
                    self._dot(out, left + along, top - 1 - down, tuple(int(c * share) for c in color))

    def _stamp(self, out, pixels, mask, left, top):
        x, y = round(left), self.height - round(top)
        height, width = mask.shape
        x0, y0 = max(x, 0), max(y, 0)
        x1, y1 = min(x + width, self.width), min(y + height, self.height)
        if x0 < x1 and y0 < y1:
            part = np.s_[y0 - y : y1 - y, x0 - x : x1 - x]
            out[y0:y1, x0:x1][mask[part]] = pixels[part][mask[part]]


def save_stills(pictures, fps, path, moments, columns=4, zoom=3):
    chosen = [pictures[min(int(at * fps), len(pictures) - 1)] for at in moments]
    chosen += [np.zeros_like(chosen[0])] * (-len(chosen) % columns)
    rows = [np.hstack(chosen[i : i + columns]) for i in range(0, len(chosen), columns)]
    Image.fromarray(np.vstack(rows).repeat(zoom, 0).repeat(zoom, 1)).save(path)
