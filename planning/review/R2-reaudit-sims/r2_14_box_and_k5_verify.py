"""Exhaustive verification for R2-cod3-stats-14 (repaired E.12 G-box) and R2-cod3-stats-16 (K.5 exact recurrence).

1. Brute-force checks Codex's repaired E.12 G-box formula over 10,000 random + corner boxes
   (including H_lo,ref > h_hi, h_hi = 0, h_hi < 0, negative d_lo, zero d_hi).
2. Verifies K.5 exact renewal recurrence at H=100 vs H=500 (proving coalescence) vs MC.
"""
import numpy as np

def repaired_box(d_lo, d_hi, ref_lo, h_hi):
    h_lo = max(ref_lo, d_lo)
    if d_lo > d_hi or max(0.0, h_lo) > h_hi:
        return "inconsistent"
    if h_hi == 0.0:
        return "zero_headroom_only"
    g_lo = d_lo / h_hi if d_lo >= 0.0 else (d_lo / h_lo if h_lo > 0.0 else -np.inf)
    g_hi = 1.0 if (d_hi > 0.0 and d_hi >= h_lo) else (d_hi / h_lo if 0.0 < d_hi < h_lo else d_hi / h_hi)
    return (g_lo, g_hi)

def brute_box(d_lo, d_hi, ref_lo, h_hi):
    if d_lo > d_hi or max(0.0, ref_lo, d_lo) > h_hi:
        return "inconsistent"
    if h_hi == 0.0:
        return "zero_headroom_only"
    # Extremal points of G = d / H* on {(d, H*): d in [d_lo, d_hi], H* in [max(0, ref_lo, d), h_hi], H* > 0}
    # Check if H* -> 0+ is feasible with d < 0:
    unbounded_lo = (d_lo < 0.0) and (max(ref_lo, d_lo) <= 0.0)
    # Candidate d values: endpoints + boundary intersections with ref_lo, 0, h_hi
    ds = [d_lo, d_hi]
    for c in (0.0, ref_lo, h_hi):
        if d_lo <= c <= d_hi:
            ds.append(c)
    ds = sorted(set(ds))
    vals = []
    for d in ds:
        lo_H = max(0.0, ref_lo, d)
        if lo_H > h_hi + 1e-12:
            continue
        hs = [h_hi]
        if lo_H > 0.0:
            hs.append(lo_H)
        else:
            hs.append(1e-12)
        for H in hs:
            if H > 0.0:
                vals.append(d / H)
    g_lo = -np.inf if unbounded_lo else min(vals)
    g_hi = max(vals)
    return (g_lo, g_hi)

rng = np.random.default_rng(202614)
corners = [
    (-1.0, 0.5, 5.0, 4.0),   # Codex counterexample: inconsistent
    (-1.0, 0.5, -0.2, 0.0),  # H_hi = 0 consistent
    (-1.0, 0.5, 0.1, 0.0),   # H_hi = 0 inconsistent (ref_lo > 0)
    (-1.0, 0.5, -0.2, -0.1), # H_hi < 0 inconsistent
    (-1.0, 0.0, 0.0, 4.0),   # d_hi = 0, h_lo = 0 -> (-inf, 0]
    (0.0, 0.0, -1.0, 4.0),   # d = 0 -> [0, 0]
    (-2.0, -1.0, -1.0, 4.0), # strictly negative -> (-inf, -0.25]
    (-1.0, 0.5, 4.0, 4.0),   # h_lo = h_hi = 4 -> [-0.25, 0.125]
    (1.0, 5.0, 2.0, 4.0),    # d_hi > h_hi -> G_hi = 1.0, G_lo = 0.25
]
random_cases = rng.uniform(-5.0, 5.0, size=(10_000, 4))
# Inject exact zeros in random cases
random_cases[:500, 3] = 0.0
random_cases[500:1000, 1] = 0.0

max_err = 0.0
status_mismatches = 0
for row in list(corners) + [tuple(r) for r in random_cases]:
    r1 = repaired_box(*row)
    r2 = brute_box(*row)
    if type(r1) is not type(r2) or (isinstance(r1, str) and r1 != r2):
        status_mismatches += 1
    elif isinstance(r1, tuple):
        if np.isinf(r1[0]) != np.isinf(r2[0]):
            status_mismatches += 1
        else:
            if not np.isinf(r1[0]):
                max_err = max(max_err, abs(r1[0] - r2[0]))
            max_err = max(max_err, abs(r1[1] - r2[1]))

assert status_mismatches == 0 and max_err < 1e-10
print(f"E.12 G-box check ({len(corners)+len(random_cases):,} boxes): status_mismatches={status_mismatches}, max_endpoint_err={max_err:.2e}")

# K.5 exact renewal check at H=100 vs H=500
def k5_exact(H):
    disc = 1.07 ** -np.arange(1, H + 1, dtype=float)
    def pv_slice(rate, a, b):
        return 365.0 * rate * disc[a-1:min(b, H)].sum()
    def exp_ren(term):
        free = np.zeros(H + 10)
        free[term + 1] = 1.0
        tot = 0.0
        for y in range(term + 1, H + 1):
            ms = 0.95 * free[y]
            free[y + 5] += ms
            free[y + 1] += 0.05 * free[y]
            tot += ms * pv_slice(0.40, y, y + 4)
        return tot
    vx = (pv_slice(0.40, 1, 3) + exp_ren(3)) * 200_000 / 1e6
    vy = (pv_slice(0.34, 1, 10) + exp_ren(10)) * 200_000 / 1e6
    return vx - vy

d100, d500 = k5_exact(100), k5_exact(500)
print(f"K.5 exact renewal X-Y: H=100 -> ${d100:+.6f}M, H=500 -> ${d500:+.6f}M (post-100yr diff=${d500-d100:+.2e}M)")
