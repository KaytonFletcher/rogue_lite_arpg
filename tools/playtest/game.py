"""The deployed web build, driven one frame at a time in a headless browser.

The page's clock is replaced, so the game runs at exactly GFPS frames a second (30, or set the
environment variable) however slowly this machine draws them, and every frame can be kept. The page
is 640 by 360 pixels: one pixel of a picture is one pixel of the art.

[`Game`] steps, holds keys, aims and clicks; [`Map`] knows what is in the way, from the recipes in
assets/config; the functions at the end read things off a picture.
"""

import base64
import functools
import heapq
import http.server
import json
import math
import os
import re
import shutil
import threading
from pathlib import Path

import cv2
import numpy as np
from playwright.sync_api import sync_playwright

REPO = Path(__file__).resolve().parents[2]
ROOT = f"{REPO}/"
WORK = Path(os.environ.get("PLAYTEST_DIR", REPO / ".playtest"))
FPS = int(os.environ.get("GFPS", "30"))
BROWSER = WORK / "browser" / "chrome-headless-shell"
# WebGPU in software. Without these the canvas stays black.
FLAGS = (
    "--enable-unsafe-webgpu --enable-features=Vulkan --ignore-gpu-blocklist "
    "--enable-unsafe-swiftshader --use-webgpu-adapter=swiftshader --use-vulkan=swiftshader "
    "--use-angle=swiftshader --js-flags=--expose-gc --font-render-hinting=none "
    "--force-color-profile=srgb"
).split()
CLOCK = """()=>{const step=1000/(+FPS_);const rn=performance.now.bind(performance);let base=0,t0=rn();const now=()=>base+Math.min(rn()-t0,step*.98);
window.__f=0;window.__allow=1e9;Performance.prototype.now=()=>now();const q=[];let id=0;const r=window.requestAnimationFrame.bind(window);
window.requestAnimationFrame=c=>{q.push([++id,c]);return id};window.cancelAnimationFrame=i=>{const k=q.findIndex(e=>e[0]===i);if(k>=0)q.splice(k,1)};
const tick=()=>{if(window.__allow>0&&q.length){window.__allow--;window.__f++;base+=step;t0=rn();const l=q.splice(0);l.forEach(e=>e[1](base));
 if(window.__want){const w=window.__want;window.__want=null;w()}}r(tick)};r(tick);
window.__step=()=>new Promise((d,no)=>{window.__want=d;window.__allow=1;setTimeout(()=>no(Error('the game has stopped')),90000)});}"""
AIM = """()=>{for(const t of ['pointermove','pointerrawupdate'])window.addEventListener(t,e=>{if(e.isTrusted)e.stopImmediatePropagation()},true);
window.__aim=(dx,dy)=>{const c=document.querySelector('canvas');for(const t of ['pointerrawupdate','pointermove']){const e=new PointerEvent(t,{bubbles:true,movementX:dx,movementY:dy,pointerId:1,pointerType:'mouse',clientX:320,clientY:180,button:-1,buttons:0});e.getCoalescedEvents=()=>[e];c.dispatchEvent(e)}}}"""


def serve(folder):
    """The address of a web server for `folder` that lasts as long as this program."""

    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *_):
            pass

    handler = functools.partial(Quiet, directory=str(folder))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{server.server_port}/"


