#!/usr/bin/env python3
"""E-12 (P2 side): exact CRPS versus a finite quantile score (numpy + stdlib only).

Run: python3 -I planning/review/R5-sims/P2/e12_crps_quantile.py

CRPS(F, y) = 2 * int_0^1 rho_tau(y - q(tau)) dtau, rho_tau(e) = e * (tau - 1{e < 0}).
  A. N(0,1) at y = 0: closed form 2*phi(0) - 1/sqrt(pi) = 0.2336949773; the one-median score 2*rho_0.5(0 - 0) = 0.
  B. an equal-weight midpoint grid of K quantiles converges to CRPS; a nonuniform grid averaged with equal weights
     does not (it needs its quadrature weights).
"""
import math
from statistics import NormalDist

import numpy as np

N = NormalDist()
phi0 = 1 / math.sqrt(2 * math.pi)
exact = 2 * phi0 - 1 / math.sqrt(math.pi)
print(f"A. CRPS(N(0,1), 0) = {exact:.10f}; one-median pinball score x2 = {2 * 0.5 * 0.0:.10f}")
assert abs(exact - 0.2336949773) < 1e-10


def pinball(tau, q, y):
    e = y - q
    return e * (tau - (e < 0))


y = 0.7
z = y
crps_y = z * (2 * N.cdf(z) - 1) + 2 * math.exp(-z * z / 2) / math.sqrt(2 * math.pi) - 1 / math.sqrt(math.pi)
print(f"B. y = {y}: exact CRPS = {crps_y:.8f}")
for K in (9, 99, 999):
    tau = (np.arange(K) + 0.5) / K
    q = np.array([N.inv_cdf(t) for t in tau])
    print(f"   K = {K:4d} midpoint levels, equal weights: 2*mean pinball = {2 * pinball(tau, q, y).mean():.8f}")
tau_nu = np.concatenate([np.linspace(0.01, 0.10, 50), np.linspace(0.11, 0.99, 50)])
q_nu = np.array([N.inv_cdf(t) for t in tau_nu])
eq = 2 * pinball(tau_nu, q_nu, y).mean()
# trapezoid weights on the nonuniform grid (tails beyond the grid omitted, so this is an approximation too)
w = np.zeros_like(tau_nu)
d = np.diff(tau_nu)
w[:-1] += d / 2
w[1:] += d / 2
tr = 2 * (w * pinball(tau_nu, q_nu, y)).sum() / w.sum()
print(f"   nonuniform 100-level grid: equal-weight score {eq:.6f} (wrong target); trapezoid-weighted {tr:.6f}")
print("OK")
