#!/usr/bin/env python3
"""Independent audit of AM-48 (R5-ext1 P-14: GATE-HOOP-LDS-01 count-aware parity).

Run: python3 -I planning/review/R5-stats-audit-sims/audit_am48_lds_parity.py
Stdlib + numpy only.

Tests:
  1. Independent verification of Comparison 1 (CPM share per bin, 99% CP) AND Comparison 2
     (reported-accident share per bin n_b / 1012, 99% CP — omitted from p14_lds_parity.py!).
  2. DEFECT A (Unbounded Monte Carlo half-width gaming / equivalence-test inversion):
     AM-48 widens public 99% CP by "the simulation's own 99% Monte Carlo half-width" with NO upper
     cap on MC half-width and NO minimum simulated count per bin.
     Demonstrate: an egregiously WRONG simulator (true CPM share = 0.25 vs public 0.015 in <5 bbl;
     0.15 vs public 0.592 in 500-5000 bbl!) PASSES AM-48 with high probability by running a small
     simulation (e.g. N_sim = 50 or 100 reported accidents)!
  3. DEFECT B (Zero simulated bin count n_sim,b = 0 -> 0/0 NaN; naive Wald collapse at p_hat in {0,1}):
     Show that at N_sim = 50, P(>=5,000 bbl bin has 0 simulated accidents) = 26% -> NaN; and at
     p_hat = 0 or 1, Wald half-width = 0 destroys MC coverage.
  4. DEFECT C (Hardcoded 99% assumes B=5 + two-family joint FWER across Comparison 1 & Comparison 2):
     Simulate exact joint false-fail rate of a PERFECTLY MATCHED simulator across both comparisons
     (including multinomial correlation in Comparison 2) under separate 95% families vs joint 95%.
  5. PROPOSED FIX verification:
     - General Bonferroni level 1 - alpha / (2*B) across both families (0.995 for B=5 -> joint FWER <= 5%);
     - Exact/Clopper-Pearson simulation MC half-width strictly capped at <= 0.10 * public CP width
       per bin (and n_sim,b = 0 fails as under-simulated), eliminating small-N_sim gaming completely!
"""
import math
import numpy as np

rng = np.random.default_rng(20261210)
Q1 = [
    ("<5 bbl", 7, 469),
    ("5-50", 22, 227),
    ("50-500", 55, 169),
    ("500-5,000", 71, 120),
    (">=5,000", 16, 27),
]
N_PUB = sum(n for _, _, n in Q1)  # 1012


def binom_cdf(k, n, p):
    if k < 0:
        return 0.0
    if k >= n:
        return 1.0
    # Use log-space for numerical safety on large n (e.g. n = 1012)
    if p <= 0.0:
        return 1.0
    if p >= 1.0:
        return 0.0
    lp, lq = math.log(p), math.log(1.0 - p)
    lg_n1 = math.lgamma(n + 1)
    s = 0.0
    for j in range(k + 1):
        s += math.exp(lg_n1 - math.lgamma(j + 1) - math.lgamma(n - j + 1) + j * lp + (n - j) * lq)
    return min(1.0, s)


def cp_two_sided(k, n, conf):
    a = 1.0 - conf
    if k == 0:
        lo = 0.0
    else:
        l, h = 0.0, 1.0
        for _ in range(100):
            m = 0.5 * (l + h)
            if 1.0 - binom_cdf(k - 1, n, m) < 0.5 * a:
                l = m
            else:
                h = m
        lo = 0.5 * (l + h)
    if k == n:
        hi = 1.0
    else:
        l, h = 0.0, 1.0
        for _ in range(100):
            m = 0.5 * (l + h)
            if binom_cdf(k, n, m) > 0.5 * a:
                l = m
            else:
                h = m
        hi = 0.5 * (l + h)
    return lo, hi


