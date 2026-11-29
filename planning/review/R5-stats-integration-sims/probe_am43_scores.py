"""Exercise finite score schemas and comparisons with certified error."""
import numpy as np


def valid_quantiles(levels, values, weights):
    levels, values, weights = map(np.asarray, (levels, values, weights))
    return (
        levels.ndim == 1 and levels.size > 0
        and levels.shape == values.shape == weights.shape
        and all(np.all(np.isfinite(xs)) for xs in (levels, values, weights))
        and np.all((levels > 0) & (levels < 1))
        and np.all(levels[1:] > levels[:-1])
        and np.all(values[1:] >= values[:-1])
        and np.all(weights > 0)
    )


q = ([0.1, 0.5, 0.9], [-2, 0, 0], [1, 2, 3])
assert valid_quantiles(*q)
invalid = [
    ([], [], []), (q[0], q[1], [1]), (q[0], q[1], [0, 1, 0]),
    (q[0], q[1], [-1, 1, 2]), (q[0], q[1], [np.inf, 1, 2]),
    (q[0], [np.nan, 0, 0], q[2]), (q[0], [0, 5, 1], q[2]),
    ([0.1, 0.1, 0.9], q[1], q[2]), ([0, 0.5, 1], q[1], q[2]),
]
assert all(not valid_quantiles(*data) for data in invalid)
huge = np.array([1e308, 1e308, 1e308])
with np.errstate(over="ignore"):
    assert np.isinf(huge.sum())
scaled = huge / huge.max()
assert np.isclose((scaled / scaled.sum()) @ [1., 2., 3.], 2.)
assert np.nextafter(0., 1.) / huge.max() == 0.
print(f"Schema refuses {len(invalid)}/{len(invalid)} malformed arrays; tied quantiles accepted; finite weight sum overflows and normalization can erase a positive weight")

support = np.array([-2., 0., 2.])
mass = np.array([0.05, 0.9, 0.05])
scores = [
    mass @ (hi - lo + 20 * np.maximum(lo - support, 0) + 20 * np.maximum(support - hi, 0))
    for lo, hi in [(0, 0), (-1, 1), (-2, 2)]
]
assert np.allclose(scores, 4.)
# CRPS at zero of (1-h)*point_mass(0)+h*Unif(-a,a) is h^2*a/6.
crps = 0.4**2 * np.array([1., 10.]) / 6
assert crps[1] > crps[0]
print(f"Flat discrete interval optima={np.round(scores, 10).tolist()}; mixed-law tied median losses=[0, 0], exact CRPS={crps[0]:.6f}/{crps[1]:.6f}")
reported = np.array([1.0000, 1.0105])
errors = np.array([0.001, 0.001])
tolerance = 0.01
gap = reported[1] - reported[0]
safe_gap = gap - errors.sum()
assert max(errors) < tolerance < gap and safe_gap < tolerance
print(f"CRPS comparison: nominal gap={gap:.4f}, errors each={errors[0]:.3f}, certified lower gap={safe_gap:.4f}, threshold={tolerance:.2f}; withhold")
