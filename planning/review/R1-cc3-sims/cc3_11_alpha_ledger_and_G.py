"""cc3 item 11: a conforming alpha ledger for the Plan 37.5 example, and sign-correct box
projection of G = dV/H* (checked against brute force).

  A. Critical values t_(1-a,23) when a named share of alpha_3 = 0.05/12 is reserved for the
     auxiliary bounds and the gain endpoints, and only the remainder is split over the 240
     directional components.
  B. Re-derive the 37.5 primary-run votes, assuming each displayed bound is mean -/+ 5.12*SE
     (the example's own critical value), under the conforming ledger.
  C. Sign-correct box enclosure for G on {dV in [d_lo,d_hi], H* in [h_lo,h_hi], dV <= H*, H* > 0}
     versus brute-force projection on random boxes, including negative d_lo and d_hi.
Python 3 + numpy only; deterministic seed.
"""
import math
import numpy as np

rng = np.random.default_rng(1111)


def betacf(a, b, x, itmax=400, eps=3e-16):
    qab, qap, qam = a + b, a + 1.0, a - 1.0
    c, d = 1.0, 1.0 - qab * x / qap
    d = 1.0 / d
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


def betai(a, b, x):
    lbt = math.lgamma(a + b) - math.lgamma(a) - math.lgamma(b) + a * math.log(x) + b * math.log(1 - x)
    if x < (a + 1) / (a + b + 2):
        return math.exp(lbt) * betacf(a, b, x) / a
    return 1.0 - math.exp(lbt) * betacf(b, a, 1 - x) / b


def t_sf(t, nu):
    return 0.5 * betai(nu / 2, 0.5, nu / (nu + t * t))


def t_isf(p, nu):
    lo, hi = 0.0, 200.0
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        lo, hi = (mid, hi) if t_sf(mid, nu) > p else (lo, mid)
    return 0.5 * (lo + hi)


alpha3 = 0.05 / 12
print("A. ledger shares (directional / auxiliary / gain endpoints) -> per-component a and t_(1-a,23)")
t_old = t_isf(alpha3 / 240, 23)
print(f"   100/0/0 (as written in 37.5): a={alpha3/240:.3e}, t={t_old:.4f}")
for d_share in (0.9, 0.8, 0.5):
    a = d_share * alpha3 / 240
    print(f"   {round(d_share*100)}/{round((1-d_share)*50)}/{round((1-d_share)*50)}: a={a:.3e}, t={t_isf(a, 23):.4f}")

# B. 37.5 primary-run rows: (cell, dV_lo, dV_hi, AB_mean, LCB(A-B), eta*H_hi at eta=0.10, H_hi)
rows = [(1, 1.42, 4.58, -3.1, -4.48, 1.06, 10.6), (2, 1.32, 4.48, -2.9, -4.28, 1.04, 10.4),
        (3, 3.02, 5.98, 2.8, 1.52, 0.94, 9.4), (4, 2.92, 5.88, 2.1, 0.72, 0.92, 9.2),
        (5, 3.42, 6.38, 4.5, 3.22, 0.84, 8.4), (6, 3.32, 6.28, 4.6, 3.32, 0.82, 8.2),
        (7, 1.22, 4.58, -3.1, -4.58, 1.10, 11.0), (8, 1.12, 4.48, -2.9, -4.38, 1.08, 10.8),
        (11, 3.02, 6.18, 4.1, 2.72, 0.88, 8.8), (12, 3.02, 6.18, 4.3, 2.92, 0.86, 8.6)]
for share in (0.8, 0.5):
  t_new = t_isf(share * alpha3 / 240, 23)
  print(f"B. 37.5 votes re-derived at t={t_new:.4f} ({share:.0%} directional share) vs the printed t=5.12")
  print("   cell  LCB dV_A old->new  hurdle(0.10)  A>N-SCRIPT old/new  KILL hurdle(0.05)  A-vs-B old/new")
  for c, lo, hi, ab, lcb_ab, hur, hhi in rows:
    mid, se = 0.5 * (lo + hi), (hi - lo) / (2 * 5.12)
    new_lo = mid - t_new * se
    se_ab = (ab - lcb_ab) / 5.12
    def vote(t):
        if ab - t * se_ab >= hur: return "A"
        if -ab - t * se_ab >= hur: return "B"
        return "neutral"
    print(f"   {c:4d}  {lo:5.2f} -> {new_lo:5.3f}      {hur:4.2f}       {('fwd' if lo >= hur else 'neut'):>4}/{('fwd' if new_lo >= hur else 'neut'):<4}"
          f"           {0.05*hhi:4.2f} ({'fwd' if new_lo >= 0.05*hhi else 'neut'})        {vote(5.12)}/{vote(t_new)}")


# C. Box enclosure for G
def g_box(d_lo, d_hi, h_lo, h_hi):
    """Sign-correct G interval on the box with dV <= H*, H* > 0. Returns None if empty."""
    h_lo = max(h_lo, d_lo)            # dV <= H* lifts the H* floor to d_lo
    if h_hi <= 0 or d_lo > h_hi or d_lo > d_hi or h_lo > h_hi:
        return None
    hpos = max(h_lo, 0.0)
    if d_lo >= 0:
        g_lo = d_lo / h_hi
    else:
        g_lo = -math.inf if hpos == 0 else d_lo / hpos
    if d_hi > 0:
        g_hi = 1.0 if d_hi >= hpos else d_hi / hpos
    else:
        g_hi = d_hi / h_hi
    return g_lo, g_hi


def g_brute(d_lo, d_hi, h_lo, h_hi, n=2001):
    if h_hi <= 0:
        return None
    d = np.linspace(d_lo, d_hi, n)[:, None]
    h = np.linspace(max(h_lo, 1e-9), h_hi, n)[None, :]
    ok = (d <= h) & (h > 0)
    if not ok.any():
        return None
    g = np.where(ok, d / h, np.nan)
    return np.nanmin(g), np.nanmax(g)


worst, n_cases, n_mismatch_empty, n_inf, n_inf_bad = 0.0, 0, 0, 0, 0
for _ in range(3000):
    d_lo, d_hi = np.sort(rng.uniform(-3, 6, 2))
    h_lo, h_hi = np.sort(rng.uniform(-2, 8, 2))      # h_lo <= 0 covers an uncertified H_lo,ref
    a, b = g_box(d_lo, d_hi, h_lo, h_hi), g_brute(d_lo, d_hi, h_lo, h_hi)
    if (a is None) != (b is None):
        n_mismatch_empty += 1; continue
    if a is None:
        continue
    n_cases += 1
    if math.isinf(a[0]):
        n_inf += 1
        n_inf_bad += int(b[0] > -1e6)
        worst = max(worst, abs(a[1] - b[1]))
        continue
    worst = max(worst, abs(a[0] - b[0]), abs(a[1] - b[1]))
print(f"C. box G formula vs brute force on {n_cases} nonempty random boxes: max |error| = {worst:.4f} "
      f"(grid resolution limited); empty-set disagreements = {n_mismatch_empty}; "
      f"unbounded-below cases {n_inf} (brute force disagrees in {n_inf_bad})")
print("   example d=[-0.5,2.0], H*=[1.0,4.0]:", tuple(round(x, 4) for x in g_box(-0.5, 2.0, 1.0, 4.0)),
      " E.12 shortcut (domain d_lo>=0 only) would give", (round(-0.5 / 4.0, 4), round(min(1, 2.0 / 1.0), 4)))