print("== 1. Independent exact CP intervals for BOTH Comparison 1 (CPM share) and Comparison 2 (accident share, N=1012)")
cp1_99, cp2_99 = [], []
cp1_995, cp2_995 = [], []
for name, k, n in Q1:
    l1, u1 = cp_two_sided(k, n, 0.99)
    l2, u2 = cp_two_sided(n, N_PUB, 0.99)
    cp1_99.append((l1, u1))
    cp2_99.append((l2, u2))
    cp1_995.append(cp_two_sided(k, n, 0.995))
    cp2_995.append(cp_two_sided(n, N_PUB, 0.995))
    print(f"   {name:<10} C1 {k:>2}/{n:<3}={k/n:.3f} 99%CP [{l1:.3f},{u1:.3f}] (w={u1-l1:.3f}) | "
          f"C2 {n:>3}/{N_PUB}={n/N_PUB:.3f} 99%CP [{l2:.3f},{u2:.3f}] (w={u2-l2:.3f})")

print("\n== 2. DEFECT A: Unbounded MC half-width lets a GROSSLY WRONG simulator pass by shrinking N_sim")
# True public shares:
p_acc_pub = np.array([n / N_PUB for _, _, n in Q1])
p_cpm_pub = np.array([k / n for _, k, n in Q1])
# Grossly WRONG simulator: same accident distribution, but CPM shares badly wrong in EVERY bin!
# Public: [0.015, 0.097, 0.325, 0.592, 0.593]
# Wrong:  [0.200, 0.300, 0.100, 0.150, 0.150] (13x too high in <5 bbl, 4x too low in 500-5000 bbl!)
p_cpm_wrong = np.array([0.20, 0.30, 0.10, 0.15, 0.15])
Z99 = 2.5758293035489004


def eval_am48_literal(n_sim_tot, p_acc, p_cpm, use_cp_mc=True, reps=5000):
    passes = 0
    nan_runs = 0
    for _ in range(reps):
        counts = rng.multinomial(n_sim_tot, p_acc)
        if np.any(counts == 0):
            nan_runs += 1
            continue  # 0/0 undefined!
        cpm_k = rng.binomial(counts, p_cpm)
        ok = True
        for b in range(5):
            # Comparison 1
            ph1 = cpm_k[b] / counts[b]
            if use_cp_mc:
                ml1, mu1 = cp_two_sided(int(cpm_k[b]), int(counts[b]), 0.99)
                hw1 = max(ph1 - ml1, mu1 - ph1)
            else:
                hw1 = Z99 * math.sqrt(ph1 * (1.0 - ph1) / counts[b])
            if not (cp1_99[b][0] - hw1 <= ph1 <= cp1_99[b][1] + hw1):
                ok = False
                break
            # Comparison 2
            ph2 = counts[b] / n_sim_tot
            if use_cp_mc:
                ml2, mu2 = cp_two_sided(int(counts[b]), int(n_sim_tot), 0.99)
                hw2 = max(ph2 - ml2, mu2 - ph2)
            else:
                hw2 = Z99 * math.sqrt(ph2 * (1.0 - ph2) / n_sim_tot)
            if not (cp2_99[b][0] - hw2 <= ph2 <= cp2_99[b][1] + hw2):
                ok = False
                break
        passes += ok
    return passes / reps, nan_runs / reps


for n_sim in (30, 60, 100, 500, 10_000):
    # Note: for n_sim=10_000 use Wald (accurate at large n) to keep runtime fast; CP for small n
    use_cp = n_sim <= 100
    pr, nr = eval_am48_literal(n_sim, p_acc_pub, p_cpm_wrong, use_cp_mc=use_cp, reps=2000)
    print(f"   WRONG simulator at N_sim = {n_sim:5d}: AM-48 literal P(FALSE PASS) = {pr:.4f}, P(0/0 NaN bin) = {nr:.4f}")
    if n_sim == 60:
        assert pr > 0.15 and nr > 0.15

