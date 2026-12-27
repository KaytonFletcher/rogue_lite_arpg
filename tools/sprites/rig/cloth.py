"""The knight's cape: a small net of points hung from the shoulders, swung by the body's motion.

It is solved between the drawn frames, and a loop is run until it repeats, so the last frame of a
walk hands over to the first.
"""
import numpy as np

from space import v

ROWS, ACROSS = 6, 5
# Down each column; uneven, because the hem is torn.
LENGTH = np.array([3.65, 4.0, 3.55, 3.95, 3.5])
TOP = np.linspace(-5.8, 5.8, ACROSS)
HEM = np.linspace(-7.0, 7.0, ACROSS)
SUBSTEPS = 12


def anchors(j, build):
    # The cloth lies on top of the shoulders and falls behind them.
    return np.array([j.at["pelvis"] + j.chest_turn @ v(x, -2.4 - 0.5 * (1 - abs(x) / 5.8),
                                                       build.shoulder + 1.7 - x * x * 0.03)
                     for x in TOP])


def hang(top):
    rows = [top]
    for r in range(1, ROWS):
        rows.append(rows[-1] + np.stack([(HEM - TOP) / (ROWS - 1), np.full(ACROSS, -0.35),
                                         -LENGTH * 0.98], -1))
    return np.stack(rows)


def back_of(j):
    """How far forward the cloth may hang: behind the trunk and behind either leg."""
    pelvis = j.at["pelvis"]
    trunk = pelvis[1] - 3.2
    knee = min(j.at["left_knee"][1], j.at["right_knee"][1]) - 2.2
    ankle = min(j.at["left_ankle"][1], j.at["right_ankle"][1]) - 2.0
    return pelvis[2], trunk, knee, ankle


def simulate(joints, seconds, build, wind, loop, start=None, gravity=520.0, damp=0.965):
    """One (ROWS, ACROSS, 3) net per frame. `wind(i)` is the push on the cloth in frame i, art
    pixels per second squared, one for all or one per row. Returns the nets and the final (points, previous) state."""
    count = len(joints)
    tops = [anchors(j, build) for j in joints]
    backs = [back_of(j) for j in joints]
    points = hang(tops[0]) if start is None else start[0].copy()
    old = points.copy() if start is None else start[1].copy()
    nets = [None] * count
    widths = (HEM - TOP) / (ROWS - 1)
    for _cycle in range(6 if loop else 1):
        for i in range(count):
            after = (i + 1) % count if loop else min(i + 1, count - 1)
            nets[i] = points.copy()
            dt = seconds[i] / SUBSTEPS
            for s in range(SUBSTEPS):
                w = (s + 1) / SUBSTEPS
                top = tops[i] * (1 - w) + tops[after] * w
                hip, trunk, knee, ankle = (np.array(backs[i]) * (1 - w)
                                           + np.array(backs[after]) * w)
                push = np.array(wind(i)) * (1 - w) + np.array(wind(after)) * w
                step = (points - old) * damp
                old = points.copy()
                points = points + step + (push + v(0, 0, -gravity)) * dt * dt
                points[0] = top
                for _ in range(5):
                    for r in range(1, ROWS):
                        d = points[r] - points[r - 1]
                        far = np.linalg.norm(d, axis=1, keepdims=True)
                        fix = d * (1 - LENGTH[:, None] / np.maximum(far, 1e-6))
                        if r == 1:
                            points[r] -= fix
                        else:
                            points[r] -= fix / 2
                            points[r - 1] += fix / 2
                    # Columns keep their distance across, so it stays a sheet.
                    for r in range(1, ROWS):
                        centre = points[r].mean(0)
                        want = (TOP + widths * r)
                        points[r, :, 0] += ((centre[0] + want) - points[r, :, 0]) * 0.35
                    points[0] = top
                    u = points[..., 2]
                    legs = np.clip((hip - u) / max(hip, 1), 0, 1)
                    limit = np.where(u > hip, trunk, trunk + (min(knee, ankle) - trunk)
                                     * np.minimum(legs * 1.6, 1))
                    free = np.arange(ROWS)[:, None] > 0
                    # It streams, but never flies up over his head.
                    lid = top[:, 2].mean() - 1.5 * np.arange(ROWS)[:, None]
                    points[..., 2] = np.where(free, np.minimum(u, lid), u)
                    points[..., 1] = np.where(free, np.minimum(points[..., 1],
                                                               np.minimum(limit, trunk + 0.8)),
                                              points[..., 1])
    return nets, (points, old)
