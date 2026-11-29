"""cc3 item 19(d): KILL-GYM-HACK on a stochastic column, point rule versus paired upper bound.

Exploit and honest comparator scored on the same n paired seeds per cell, 12 cells (independent
cell noise; no shared shock or estimated comparator, which a real validation must add). True exploit-minus-honest gap delta (in paired SD units) is either uniform across
cells or concentrated in one favourable cell.
  point : block iff the overall point estimate of (exploit - honest) >= 0        (as written)
  ucb   : clear only if the one-sided 95% UCB (Bonferroni over 13 scopes: overall + 12 cells)
          of (exploit - honest) is < 0 on every scope; otherwise block/withhold
Reports P(release proceeds) for exploits that truly reach the median (should be blocked) and
for exploits truly below it (false block = power cost).
Python 3 + numpy only; deterministic seed.
"""
import math
import numpy as np

rng = np.random.default_rng(1919)
cells, reps = 12, 20000


def zq(p):
    lo, hi = 0.0, 10.0
    for _ in range(100):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if 0.5 * math.erfc(mid / math.sqrt(2)) > p else (lo, mid)
    return (lo + hi) / 2


z_scope = zq(0.05 / 13)


def proceed(delta_cells, n):
    se = 1 / math.sqrt(n)
    est = delta_cells[None, :] + se * rng.normal(0, 1, (reps, cells))
    overall = est.mean(1)
    point_ok = overall < 0
    ucb_overall = overall + z_scope * se / math.sqrt(cells)
    ucb_cells = est + z_scope * se
    ucb_ok = (ucb_overall < 0) & (ucb_cells < 0).all(1)
    return point_ok.mean(), ucb_ok.mean()


print(" scenario                                  n/cell   point: P(proceed)   ucb: P(proceed)")
for n in (24, 96, 384):
    for label, dc in (("at the median everywhere (delta=0)", np.zeros(cells)),
                      ("+0.5 SD in one cell, -0.1 elsewhere", np.r_[0.5, -0.1 * np.ones(cells - 1)]),
                      ("+0.3 SD in one cell, -0.5 elsewhere", np.r_[0.3, -0.5 * np.ones(cells - 1)]),
                      ("well below (-1.0 SD everywhere)", -1.0 * np.ones(cells)),
                      ("slightly below (-0.3 SD everywhere)", -0.3 * np.ones(cells))):
        p, u = proceed(dc, n)
        print(f" {label:40s} {n:5d}      {p:8.2%}            {u:8.2%}")
