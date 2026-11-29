"""cc3 item 17: GEN-02 Kendall tau with anchors, point-tau noise, and the compatible-tau rule.

Three generator families, policies valued with Monte Carlo error (normal, SE s per policy value,
independent across families). Rules:
  point     : publish iff every family-pair point tau_a >= 0.6; withdraw iff any < 0.2 (D-33 as written)
  compatible: simultaneous Bonferroni CIs (alpha = 0.05) for all within-family pair differences;
              a pair's sign is fixed if its CI excludes [-tol, tol], tied if its CI lies inside
              [-tol, tol], free otherwise. For each family pair, tau_min / tau_max over free signs
              (pairwise relaxation: a lower/upper bound on the true min/max over total orders, so
              conservative for both publication and withdrawal). Publish iff every tau_min >= 0.6;
              withdraw iff some tau_max < 0.2; else withhold.
Python 3 + numpy only; deterministic seed.
"""
import itertools
import math
import numpy as np

rng = np.random.default_rng(1717)
FAM = 3


def z_bonf(m):
    # normal quantile for one-sided level 0.05/(2m) by bisection on erfc
    p = 0.05 / (2 * m)
    lo, hi = 0.0, 10.0
    for _ in range(100):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if 0.5 * math.erfc(mid / math.sqrt(2)) > p else (lo, mid)
    return (lo + hi) / 2


def evaluate(true_vals, s, tol, reps, anchors=0):
    """true_vals: (FAM, k). Anchors appended as far-below policies with the same order everywhere."""
    if anchors:
        true_vals = np.concatenate([true_vals, np.tile(-10.0 - np.arange(anchors), (FAM, 1))], 1)
    k = true_vals.shape[1]
    pairs = list(itertools.combinations(range(k), 2))
    zc = z_bonf(FAM * len(pairs))
    est = true_vals[None] + s * rng.normal(0, 1, (reps, FAM, k))
    d = np.stack([est[:, :, i] - est[:, :, j] for i, j in pairs], -1)        # (reps, FAM, P)
    se_d = s * math.sqrt(2)
    sign_pt = np.sign(d)
    lo, hi = d - zc * se_d, d + zc * se_d
    fixed = np.where(lo > tol, 1, np.where(hi < -tol, -1, 0))
    tied = (lo >= -tol) & (hi <= tol)
    free = (fixed == 0) & ~tied
    res = {"pt_pub": [], "pt_wd": [], "cp_pub": [], "cp_wd": []}
    taus_pt = []
    tmins, tmaxs = [], []
    for f, g in itertools.combinations(range(FAM), 2):
        taus_pt.append((sign_pt[:, f] * sign_pt[:, g]).mean(-1))
        prod_fixed = fixed[:, f] * fixed[:, g]
        anyfree = free[:, f] | free[:, g]
        tmins.append(np.where(anyfree, -1, prod_fixed).mean(-1))
        tmaxs.append(np.where(anyfree, 1, prod_fixed).mean(-1))
    taus_pt, tmins, tmaxs = np.array(taus_pt), np.array(tmins), np.array(tmaxs)
    return dict(pt_pub=(taus_pt >= 0.6).all(0).mean(), pt_wd=(taus_pt < 0.2).any(0).mean(),
                cp_pub=(tmins >= 0.6).all(0).mean(), cp_wd=(tmaxs < 0.2).any(0).mean())


print("A. anchor inflation: 3 serious policies reordered across families + anchors kept in the roster")
print("   (the compatible rule alone does not remove anchor inflation; the roster rule does)")
serious = np.array([[3.0, 2.0, 1.0], [1.0, 3.0, 2.0], [2.0, 1.0, 3.0]])   # pairwise tau among serious ~ -0.33
for a in (0, 2, 3):
    r = evaluate(serious, 0.01, 0.0, 2000, anchors=a)
    print(f"   anchors={a}: point publish {r['pt_pub']:.2%}, point withdraw {r['pt_wd']:.2%}; "
          f"compatible publish {r['cp_pub']:.2%}, withdraw {r['cp_wd']:.2%}")
print("B. true tau = 1 in every family pair (5 claim policies, gap 1.0 between neighbours)")
print("   SE/gap  point: publish  withdraw | compatible (tol=0): publish  withdraw  withhold")
base = np.tile(np.array([4.0, 3.0, 2.0, 1.0, 0.0]), (FAM, 1))
for s in (0.05, 0.15, 0.25, 0.4, 0.8, 1.2):
    r = evaluate(base, s, 0.0, 4000)
    print(f"   {s:5.2f}      {r['pt_pub']:7.2%}  {r['pt_wd']:7.2%}  |        {r['cp_pub']:7.2%}  {r['cp_wd']:7.2%}  {1-r['cp_pub']-r['cp_wd']:7.2%}")
print("C. true reversal: family orders 0>1>2>3>4, 4>3>2>1>0, 0>1>2>3>4 (tau = -1 for two pairs)")
rev = np.array([[4.0, 3.0, 2.0, 1.0, 0.0], [0.0, 1.0, 2.0, 3.0, 4.0], [4.0, 3.0, 2.0, 1.0, 0.0]])
for s in (0.15, 0.4, 1.2):
    r = evaluate(rev, s, 0.0, 4000)
    print(f"   SE/gap {s:4.2f}: point withdraw {r['pt_wd']:7.2%}; compatible withdraw {r['cp_wd']:7.2%}, publish {r['cp_pub']:.2%}")
print("D. three near-tied claim policies (2.05, 2.00, 1.95) among five; practical tie tolerance tol")
near = np.tile(np.array([4.0, 2.05, 2.0, 1.95, 0.0]), (FAM, 1))
for s, tol in ((0.05, 0.0), (0.05, 0.2), (0.02, 0.2)):
    r = evaluate(near, s, tol, 4000)
    print(f"   SE {s:4.2f}, tol {tol:3.1f}: point publish {r['pt_pub']:7.2%}; compatible publish {r['cp_pub']:7.2%}, withhold {1-r['cp_pub']-r['cp_wd']:7.2%}")
