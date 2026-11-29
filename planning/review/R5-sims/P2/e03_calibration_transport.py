#!/usr/bin/env python3
"""E-03: which transformations transport calibration (numpy only).

Run: python3 -I planning/review/R5-sims/P2/e03_calibration_transport.py

A registered predictive CDF F for Y and an exact, known, strictly increasing g give F_Z(z) = F(g^-1(z)) for Z = g(Y),
so F_Z(Z) = F(Y): PIT values and central-interval hits are unchanged. Checked:
  A. exact affine re-expression (psi -> kPa, a = 6.894757293168361 kPa/psi > 0): PIT and hits identical; CRPS
     scales by a; round trip returns the same PIT.
  B. exact strictly increasing nonlinear g (log): PIT identical; CRPS does not scale by a constant, so a score with
     units is recomputed from the transformed law, never copied.
  C. an uncertain conversion factor treated as exact (energy = volume x heating value): PIT no longer uniform.
  D. a sum of two marginally calibrated inputs under an unqualified independence assumption: joint calibration fails.
"""
import math

import numpy as np

rng = np.random.default_rng(20261128)
erf = np.vectorize(math.erf)


def Phi(x):
    return 0.5 * (1.0 + erf(np.asarray(x) / math.sqrt(2.0)))


def crps_normal(mu, s, y):
    z = (y - mu) / s
    phi = np.exp(-z * z / 2) / math.sqrt(2 * math.pi)
    return s * (z * (2 * Phi(z) - 1) + 2 * phi - 1 / math.sqrt(math.pi))


n = 20000
mu = rng.uniform(800, 1000, n)        # psig forecast means
sd = rng.uniform(5, 15, n)
y = mu + sd * rng.standard_normal(n)  # outcomes from the registered law: calibrated
u_y = Phi((y - mu) / sd)
z80 = 1.2815515655446004
hit_y = np.abs(y - mu) <= z80 * sd

# A. exact affine ---------------------------------------------------------------------------------------------
a, b = 6.894757293168361, 0.0
zv = a * y + b
u_z = Phi((zv - (a * mu + b)) / (a * sd))
hit_z = np.abs(zv - (a * mu + b)) <= z80 * a * sd
c_y = crps_normal(mu, sd, y)
c_z = crps_normal(a * mu + b, a * sd, zv)
u_back = Phi(((zv - b) / a - mu) / sd)
print("A. exact affine psi -> kPa")
print(f"   max |PIT_Z - PIT_Y| = {np.abs(u_z - u_y).max():.1e}; hits identical: {bool((hit_z == hit_y).all())}; "
      f"coverage {hit_y.mean():.4f}")
print(f"   max |CRPS_Z / CRPS_Y - a| = {np.abs(c_z / c_y - a).max():.1e}; round-trip max |dPIT| = "
      f"{np.abs(u_back - u_y).max():.1e}")
assert np.abs(u_z - u_y).max() < 1e-12 and (hit_z == hit_y).all()

# B. exact strictly increasing nonlinear map ------------------------------------------------------------------------
ly = np.log(y)
u_l = Phi((np.exp(ly) - mu) / sd)  # F_Z(z) = F(exp(z))
# CRPS of the log-transformed law by quadrature over its quantile function: CRPS = 2 * int_0^1 pinball dtau
tau = (np.arange(4000) + 0.5) / 4000
from statistics import NormalDist  # stdlib inverse CDF; numpy has none
zq = np.array([NormalDist().inv_cdf(t) for t in tau])
idx = np.arange(0, n, 400)
r = []
for i in idx:
    qz = np.log(mu[i] + sd[i] * zq)
    crps_log = 2 * np.mean((((ly[i] < qz).astype(float)) - tau) * (qz - ly[i]))
    r.append(crps_log / c_y[i])
r = np.array(r)
print("B. exact strictly increasing g = log")
print(f"   max |PIT_logZ - PIT_Y| = {np.abs(u_l - u_y).max():.1e}")
print(f"   CRPS_log / CRPS_Y ranges over [{r.min():.2e}, {r.max():.2e}]: no constant factor, recompute the score")
assert np.abs(u_l - u_y).max() < 1e-12 and r.max() / r.min() > 1.1

# C. uncertain conversion factor treated as exact --------------------------------------------------------------------
vol_mu = rng.uniform(400, 600, n)
vol_sd = 0.01 * vol_mu
vol = vol_mu + vol_sd * rng.standard_normal(n)               # calibrated volume forecasts
hv_reg = 1.037                                             # registered nominal heating value, Dth/Mcf
hv_true = hv_reg + 0.012 * rng.standard_normal(n)          # actual daily heating value varies
energy = vol * hv_true
u_e = Phi((energy / hv_reg - vol_mu) / vol_sd)
cov_e = np.mean(np.abs(energy / hv_reg - vol_mu) <= z80 * vol_sd)
print("C. energy from a calibrated volume x an uncertain heating value treated as exact")
print(f"   nominal 80% interval coverage = {cov_e:.3f}; PIT share in the outer 10% tails = "
      f"{np.mean((u_e < 0.1) | (u_e > 0.9)):.3f} (0.200 if calibrated)")
assert cov_e < 0.7

# D. sum of marginals with unspecified dependence ------------------------------------------------------------------
for rho in (0.8, 0.0, -0.5):
    x1 = rng.standard_normal(n)
    x2 = rho * x1 + math.sqrt(1 - rho * rho) * rng.standard_normal(n)
    s = x1 + x2
    cov = np.mean(np.abs(s) <= z80 * math.sqrt(2.0))      # forecast sum ~ N(0, 2) under assumed independence
    exact = 2 * Phi(z80 * math.sqrt(2.0) / math.sqrt(2 + 2 * rho)) - 1
    print(f"D. true corr {rho:+.1f}: nominal 80% sum interval covers {cov:.3f} (exact {float(exact):.3f}); each "
          f"marginal covers {np.mean(np.abs(x1) <= z80):.3f}")
print("OK")
