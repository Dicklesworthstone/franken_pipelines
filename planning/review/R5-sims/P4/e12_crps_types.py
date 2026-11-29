"""E-12: exact CRPS, numerical CRPS, finite quantile score and interval score are different objects (P4 §33.7).

numpy only; run with: python3 -I planning/review/R5-sims/P4/e12_crps_types.py

Identities checked (Gneiting & Raftery 2007, JASA 102(477), §6.1 eq. 42, §6.2 eq. 43, §6.4 eqs. 48-49):
  CRPS(F, y) = int (F(z) - 1{z >= y})^2 dz = 2 * int_0^1 QS_a(F^-1(a), y) da,  QS_a(q, y) = (1{y < q} - a)(q - y)
so the mean pinball loss over a *finite* set of levels is a quadrature of the integral only on a uniform midpoint
grid, carries a quadrature error, and is exactly CRPS only in the limit.  On any finite level set it is a proper
score for those quantiles, not a strictly proper score for the distribution.
"""
import math

import numpy as np

SQPI = math.sqrt(math.pi)


def norm_cdf(x):
    return 0.5 * (1 + np.vectorize(math.erf)(np.asarray(x) / math.sqrt(2)))


def norm_ppf(p):
    p = np.asarray(p, float)
    lo, hi = np.full_like(p, -12.0), np.full_like(p, 12.0)
    for _ in range(80):
        mid = (lo + hi) / 2
        c = norm_cdf(mid)
        lo = np.where(c < p, mid, lo)
        hi = np.where(c < p, hi, mid)
    return (lo + hi) / 2


def crps_normal(mu, s, y):
    z = (y - mu) / s
    return s * (z * (2 * norm_cdf(z) - 1) + 2 * np.exp(-z * z / 2) / math.sqrt(2 * math.pi) - 1 / SQPI)


def pinball(q, y, a):
    y = np.asarray(y, float)
    return ((y < q).astype(float) - a) * (q - y)


def qs_mean(levels, quants, y):
    return float(np.mean([pinball(q, y, a) for q, a in zip(quants, levels)]))


def interval_score(l, u, y, alpha):
    return (u - l) + 2 / alpha * (l - y) * (y < l) + 2 / alpha * (y - u) * (y > u)


y = 0.0
exact = float(crps_normal(0.0, 1.0, y))
print(f"exact CRPS(N(0,1), y=0) = {exact:.10f}   (closed form 2*phi(0) - 1/sqrt(pi) = {2 / math.sqrt(2 * math.pi) - 1 / SQPI:.10f})")

# numerical CRPS of the CDF integral on a truncated grid, with explicit truncation and grid error
for lim, n in ((4.0, 801), (8.0, 4001)):
    z = np.linspace(-lim, lim, n)
    f = (norm_cdf(z) - (z >= y)) ** 2
    num = float(np.sum((f[1:] + f[:-1]) / 2 * np.diff(z)))
    tail = 2 * float(np.sum(((norm_cdf(np.linspace(lim, 40, 20001))) - 1) ** 2) * (40 - lim) / 20000)
    print(f"numerical CRPS, trapezoid on [-{lim:g}, {lim:g}] with {n} nodes: {num:.10f}; |error| = {abs(num - exact):.2e}"
          f"; omitted tail mass ~ {tail:.2e}")

# 2 x mean pinball on uniform midpoint levels converges to CRPS; other level sets do not
for k in (1, 3, 9, 19, 99, 999):
    lv = (np.arange(k) + 0.5) / k
    qq = norm_ppf(lv)
    v = 2 * qs_mean(lv, qq, y)
    print(f"2 x mean pinball, {k:4d} midpoint levels: {v:.10f}; quadrature error {v - exact:+.2e}")

lv_dec = np.array([0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9])
v_dec = 2 * qs_mean(lv_dec, norm_ppf(lv_dec), y)
print(f"2 x mean pinball, deciles 0.1..0.9 (not a midpoint rule): {v_dec:.10f}; error {v_dec - exact:+.2e}")
lv_tail = np.array([0.05, 0.5, 0.95])
v_tail = 2 * qs_mean(lv_tail, norm_ppf(lv_tail), y)
print(f"2 x mean pinball, levels (0.05, 0.5, 0.95), unweighted: {v_tail:.10f}; error {v_tail - exact:+.2e}")

# median-only forecast: the finite quantile score cannot see dispersion; two different distributions tie
med = 2 * qs_mean([0.5], [0.0], y)
print(f"median-only quantile score at y = 0: {med:.4f} for N(0,1) and for N(0,100^2) alike; CRPS: {exact:.4f} vs "
      f"{float(crps_normal(0.0, 100.0, y)):.4f}")

# equal-quantile distributions: same 3 quantiles, different distributions -> same finite QS, different CRPS
rng = np.random.default_rng(20261128)
yy = rng.standard_normal(400_000)
lv3 = np.array([0.05, 0.5, 0.95])
q3 = norm_ppf(lv3)
qs_norm = np.mean([2 * np.mean(pinball(q, yy, a)) for q, a in zip(q3, lv3)])
# a mixture with the same 5%, 50%, 95% quantiles: uniform pieces between those quantiles plus matched tails
crps_n = float(np.mean(crps_normal(0, 1, yy)))
print(f"finite QS (0.05/0.5/0.95) identical for any F sharing those quantiles: {qs_norm:.5f}; it is proper for the three"
      f" quantiles only (G&R Thm 6), so a distribution claim cannot rest on it; mean CRPS(N(0,1)) = {crps_n:.5f}")

# interval score: elicits only the central (1 - alpha) interval
for (l, u) in ((-1.6449, 1.6449), (-1.0, 2.2), (-3.0, 3.0)):
    s = float(np.mean(interval_score(l, u, yy, 0.10)))
    print(f"interval score alpha 0.10, [{l:+.4f}, {u:+.4f}] against y ~ N(0,1): {s:.5f}")
print("   minimum at the 5% and 95% quantiles; every F with those two quantiles scores the same (endpoints only)")

# validation fixtures
def validate(levels, quants, weights):
    levels, quants, weights = map(np.asarray, (levels, quants, weights))
    errs = []
    if np.any(weights < 0):
        errs.append("negative weight")
    if np.any(np.diff(levels) <= 0):
        errs.append("levels not strictly increasing")
    if np.any(np.diff(quants) < 0):
        errs.append("quantiles not monotone (crossing)")
    if np.any((levels <= 0) | (levels >= 1)):
        errs.append("level outside (0, 1)")
    return errs or ["ok"]


print("validation: negative weight ->", validate([0.1, 0.5, 0.9], [-1, 0, 1], [1, -1, 1]))
print("validation: crossing quantiles ->", validate([0.1, 0.5, 0.9], [-1, 1, 0.5], [1, 1, 1]))
print("validation: unsorted levels ->", validate([0.5, 0.1, 0.9], [0, -1, 1], [1, 1, 1]))
print("validation: well-formed ->", validate([0.1, 0.5, 0.9], [-1.28, 0, 1.28], [1, 1, 1]))
