"""P-14: LDS public parity as an observation process.

1. Bin-count-aware intervals on the B6 Q1 table (two-sided Clopper-Pearson, Bonferroni over five bins).
2. A toy joint generative sequence: improving only detection latency moves releases into smaller final-volume
   bins; changing only the reporting threshold changes the observed CPM-identified fractions while intrinsic
   sensitivity is fixed.
numpy-only (plus math). Run: python3 -I p14_lds_parity.py
"""
import math

import numpy as np

rng = np.random.default_rng(20261128)


def binom_cdf(k, n, p):
    return sum(math.comb(n, j) * p**j * (1 - p) ** (n - j) for j in range(0, k + 1))


def cp_two_sided(k, n, conf):
    a = 1 - conf
    if k == 0:
        lo = 0.0
    else:
        l, h = 0.0, 1.0
        for _ in range(200):
            m = 0.5 * (l + h)
            if 1 - binom_cdf(k - 1, n, m) < a / 2:
                l = m
            else:
                h = m
        lo = 0.5 * (l + h)
    if k == n:
        hi = 1.0
    else:
        l, h = 0.0, 1.0
        for _ in range(200):
            m = 0.5 * (l + h)
            if binom_cdf(k, n, m) > a / 2:
                l = m
            else:
                h = m
        hi = 0.5 * (l + h)
    return lo, hi


print("== 1. Q1 bins: point fraction, +/-10 pp band, and 99% Clopper-Pearson (family 95% over 5 bins)")
q1 = [("<5 bbl", 7, 469), ("5-50", 22, 227), ("50-500", 55, 169), ("500-5,000", 71, 120), (">=5,000", 16, 27)]
for name, k, n in q1:
    p = k / n
    lo, hi = cp_two_sided(k, n, 0.99)
    print(f"   {name:<10} {k:>3}/{n:<3} = {p:.3f};  +/-10 pp: [{max(0, p - 0.1):.3f}, {min(1, p + 0.1):.3f}];"
          f"  99% CP: [{lo:.3f}, {hi:.3f}] (width {hi - lo:.3f})")

print("== 2. Toy joint sequence: fixed leak population, detector, response, release, reporting")
N = 400_000
rate = np.exp(rng.normal(math.log(20.0), 1.6, N))  # bbl/h leak rate, fixed physical population
# intrinsic CPM sensitivity depends only on leak rate (a logistic in log rate), fixed across scenarios
p_cpm = 1 / (1 + np.exp(-(np.log(rate) - math.log(60.0)) / 0.6))
cpm_hit = rng.random(N) < p_cpm
t_cpm = rng.exponential(0.5, N)  # h after onset when CPM alarms, if it alarms
t_other = rng.exponential(8.0, N)  # h until someone else finds it
bins = [0, 5, 50, 500, 5000, np.inf]


def run(latency_scale, report_min_bbl):
    t_detect_cpm = np.where(cpm_hit, t_cpm * latency_scale, np.inf)
    t_detect = np.minimum(t_detect_cpm, t_other)
    cpm_identified = t_detect_cpm <= t_other
    vol = rate * (t_detect + 0.5) + 2.0  # response 0.5 h, drain 2 bbl
    reported = vol >= report_min_bbl
    idx = np.digitize(vol, bins) - 1
    out = []
    pooled = float(cpm_identified[reported].mean())
    for b in range(5):
        sel = reported & (idx == b)
        out.append((int(sel.sum()), float(cpm_identified[sel].mean()) if sel.any() else float("nan")))
    return out, float(np.mean(cpm_hit)), pooled


for label, ls, rmin in (("baseline latency, report >= 0.12 bbl (5 gal)", 1.0, 0.119),
                        ("latency halved, same threshold", 0.5, 0.119),
                        ("baseline latency, report >= 20 bbl", 1.0, 20.0)):
    out, sens, pooled = run(ls, rmin)
    cells = "  ".join(f"{n:>6}:{f:.3f}" if n else f"{n:>6}:  -  " for n, f in out)
    print(f"   {label:<46} intrinsic P(CPM alarms) {sens:.3f} | pooled reported CPM share {pooled:.3f} | per bin n:CPM-share  {cells}")
print("   (latency changes bin membership and counts; the threshold changes the pooled share and the share in the bin it cuts;"
      " intrinsic sensitivity is the same in every row)")
