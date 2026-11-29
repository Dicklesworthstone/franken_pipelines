"""Check the preregistered compatible-domain coverage requirement."""
import numpy as np

def gain(x):
    return 0.18 - 0.34 * (1 - np.abs(2 * x - 1))

points = np.array([0., 1.])
dense = np.linspace(0, 1, 10001)
minimum = 0.10
slope_bound = 0.68
selected_pass = np.min(gain(points)) >= minimum
complete_pass = np.min(gain(dense)) >= minimum
assert selected_pass and not complete_pass
coarse_bound = np.min(gain(points)) - slope_bound * 0.5
assert coarse_bound < minimum
print(f"Preregistered extreme points={gain(points).tolist()} pass; compatible interior min={gain(dense).min():+.2f}; certificate lower bound={coarse_bound:+.2f}; withhold")
robust_grid = np.linspace(0, 1, 11)
robust_gain = 0.14 + 0.02 * robust_grid
certified_minimum = np.min(robust_gain) - 0.02 * 0.05
assert certified_minimum >= minimum
print(f"Covered grid with known Lipschitz bound: certified minimum={certified_minimum:.3f}; rank eligible if the independent holdout and other gates pass")
