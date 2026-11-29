"""Probe the registered stake range and conditional-mean contract."""
import numpy as np

c0 = -0.07484806175927663
z = np.r_[-np.inf, np.linspace(-12, 12, 50001), np.inf]
location = np.tanh(z / 2)
dispersion = np.tanh((z**2 - 1) / 2) - c0
assert np.array_equal(location[[0, -1]], [-1, 1])
assert np.all(dispersion[[0, -1]] == 1 - c0)
assert dispersion.min() > -0.387270 and dispersion.max() < 1.074849
old_min = (1 + 2.582184 * dispersion).min()
new_min = [(1 + stake * dispersion).min() for stake in (-0.930364, 2.582183)]
assert old_min < 0 and min(new_min) > 0
print(f"Endpoints included; old minimum={old_min:+.9e}; inward endpoint minima={new_min[0]:.9e}, {new_min[1]:.9e}")

nodes, weights = np.polynomial.legendre.leggauss(96)
grid = np.linspace(-12, 12, 193)
step = grid[1] - grid[0]
points = grid[:-1, None] + (nodes + 1) * step / 2
mass = np.exp(-points**2 / 2) / np.sqrt(2 * np.pi) * weights * step / 2
means = np.sum(np.stack([np.tanh(points / 2), np.tanh((points**2 - 1) / 2) - c0]) * mass, axis=(1, 2))
assert np.max(np.abs(means)) < 3e-16
print(f"Independent Gaussian quadrature: centered scores means=({means[0]:+.2e}, {means[1]:+.2e})")

for name, cut in [("Bernoulli", 0.7), ("mixed atom/continuous", 0.27)]:
    rng = np.random.default_rng(4242)
    component = rng.choice(2, size=200_000, p=[cut, 1 - cut])
    lo, hi = np.array([[0, cut], [cut, 1]])[component].T
    u = lo + (hi - lo) * rng.random(component.size)
    levels = np.arange(1, 10) / 10
    error = np.max(np.abs(np.mean(u[:, None] <= levels, axis=0) - levels))
    assert error < 0.005
    print(f"{name} conditional randomized PIT: max CDF error on deciles={error:.5f}")

# Rounding a continuous PIT to 0, 0.5 or 1 can leave all factors positive
# but change their conditional null mean.
implemented = dispersion[[0, len(z) // 2, -1]]
probabilities = np.array([0.1, 0.8, 0.1])
mean = probabilities @ implemented
stake = np.copysign(0.9, mean)
nominal = probabilities @ (1 + stake * implemented)
budget = np.nextafter(abs(mean), np.inf)
protected = nominal / (1 + abs(stake) * budget)
assert nominal > 1 and protected <= 1 + 2e-16
print(f"Rounded PIT: mean={mean:+.6f}; nominal E[factor]={nominal:.9f}; bias-budgeted E[factor]={protected:.9f}")
