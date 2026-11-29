"""Exercise constrained and nonlinear mixture objectives."""
import numpy as np

# A finite domain does not imply an attained optimum if the constraint is strict.
q = 1 / np.array([10., 100., 1000., 10000.])
assert np.all(q > 0) and np.all(np.diff(q) < 0)
print(f"Open finite ambiguity set: feasible losses approach 0 ({q[-1]:.5f}) without attaining it")

# A boundary both with and without an admissible contaminant.
grid = np.linspace(0, 1, 10001)
p = np.array([0.8, 0.2])
value = np.array([2., -3.])
worlds = np.stack([1 - grid, grid], axis=1)
feasible = worlds[worlds[:, 1] <= 0.25]
assert np.isclose(np.min(feasible @ value), 0.75)
assert np.isclose(p @ value, 1)
assert not np.any(worlds[:, 1] < 0)
print(f"epsilon=1 constrained value={(feasible @ value).min():.2f}; epsilon=0 base value={p @ value:.2f}; empty positive-radius domain has no certificate")

# Even a fully enumerated finite ambiguity set can make a ratio undefined.
denominator = worlds @ [1., 0.]
assert denominator[-1] == 0
rankable = np.all(denominator > 0)
assert not rankable
print("Finite nonlinear ratio fixture: denominator hits zero in an admissible world; no robust numeric rank.")
