"""A player for the headless game: sees warriors and their wind-ups, dodges, hits back, walks."""

import math
import random

import cv2
import numpy as np

from game import ROOT, health, navy, playing, reticle, scenery

C = np.array([320.0, 180.0])

WARRIOR = cv2.imread(ROOT + "assets/enemies/warrior_34.png", cv2.IMREAD_UNCHANGED)


def cell(sh, r, c):
    q = sh[r * 96 : r * 96 + 96, c * 96 : c * 96 + 96]
    ys, xs = np.nonzero(q[..., 3])
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    return (
        q[y0:y1, x0:x1, :3].copy(),
        ((q[y0:y1, x0:x1, 3] > 200) * 255).astype(np.uint8),
        np.array([x0 - 48, y0 - 48]),
    )


# The two frames of his chop with the sword up (tools/sprites/sheet34.py has the rows).
RAISING = {(d, c): cell(WARRIOR, 9 + d, c) for d in range(4) for c in (1, 2)}


def sprite(im, t, lo, hi):
    """Best match of a drawn frame inside the box: (score, centre)."""
    px, m, o = t
    x0, y0 = np.maximum(np.array(lo, int), 0)
    x1, y1 = np.minimum(np.array(hi, int), [640, 360])
    r = im[y0:y1, x0:x1]
    if r.shape[0] < px.shape[0] or r.shape[1] < px.shape[1]:
        return 1e9, None
    d = cv2.matchTemplate(r, px, cv2.TM_SQDIFF, mask=cv2.merge([m] * 3))
    k = np.unravel_index(np.argmin(d), d.shape)
    return float(d[k]) / (m > 0).sum(), np.array([k[1] + x0, k[0] + y0]) - o


def windup(im, me):
    """The warrior near the knight that looks most like one raising its blade: how badly it matches
    (0 is perfect; other light and blood on it bring that to 3000), where, and which frame."""
    best = (1e9, None, None)
    for (d, c), t in RAISING.items():
        s, p = sprite(im, t, me - 95, me + 95)
        if s < best[0]:
            best = (s, p, (d, c))
    return best


