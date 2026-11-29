"""Check exact assertions and jointly projected roster gain screens."""
from statistics import NormalDist

import numpy as np

assert np.all(np.zeros(24) == 0)
for difference in [np.r_[1e-12, np.zeros(23)], np.r_[-1e-12, np.zeros(23)]]:
    assert not np.all(difference == 0)
# The median of expected scores is a different functional from the
# expected per-window median.
scores = np.array([[0, 0, 9], [0, 9, 0], [9, 0, 0]])
assert np.median(scores.mean(axis=0)) == 3
assert np.median(scores, axis=1).mean() == 0
rng = np.random.default_rng(3605)
# Simultaneous component bounds include all honest arms, columns and scopes,
# including stochastic ties. Project them only after bounding the family.
noise = rng.normal(size=(40_000, 8, 3, 3))
noise = (noise + rng.normal(size=(40_000, 8, 1, 1))) / np.sqrt(2)
mean = np.array([4, 0, 0])
marginal = np.median(noise + mean - NormalDist().inv_cdf(0.95), axis=-1)
joint = np.median(noise + mean - NormalDist().inv_cdf(1 - 0.05 / (8 * 3 * 3)), axis=-1)
false_marginal = np.mean(np.any(marginal > 0, axis=(1, 2)))
false_joint = np.mean(np.any(joint > 0, axis=(1, 2)))
assert false_joint < 0.05 and false_marginal > 0.05
print(f"Exact zero passed and both signed leaks refused; roster median 3 vs mean window median 0; marginal false blocks={false_marginal:.5f}, joint projected={false_joint:.5f}")
