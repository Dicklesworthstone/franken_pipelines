"""P-18 (public integrity summaries move with policy on a fixed latent population) and X-06 (a tail-severity
estimator must carry the world law's likelihood ratio).

numpy-only (plus math). Run: python3 -I p18_policy_dependence_x06_is.py
"""
import math

import numpy as np

rng = np.random.default_rng(20261128)

print("== P-18. One latent population, four policies")
# Latent features: true failure-pressure ratio R = P_f / MOP, fixed for every policy (a lognormal tail near 1).
n = 2_000_000
R = np.exp(rng.normal(math.log(1.6), 0.25, n))
pod = 0.9  # inspection detects a feature with probability 0.9 (assumed)
seen = rng.random(n) < pod


def summarise(remove_below, op_mean, label):
    removed = seen & (R < remove_below)
    alive = ~removed
    # operating pressure ratio per feature over the year: op_mean with day-to-day spread; failure when R <= max pressure
    peak = np.minimum(1.0, op_mean + 0.05 * np.abs(rng.standard_normal(n)))  # lawful: never above MOP
    fail = alive & (R <= peak)
    ratio = np.minimum(R[fail], peak[fail]) / 1.0  # accident pressure / MOP = pressure at failure = R (first passage)
    med = float(np.median(ratio)) if fail.any() else float("nan")
    print(f"   {label:<42} failures per 1e6 features {fail.sum() / n * 1e6:8.1f};  accident-pressure/MOP median {med:.3f}")


summarise(0.0, 0.90, "no removal, operate at 0.90 MOP")
summarise(1.25, 0.90, "remove seen R < 1.25, operate at 0.90 MOP")
summarise(0.0, 0.80, "no removal, operate at 0.80 MOP")
summarise(1.25, 0.80, "remove seen R < 1.25, operate at 0.80 MOP")
print("   (the latent population is identical in every row; the public summaries move with the policy)")

print("== X-06. Tail probability under importance sampling, with and without the likelihood ratio")
# Severity S ~ lognormal(mu=0, s=1); target P(S > 50). Proposal: lognormal(mu=3, s=1) oversamples the tail.
mu, s, thr = 0.0, 1.0, 50.0
exact = 0.5 * math.erfc((math.log(thr) - mu) / (s * math.sqrt(2)))
m = 200_000
x_mc = np.exp(rng.normal(mu, s, m))
mc = float(np.mean(x_mc > thr))
mu_q = 3.0
y = rng.normal(mu_q, s, m)
w = np.exp(-((y - mu) ** 2 - (y - mu_q) ** 2) / (2 * s**2))  # likelihood ratio p(y)/q(y) in log space
ind = np.exp(y) > thr
is_est = float(np.mean(ind * w))
is_se = float(np.std(ind * w) / math.sqrt(m))
naive = float(np.mean(ind))
print(f"   exact P(S > 50) = {exact:.6f}; plain MC (2e5) = {mc:.6f}; IS with LR = {is_est:.6f} (s.e. {is_se:.2e});"
      f" proposal frequency without LR = {naive:.4f}")
