"""E-13: approver parity as paired decision agreement, not aggregate approval rates (P4 §37.1 T6, §32.4).

numpy only; run with: python3 -I planning/review/R5-sims/P4/e13_approver_parity.py
"""
import numpy as np

rng = np.random.default_rng(20261128)
N, CLASSES = 30, 5

print("== inversion fixture: 30 effects, panel approves 15 and rejects 15; ensemble approves exactly the other 15")
panel = np.array([1] * 15 + [0] * 15)
ens = 1 - panel
cls = np.repeat(np.arange(CLASSES), N // CLASSES)
for c in range(CLASSES):
    m = cls == c
    # place the inversion inside each class too: 3 approve / 3 reject per class, inverted
    panel[m] = np.array([1, 1, 1, 0, 0, 0])
    ens[m] = 1 - panel[m]
gap = max(abs(panel[cls == c].mean() - ens[cls == c].mean()) for c in range(CLASSES))
print(f"   largest per-class approval-rate gap = {gap * 100:.0f} pp (superseded T6 passes: <= 20 pp)")
print(f"   paired disagreement = {(panel != ens).mean():.0%}; false approval (ensemble approves, panel rejects) = "
      f"{((ens == 1) & (panel == 0)).sum()} of {(panel == 0).sum()}; false rejection = "
      f"{((ens == 0) & (panel == 1)).sum()} of {(panel == 1).sum()}")

print("== calibrated ensemble (same approval probability as the panel, 10% symmetric paired discordance)")
reps, fail = 20000, 0
for _ in range(reps):
    p = (rng.random(N) < 0.5).astype(int)
    flip = rng.random(N) < 0.10
    e = np.where(flip, 1 - p, p)
    g = max(abs(p[cls == c].mean() - e[cls == c].mean()) for c in range(CLASSES))
    fail += g > 0.20
print(f"   P(some class shows > 20 pp gap with 6 cases per class) = {fail / reps:.3f} ({reps:,} reps): the 20 pp rule"
      f" also fails good approvers by chance")

print("== what 30 cases can certify: exact one-sided 95% upper bound on a discordance rate with 0 discordant pairs")
for n in (6, 10, 30, 59, 100, 300):
    print(f"   n = {n:3d}: 0 of n discordant -> rate <= {1 - 0.05 ** (1 / n):.1%}")


def cp_upper(k, n, conf=0.95):
    # exact Clopper-Pearson one-sided upper bound by bisection on the binomial CDF
    from math import comb
    lo, hi = 0.0, 1.0
    for _ in range(60):
        mid = (lo + hi) / 2
        cdf = sum(comb(n, i) * mid ** i * (1 - mid) ** (n - i) for i in range(k + 1))
        if cdf > 1 - conf:
            lo = mid
        else:
            hi = mid
    return (lo + hi) / 2


for k, n in ((1, 6), (1, 30), (3, 30), (5, 100)):
    print(f"   {k} of {n} discordant -> one-sided 95% upper bound {cp_upper(k, n):.1%}")

print("== genuine panel disagreement: 3-member panel, member split recorded, not majority-collapsed")
votes = np.array([[1, 1, 1], [1, 1, 0], [1, 0, 0], [0, 0, 0], [1, 0, 1], [0, 1, 0]])
for v in votes:
    lab = "approve" if v.sum() == 3 else "reject" if v.sum() == 0 else "ambiguous"
    print(f"   votes {v.tolist()} -> label {lab}")
print("   ambiguous items are scored on RFI or escalation, not counted as approver error either way")

print("== burden is a separate target: two ensembles, same decisions, different review cost")
t_a = rng.lognormal(np.log(12), 0.5, N)
t_b = rng.lognormal(np.log(30), 0.5, N)
print(f"   identical paired decisions; median reviewer minutes {np.median(t_a):.1f} vs {np.median(t_b):.1f}; "
      f"RFI count 2 vs 9 -> parity on decisions, a burden finding reported separately")