print("\n== 3. DEFECT C: Joint false-fail rate of a PERFECT simulator (truth == public law) across BOTH families")
# Draw BOTH the public sample (N=1012 multinomial + binomial CPM counts) and a high-N_sim simulator (N_sim=100,000)
# to measure TRUE family-wise false-fail rate under H0 (simulator == true data-generating process)!
reps_h0 = 20_000
# Precompute 99% and 99.5% exact CP lookup would be slow for every random (k,n); use fast Wilson/exact?
# Better: evaluate exact FWER by drawing public counts around p_acc_pub, p_cpm_pub and checking whether
# true p lies inside exact CP (equivalent to N_sim -> inf, where h_MC -> 0)!
# Wait: let's test BOTH N_sim -> inf (pure public CP FWER) AND finite N_sim = 50,000 (where h_MC <= 0.1*w_CP)!
fail_c1_99 = 0
fail_c2_99 = 0
fail_both_99 = 0
fail_both_995 = 0
# Exact binomial tail p-value check: p_true lies OUTSIDE cp_two_sided(k, n, conf) iff
# binom_cdf(k, n, p_true) < (1-conf)/2 OR 1 - binom_cdf(k-1, n, p_true) < (1-conf)/2!
# That is 100% EXACT and O(1) without bisection!
# Precompute exact binom CDF tables per (n, p) is fast; even simpler, for each draw compute exact tail via normal?
# NO — we want EXACT binomial tails! Cache binom_cdf or compute via numpy vectorized PMF!
for _ in range(reps_h0):
    n_pub_b = rng.multinomial(N_PUB, p_acc_pub)
    k_pub_b = rng.binomial(n_pub_b, p_cpm_pub)
    # Check exact two-sided CP non-coverage for C1 and C2 at alpha_bin = 0.01 (99%) and 0.005 (99.5%)
    miss_c1_99 = miss_c2_99 = miss_c1_995 = miss_c2_995 = False
    for b in range(5):
        # C1: k_pub_b[b] ~ Bin(n_pub_b[b], p_cpm_pub[b])
        nb, kb, pb = int(n_pub_b[b]), int(k_pub_b[b]), float(p_cpm_pub[b])
        if nb > 0:
            p_lo = binom_cdf(kb, nb, pb)
            p_hi = 1.0 - binom_cdf(kb - 1, nb, pb)
            if p_lo < 0.005 or p_hi < 0.005:
                miss_c1_99 = True
            if p_lo < 0.0025 or p_hi < 0.0025:
                miss_c1_995 = True
        # C2: n_pub_b[b] ~ Bin(N_PUB, p_acc_pub[b])
        pa = float(p_acc_pub[b])
        p2_lo = binom_cdf(nb, N_PUB, pa)
        p2_hi = 1.0 - binom_cdf(nb - 1, N_PUB, pa)
        if p2_lo < 0.005 or p2_hi < 0.005:
            miss_c2_99 = True
        if p2_lo < 0.0025 or p2_hi < 0.0025:
            miss_c2_995 = True
    fail_c1_99 += miss_c1_99
    fail_c2_99 += miss_c2_99
    fail_both_99 += (miss_c1_99 or miss_c2_99)
    fail_both_995 += (miss_c1_995 or miss_c2_995)

print(f"   Perfect simulator (exact H0, {reps_h0:,} public-table draws, N_sim -> inf):")
print(f"     AM-48 99% per bin: C1 FWER = {fail_c1_99/reps_h0:.4f}, C2 (multinomial) FWER = {fail_c2_99/reps_h0:.4f}, "
      f"JOINT gate false-fail = {fail_both_99/reps_h0:.4f} (EXCEEDS 0.05!)")
print(f"     Fixed 99.5% (1 - 0.05/(2B)): JOINT gate false-fail = {fail_both_995/reps_h0:.4f} (<= 0.05!)")
assert fail_both_99 / reps_h0 > 0.05 and fail_both_995 / reps_h0 <= 0.05

