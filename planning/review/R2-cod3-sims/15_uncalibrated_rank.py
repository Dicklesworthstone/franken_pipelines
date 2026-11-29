import numpy as np


rng = np.random.default_rng(2115)
n, k = 100_000, 24
# Shared exogenous panel in both full runs. All 12 cells share the same
# panel-level shock, while an IID analysis estimates only within-panel noise.
panel_shock = rng.normal(0, 2, n)
within_panel = rng.normal(size=(n, k))
paired_gains = panel_shock[:, None] + within_panel
mean = paired_gains.mean(axis=1)
iid_se = paired_gains.std(ddof=1, axis=1) / np.sqrt(k)
nominal_lcb = mean - 5.2096 * iid_se
false_release = np.mean(nominal_lcb >= 0.5)
assert false_release > 0.20
print(f"{n:,} null releases: all 12 cell votes agree, same exogenous panel in both runs; unvalidated IID gate falsely publishes {false_release:.3%}")
print("frozen prerequisites open: blocked rank and interval G; unranked diagnostics retained")