class Game:
    """`build` is a folder in .playtest (V, M or one that arena.py made); the frames go to `out`
    there. `im` is always the last picture. In a build that `arena.py --watched` made, `state` says where
    everyone is (`src/playtest.rs`)."""

    def __init__(s, build, out):
        s.pw = sync_playwright().start()
        s.b = s.pw.chromium.launch(executable_path=str(BROWSER), args=FLAGS)
        s.p = s.b.new_page(viewport={"width": 640, "height": 360}, device_scale_factor=0.5)
        s.p.on("pageerror", lambda e: print("ERR", str(e)[:200], flush=True))
        s.p.on("console", lambda m: "ERROR" in m.text and print("ERR", m.text[:600], flush=True))
        s.state = None
        s.p.on("console", s._read)
        s.p.add_init_script("(" + CLOCK.replace("FPS_", str(FPS)) + ")()")
        s.p.goto(serve(WORK / build))
        s.out = WORK / out
        shutil.rmtree(s.out, ignore_errors=True)
        s.out.mkdir(parents=True)
        s.n = 0
        s.keys = set()
        s.aim = np.zeros(2)
        s.down = False
        s.p.wait_for_timeout(9000)
        s.p.evaluate("window.__allow=0")
        s.cdp = s.p.context.new_cdp_session(s.p)
        s.p.wait_for_timeout(400)

    def _read(s, message):
        text = message.text
        if "WATCH {" in text:
            s.state = json.loads(text[text.index("WATCH {") + 6 : text.rindex("}") + 1])

    def play(s):
        """From the title screen into the game, with the reticle where `aim` says."""
        begin(s, 4)
        for _ in range(400):
            s.step(save=False)
            if playing(s.im):
                break
            s.p.wait_for_timeout(60)
        else:
            raise SystemExit("the game never started: look at the last frames")
        s.calibrate()
        for _ in range(3):
            s.step()

    def step(s, save=True, look=True):
        """One frame of the game. Without `look` nobody sees it, which is faster."""
        s.p.evaluate("window.__step()")
        if not look:
            s.n += 1
            if s.n % 8 == 0:
                s.p.evaluate("gc()")
            return s.im
        raw = base64.b64decode(
            s.cdp.send("Page.captureScreenshot", {"format": "png", "optimizeForSpeed": True})[
                "data"
            ]
        )
        if save:
            open(f"{s.out}/{s.n:05d}.png", "wb").write(raw)
            s.n += 1
            if s.n % 8 == 0:
                s.p.evaluate("gc()")
        s.im = cv2.imdecode(np.frombuffer(raw, np.uint8), 1)
        return s.im

    def calibrate(s):
        """Throws the reticle to the far right, where its place is known: nobody can read it."""
        s.p.evaluate(AIM)
        s.p.evaluate("window.__aim(200000,0)")
        s.aim = np.array([120.0, 0.0])

    def aim_at(s, v):
        """Moves the reticle to `v` pixels from the knight, right and down."""
        v = np.array(v, float)
        L = np.hypot(*v)
        v = v * min(1, 110 / max(L, 1e-6))
        d = np.round((v - s.aim) * 2)
        if abs(d).max() < 2:
            return
        s.p.evaluate(f"window.__aim({int(d[0])},{int(d[1])})")
        s.aim = s.aim + d * 0.5
        L = np.hypot(*s.aim)
        if L > 120:
            s.aim *= 120 / L

    def hold(s, ks):
        """Holds exactly these keys."""
        ks = set(ks)
        for k in s.keys - ks:
            s.p.keyboard.up(k)
        for k in ks - s.keys:
            s.p.keyboard.down(k)
        s.keys = ks

    def mouse(s, on):
        if on != s.down:
            (s.p.mouse.down if on else s.p.mouse.up)()
            s.down = on


# ---- the maps ------------------------------------------------------------------------------
def recipe():
    return open(ROOT + "assets/config/map_recipes.ron").read()


def solids():
    s = open(ROOT + "assets/config/props.ron").read()
    out = {}
    for m in re.finditer(r'"(\w+)": \((.*?)\n        \),', s, re.S):
        k = re.search(r"solid: \w+\(\((\d+), (\d+)\)\)", m.group(2))
        if k:
            out[m.group(1)] = (int(k.group(1)), int(k.group(2)))
    return out


G = 8