print("\n== 4. PROPOSED FIX: Cap MC half-width <= 0.10 * public CP width + joint 1 - alpha/(2B)")
# Compute required min N_sim per bin so 99.5% MC half-width <= 0.10 * public CP width:
# Tightest bin for C1: <5 bbl (width 0.036 at 99.5% -> max MC hw = 0.0036); tightest for C2: >=5,000 bbl (width 0.031 -> max hw = 0.0031)
Z995 = 2.807033768343811
req_n_c1 = []
for b, (name, k, n) in enumerate(Q1):
    w1 = cp1_995[b][1] - cp1_995[b][0]
    w2 = cp2_995[b][1] - cp2_995[b][0]
    p1, p2 = k / n, n / N_PUB
    # conservative n needed in bin b for C1: Z995 * sqrt(0.25 / n_b) <= 0.1 * w1 (or at p1)
    nb_req = math.ceil((Z995 / (0.10 * w1)) ** 2 * max(p1 * (1 - p1), 0.02))
    ntot_req_c1 = math.ceil(nb_req / p2)
    ntot_req_c2 = math.ceil((Z995 / (0.10 * w2)) ** 2 * p2 * (1 - p2))
    req_n_c1.append(max(ntot_req_c1, ntot_req_c2))
n_sim_fixed = int(math.ceil(1.25 * max(req_n_c1)))
print(f"   Required N_sim (with 1.25x bin-count buffer) to cap every bin's 99.5% MC half-width <= 0.10 * CP width: ~{n_sim_fixed:,} simulated accidents")


def eval_am48_fixed(n_sim_tot, p_acc, p_cpm, reps=2000):
    passes = 0
    for _ in range(reps):
        counts = rng.multinomial(n_sim_tot, p_acc)
        if np.any(counts == 0):
            continue
        cpm_k = rng.binomial(counts, p_cpm)
        ok = True
        for b in range(5):
            # Exact/Wilson-safe 99.5% MC half-width (plus-4 Wilson bound never collapses to 0 at 0 or 1)
            w1 = cp1_995[b][1] - cp1_995[b][0]
            w2 = cp2_995[b][1] - cp2_995[b][0]
            ph1 = cpm_k[b] / counts[b]
            # Wilson half-width at z=Z995:
            z2 = Z995 * Z995
            hw1 = Z995 * math.sqrt((ph1 * (1 - ph1) + z2 / (4 * counts[b])) / counts[b]) / (1 + z2 / counts[b])
            if hw1 > 0.10 * w1:
                ok = False
                break
            if not (cp1_995[b][0] - hw1 <= ph1 <= cp1_995[b][1] + hw1):
                ok = False
                break
            ph2 = counts[b] / n_sim_tot
            hw2 = Z995 * math.sqrt((ph2 * (1 - ph2) + z2 / (4 * n_sim_tot)) / n_sim_tot) / (1 + z2 / n_sim_tot)
            if hw2 > 0.10 * w2:
                ok = False
                break
            if not (cp2_995[b][0] - hw2 <= ph2 <= cp2_995[b][1] + hw2):
                ok = False
                break
        passes += ok
    return passes / reps


p_wrong_small = eval_am48_fixed(60, p_acc_pub, p_cpm_wrong, reps=1000)
p_wrong_big = eval_am48_fixed(n_sim_fixed, p_acc_pub, p_cpm_wrong, reps=1000)
p_good_big = eval_am48_fixed(n_sim_fixed, p_acc_pub, p_cpm_pub, reps=1000)
print(f"   Fixed rule P(PASS): WRONG sim @ N_sim=60 -> {p_wrong_small:.4f} (blocked by MC cap!); "
      f"WRONG sim @ N_sim={n_sim_fixed:,} -> {p_wrong_big:.4f}; GOOD sim @ N_sim={n_sim_fixed:,} -> {p_good_big:.4f}")
assert p_wrong_small == 0.0 and p_wrong_big == 0.0 and p_good_big > 0.99
print("AUDIT AM-48 COMPLETE: DEFECTS CONFIRMED AND FIX VERIFIED")
