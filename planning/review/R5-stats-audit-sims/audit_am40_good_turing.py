#!/usr/bin/env python3
"""Independent audit of AM-40 (R5-ext1 E-09: Good-Turing estimator vs documented catch-all floor).

Run: python3 -I planning/review/R5-stats-audit-sims/audit_am40_good_turing.py
Stdlib + numpy only.

Tests:
  1. Exact Good-Turing bias identity: E[n1/N] - E[M0] = sum_s p_s^2 (1 - p_s)^{N-1} >= 0,
     verified against Monte Carlo.
  2. Not a lower bound: P(n1/N < M0) under Zipf AND the catastrophic n1 = 0 edge case (common mode
     + rare unseen mode -> n1/N = 0 with high probability while M0 > 0!).
  3. Ontology non-invariance: relabelling categories shifts n1/N arbitrarily with zero physical change.
  4. Undetected-mechanism blindness: mechanisms with detection prob 0 never enter n1 at any exposure.
"""
import numpy as np

rng = np.random.default_rng(20261205)


def exact_gt_moments(p, n):
    """Exact E[M0] and E[n1/n] under IID draws from p."""
    p = np.asarray(p, dtype=float)
    e_m0 = float(np.sum(p * (1.0 - p) ** n))
    e_gt = float(np.sum(p * (1.0 - p) ** (n - 1)))
    bias = float(np.sum((p ** 2) * (1.0 - p) ** (n - 1)))
    return e_m0, e_gt, bias


print("== 1. Exact Good-Turing bias identity vs Monte Carlo (Zipf(1.1), K=200, n=50)")
K, n, reps = 200, 50, 30_000
p = 1.0 / (np.arange(1, K + 1) ** 1.1)
p /= p.sum()
e_m0, e_gt, exact_bias = exact_gt_moments(p, n)
draws = rng.multinomial(n, p, size=reps)
m0_mc = (draws == 0) @ p
gt_mc = (draws == 1).sum(axis=1) / float(n)
p_below = float(np.mean(gt_mc < m0_mc))
rmse = float(np.sqrt(np.mean((gt_mc - m0_mc) ** 2)))
print(f"   Exact: E[M0]={e_m0:.6f}, E[n1/N]={e_gt:.6f}, E[n1/N - M0]={exact_bias:+.6f}")
print(f"   MC:    E[M0]={m0_mc.mean():.6f}, E[n1/N]={gt_mc.mean():.6f}, RMSE={rmse:.6f}, P(n1/N < M0)={p_below:.4f}")
assert abs(m0_mc.mean() - e_m0) < 0.002 and abs(gt_mc.mean() - e_gt) < 0.002
assert 0.45 < p_below < 0.55

print("\n== 2. Catastrophic n1 = 0 edge case (common mode 0.95 + 10 rare modes of 0.005 each)")
p_bimodal = np.array([0.95] + [0.005] * 10)
n_small = 20
draws2 = rng.multinomial(n_small, p_bimodal, size=reps)
m0_2 = (draws2 == 0) @ p_bimodal
gt_2 = (draws2 == 1).sum(axis=1) / float(n_small)
p_zero_gt_pos_m0 = float(np.mean((gt_2 == 0.0) & (m0_2 > 0.0)))
print(f"   n={n_small}: E[M0]={m0_2.mean():.4f}, P(n1/N == 0 while M0 > 0) = {p_zero_gt_pos_m0:.4f} (fails completely as a floor!)")
assert p_zero_gt_pos_m0 > 0.30

print("\n== 3. Ontology splitting & merging on identical 20 physical events")
base = np.array([5, 4, 3, 2, 1, 1, 1, 1, 1, 1])
split = np.array([1, 1, 1, 1, 1, 4, 3, 2, 1, 1, 1, 1, 1, 1])
merged = np.array([5, 4, 3, 2, 6])  # merge the 6 singletons into one 'misc' bucket
print(f"   base n1/N   = {(base == 1).sum() / base.sum():.2f}")
print(f"   split n1/N  = {(split == 1).sum() / split.sum():.2f}")
print(f"   merged n1/N = {(merged == 1).sum() / merged.sum():.2f}")
assert (split == 1).sum() > (base == 1).sum() and (merged == 1).sum() == 0

print("\n== 4. Undetected mechanisms: zero detection prob stays invisible as exposure -> inf")
# 5 undetectable mechanisms holding 25% of physical risk; 25 detectable mechanisms holding 75%.
p_det_law = np.array([0.05] * 5 + [0.03] * 25)
det_prob = np.array([0.0] * 5 + [0.5] * 25)
for exp_events in (50, 500, 5000):
    ev = rng.poisson(p_det_law * exp_events)
    det = rng.binomial(ev, det_prob)
    gt_det = (det == 1).sum() / det.sum() if det.sum() > 0 else float("nan")
    print(f"   E[total events]={exp_events:4d}: detected-only n1/N = {gt_det:.4f}, true undetected mass = {p_det_law[:5].sum():.2f}")
print("AUDIT AM-40 COMPLETE: CONFIRMED")