class Map:
    """Where one can walk on a drawn map, in pixels from its upper left corner."""

    def __init__(s, name):
        t = recipe()
        i = t.index(f'"{name}": (')
        nxt = re.search(r'\n        "\w+": \(\n            floor', t[i + 20 :])
        t = t[i : i + 20 + nxt.start()] if nxt else t[i : t.index("\n    hub: (")]
        gl = re.findall(r'"([^"]+)"', t[t.index("glyphs: [") : t.index("],", t.index("glyphs: ["))])
        s.gl = gl
        s.w, s.h = len(gl[0]) * 32, len(gl) * 32
        occ = np.zeros((s.h // G, s.w // G), bool)
        for r, row in enumerate(gl):
            for c, ch in enumerate(row):
                if ch in "%~o":
                    occ[r * 4 : r * 4 + 4, c * 4 : c * 4 + 4] = True
        sol = solids()
        s.n = 0
        for m in re.finditer(r'"(\w+)": \[((?:\s*\(-?\d+, -?\d+\),?)+)\s*\]', t):
            if m.group(1) not in sol:
                continue
            w, h = sol[m.group(1)]
            for x, y in re.findall(r"\((-?\d+), (-?\d+)\)", m.group(2)):
                x, y = int(x), int(y)
                s.n += 1
                a = lambda v, n: max(0, min(n, v))
                occ[
                    a(int((y - h) // G), occ.shape[0]) : a(int(-(-y // G)), occ.shape[0]),
                    a(int((x - w / 2) // G), occ.shape[1]) : a(
                        int(-(-(x + w / 2) // G)), occ.shape[1]
                    ),
                ] = True
        s.raw = occ
        k = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (3, 3))
        s.occ = cv2.dilate(occ.astype(np.uint8), k, iterations=2) > 0
        s.dist = cv2.distanceTransform((~s.occ).astype(np.uint8), cv2.DIST_L2, 3)

    def free(s, p):
        r, c = int(p[1] // G), int(p[0] // G)
        return 0 <= r < s.occ.shape[0] and 0 <= c < s.occ.shape[1] and not s.occ[r, c]

    def near(s, p):
        r0, c0 = int(p[1] // G), int(p[0] // G)
        rr, cc = np.nonzero(~s.occ)
        k = np.argmin((rr - r0) ** 2 + (cc - c0) ** 2)
        return int(rr[k]), int(cc[k])

    def path(s, a, b):
        A, Bq = s.near(a), s.near(b)
        q = [(0, A)]
        best = {A: 0}
        prev = {}
        while q:
            f, u = heapq.heappop(q)
            if u == Bq:
                break
            for dr in (-1, 0, 1):
                for dc in (-1, 0, 1):
                    v = (u[0] + dr, u[1] + dc)
                    if (
                        (dr or dc)
                        and 0 <= v[0] < s.occ.shape[0]
                        and 0 <= v[1] < s.occ.shape[1]
                        and not s.occ[v]
                    ):
                        if dr and dc and (s.occ[u[0] + dr, u[1]] or s.occ[u[0], u[1] + dc]):
                            continue
                        g = best[u] + math.hypot(dr, dc) * (1 + 1.2 / (s.dist[v] + 0.5))
                        if g < best.get(v, 1e18):
                            best[v] = g
                            prev[v] = u
                            heapq.heappush(q, (g + math.hypot(v[0] - Bq[0], v[1] - Bq[1]), v))
        out = [Bq]
        while out[-1] != A:
            if out[-1] not in prev:
                return []
            out.append(prev[out[-1]])
        return [np.array([(c + 0.5) * G, (r + 0.5) * G]) for r, c in out[::-1]]


# ---- what is on screen ---------------------------------------------------------------------
_r = cv2.imread(ROOT + "assets/ui/reticle.png", cv2.IMREAD_UNCHANGED)
RET, RMASK = _r[..., :3], ((_r[..., 3] > 250) * 255).astype(np.uint8)


def reticle(im):
    """Where the reticle is, and how badly it matches: over 1500 it isn't there."""
    d = cv2.matchTemplate(im, RET, cv2.TM_SQDIFF, mask=cv2.merge([RMASK] * 3))
    _i = np.unravel_index(np.argmin(d), d.shape)
    return np.array([_i[1] + 6.5, _i[0] + 6.5]), float(d.min()) / max((RMASK > 0).sum(), 1)


CLICK = """([x,y,t])=>{const c=document.querySelector('canvas');c.focus();const m={pointermove:[-1,0],pointerdown:[0,1],pointerup:[0,0]}[t];const e=new PointerEvent(t,{bubbles:true,cancelable:true,pointerId:1,pointerType:'mouse',isPrimary:true,clientX:x,clientY:y,button:m[0],buttons:m[1]});e.getCoalescedEvents=()=>[e];c.dispatchEvent(e)}"""


def begin(g, frames):
    for _ in range(frames):
        g.step()
    g.p.evaluate(CLICK, [640, 408, "pointermove"])
    [g.step() for _ in range(10)]
    g.p.evaluate(CLICK, [640, 408, "pointerdown"])
    [g.step() for _ in range(4)]
    g.p.evaluate(CLICK, [640, 408, "pointerup"])


def health(im):
    """The length of the red bar, about 100 when full."""
    b = im[8:18, 24:130].astype(int)
    return int(((b[..., 2] > 110) & (b[..., 1] < 60)).any(0).sum())


def playing(im):
    return health(im) > 20


def navy(im):
    """Pixels as blue as a Kingdom tabard."""
    i = im.astype(int)
    b, gg, r = i[..., 0], i[..., 1], i[..., 2]
    return ((b - r) > 22) & (b > 48) & (b < 125) & ((gg - r) < 15) & ((gg - r) > -8)


def scenery(name):
    """Boxes on the map where a prop is as blue as a soldier."""
    t = open(ROOT + "assets/config/props.ron").read()
    sheets = {
        k: cv2.imread(ROOT + f"assets/props/{k}.png", cv2.IMREAD_UNCHANGED)
        for k in ("home", "faded", "war")
    }
    spec = {}
    for m in re.finditer(r'"(\w+)": \((.*?)\n        \),', t, re.S):
        for kind, art in (("look", "home"), ("look", "faded"), ("war", "war")):
            k = re.search(kind + r": \(frames: \[(.*?)\], foot: \((\d+), (\d+)\)", m.group(2))
            if not k:
                continue
            fx, fy = int(k.group(2)), int(k.group(3))
            box = None
            for f in re.findall(r"\((\d+), (\d+), (\d+), (\d+)\)", k.group(1))[:3]:
                x, y, w, h = map(int, f)
                c = sheets[art][y : y + h, x : x + w]
                if c.size == 0:
                    continue
                n = navy(c[..., :3]) & (c[..., 3] > 128)
                if n.sum() > 30:
                    yy, xx = np.nonzero(n)
                    bb = (xx.min() - fx, yy.min() - fy, xx.max() - fx, yy.max() - fy)
                    box = bb
            if box:
                spec.setdefault(m.group(1), []).append(box)
    r = recipe()
    i = r.index(f'"{name}": (')
    r = r[i:]
    nx = re.search(r'\n        "\w+": \(\n            floor', r[20:])
    r = r[: 20 + nx.start()] if nx else r[: r.index("\n    hub: (")]
    out = []
    for m in re.finditer(r'"(\w+)": \[((?:\s*\(-?\d+, -?\d+\),?)+)\s*\]', r):
        for bb in spec.get(m.group(1), []):
            for x, y in re.findall(r"\((-?\d+), (-?\d+)\)", m.group(2)):
                x, y = int(x), int(y)
                X = max(abs(bb[0]), abs(bb[2]))
                out.append((x - X - 5, y + bb[1] - 5, x + X + 5, y + bb[3] + 5, m.group(1)))
    return out
