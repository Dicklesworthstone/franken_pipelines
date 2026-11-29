"""C-04: a per-segment MDQ screen is necessary, not sufficient. numpy only; python3 -I c04_shared_compressor.py

Synthetic design-day case [HYP inputs]: one compressor station feeds branches A and B. Each branch's pipe
limit is 100 units/d. The station's power limit at the design suction and discharge pressures is 15 MW, with a
specific work of 0.1 MW per unit/d, so the station passes at most 150 units/d.
"""
import numpy as np

K_seg = {"A": 100.0, "B": 100.0}
P_max, w = 15.0, 0.1
Q_station = P_max / w


def segment_screen(E):
    return all(E[s] <= K_seg[s] for s in E)


def envelope(E):
    return segment_screen(E) and (sum(E.values()) <= Q_station + 1e-12)


print("station limit", Q_station)
for E in ({"A": 100.0, "B": 100.0}, {"A": 100.0, "B": 50.0}, {"A": 75.0, "B": 75.0}):
    print(E, "segment screen:", segment_screen(E), "envelope:", envelope(E))
print("nomination A=100 alone:", envelope({"A": 100.0, "B": 0.0}), "; B=100 alone:", envelope({"A": 0.0, "B": 100.0}),
      "; together:", envelope({"A": 100.0, "B": 100.0}))
rng = np.random.default_rng(7)
pts = rng.uniform(0, 100, size=(100000, 2))
scr = np.all(pts <= 100, axis=1)
env = scr & (pts.sum(axis=1) <= Q_station)
print("share of segment-screen-feasible combinations outside the envelope:", round(float((scr & ~env).sum() / scr.sum()), 4))
excess = 2 * 100.0 - Q_station
print("exact share (corner triangle):", (excess**2 / 2) / (100.0 * 100.0))
