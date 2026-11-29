"""P-15: Clopper-Pearson spec check under clustered unity pairs, reference bias, cross-vendor covariance.

numpy-only (plus math). Run: python3 -I p15_cluster_unity.py
"""
import math

import numpy as np

rng = np.random.default_rng(20261128)


def binom_sf(k, n, p):
    """P(X >= k), X ~ Bin(n, p)."""
    return sum(math.comb(n, j) * p**j * (1 - p) ** (n - j) for j in range(k, n + 1))


def cp_lower(k, n, alpha=0.05):
    """One-sided (1-alpha) Clopper-Pearson lower bound: p_L with P(X >= k | p_L) = alpha."""
    if k == 0:
        return 0.0
    lo, hi = 0.0, 1.0
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        if binom_sf(k, n, mid) < alpha:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


print("== 1. Pinned Clopper-Pearson values")
for k, n in ((25, 25), (24, 25), (23, 25), (1, 1)):
    print(f"   k={k:>2}, n={n:>2}: one-sided 95% lower bound = {cp_lower(k, n):.4f}")
print(f"   closed form for k = n = 25: 0.05**(1/25) = {0.05 ** (1 / 25):.4f}")
kmin = min(k for k in range(26) if cp_lower(k, 25) >= 0.80)
print(f"   smallest k with lower bound >= 0.80 at n = 25: {kmin}")

print("== 2. False acceptance when the true within-tolerance share is 0.70 (below the 0.80 spec)")
# Pair error = run effect b_r + pair noise; pass if |error| <= 10 %wt. Calibrate so the marginal pass share is 0.70.
tol = 10.0
reps = 40_000


def marginal_pass(sig_b, sig_e, m=2_000_000):
    e = rng.normal(0, sig_b, m) + rng.normal(0, sig_e, m)
    return float(np.mean(np.abs(e) <= tol))


def solve_sigma_total(target=0.70):
    # Gaussian total s.d. s with P(|N(0,s)| <= tol) = target
    lo, hi = 1.0, 50.0
    for _ in range(100):
        mid = 0.5 * (lo + hi)
        p = math.erf(tol / (mid * math.sqrt(2)))
        if p > target:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


s_tot = solve_sigma_total()
print(f"   total error s.d. for a 0.70 pass share: {s_tot:.3f} %wt")
for share_run in (0.0, 0.5, 0.9):
    sig_b = s_tot * math.sqrt(share_run)
    sig_e = s_tot * math.sqrt(1 - share_run)
    for runs in (25, 5, 1):
        per = 25 // runs
        b = rng.normal(0, sig_b, (reps, runs)).repeat(per, axis=1)
        e = rng.normal(0, sig_e, (reps, 25))
        k = np.sum(np.abs(b + e) <= tol, axis=1)
        # acceptance iff k >= kmin (the Clopper-Pearson rule on raw pairs)
        acc = float(np.mean(k >= kmin))
        print(f"   run-effect variance share {share_run:.1f}, {runs:>2} runs x {per:>2} pairs: false acceptance {acc:.4f}")
print("   (independent pairs keep false acceptance <= 0.05; shared run error inflates it)")

print("== 3. A biased reference can hide a biased tool")
m = 200_000
d_true = rng.normal(30, 10, m)
b_shared = 8.0  # %wt, e.g. a common nominal-wall error entering both depth percentages (assumed)
d_ili = d_true + b_shared + rng.normal(0, 3.0, m)
d_field = d_true + b_shared + rng.normal(0, 2.0, m)
agree = float(np.mean(np.abs(d_ili - d_field) <= tol))
acc = float(np.mean(np.abs(d_ili - d_true) <= tol))
print(f"   |d_ILI - d_field| <= 10: {agree:.4f};  |d_ILI - d_true| <= 10: {acc:.4f}")

print("== 4. Cross-vendor growth variance with a shared nominal-wall error")
s1 = s2 = 5.0  # %wt per-run sizing s.d. (assumed)
s_shared = 3.0  # %wt shared wall/reference component inside each (assumed)
rho = s_shared**2 / (s1 * s2)
dt = 5.0
var_rho0 = (s1**2 + s2**2) / dt**2
var_true = (s1**2 + s2**2 - 2 * rho * s1 * s2) / dt**2
print(f"   implied rho12 = {rho:.3f}; growth s.d. with rho=0: {math.sqrt(var_rho0):.3f} %wt/yr; with derived rho: {math.sqrt(var_true):.3f} %wt/yr")
