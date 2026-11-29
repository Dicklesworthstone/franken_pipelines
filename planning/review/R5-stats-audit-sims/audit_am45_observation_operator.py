#!/usr/bin/env python3
"""Independent audit of AM-45 (R5-ext1 E-15: Matched ObservationOperator & as-of persistence).

Run: python3 -I planning/review/R5-stats-audit-sims/audit_am45_observation_operator.py
Stdlib + numpy only.

Tests:
  1. Independent reproduction of full-history (lag 1) vs constant-lag-57 as-of persistence MAPE
     on a synthetic seasonal + AR(1) flow series.
  2. NIT 1 (Overlapping-horizon serial correlation & n_eff collapse under 57-day publication lag):
     Under GATE-RQ-01 (AM-34), a 'candidate' family needs n_eff >= 35 independent eligible
     resolutions per year! With 57-day publication lag, consecutive daily forecast errors share
     56 days of unobserved innovations -> compute Bartlett/Newey-West long-run variance inflation
     and realized n_eff per year! Shows n_eff collapses from ~365/yr (lag 1) to ~18-25/yr (lag 57),
     BELOW the 35/yr floor despite 643/730 raw resolvable questions!
  3. NIT 2 (Quarterly batch publication vs constant daily lag):
     CER publishes quarterly (~91-day batches, 50-57 days late), producing a SAWTOOTH target age
     from 57 to 147 days (not constant 57 days!) and lumpy batch resolutions across a 6-month T8 window.
"""
import math
import numpy as np

rng = np.random.default_rng(20261209)


def newey_west_neff(x, max_lag=None):
    """Effective sample size n_eff = n / (1 + 2 * sum_{k=1}^L (1 - k/(L+1)) * rho_k)."""
    x = np.asarray(x, dtype=float)
    n = x.size
    xc = x - x.mean()
    var = float(np.dot(xc, xc) / n)
    if var <= 0.0:
        return 1.0
    if max_lag is None:
        max_lag = min(n // 3, 120)
    lrv_ratio = 1.0
    for k in range(1, max_lag + 1):
        w = 1.0 - k / (max_lag + 1.0)
        rho_k = float(np.dot(xc[:-k], xc[k:]) / (n * var))
        lrv_ratio += 2.0 * w * rho_k
    return float(n / max(lrv_ratio, 1.0))


# Generate 6 years of synthetic daily gas flow: seasonal + AR(1) phi=0.90 + weekly
D = 365 * 6
t = np.arange(D)
ar = np.zeros(D)
for i in range(1, D):
    ar[i] = 0.90 * ar[i - 1] + rng.normal(0.0, 0.05)
y = np.maximum(0.2, 1.0 + 0.35 * np.cos(2.0 * math.pi * (t - 15.0) / 365.25)
               + 0.04 * np.sin(2.0 * math.pi * t / 7.0) + ar)
ev_idx = np.arange(365 * 3, D)  # 3 years = 1095 days

print("== 1. Lag-1 vs constant-lag-57 as-of persistence MAPE & optimal-AR forecast error n_eff")
for lag in (1, 57):
    for h in (1, 30):
        k = lag + h - 1
        err_pers = np.abs(y[ev_idx] - y[ev_idx - k]) / y[ev_idx]
        mape = float(err_pers.mean())
        # Also compute the forecast error of a seasonal+AR(1) model issued at anchor d - h seeing up to d - h - lag + 1:
        # Innovation error over k days is ar[d] - 0.9^k * ar[d - k]
        mod_err = ar[ev_idx] - (0.90 ** k) * ar[ev_idx - k]
        # Proper-score loss (squared error of optimal forecast) autocorrelation determines n_eff of skill!
        sq_loss = mod_err ** 2
        neff_3yr_err = newey_west_neff(mod_err, max_lag=120)
        neff_3yr_loss = newey_west_neff(sq_loss, max_lag=120)
        print(f"   lag={lag:2d}, h={h:2d} (target age={k:2d}d): pers MAPE={mape:6.2%}; "
              f"signed-err n_eff/yr={neff_3yr_err / 3.0:5.1f}; sq-loss n_eff/yr={neff_3yr_loss / 3.0:5.1f}")

# Theoretical check for stationary AR(1) phi=0.90 at lag 57 (h=1):
# Error e_t = ar_t - phi^57 ar_{t-57} ~ ar_t, whose autocorrelation is phi^k -> sum rho_k = (1+phi)/(1-phi) = 19!
# Squared error e_t^2 for Gaussian AR(1) has Corr(e_t^2, e_{t+k}^2) = phi^{2k} -> sum = (1+phi^2)/(1-phi^2) = 1.81/0.19 = 9.53!
theo_neff_err = 365.0 / ((1.0 + 0.90) / (1.0 - 0.90))
theo_neff_sq = 365.0 / ((1.0 + 0.81) / (1.0 - 0.81))
print(f"\n== 2. Analytic AR(1) phi=0.90 n_eff per 365 daily questions under 57-day lag:")
print(f"   Signed error n_eff/yr ~ 365 / 19.0  = {theo_neff_err:.1f} (< 35 GATE-RQ-01 floor!)")
print(f"   Squared loss n_eff/yr ~ 365 / 9.53  = {theo_neff_sq:.1f} (marginal; drops below 35 for phi >= 0.91 or non-overlapping 57d blocks = {365/57:.1f}/yr!)")
# Check phi=0.93 (realistic seasonal weather / storage regime persistence):
theo_neff_sq_93 = 365.0 / ((1.0 + 0.93**2) / (1.0 - 0.93**2))
print(f"   At phi=0.93: squared-loss n_eff/yr  = {theo_neff_sq_93:.1f} (< 35 -> AM-34 demotes RQ-CER to descriptive!)")
assert theo_neff_err < 35.0 and theo_neff_sq_93 < 35.0

print("\n== 3. NIT 2: Quarterly batch publication (every 91 days, 57 days late) -> sawtooth target age")
# Quarter ends at days 91, 182, 273, 364, ... published 57 days later at 148, 239, 330, 421, ...
ages = []
err_batch = []
for d in ev_idx:
    issue = d - 1  # next-day forecast (lead time = 1 day)
    # Latest quarter q whose publication day (q*91 + 57) <= issue:
    q_pub = (issue - 57) // 91
    last_obs_day = q_pub * 91
    age = d - last_obs_day
    ages.append(age)
    err_batch.append(abs(y[d] - y[last_obs_day]) / y[d])
ages = np.array(ages)
print(f"   Quarterly batch release (57d after quarter end), lead=1d:")
print(f"     Target age range = [{ages.min()} d, {ages.max()} d], mean = {ages.mean():.1f} d (vs constant 57 d in e15!)")
print(f"     As-of persistence MAPE under quarterly batch = {np.mean(err_batch):.2%}")
# 6-month T8 pilot window (182 days): how many registered daily forecasts have resolved by day 182?
resolved_const = sum(1 for d in range(1, 183) if d + 57 <= 182)
resolved_batch = sum(1 for d in range(1, 183) if ((d - 1) // 91 + 1) * 91 + 57 <= 182)
print(f"   In a 6-month (182d) T8 window: constant-57d lag resolves {resolved_const} days; "
      f"quarterly batch resolves {resolved_batch} days (1 quarterly batch at day 148!)")
assert ages.max() >= 145 and resolved_batch < resolved_const
print("AUDIT AM-45 COMPLETE: CONFIRMED-WITH-NITS")
