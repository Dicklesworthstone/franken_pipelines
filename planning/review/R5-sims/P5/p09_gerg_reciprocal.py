"""R5 P-09 (P5 §41.6 side): a GERG reducing-function card is not a symmetric k_ij.

Numpy-only. Run: python3 -I planning/review/R5-sims/P5/p09_gerg_reciprocal.py

Uses the reducing-function pair term stated in P3a §12.4 (Kunz and Wagner 2012):
  f_ij = beta_ij * gamma_ij * (x_i + x_j) / (beta_ij^2 * x_i + x_j)
Shows (1) swapping the component order with beta_ji = 1/beta_ij and gamma_ji = gamma_ij reproduces
f_ij exactly; (2) reusing beta_ij unchanged for the swapped order (a symmetric k_ij-style scalar)
gives a different value whenever beta != 1; (3) the PR term (1 - k_ij) sqrt(a_i a_j) is symmetric.
"""
import numpy as np


def f_red(xi, xj, beta, gamma):
    return beta * gamma * (xi + xj) / (beta**2 * xi + xj)


def main():
    rng = np.random.default_rng(12)
    worst_ok, best_wrong = 0.0, np.inf
    for _ in range(10000):
        xi, xj = rng.uniform(0.01, 0.99, size=2)
        beta = rng.uniform(0.9, 1.1)
        if abs(beta - 1.0) < 1e-3:
            continue
        gamma = rng.uniform(0.9, 1.1)
        fij = f_red(xi, xj, beta, gamma)
        fji_reciprocal = f_red(xj, xi, 1.0 / beta, gamma)
        fji_symmetric = f_red(xj, xi, beta, gamma)
        worst_ok = max(worst_ok, abs(fji_reciprocal - fij) / abs(fij))
        best_wrong = min(best_wrong, abs(fji_symmetric - fij) / abs(fij))
    print(f"reciprocal rule beta_ji = 1/beta_ij: max rel diff {worst_ok:.1e}")
    print(f"same beta reused for the swapped order (|beta-1| >= 1e-3): min rel diff {best_wrong:.1e} (> 0)")
    assert worst_ok < 1e-14 and best_wrong > 0
    # PR attraction cross term is symmetric in i, j
    ai, aj, kij = 0.3, 0.7, 0.03
    assert (1 - kij) * np.sqrt(ai * aj) == (1 - kij) * np.sqrt(aj * ai)
    print("PR cross term (1 - k_ij) sqrt(a_i a_j) is symmetric: True")
    print("\nALL ASSERTIONS PASSED")


if __name__ == "__main__":
    main()
