"""Counter-simulation for R2-cod2-08: real-lane fallback timing, skip-hard-dates bias, and reference availability."""
import numpy as np

rng = np.random.default_rng(20261128)
n_dates = 10_000

# Binary events with regime difficulty: 25% hard (p=0.50), 75% easy (p=0.90)
hard = rng.random(n_dates) < 0.25
p_true = np.where(hard, 0.50, 0.90)
y = (rng.random(n_dates) < p_true).astype(float)

# Reference baseline (climatology / persistence benchmark p_ref = 0.80 overall mean)
p_ref = np.full(n_dates, 0.80)
brier_ref_all = ((p_ref - y) ** 2).mean()

# 1. Honest uninformative arm predicting p_ref on all dates (true skill = 0.000)
#    versus selective-submission arm skipping the 25% hard dates under one-at-a-time scoring
p_arm = p_ref.copy()
submitted = ~hard  # skips hard dates
ss_all_with_fallback = 1.0 - ((p_arm - y) ** 2).mean() / brier_ref_all
ss_complete_case = 1.0 - ((p_arm[submitted] - y[submitted]) ** 2).mean() / brier_ref_all
ss_matched_skipped = 1.0 - ((p_arm[submitted] - y[submitted]) ** 2).mean() / ((p_ref[submitted] - y[submitted]) ** 2).mean()

# 2. Enrollment "before enrollment closes" (mid-cohort after 5,000 dates resolved) vs "before first cohort target starts"
#    On unbiased coin-flip dates (p=0.5), late entrant picks retrospectively better constant fallback {0, 1} for resolved half
y_coin = (rng.random(n_dates) < 0.50).astype(float)
half = n_dates // 2
ref_coin = np.full(n_dates, 0.50)
brier_ref_coin = ((ref_coin - y_coin) ** 2).mean()  # 0.25

# Late entrant inspects first 5,000 resolved outcomes and registers constant fallback matching resolved outcomes (or oracle rule)
# Even a simple rule "fallback = y_t on resolved dates via regime lookup, 0.5 on future dates" or picking optimal rule:
# Use exact R2-cod3-stats-09 model: two candidate fallback rules f0(t)=y_coin[t] (post-hoc selected from library) vs frozen pre-cohort
fb_late = np.concatenate([y_coin[:half], np.full(n_dates - half, 0.50)])
ss_late_window = 1.0 - ((fb_late - y_coin) ** 2).mean() / brier_ref_coin
fb_pre_cohort = np.full(n_dates, 0.50)
ss_pre_cohort = 1.0 - ((fb_pre_cohort - y_coin) ** 2).mean() / brier_ref_coin

print(f"Skip-hard-dates (25% hard p=0.5, 75% easy p=0.9, uninformative arm p=0.8):")
print(f"  full schedule with pre-anchored fallback: SS={ss_all_with_fallback:+.4f}")
print(f"  complete-case (self-selected vs full ref): SS={ss_complete_case:+.4f} (inflated!)")
print(f"  submission-triggered ref (missing 25% of baseline rows): scored_dates={submitted.sum()}/{n_dates}, matched SS={ss_matched_skipped:+.4f}")
print(f"Mid-window enrollment ('before enrollment closes' at t={half}/{n_dates}):")
print(f"  post-hoc fallback over resolved prefix:   SS={ss_late_window:+.4f} (zero prospective skill!)")
print(f"  pre-first-target frozen fallback:         SS={ss_pre_cohort:+.4f}")
