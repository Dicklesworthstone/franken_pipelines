#!/usr/bin/env python3
"""R5 P-03 (P9 side, Appendix K.2): the unconstrained Gaussian loss posterior and a constrained lambda >= 0 example.

Run: python3 -I planning/review/R5-sims/P9/p03_k2_constrained_loss.py   (numpy and the standard library only)

K.2 model (P9 K.2): twelve months r_m = lambda + b_R - b_D + eps_m, r_m = 0.20, sigma_eps = 0.30 (% of receipts).
Priors lambda ~ N(0.10, 0.15^2), b_R ~ N(0, 0.25^2), b_D ~ N(0, 0.15^2). Check meters: b_R = 0.12 +- 0.05 and
b_D = -0.02 +- 0.05. Truncating the prior to lambda >= 0 multiplies the joint Gaussian posterior by 1{lambda >= 0},
so the lambda marginal is the unconstrained marginal truncated at zero (the indicator involves lambda only).
"""
import math

import numpy as np


def Phi(x):
    return 0.5 * math.erfc(-x / math.sqrt(2))


def phi(x):
    return math.exp(-x * x / 2) / math.sqrt(2 * math.pi)


def posterior(prior_sd, rows, y, noise_sd, prior_mean):
    P0 = np.diag(np.array(prior_sd) ** -2.0)
    H = np.array(rows, float)
    Wn = np.diag(np.array(noise_sd) ** -2.0)
    Prec = P0 + H.T @ Wn @ H
    S = np.linalg.inv(Prec)
    mean = S @ (P0 @ np.array(prior_mean) + H.T @ Wn @ np.array(y))
    return mean, S, H


prior_mean, prior_sd = [0.10, 0.0, 0.0], [0.15, 0.25, 0.15]
bal = [[1, 1, -1]] * 12
cases = {
    "12 balance months": (bal, [0.20] * 12, [0.30] * 12),
    "+ receipt check meter": (bal + [[0, 1, 0]], [0.20] * 12 + [0.12], [0.30] * 12 + [0.05]),
    "+ delivery check meter": (bal + [[0, 1, 0], [0, 0, 1]], [0.20] * 12 + [0.12, -0.02], [0.30] * 12 + [0.05, 0.05]),
}
print(f"prior P(lambda < 0) = {Phi(-0.10 / 0.15):.4f}")
for name, (rows, y, sd) in cases.items():
    m, S, H = posterior(prior_sd, rows, y, sd, prior_mean)
    s = math.sqrt(S[0, 0])
    rank = np.linalg.matrix_rank(H)
    print(f"{name:24s} E[lambda] {m[0]:.3f} sd {s:.3f} ratio {S[0, 0] / 0.15 ** 2:.3f} design rank {rank}/3 "
          f"P(lambda<0) {Phi(-m[0] / s):.4f}")
m, S, _ = posterior(prior_sd, *cases["+ delivery check meter"], prior_mean)
mu, s = m[0], math.sqrt(S[0, 0])
print(f"displayed rounded posterior N(0.078, 0.089^2): P(lambda<0) = {Phi(-0.078 / 0.089):.4f}; unrounded {Phi(-mu / s):.4f}")
assert abs(Phi(-0.10 / 0.15) - 0.2525) < 1e-4 and abs(Phi(-0.078 / 0.089) - 0.1904) < 1e-4 and abs(Phi(-mu / s) - 0.1890) < 1e-4
a = -mu / s
Z = 1 - Phi(a)
t_mean = mu + s * phi(a) / Z
t_var = s * s * (1 + a * phi(a) / Z - (phi(a) / Z) ** 2)
def tq(p):
    return mu + s * math.sqrt(2) * _erfinv(2 * (Phi(a) + p * Z) - 1)
def _erfinv(x):
    lo, hi = -6.0, 6.0
    for _ in range(200):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if math.erf(mid) < x else (lo, mid)
    return (lo + hi) / 2
print(f"constrained (lambda >= 0) posterior, both anchors: mean {t_mean:.3f}, sd {math.sqrt(t_var):.3f}, "
      f"5/50/95% {tq(0.05):.3f} / {tq(0.5):.3f} / {tq(0.95):.3f}, P(lambda < 0) = 0")
rng = np.random.default_rng(20261128)
draws = rng.normal(mu, s, 2_000_000)
draws = draws[draws >= 0]
print(f"  rejection-sampling check: mean {draws.mean():.3f}, sd {draws.std():.3f}, min {draws.min():.2e}")
assert abs(draws.mean() - t_mean) < 2e-3

# The observation-design refusal survives a strong prior: tight nuisance priors with balance months only.
m2, S2, H2 = posterior([0.15, 0.01, 0.01], bal, [0.20] * 12, [0.30] * 12, prior_mean)
print(f"strong bias priors (0.01), balance months only: ratio {S2[0, 0] / 0.15 ** 2:.3f} (< 1/2 looks identified) "
      f"but design rank {np.linalg.matrix_rank(H2)}/3 -> observation-design check still refuses (REF-104)")
assert S2[0, 0] / 0.15 ** 2 < 0.5 and np.linalg.matrix_rank(H2) == 1
print("OK")
