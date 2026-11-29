#!/usr/bin/env python3
"""Independent audit of AM-37 (R5-ext1 E-06: PredictionQualification vs InterventionQualification).

Run: python3 -I planning/review/R5-stats-audit-sims/audit_am37_fuel_intervention.py
Stdlib + numpy only.

Tests:
  1. Stationary-station paradox: N0 persistence passes 100% of holdout years -> D-14 annual battery
     is unpassed even for the exact true physical dispatch model.
  2. Observational equivalence / opposite dispatch gradients: two models with swapped unit curves match
     every daily & annual passive observation at s = 0.5 identically while predicting opposite signs
     of fuel saving at s != 0.5.
  3. N2 post-treatment bias: when dispatch changes unit run hours (e.g. shutting down inefficient unit 2
     part of the time), N2 (fuel(Y-1) * hours(Y)/hours(Y-1)) conditions on a post-treatment variable
     and distorts counterfactual fuel savings.
  4. Constrained-boundary likelihood-ratio set coverage (e06_dispatch_response.py check): verify
     coverage of the 95% LR set using chi2_{1,0.95} = 3.8415 when the true parameter sits on the
     boundary d = -0.004 of [-0.004, 0.004] (Chernoff 1954 check: conservative >= 95%, ~97.5%).
"""
import math
import numpy as np

rng = np.random.default_rng(20261202)
A1, A2, B = 0.010, 0.014, 1.0e-5


def fuel(q, s, a1, a2, b=B):
    x1, x2 = s * q, (1.0 - s) * q
    return a1 * x1 + b * x1 * x1 + a2 * x2 + b * x2 * x2


print("== 1. Stationary station: N0 persistence vs D-14 battery")
errs = []
for _ in range(100):
    mean_q = rng.uniform(600.0, 1200.0)
    t = np.arange(365)
    tots = []
    for _y in range(4):
        q = mean_q + 50.0 * np.sin(2.0 * math.pi * t / 365.0) + rng.normal(0.0, 20.0, 365)
        tots.append(float(fuel(q, 0.5, A1, A2).sum()))
    errs.append([abs(tots[y] - tots[y - 1]) / tots[y] for y in (1, 2, 3)])
errs = np.array(errs)
print(f"   100 stationary stations x 3 holdout years: max |rel err| = {errs.max():.4%}, "
      f"pass rate (<=15%) = {(errs <= 0.15).mean():.4f}")
assert (errs <= 0.15).all()

print("\n== 2. Observational equivalence on passive s=0.5, opposite gradients on intervention")
q0 = 900.0
f_base_true = fuel(q0, 0.5, A1, A2)
f_base_swap = fuel(q0, 0.5, A2, A1)
s_star = 0.5 - (A1 - A2) / (4.0 * B * q0)
df_true = f_base_true - fuel(q0, s_star, A1, A2)
df_swap = f_base_swap - fuel(q0, s_star, A2, A1)
print(f"   Passive s=0.5: |truth - swapped| = {abs(f_base_true - f_base_swap):.2e} MMcf/d")
print(f"   Intervention s=0.5 -> {s_star:.4f}: true saving = {df_true:+.4f} MMcf/d, "
      f"swapped model predicts = {df_swap:+.4f} MMcf/d")
assert abs(f_base_true - f_base_swap) == 0.0 and df_true > 0 and df_swap < 0

print("\n== 3. N2 post-treatment bias: dispatch alters unit run hours")
# Baseline year Y-1: both units run 4000 h each (8000 station unit-hours total) at equal load,
# unit 1 uses 0.50 MMcf/h, unit 2 uses 0.70 MMcf/h -> annual fuel = 2000 + 2800 = 4800 MMcf.
# Dispatch intervention in year Y: shift load so unit 1 runs 6000 h (at 0.55 MMcf/h -> 3300 MMcf)
# and unit 2 runs only 1500 h (at 0.70 MMcf/h -> 1050 MMcf).
# Actual year-Y fuel = 4350 MMcf -> TRUE dispatch saving vs counterfactual no-action (4800 MMcf) = +450 MMcf!
# Total station run hours fell from 8000 to 7500.
# N2 hindcast predictor: fuel(Y-1) * hours(Y)/hours(Y-1) = 4800 * (7500/8000) = 4500 MMcf.
# Using N2 as counterfactual credits only 4500 - 4350 = +150 MMcf (hides 2/3 of true +450 MMcf saving)!
f_prev, h_prev = 4800.0, 8000.0
f_curr, h_curr = 4350.0, 7500.0
n2_pred = f_prev * (h_curr / h_prev)
print(f"   True counterfactual saving = {f_prev - f_curr:+.1f} MMcf; "
      f"N2 post-treatment residual = {n2_pred - f_curr:+.1f} MMcf (absorbs {(f_prev - n2_pred)/(f_prev - f_curr):.1%} of true saving)")
assert (f_prev - f_curr) == 450.0 and abs((n2_pred - f_curr) - 150.0) < 1e-9

print("\n== 4. Boundary-constrained 95% LR confidence set coverage (Chernoff boundary check)")
# True d = a1 - a2 = -0.004 lies right on the lower boundary of [-0.004, 0.004].
# Perturbation at s = 0.7: fuel(q0, 0.7, d) = 0.012*q0 + 0.2*q0*d + B*q0^2*(0.7^2 + 0.3^2)
# Linear in d! Let c = 0.2 * q0 = 180 MMcf/d per unit of d.
sig = 0.01 * f_base_true
d_true = -0.004
d_grid = np.linspace(-0.004, 0.004, 801)
mu_grid = fuel(q0, 0.7, (0.024 + d_grid) / 2.0, (0.024 - d_grid) / 2.0)
mu_true = fuel(q0, 0.7, A1, A2)
n_mc = 100_000
y_draws = mu_true + rng.normal(0.0, sig, n_mc)
# Analytic constrained MLE on [-0.004, 0.004]:
slope = 0.2 * q0
d_hat_unc = d_true + (y_draws - mu_true) / slope
d_hat_con = np.clip(d_hat_unc, -0.004, 0.004)
mu_hat_con = mu_true + slope * (d_hat_con - d_true)
lr_stat = ((y_draws - mu_true) ** 2 - (y_draws - mu_hat_con) ** 2) / (sig ** 2)
cov_boundary = float(np.mean(lr_stat <= 3.8414588206941245))
# Interior point d_int = 0.0
mu_int = fuel(q0, 0.7, 0.012, 0.012)
y_int = mu_int + rng.normal(0.0, sig, n_mc)
d_hat_int = np.clip((y_int - mu_int) / slope, -0.004, 0.004)
lr_int = ((y_int - mu_int) ** 2 - (y_int - (mu_int + slope * d_hat_int)) ** 2) / (sig ** 2)
cov_interior = float(np.mean(lr_int <= 3.8414588206941245))
print(f"   95% LR set (chi2_1 = 3.8415, {n_mc:,} reps):")
print(f"     At boundary d = -0.004: coverage = {cov_boundary:.4f} (Chernoff exact 0.5 + 0.5*0.95 = 0.9750 -> conservative)")
print(f"     At interior d =  0.000: coverage = {cov_interior:.4f} (nominal 0.9500)")
assert abs(cov_boundary - 0.975) < 0.003 and abs(cov_interior - 0.950) < 0.003
print("AUDIT AM-37 COMPLETE: CORE MATH CONFIRMED (NITS DOCUMENTED IN REPORT)")
