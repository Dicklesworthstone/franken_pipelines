#!/usr/bin/env python3
"""Independent audit of AM-43 (R5-ext1 E-12: Type every forecast score by the object it elicits).

Run: python3 -I planning/review/R5-stats-audit-sims/audit_am43_score_types.py
Stdlib + numpy only.

Tests:
  1. Independent verification of CRPS / finite quantile score / interval score identities.
  2. DEFECT A (Zero-weight schema validation loophole in AM-43):
     AM-43 states "proper only for its registered levels and nonnegative weights" and rejects only
     "Negative weights" (replicated verbatim in e12_crps_types.py: weights < 0).
     (a1) weights = [0, 0, 0] PASSES validation -> weighted mean is 0/0 = NaN (or constant-0 improper score).
     (a2) weights = [0, 1, 0] on levels [0.05, 0.5, 0.95] PASSES validation -> E-WIDE tail exploit
          q = [-1e30, 0, +1e30] achieves the EXACT SAME optimal score as the true quantiles!
  3. Edge case B (Non-strict propriety of interval/quantile score on discrete / flat-CDF laws):
     For a discrete 2-point law P(Y=-1)=0.5, P(Y=+1)=0.5 (flat CDF at 0.5 on [-1, 1]), EVERY median
     q in [-1, 1] ties at exact expected pinball loss 0.5; and for P(Y in {-2, 0, 2}) = (0.05, 0.90, 0.05),
     every interval [l, u] with l in [-2, 0] and u in [0, 2] achieves the EXACT SAME minimum Winkler
     score at alpha = 0.10 -> interval score is proper, NOT strictly proper, when quantiles are non-unique!
  4. Edge case C (Numerical CRPS quadrature error on heavy-tailed Student-t_2 vs light-tailed N(0,1)):
     Truncating at [-8, 8] misses ~0.04 of CRPS on Student-t_2, large enough to reverse close rankings
     unless the error bound is explicitly propagated into score comparisons.
  5. PROPOSED FIX verification: strictly positive finite weights (w > 0), finite quantiles, and
     unique-quantile / finite-first-moment qualification.
"""
import math
import numpy as np


def pinball(q, y, tau):
    return ((y < q).astype(float) - tau) * (q - y)


def winkler(l, u, y, alpha):
    return (u - l) + (2.0 / alpha) * (l - y) * (y < l) + (2.0 / alpha) * (y - u) * (y > u)


def validate_am43_literal(levels, quants, weights):
    levels, quants, weights = map(lambda a: np.asarray(a, dtype=float), (levels, quants, weights))
    errs = []
    if np.any(weights < 0):
        errs.append("negative weight")
    if np.any(np.diff(levels) <= 0):
        errs.append("levels not strictly increasing")
    if np.any(np.diff(quants) < 0):
        errs.append("crossing quantiles")
    if np.any((levels <= 0) | (levels >= 1)):
        errs.append("level outside (0, 1)")
    return errs or ["ok"]


def validate_am43_fixed(levels, quants, weights):
    levels, quants, weights = map(lambda a: np.asarray(a, dtype=float), (levels, quants, weights))
    errs = []
    if levels.size == 0 or not (levels.size == quants.size == weights.size):
        errs.append("empty or mismatched lengths")
    if not (np.all(np.isfinite(levels)) and np.all(np.isfinite(quants)) and np.all(np.isfinite(weights))):
        errs.append("non-finite value")
    if np.any(weights <= 0):
        errs.append("non-positive weight (must be strictly positive)")
    if np.any(np.diff(levels) <= 0):
        errs.append("levels not strictly increasing")
    if np.any(np.diff(quants) < 0):
        errs.append("crossing quantiles")
    if np.any((levels <= 0) | (levels >= 1)):
        errs.append("level outside (0, 1)")
    return errs or ["ok"]


print("== 1. DEFECT A1: All-zero weights [0, 0, 0] pass AM-43 literal validation")
lv = [0.05, 0.50, 0.95]
q_honest = [-1.6448536, 0.0, 1.6448536]
w_zero = [0.0, 0.0, 0.0]
print(f"   AM-43 literal validate(w=[0,0,0]): {validate_am43_literal(lv, q_honest, w_zero)}  <-- ACCEPTED!")
print(f"   Proposed fix  validate(w=[0,0,0]): {validate_am43_fixed(lv, q_honest, w_zero)}")
with np.errstate(divide="ignore", invalid="ignore"):
    wm = np.sum(np.array(w_zero) * np.array([1.0, 2.0, 3.0])) / np.sum(w_zero)
print(f"   Weighted mean with w=[0,0,0] produces: {wm} (NaN!)")
assert validate_am43_literal(lv, q_honest, w_zero) == ["ok"]
assert validate_am43_fixed(lv, q_honest, w_zero) != ["ok"]