def keys(v):
    """The keys that walk along `v`."""
    k = int((math.degrees(math.atan2(v[1], v[0])) % 360 + 22.5) // 45) % 8
    return [("d",), ("d", "s"), ("s",), ("s", "a"), ("a",), ("a", "w"), ("w",), ("w", "d")][k]


def navy_at(im, me):
    """The middles of all warriors in sight, nearest first."""
    k = navy(im)
    k[:36, :140] = 0
    k[325:] = 0
    n, _, st, ce = cv2.connectedComponentsWithStats(
        cv2.morphologyEx(k.astype(np.uint8), cv2.MORPH_CLOSE, np.ones((5, 5), np.uint8)), 8
    )
    return sorted(
        [ce[j] for j in range(1, n) if 45 < st[j][4] < 900 and np.hypot(*(ce[j] - me)) > 12],
        key=lambda p: np.hypot(*(p - me)),
    )


class Bot:
    """Finds its way over a drawn map, fights what comes near and dodges every blade that goes up. It
    knows only what is on screen: it follows the ground from frame to frame to tell where it is."""

    def __init__(s, g, m, start):
        s.g, s.m = g, m
        s.f = 0
        s.prev = None
        s.ban = []
        s.still = {}
        s.boxes = scenery("Moor")
        s.look(start)
        s.loaded = False
        s.state = "go"
        s.lost = 0
        s.plan = None
        s.rest = s.turn = s.swing = 0
        s.dodges = []

    def gray(s, im):
        a = cv2.cvtColor(im, cv2.COLOR_BGR2GRAY).astype(np.float32)
        a = a - cv2.GaussianBlur(a, (0, 0), 6)
        a[:36, :140] = 0
        a[330:] = 0
        return a

    def look(s, start=None):
        im = s.g.im
        pos, sc = reticle(im)
        s.ok = sc < 1500
        if not s.ok:
            s.lost += 1
            return False
        s.lost = 0
        me = pos - s.g.aim
        gr = s.gray(im)
        if start is not None:
            s.cam = np.array(start, float) - (me - C)
            s.world = np.array(start, float)
        else:
            M = 26
            tp = s.prev[60 + M : 320 - M, 20 + M : 620 - M]
            res = cv2.matchTemplate(gr[60:320, 20:620], tp, cv2.TM_CCOEFF_NORMED)
            _, q, _, mx = cv2.minMaxLoc(res)
            s.q = q
            if q > 0.3:
                s.cam = s.cam - np.array([mx[0] - M, mx[1] - M], float)
            s.world = s.cam + (me - C)
        s.prev = gr
        s.me = me
        s.find(im)
        s.hp = health(im)
        return True

    def find(s, im):
        k = navy(im)
        k[:36, :140] = 0
        k[325:] = 0
        k = cv2.morphologyEx(k.astype(np.uint8), cv2.MORPH_CLOSE, np.ones((5, 5), np.uint8))
        n, lab, st, ce = cv2.connectedComponentsWithStats(k, 8)
        s.en = []
        now = {}
        for j in range(1, n):
            x, y, w, h, a = st[j]
            if a < 45 or a > 900 or w > 1.35 * h:
                continue
            d = ce[j] - s.me
            if np.hypot(*d) < 12 and a < 110:
                continue
            p = s.cam + (ce[j] - C)
            if any(np.hypot(*(p - q)) < 15 for q in s.ban):
                continue
            if any(x0 <= p[0] <= x1 and y0 <= p[1] <= y1 for x0, y0, x1, y1, _ in s.boxes):
                continue
            # Anything that keeps to the pixel for two seconds is a body or a rag on the ground.
            old = min(
                s.still.items(),
                key=lambda kv: abs(kv[0][0] - p[0]) + abs(kv[0][1] - p[1]),
                default=None,
            )
            age = 0
            if (
                old
                and abs(old[0][0] - p[0]) + abs(old[0][1] - p[1]) < 2.5
                and abs(old[1][1] - a) < 0.15 * a + 4
            ):
                age = old[1][0] + 1
            now[(p[0], p[1])] = (age, a, s.f)
            if age > 26:
                s.ban.append(p.copy())
                continue
            s.en.append((np.hypot(*d), d, p, a))
        for kk, vv in s.still.items():
            if s.f - vv[2] < 90 and not any(abs(kk[0] - q[0]) + abs(kk[1] - q[1]) < 6 for q in now):
                now[kk] = vv
        s.still = now
        s.en.sort(key=lambda e: e[0])

    def tick(s, keys, aim=None, click=False):
        s.g.hold(keys)
        if aim is not None:
            s.g.aim_at(aim)
        s.g.mouse(click)
        s.g.step()
        s.f += 1
        if not playing(s.g.im) and s.f > 3:
            s.loaded = True
            s.lost += 1
            return False
        ok = s.look()
        if s.f % 30 == 0:
            print(
                s.g.n,
                s.state,
                "pos",
                s.world.round().tolist() if ok else None,
                "hp",
                getattr(s, "hp", None),
                "en",
                [(int(e[0]), int(e[3])) for e in getattr(s, "en", [])[:5]],
                flush=True,
            )
        return ok

    FEET = np.array([0.0, 24.0])

    def walk(s, goal, limit=900, near=20, fight=True, speed_look=True):
        """Goes to a point of the map (pixels), fighting whatever comes near. True when it is there."""
        goal = np.array(goal, float)
        path = None
        t = 0
        last = s.world.copy()
        stuck = 0
        while t < limit:
            if fight and s.en and s.en[0][0] < 190:
                if not s.fight():
                    return False
                path = None
            feet = s.world + s.FEET
            if np.hypot(*(goal - feet)) < near:
                return True
            if path is None or t % 40 == 0:
                path = s.m.path(feet, goal)
            if not path:
                path = [feet, goal]
            k = int(np.argmin([np.hypot(*(p - feet)) for p in path]))
            to = path[min(k + 4, len(path) - 1)]
            far = path[min(k + 14, len(path) - 1)]
            v = to - feet
            a = far - feet
            a = a / max(np.hypot(*a), 1) * 95
            cur = s.g.aim
            a = cur + (a - cur) * 0.25
            if np.hypot(*a) < 40:
                a = np.array([a[1], -a[0]]) + a / max(np.hypot(*a), 1) * 50
            if not s.tick(keys(v), a):
                if s.lost > 6 or s.loaded:
                    return False
                continue
            t += 1
            if t % 15 == 0:
                if np.hypot(*(s.world - last)) < 12:
                    stuck += 1
                    w = np.array([-v[1], v[0]]) * (1 if stuck % 2 else -1)
                    [s.tick(keys(w), a) for _ in range(6)]
                    path = None
                last = s.world.copy()
        return False

    def clear(s, u, n=6):
        f = s.world + s.FEET
        return sum(s.m.free(f + u * r) for r in range(12, 12 * n + 1, 12))

    def dash(s, u, aim):
        s.g.p.keyboard.down(" ")
        ok = s.tick(keys(u), aim)
        s.g.p.keyboard.up(" ")
        s.dodges.append(s.g.n)
        return ok

    def fight(s, limit=1500):
        s.state = "fight"
        t = 0
        calm = 0
        route = None
        while t < limit:
            t += 1
            s.rest -= 1
            s.swing -= 1
            if s.lost > 30 or s.loaded:
                return False
            near = [e for e in s.en if e[0] < 230]
            if not near:
                calm += 1
                s.tick(())
                if calm > 12:
                    break
                continue
            calm = 0
            d, v, p, _ = near[0]
            aim = v / max(d, 1) * max(min(d, 100), 45)
            if s.plan is None and s.rest <= 0 and d < 110:
                sc, q, w = windup(s.g.im, s.me)
                if (
                    sc < 3400
                    and np.hypot(*(q - s.me)) < 82
                    and any(np.hypot(*(e[1] + s.me - q)) < 30 for e in s.en)
                ):
                    s.plan = [4, q - s.me, w]
            if s.plan:
                s.plan[0] -= 1
                if s.plan[0] > 0:
                    s.tick((), aim)
                    continue
                to = s.plan[1] / max(np.hypot(*s.plan[1]), 1)
                s.plan = None
                s.rest = 17
                s.turn += 1
                best = None
                for k in range(8):
                    u = np.array([math.cos(k * math.pi / 4), math.sin(k * math.pi / 4)])
                    c = float(np.dot(u, to))
                    room = s.clear(u)
                    # through him, past his side, or back, in turn; never into a wall or another blade
                    want = [abs(c) < 0.4, c > 0.8, abs(c) < 0.4, c < -0.8][s.turn % 4]
                    crowd = sum(1 for e in near[1:] if np.hypot(*(e[1] - u * 66)) < 48)
                    sc = room * 0.5 + 3 * want - 2.5 * crowd + random.random() * 0.2
                    if best is None or sc > best[0]:
                        best = (sc, u)
                u = best[1]
                s.dash(u, aim)
                for _ in range(8):
                    s.tick((), (s.en[0][1] if s.en and s.en[0][0] < 140 else v) / 1.0)
                continue
            crowd = sum(e[0] < 75 for e in near)
            if d > 46:
                if t % 6 == 1 or route is None:
                    route = s.m.path(s.world + s.FEET, p + s.FEET)
                go = v
                if d > 90 and route and len(route) > 3:
                    f = s.world + s.FEET
                    k = int(np.argmin([np.hypot(*(q - f)) for q in route]))
                    go = route[min(k + 3, len(route) - 1)] - f
                s.tick(keys(go), aim)
            elif s.swing <= 0:
                s.swing = 12
                for q in range(3):
                    s.tick(keys(v) if d > 30 and q < 1 else (), aim, click=q < 2)
            else:
                s.tick((), aim)
        s.state = "go"
        s.g.mouse(False)
        return True


def T(c, r):
    return np.array([(c + 0.5) * 32, (r + 0.5) * 32])
