"""R2 third audit, item 01: direction of Bayes-risk bounds in the seal leak test (AM-08, §35.5).

Model. theta ~ N(0,1). Allowed observation x = theta + e1, e1 ~ N(0,1), so the allowed-information Bayes risk
(squared error) is L_allowed = 1/2. A leaking channel also carries z = theta + e2 with Var(e2) = s2; the adversary
using (x, z) has loss 1/(2 + 1/s2). Excess recovery D = L_allowed - L_actual. Margin m = 0.10.

Checks.
  A. Codex defect: a proved LOWER bound B <= L_allowed used for qualification passes a leaking channel.
  B. Gemini gap: a proved UPPER bound U >= L_allowed used for leak detection halts a clean channel.
  C. Third-audit probe of the revised text: an upper bound that is itself estimated (the expected loss of an
     allowed-information estimator, which Gemini's text offers as an example) and plugged in as if exact gives
     false qualification above 5% at the margin. Computing it on the same paired cases, so its sampling error
     enters the same one-sided bound, restores the level.
Python 3 + numpy only; seeded.
Run: python3 -I planning/review/R2-cc-stats-sims/01_seal_direction.py
"""
import numpy as np

rng = np.random.default_rng(20201)
z95 = 1.6448536269514722
m = 0.10
n, reps = 400, 20_000


def channel(s2, size):
    th = rng.standard_normal(size)
    x = th + rng.standard_normal(size)
    honest = x / 2.0                                    # allowed-information posterior mean
    if s2 is None:
        adv = honest
    else:
        z = th + np.sqrt(s2) * rng.standard_normal(size)
        w = np.array([1.0, 1.0 / s2])
        adv = (w[0] * x + w[1] * z) / (1.0 + w.sum())  # posterior mean given (x, z)
    return (honest - th) ** 2, (adv - th) ** 2


def rates(s2, label):
    q_lower = h_upper = q_plug = q_pair = q_exact = 0
    for _ in range(reps // 100):
        hon, adv = channel(s2, (100, n))
        hon_ind, _ = channel(None, (100, n))           # independent sample used to estimate U
        la, sa = adv.mean(1), adv.std(1, ddof=1) / np.sqrt(n)
        # A: lower bound B = 0.25 used for qualification
        q_lower += np.sum((0.25 - la) + z95 * sa < m)
        # B: loose upper bound U = 1.0 (raw x as estimator) used for detection
        h_upper += np.sum((1.0 - la) - z95 * sa > 0)
        # C: estimated upper bound U_hat (honest estimator's loss, independent sample) plugged in as exact
        u_hat = hon_ind.mean(1)
        q_plug += np.sum((u_hat - la) + z95 * sa < m)
        # C': same paired cases, one-sided bound on the paired difference
        d = hon - adv
        q_pair += np.sum(d.mean(1) + z95 * d.std(1, ddof=1) / np.sqrt(n) < m)
        q_exact += np.sum((0.5 - la) + z95 * sa < m)
    k = reps // 100 * 100
    print(f"== {label}")
    print(f"   qualify with lower bound B=0.25: {q_lower/k:.4%}   halt with loose upper bound U=1.00: {h_upper/k:.4%}")
    print(f"   qualify with exact L_floor: {q_exact/k:.4%}   estimated U plugged in as exact: {q_plug/k:.4%}   "
          f"estimated U on the same paired cases: {q_pair/k:.4%}")


rates(None, "clean channel (L_actual = 0.50, excess 0)")
rates(2.0, "margin channel (L_actual = 0.40, excess = m = 0.10: qualification should be <= 5%)")
rates(1.0 / 2.0, "leaking channel (L_actual = 0.25, excess 0.25)")
# Exact large-sample plug-in rate at the margin with se_U = se_actual (normal approximation)
from math import erf, sqrt
phi = lambda x: 0.5 * (1 + erf(x / sqrt(2)))
# Finite-sample check of the paired normal-theory bound itself (skewed loss differences)
for nn in (400, 1600, 6400):
    hits = 0
    for _ in range(100):
        hon, adv = channel(2.0, (200, nn))
        d = hon - adv
        hits += np.sum(d.mean(1) + z95 * d.std(1, ddof=1) / np.sqrt(nn) < m)
    print(f"   paired normal-theory bound at the margin, n = {nn}: false qualification {hits/20000:.3%} (20,000 reps)")
print(f"   normal-theory plug-in rate at the margin with se_U = se_actual: Phi(-1.645/sqrt 2) = {phi(-z95/sqrt(2)):.4f}")