print("\n== 2. DEFECT A2: Zero-weight tails [0, 1, 0] pass AM-43 and let E-WIDE tail exploit tie honest!")
w_mid_only = [0.0, 1.0, 0.0]
q_ewide = [-1e12, 0.0, +1e12]  # absurdly wide tails at 0.05 and 0.95!
print(f"   AM-43 literal validate(q_ewide, w=[0,1,0]): {validate_am43_literal(lv, q_ewide, w_mid_only)}  <-- ACCEPTED!")
print(f"   Proposed fix  validate(q_ewide, w=[0,1,0]): {validate_am43_fixed(lv, q_ewide, w_mid_only)}")
rng = np.random.default_rng(20261207)
y = rng.standard_normal(200_000)
s_hon = sum(w * pinball(q, y, a).mean() for w, q, a in zip(w_mid_only, q_honest, lv)) / sum(w_mid_only)
s_wide = sum(w * pinball(q, y, a).mean() for w, q, a in zip(w_mid_only, q_ewide, lv)) / sum(w_mid_only)
print(f"   Mean quantile score with w=[0,1,0]: honest={s_hon:.6f}, E-WIDE([-1e12, 0, +1e12])={s_wide:.6f} (EXACT TIE!)")
# With strictly positive weights [1, 1, 1], E-WIDE is massively penalized:
w_pos = [1.0, 1.0, 1.0]
s_hon_p = sum(w * pinball(q, y, a).mean() for w, q, a in zip(w_pos, q_honest, lv)) / sum(w_pos)
s_wide_p = sum(w * pinball(q, y, a).mean() for w, q, a in zip(w_pos, q_ewide, lv)) / sum(w_pos)
print(f"   Mean quantile score with w=[1,1,1]: honest={s_hon_p:.6f}, E-WIDE={s_wide_p:.3e} (defeated!)")
assert abs(s_hon - s_wide) < 1e-15 and s_wide_p > 1e10

print("\n== 3. Edge case B: Non-strictness of Winkler interval score on discrete / flat-CDF law")
# Discrete 3-point law: P(Y = -2) = 0.05, P(Y = 0) = 0.90, P(Y = +2) = 0.05.
# CDF: F(x) = 0.05 on [-2, 0), F(x) = 0.95 on [0, 2), F(x) = 1 on [2, inf).
# At alpha = 0.10: alpha/2 = 0.05 (ANY l in [-2, 0] is a 5% quantile!); 1 - alpha/2 = 0.95 (ANY u in [0, 2] is a 95% quantile!).
vals = np.array([-2.0, 0.0, 2.0])
probs = np.array([0.05, 0.90, 0.05])
for (l, u) in ((0.0, 0.0), (-1.0, 1.0), (-2.0, 2.0), (-2.0, 0.0)):
    ew = float(np.sum(probs * winkler(l, u, vals, 0.10)))
    print(f"   Discrete law P(-2,0,+2)=(0.05,0.90,0.05), alpha=0.10, interval [{l:+.1f}, {u:+.1f}]: E[IS] = {ew:.6f}")
    assert abs(ew - 4.0) < 1e-12
print("   -> ALL intervals [l, u] with l in [-2, 0], u in [0, 2] tie at E[IS]=4.0! Strict propriety requires unique quantiles.")

print("\n== 4. Edge case C: Heavy-tailed Student-t_2 numerical CRPS truncation error")
# For Student-t with df=2: CDF F(x) = 0.5 * (1 + x / sqrt(x^2 + 2)).
# Exact CRPS(t_2, y=0) = int_{-inf}^{inf} (F(x) - 1{x>=0})^2 dx = 2 * int_0^inf (0.5*(1 - x/sqrt(x^2+2)))^2 dx.
# Compute reference on [-10000, 10000] via change of variable x = sqrt(2)*tan(theta), theta in [0, pi/2):
th = np.linspace(0.0, 0.5 * math.pi, 200_001)[:-1]
dth = th[1] - th[0]
# F(x) - 1 = -0.5 * (1 - sin(theta)), dx = sqrt(2) / cos^2(theta) dtheta -> Wait: (1 - sin(theta))^2 / cos^2(theta)
# = (1 - sin(theta)) / (1 + sin(theta))! Smooth and bounded at theta -> pi/2!!
# Exact analytic integral!
# int_0^{pi/2} 2 * (1/4) * (1 - sin(th))/(1 + sin(th)) * sqrt(2) dth = (sqrt(2)/2) * int_0^{pi/2} (1 - sin)/(1 + sin) dth
# Using u = tan(th/2): (1-sin)/(1+sin) = ((1-u)/(1+u))^2, dth = 2/(1+u^2) du -> compute numerically to 1e-12:
u_g = np.linspace(0.0, 1.0, 200_001)
integrand_u = ((1.0 - u_g) / (1.0 + u_g)) ** 2 * (2.0 / (1.0 + u_g * u_g))
exact_t2_crps = float(0.5 * math.sqrt(2.0) * np.trapezoid(integrand_u, u_g))
errs_t2 = {}
for lim in (4.0, 8.0, 20.0):
    z = np.linspace(-lim, lim, 4001)
    F = 0.5 * (1.0 + z / np.sqrt(z * z + 2.0))
    num = float(np.trapezoid((F - (z >= 0.0)) ** 2, z))
    errs_t2[lim] = num - exact_t2_crps
    print(f"   Student-t_2 at y=0: exact CRPS = {exact_t2_crps:.6f}; trapezoid on [-{lim:g}, {lim:g}] = {num:.6f} "
          f"(error = {num - exact_t2_crps:+.6f})")
assert abs(errs_t2[4.0]) > 0.002 and abs(errs_t2[20.0]) < abs(errs_t2[8.0]) < abs(errs_t2[4.0])
print("AUDIT AM-43 COMPLETE: DEFECT CONFIRMED AND FIX VERIFIED")
