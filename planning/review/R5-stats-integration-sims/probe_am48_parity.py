"""Verify asymmetric finite-sample intervals and the joint parity budget."""
from math import comb, lgamma

import numpy as np


def cp_table(n, level):
    """Exact Clopper-Pearson endpoints by inversion of binomial tails."""
    x = np.arange(n + 1)
    coefficients = np.array([comb(n, int(i)) for i in x], dtype=np.float64)
    intervals = np.empty((n + 1, 2))
    target = (1 - level) / 2
    for k, row in enumerate(intervals):
        for side, outcomes in enumerate((x[k:], x[:k + 1])):
            if (side == 0 and k == 0) or (side == 1 and k == n):
                row[side] = float(side)
                continue
            low, high = 0., 1.
            for _ in range(52):
                mid = (low + high) / 2
                tail = sum(coefficients[outcomes] * mid**outcomes * (1 - mid)**(n - outcomes))
                if (tail < target) == (side == 0):
                    low = mid
                else:
                    high = mid
            row[side] = (low + high) / 2
    return intervals


alpha, bins = 0.05, 5
level = 1 - alpha / (4 * bins)
assert np.isclose(level, 0.9975)
assert np.isclose(4 * bins * (1 - level), alpha)
assert np.isclose(4 * bins * (alpha / (2 * bins)), 2 * alpha)
# For every marginal, check actual coverage on the same near-boundary grid,
# including all-zero/all-success outcomes and a zero public or sim count guard.
for n in (27, 51):
    intervals = cp_table(n, level)
    x = np.arange(n + 1)
    p = np.unique(np.r_[np.linspace(0, 1, 2001), intervals.ravel()])
    mass = (np.array([comb(n, int(k)) for k in x]) * p[:, None]**x
            * (1 - p[:, None])**(n - x))
    miss = np.sum(mass * ((p[:, None] < intervals[:, 0] - 1e-13)
                         | (p[:, None] > intervals[:, 1] + 1e-13)), axis=1)
    assert miss.max() <= 1 - level + 1e-12
    assert intervals[0, 0] == 0 and intervals[0, 1] > 0
    assert intervals[-1, 1] == 1 and intervals[-1, 0] < 1
    print(f"Exact binomial n={n}: max marginal miss={miss.max():.6f}; zero-event interval=[0,{intervals[0, 1]:.6f}]")

lo, hi = cp_table(51, level)[0]
public = np.array([0.08, 0.96])
symmetric_radius = (hi - lo) / 2
directional_radius = hi
cap = 0.10 * np.ptp(public)
assert symmetric_radius < public[0] <= hi
assert symmetric_radius <= cap < directional_radius
print(f"Asymmetric zero-event interval: symmetric radius={symmetric_radius:.5f}, upper radius={directional_radius:.5f}; symmetric widening misses overlap and false-passes precision cap={cap:.5f}")

for b in (1, 5, 9):
    per_interval = alpha / (4 * b)
    assert np.isclose(4 * b * per_interval, alpha)
print("Both data sources × both observable families: joint mismatch bound 0.050000 for B=1, 5, 9; Gemini's per-source allocation only gives a 0.100000 union bound.")
print("Zero denominators and failed precision are under-evidenced, separate from an interval mismatch.")

# Test pass, mismatch and insufficient precision using corresponding counts.
# The binomial tail is evaluated in log space for these larger fixtures.
def exact_interval(k, n, confidence):
    tail = (1 - confidence) / 2
    limits = [0., 1.]
    for side in range(2):
        if (side == 0 and k == 0) or (side == 1 and k == n):
            continue
        outcomes = np.arange(k, n + 1) if side == 0 else np.arange(k + 1)
        coefficients = np.fromiter(
            (lgamma(n + 1) - lgamma(int(i) + 1) - lgamma(n - int(i) + 1) for i in outcomes),
            dtype=np.float64,
        )
        lo, hi = 0., 1.
        for _ in range(50):
            mid = (lo + hi) / 2
            probability = np.exp(coefficients + outcomes * np.log(mid) + (n - outcomes) * np.log1p(-mid)).sum()
            if (probability < tail) == (side == 0):
                lo = mid
            else:
                hi = mid
        limits[side] = (lo + hi) / 2
    return np.array(limits)


public_bins = np.array([469, 227, 169, 120, 27])
reported_hits = np.array([7, 22, 55, 71, 16])
public = [
    (reported_hits, public_bins),
    (public_bins, np.repeat(public_bins.sum(), bins)),
]
public_intervals = [[exact_interval(k, n, level) for k, n in zip(hits, totals)] for hits, totals in public]


def disposition(sim_bins, sim_hits):
    if min(sim_bins) <= 0:
        return "under-evidenced"
    simulated = [(sim_hits, sim_bins), (sim_bins, np.repeat(sim_bins.sum(), bins))]
    overlap = []
    for public_family, (hits, totals) in zip(public_intervals, simulated):
        for pi, k, n in zip(public_family, hits, totals):
            si = exact_interval(k, n, level)
            if max(abs(si - k / n)) > 0.1 * np.ptp(pi):
                return "under-evidenced"
            overlap.append(max(si[0], pi[0]) <= min(si[1], pi[1]))
    return "pass" if all(overlap) else "mismatch"


full_bins = 120 * public_bins
full_hits = 120 * reported_hits
wrong_hits = full_hits.copy()
wrong_hits[0] = full_bins[0] // 14
cases = [
    disposition(full_bins, full_hits),
    disposition(full_bins, wrong_hits),
    disposition(np.array([28, 13, 10, 7, 2]), np.array([0, 1, 3, 4, 1])),
    disposition(np.array([30, 13, 10, 7, 0]), np.array([0, 1, 3, 4, 0])),
]
assert cases == ["pass", "mismatch", "under-evidenced", "under-evidenced"], cases
print("Q1-shaped fixtures: matched large count=pass; wrong large count=mismatch; N=60 with/without all bins=under-evidenced.")
