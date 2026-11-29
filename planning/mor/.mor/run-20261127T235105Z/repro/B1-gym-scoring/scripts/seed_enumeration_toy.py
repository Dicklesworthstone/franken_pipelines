"""C017 toy (auditor-A1): if the seed is NOT shown but drawn from a small/conventional set, enumerate it.

Same observation equations as fmine-gen worlds.rs:227-260 (draw order z_t, z_g, rm_t, rm_g, truck, samp, ref),
with Python's random.Random standing in for Philox (the real-generator Rust test is in rust_repro/, not run:
rch had no admissible worker). The consistency test is the truck-scale identity
log(truck) - 0.06 z_t = c + sigma z_truck, exact only for the true seed.
Usage: python3 -I seed_enumeration_toy.py
"""
import math
import random
import time


def gen(seed, periods=40, base_t=100000.0, base_g=2.0, sigma=0.02, moist=1.0):
    r = random.Random(seed)
    obs = []
    for _ in range(periods):
        zt, _zg = r.gauss(0, 1), r.gauss(0, 1)
        n = [math.exp(sigma * r.gauss(0, 1)) for _ in range(4)]
        _nref = math.exp(0.25 * sigma * r.gauss(0, 1))
        obs.append(base_t * math.exp(0.06 * zt) * moist * n[2])
    return obs


def consistent(obs_truck, cand, k=4):
    r = random.Random(cand)
    xs, ys = [], []
    for i in range(k):
        zt, _zg = r.gauss(0, 1), r.gauss(0, 1)
        zr = [r.gauss(0, 1) for _ in range(4)]
        _zref = r.gauss(0, 1)
        xs.append(zr[2])
        ys.append(math.log(obs_truck[i]) - 0.06 * zt)
    mx, my = sum(xs) / k, sum(ys) / k
    sxx = sum((x - mx) ** 2 for x in xs)
    sxy = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    s = sxy / sxx
    c = my - s * mx
    res = max(abs(y - c - s * x) for x, y in zip(xs, ys))
    return res < 1e-9 and 0 < s < 0.5


truck = gen(4242)
N = 1 << 16
t0 = time.perf_counter()
hits = [c for c in range(N) if consistent(truck, c)]
dt = time.perf_counter() - t0
per = dt / N
print(f"python toy: enumerated {N} seeds in {dt:.2f}s ({per:.2e} s/candidate, 1 thread); hits={hits}; "
      f"extrapolated 1-thread python time: 2^32={per * 2**32 / 86400:.1f} days, 2^64={per * 2**64 / 3.15576e7:.2e} years")
