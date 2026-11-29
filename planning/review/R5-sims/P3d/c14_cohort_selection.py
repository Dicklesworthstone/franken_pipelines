#!/usr/bin/env python3
"""R5 C-14: why a controversy-selected case book is not a sampling frame for population hazards.

Run: python3 -I planning/review/R5-sims/P3d/c14_cohort_selection.py

A fully enumerated synthetic inception cohort: each project has a latent contest intensity z ~ N(0, 1) that raises
both its annual cancellation hazard and its schedule delay. Follow-up is administratively censored. We compare the
estimator on (1) the full cohort, (2) only the most-contested projects (a "famous disputes" book), and (3) only
projects that completed. The full-cohort exponential MLE (events / exposure) recovers the true population average
hazard implied by the generator; the selected books do not.
"""
import numpy as np

rng = np.random.default_rng(20261128)
N, FOLLOW_UP = 20000, 5.0                      # projects; years of follow-up before censoring
z = rng.standard_normal(N)
lam_cancel = 0.04 * np.exp(0.9 * z)             # cancellation hazard per year
build_years = 3.0 * np.exp(0.35 * z)            # time to in-service if not cancelled
t_cancel = rng.exponential(1.0 / lam_cancel)
t_end = np.minimum.reduce([t_cancel, build_years, np.full(N, FOLLOW_UP)])
cancelled = (t_cancel <= build_years) & (t_cancel <= FOLLOW_UP)
completed = (build_years < t_cancel) & (build_years <= FOLLOW_UP)


def mle(mask):
    return cancelled[mask].sum() / t_end[mask].sum()


def cum_incidence(mask, horizon=FOLLOW_UP):
    return cancelled[mask].mean()


full = np.ones(N, bool)
disputed = z > np.quantile(z, 0.99)             # the top 1% most contested: a "seven famous projects" analogue
done = completed
true_mean_hazard_exposure_weighted = (lam_cancel * t_end).sum() / t_end.sum()
print(f"full cohort: hazard MLE {mle(full):.4f}/yr (exposure-weighted true {true_mean_hazard_exposure_weighted:.4f}); "
      f"cancelled share {cum_incidence(full):.3f}; right-censored {((~cancelled) & (~completed)).mean():.3f}")
print(f"disputed-only book: hazard MLE {mle(disputed):.4f}/yr; cancelled share {cum_incidence(disputed):.3f}")
print(f"completed-only book: hazard MLE {mle(done):.4f}/yr; cancelled share {cum_incidence(done):.3f}")
assert abs(mle(full) - true_mean_hazard_exposure_weighted) / true_mean_hazard_exposure_weighted < 0.05
assert mle(disputed) > 2.5 * mle(full)          # controversy selection inflates the hazard
assert mle(done) == 0.0                         # outcome selection erases it
print("C-14 checks: OK (selection on controversy or on outcome biases the fitted hazard; the full cohort recovers it)")
