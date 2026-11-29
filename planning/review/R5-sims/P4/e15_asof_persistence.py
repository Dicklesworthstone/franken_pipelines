"""E-15: matched observation operator; as-of persistence uses the last *available* value (P4 §36.2, §36.5).

numpy only; run with: python3 -I planning/review/R5-sims/P4/e15_asof_persistence.py

Synthetic [HYP] daily gas-demand-like series: annual seasonality, AR(1) weather anomaly, weekly cycle.  CER publishes
daily gas with a lag of about 7-8 weeks (P4 §36.2 RQ-CER).  Persistence on the full history (lag 1) describes the
series; persistence a forecaster can actually issue at registration uses the value published by then (lag ~50-57).
"""
import numpy as np

rng = np.random.default_rng(20261128)
D = 365 * 6
t = np.arange(D)
ar = np.zeros(D)
for i in range(1, D):
    ar[i] = 0.9 * ar[i - 1] + rng.normal(0, 0.05)
y = 1.0 + 0.35 * np.cos(2 * np.pi * (t - 15) / 365.25) + 0.04 * np.sin(2 * np.pi * t / 7) + ar
y = np.maximum(y, 0.2)
ev = slice(365 * 3, D)  # latest three years


def mape(lag, horizon=1):
    # forecast for day d issued at d - horizon, using the last value available at issue: day d - horizon - lag + 1
    k = horizon + lag - 1
    pred = y[np.arange(D)[ev] - k]
    return float(np.mean(np.abs(pred - y[ev]) / y[ev]))


print("persistence MAPE on the latest three years (D-14 screen: 1-day > 3% or 30-day > 10%)")
print(f"   full-history (lag 1):   1-day {mape(1, 1):.2%}, 30-day {mape(1, 30):.2%}")
for lag in (50, 57):
    print(f"   as-of, publication lag {lag} d: next-day target {mape(lag, 1):.2%} (target age {lag} d), "
          f"30-day target {mape(lag, 30):.2%} (target age {lag + 29} d)")
print("   -> the same series gives a different headroom figure under the as-of operator; the screen is recomputed under")
print("      the operator the forecaster faces, and lead time (registration -> target day) is reported apart from")
print("      target age (last published day -> target day)")
# resolution counts: questions registered over a 24-month window resolve only once the target is published
W = 730
for lag in (1, 57):
    for h in (1, 30):
        resolved = max(0, W - h - lag)
        print(f"   24-month window, lag {lag:2d}, horizon {h:2d}: resolvable registered questions {resolved} of {W}")
