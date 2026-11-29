"""E-06 / X-02 / E-19: annual fuel accuracy does not identify dispatch response (P4 §34.8-§34.9, §31.9).

numpy only; run with: python3 -I planning/review/R5-sims/P4/e06_dispatch_response.py

Fixture [DESIGN, illustrative]: one station, two compressor units, historical dispatch splits load equally
(s = 0.5 on unit 1).  Unit fuel f_i(x) = a_i x + b x^2 (MMcf/d of fuel for x MMcf/d of throughput on the unit).
Truth: a1 = 0.010, a2 = 0.014.  A level-matching model swaps a1 and a2.  On the historical s = 0.5 path both give
identical daily and annual fuel, so no annual (or daily) passive record can separate them, yet their dispatch
gradients have opposite signs.
"""
import numpy as np

rng = np.random.default_rng(20261128)
A1, A2, B = 0.010, 0.014, 1.0e-5
DAYS = 365


def fuel(q, s, a1, a2, b=B):
    x1, x2 = s * q, (1 - s) * q
    return a1 * x1 + b * x1 ** 2 + a2 * x2 + b * x2 ** 2


def s_opt(q, a1, a2, b=B):
    s = 0.5 - (a1 - a2) / (4 * b * q)
    return np.clip(s, 0.0, 1.0)


def year_q(mean=900.0):
    d = np.arange(DAYS)
    return mean + 50 * np.sin(2 * np.pi * d / 365.0) + rng.normal(0, 20, DAYS)


q_years = [year_q() for _ in range(4)]
truth_tot = [fuel(q, 0.5, A1, A2).sum() for q in q_years]
level_tot = [fuel(q, 0.5, A2, A1).sum() for q in q_years]
print("== passive history (s = 0.5)")
print(f"   annual fuel truth  : {', '.join(f'{x:,.1f}' for x in truth_tot)} MMcf")
print(f"   annual fuel level-matching model (a1, a2 swapped): {', '.join(f'{x:,.1f}' for x in level_tot)} MMcf")
print(f"   max |truth - model| over all days and years: "
      f"{max(np.abs(fuel(q, 0.5, A1, A2) - fuel(q, 0.5, A2, A1)).max() for q in q_years):.3e} MMcf/d")

# N0 persistence on a panel of 10 stationary stations: relative annual error
errs = []
for st in range(10):
    m = rng.uniform(600, 1200)
    tots = [fuel(year_q(m), 0.5, A1, A2).sum() for _ in range(4)]
    errs.append([abs(tots[y] - tots[y - 1]) / tots[y] for y in (1, 2, 3)])
errs = np.array(errs)
print(f"   N0 persistence on 10 stationary stations: max |relative error| = {errs.max():.4%}; "
      f"share of stations within 15% in each of 3 holdout years = {(errs <= 0.15).mean(axis=0)}")
print("   -> N0 passes every year, so 'each null fails >= 2 of 3 years' cannot hold: the annual battery is unpassed for")
print("      any candidate, including the true dispatch model (superseded R1 AM-14(c) reading refuses its saving claim)")

q = 900.0
s_star_true = float(s_opt(q, A1, A2))
base = fuel(q, 0.5, A1, A2)
sav_true = base - fuel(q, s_star_true, A1, A2)
sav_model = base - fuel(q, s_star_true, A2, A1)
print("== intervention response at q = 900 MMcf/d")
print(f"   truth optimal split s* = {s_star_true:.3f}; baseline fuel {base:.3f} MMcf/d")
print(f"   moving s 0.5 -> {s_star_true:.3f}: truth saves {sav_true:.3f} MMcf/d ({sav_true / base:.2%}); "
      f"level-matching model predicts {sav_model:+.3f} ({sav_model / base:+.2%}), i.e. a fuel increase")

# admissible world family consistent with the passive record: a1 + a2 fixed, a1 - a2 = d in [-0.004, 0.004]
ds = np.linspace(-0.004, 0.004, 801)
s_set = s_opt(q, (0.024 + ds) / 2, (0.024 - ds) / 2)
print("== decision sufficiency before new evidence (admissible family a1 + a2 = 0.024, a1 - a2 in [-0.004, 0.004])")
print(f"   optimal split ranges over [{s_set.min():.3f}, {s_set.max():.3f}] -> the action set contains both 'shift to unit 1'"
      f" and 'shift to unit 2': unresolved; annual evidence cannot choose")

# one authorized perturbation day at s = 0.7 with 1% measurement noise on daily station fuel
sig = 0.01 * base
y_obs = fuel(q, 0.7, A1, A2) + rng.normal(0, sig)
pred = fuel(q, 0.7, (0.024 + ds) / 2, (0.024 - ds) / 2)
loglik = -0.5 * ((y_obs - pred) / sig) ** 2
keep = loglik >= loglik.max() - 0.5 * 3.8414588206941245  # 95% likelihood-ratio set for one parameter
s_after = s_set[keep]
print(f"   one perturbation day at s = 0.7, noise sd {sig:.3f} MMcf/d: models differ there by "
      f"{abs(fuel(q, 0.7, A1, A2) - fuel(q, 0.7, A2, A1)):.3f} MMcf/d ({abs(fuel(q, 0.7, A1, A2) - fuel(q, 0.7, A2, A1)) / sig:.1f} sd)")
print(f"   95% LR set for a1 - a2: [{ds[keep].min():+.5f}, {ds[keep].max():+.5f}]; optimal split now in "
      f"[{s_after.min():.3f}, {s_after.max():.3f}] -> 'shift toward unit 1' certified on this family")

# WorldChallenge (E-19): search the evidence-matched family for the world minimising the recommendation's margin
rec = s_star_true
margins = fuel(q, 0.5, (0.024 + ds) / 2, (0.024 - ds) / 2) - fuel(q, rec, (0.024 + ds) / 2, (0.024 - ds) / 2)
i = int(np.argmin(margins))
print("== WorldChallenge over the evidence-matched family (passive record matched exactly in every member)")
print(f"   recommendation s = {rec:.3f}: worst admissible world a1 - a2 = {ds[i]:+.4f} gives margin {margins[i]:+.3f} MMcf/d"
      f" (reversed); smallest reversing |a1 - a2 - truth| = "
      f"{np.min(np.abs(ds[margins < 0] - (A1 - A2))):.5f}")
bad = (0.024 + 0.030) / 2, (0.024 - 0.030) / 2
print(f"   a physically impossible world (a2 = {bad[1]:+.3f} < 0) is outside the admissible constraint set and is not searched")
print(f"   after the perturbation day the worst admissible margin is "
      f"{margins[keep].min():+.3f} MMcf/d -> no reversing world remains in the family")
