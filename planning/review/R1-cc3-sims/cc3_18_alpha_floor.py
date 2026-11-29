"""cc3 item 18: lifetime spending alpha_i = alpha/[i(i+1)], an operational 613 floor, and the
reduced-gate detectable excess per release (FINAL D-21 [HYP] sizing law, 240 components).

For each release i: alpha_i, per-component a = alpha_i/240, t_(1-a,23), and the excess d (paired
SD) solving P[T'_23(sqrt(24) d) > t] = 0.869284. Also a funded-slot alternative for the unspent
remainder after release k, and the union-bound ledger check.
Python 3 + numpy only; deterministic seed (no Monte Carlo needed).
"""
import math
import numpy as np


def betacf(a, b, x, itmax=400, eps=3e-16):
    qab, qap, qam = a + b, a + 1.0, a - 1.0
    c, d = 1.0, 1.0 / (1.0 - qab * x / qap)
    h = d
    for mm in range(1, itmax + 1):
        m2 = 2 * mm
        aa = mm * (b - mm) * x / ((qam + m2) * (a + m2))
        d = 1.0 / (1.0 + aa * d); c = 1.0 + aa / c; h *= d * c
        aa = -(a + mm) * (qab + mm) * x / ((a + m2) * (qap + m2))
        d = 1.0 / (1.0 + aa * d); c = 1.0 + aa / c; de = d * c; h *= de
        if abs(de - 1.0) < eps:
            break
    return h


def t_sf(t, nu):
    x = nu / (nu + t * t)
    lbt = math.lgamma(nu / 2 + 0.5) - math.lgamma(nu / 2) - math.lgamma(0.5) + (nu / 2) * math.log(x) + 0.5 * math.log(1 - x)
    if x < (nu / 2 + 1) / (nu / 2 + 0.5 + 2):
        return 0.5 * math.exp(lbt) * betacf(nu / 2, 0.5, x) / (nu / 2)
    return 0.5 * (1.0 - math.exp(lbt) * betacf(0.5, nu / 2, 1 - x) / 0.5)


def t_isf(p, nu):
    lo, hi = 0.0, 400.0
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        lo, hi = (mid, hi) if t_sf(mid, nu) > p else (lo, mid)
    return 0.5 * (lo + hi)


nu, n = 23, 24
v = np.linspace(1e-6, 120, 120001)
logpdf = (nu / 2 - 1) * np.log(v) - v / 2 - (nu / 2) * math.log(2) - math.lgamma(nu / 2)
w = np.exp(logpdf)
w /= np.trapezoid(w, v)
erfc = np.vectorize(math.erfc)


def power(c, d):
    delta = math.sqrt(n) * d
    return float(np.trapezoid(w * 0.5 * erfc((c * np.sqrt(v / nu) - delta) / math.sqrt(2)), v))


def excess_for(c, target=0.869284):
    lo, hi = 0.0, 10.0
    for _ in range(60):
        mid = 0.5 * (lo + hi)
        lo, hi = (lo, mid) if power(c, mid) > target else (mid, hi)
    return 0.5 * (lo + hi)


print("check FINAL sizing: d at a=0.05 ->", f"{excess_for(t_isf(0.05, nu)):.3f};",
      "a=0.025/24 ->", f"{excess_for(t_isf(0.025/24, nu)):.3f};", "a=0.025/72 ->", f"{excess_for(t_isf(0.025/72, nu)):.3f}")
alpha = 0.05
print(" release i   alpha_i      a=alpha_i/240   t_(1-a,23)   detectable excess d (SD)   cumulative spend")
for i in (1, 2, 3, 5, 10, 20, 50, 100, 1000):
    ai = alpha / (i * (i + 1))
    a = ai / 240
    c = t_isf(a, nu)
    print(f"   {i:6d}   {ai:10.3e}   {a:12.3e}     {c:8.3f}          {excess_for(c):6.3f}               {alpha*i/(i+1):.6f}")
print("remaining after release k is alpha/(k+1); e.g. k=2 -> {:.5f}; split into 4 funded slots -> {:.5f} each".format(alpha/3, alpha/12))
for slots in (4, 8):
    ai = alpha / 3 / slots
    c = t_isf(ai / 240, nu)
    print(f"   {slots} funded slots after release 2: alpha_slot={ai:.3e}, t={c:.3f}, d={excess_for(c):.3f}")
print("ledger: sum of release allowances <= alpha bounds lifetime family-wise false publication by the union bound")
print("        regardless of dependence; 20 'fresh epochs' at 5% each would give up to 1-0.95^20 =", f"{1-0.95**20:.2%} (independent case)")
