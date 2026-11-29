#!/usr/bin/env python3
"""E-09: Good-Turing is a scoped missing-mass estimator, not a universal prior floor (numpy only).

Run: python3 -I planning/review/R5-sims/P2/e09_good_turing.py

Setup (Skorski 2021, arXiv 2104.07029, section I.A, read 2026-11-28): X_1..X_n IID from p on a countable alphabet;
missing mass M0 = sum_s p_s 1{f_s = 0}; Good-Turing estimate M_hat = (1/n) sum_s 1{f_s = 1} = n1/N.

  A. Ontology dependence: the same 20 surprise events, relabelled by splitting one mechanism, change n1/N.
  B. Not a lower bound: under exact IID sampling, M_hat falls below the true M0 in a large share of samples.
  C. Selection: a surprise-selected (detected-only) record estimates novelty of the detection process; mechanisms
     that are never detected contribute nothing to n1 however much exposure accumulates.
"""
import numpy as np

rng = np.random.default_rng(20261128)


def gt(counts):
    counts = np.asarray(counts)
    n = counts.sum()
    return (counts == 1).sum() / n if n else np.nan


# A. ontology ----------------------------------------------------------------------------------------------------
v1 = [5, 4, 3, 2, 1, 1, 1, 1, 1, 1]          # 20 events in 10 mechanism labels
v2 = [1, 1, 1, 1, 1] + v1[1:]                # the 5-event mechanism split into 5 incident-specific labels
print("A. same 20 events, two ontologies")
print(f"   v1: N = {sum(v1)}, n1 = {sum(c == 1 for c in v1)}, n1/N = {gt(v1):.2f}")
print(f"   v2: N = {sum(v2)}, n1 = {sum(c == 1 for c in v2)}, n1/N = {gt(v2):.2f}  (no change in physical risk)")

# B. not a floor -------------------------------------------------------------------------------------------------
K, n, reps = 200, 50, 20000
p = 1.0 / np.arange(1, K + 1) ** 1.1
p /= p.sum()
below, est, true = 0, [], []
for _ in range(reps):
    c = np.bincount(rng.choice(K, size=n, p=p), minlength=K)
    m0 = p[c == 0].sum()
    mh = gt(c)
    below += mh < m0
    est.append(mh)
    true.append(m0)
est, true = np.array(est), np.array(true)
print(f"B. Zipf(1.1) on {K} mechanisms, n = {n} IID draws, {reps} samples")
print(f"   mean M0 = {true.mean():.4f}, mean n1/N = {est.mean():.4f}, RMSE = {np.sqrt(((est - true) ** 2).mean()):.4f}")
print(f"   share of samples with n1/N < M0: {below / reps:.3f}  (an estimator, not a guaranteed floor)")
assert 0.2 < below / reps < 0.8

# C. selection by the discovery process --------------------------------------------------------------------------
K2 = 30
rate = rng.gamma(0.5, 2.0, size=K2)
rate /= rate.sum()                              # event-mechanism law per exposure-year
detect = np.where(np.arange(K2) < 6, 0.0, rng.uniform(0.2, 1.0, size=K2))  # 6 mechanisms never detected
undetected_mass = rate[detect == 0].sum()
for years in (10, 100, 1000):
    events = rng.poisson(rate * 3.0 * years)            # all-exposure record (an ideal audit)
    detected = rng.binomial(events, detect)             # surprise-selected record
    print(f"C. {years:5d} exposure-years: all-exposure n1/N = {gt(events):.4f}; detected-only n1/N = "
          f"{gt(detected):.4f}; mass of never-detected mechanisms = {undetected_mass:.4f}")
print("   the detected-only estimate goes to 0 with exposure while the never-detected mass stays fixed")
print("OK")
