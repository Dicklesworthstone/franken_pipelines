"""Counter-simulation & algebraic proof verification for R2-cod3-stats-17 (AM-05 T1 Kendall W).

Proves that Codex's counterexample (across=[0.59, NaN], all 12 within >= 0.90) is
ALGEBRAICALLY IMPOSSIBLE when Kendall's W is computed from T1 rank lists under FINAL D-21 L212:
  - Whenever Run 2 is all-tied in member i (T2 = k^3 - k) and Run 1 is not (T1 < k^3 - k),
    the tie-corrected within-member reseed W equals EXACTLY 0.500000000000 (< 0.90)
    regardless of Run 1's tie structure!
  - Whenever both Run 1 and Run 2 are all-tied in member i, within[i] is NaN (0/0).
  - Whenever member i is missing a run list, within[i] is NaN.
Therefore, all 12 within[m] finite & >= 0.90 strictly implies both across-member W values
have 12 valid lists and strictly positive denominators (never NaN).
"""
import numpy as np

def midranks(vals):
    vals = np.asarray(vals, float)
    order = np.argsort(vals, kind="mergesort")
    sv = vals[order]
    r = np.empty_like(sv)
    i, n = 0, len(sv)
    T = 0.0
    while i < n:
        j = i + 1
        while j < n and sv[j] == sv[i]:
            j += 1
        t = j - i
        r[order[i:j]] = 0.5 * (i + j + 1)  # 1-based midrank
        T += t**3 - t
        i = j
    return r, T

def kendall_w(rank_lists, Ts):
    m = len(rank_lists)
    k = len(rank_lists[0])
    if m < 2:
        return np.nan
    R = np.sum(rank_lists, axis=0)
    S = np.sum((R - m * (k + 1) / 2.0) ** 2)
    denom = m * m * (k**3 - k) - m * np.sum(Ts)
    return (12.0 * S / denom) if denom > 0 else np.nan

# 1. Verify algebraic identity: Run 2 all-tied => within W == 0.500000000000 for ALL Run-1 tie patterns
rng = np.random.default_rng(202617)
k = 8
r2_tied, T2_tied = midranks(np.zeros(k))
max_dev_from_half = 0.0
n_patterns = 0
for _ in range(10_000):
    # Random discrete scores producing diverse tie structures (excluding all-tied Run 1)
    scores1 = rng.integers(0, rng.integers(2, 9), size=k)
    if np.all(scores1 == scores1[0]):
        continue
    r1, T1 = midranks(scores1)
    w = kendall_w([r1, r2_tied], [T1, T2_tied])
    max_dev_from_half = max(max_dev_from_half, abs(w - 0.5))
    n_patterns += 1

assert max_dev_from_half < 1e-14
print(f"All-tied Run 2 identity ({n_patterns:,} Run-1 tie patterns, k={k}): within W = 0.500000000000 (max |W-0.5|={max_dev_from_half:.2e})")

# 2. Adversarial search across 100,000 random T1 panels (m=12, k=8) with heavy tie injection
# Check if all 12 within >= 0.90 can EVER coincide with NaN across_run1 or across_run2
impossible_hits = 0
stable_panels = 0
for _ in range(100_000):
    # Mix continuous, discrete tied, and occasional all-tied members
    p_all_tie = 0.05 if rng.random() < 0.5 else 0.0
    r1_list, T1_list, r2_list, T2_list = [], [], [], []
    within_ws = []
    for m in range(12):
        if rng.random() < p_all_tie:
            s1 = np.zeros(k)
            s2 = np.zeros(k)
        else:
            base = rng.integers(0, 6, size=k).astype(float)
            s1 = base
            s2 = base + (0.0 if rng.random() < 0.8 else rng.normal(0, 0.5, size=k))
        r1, T1 = midranks(s1)
        r2, T2 = midranks(s2)
        r1_list.append(r1); T1_list.append(T1)
        r2_list.append(r2); T2_list.append(T2)
        within_ws.append(kendall_w([r1, r2], [T1, T2]))
    within_ws = np.array(within_ws)
    if np.isfinite(within_ws).all() and (within_ws >= 0.90).all():
        stable_panels += 1
        w_a1 = kendall_w(r1_list, T1_list)
        w_a2 = kendall_w(r2_list, T2_list)
        if not (np.isfinite(w_a1) and np.isfinite(w_a2)):
            impossible_hits += 1

assert impossible_hits == 0 and stable_panels > 0
print(f"100,000 adversarial T1 panels (m=12, k=8): stable_panels={stable_panels:,}, (within>=0.90 & across NaN) hits={impossible_hits}")
