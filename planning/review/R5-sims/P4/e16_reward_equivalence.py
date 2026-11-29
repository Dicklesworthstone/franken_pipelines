"""E-16: Skalse et al. (NeurIPS 2022) unhackability is about policy orderings; equivalent rewards are unhackable.

numpy only; run with: python3 -I planning/review/R5-sims/P4/e16_reward_equivalence.py

Definition 1 (§4.2): R1, R2 are hackable on a policy set if some pi, pi' have J1(pi) < J1(pi') and J2(pi) > J2(pi').
Equivalent rewards (same ordering) and trivial rewards (constant J) are unhackable (§4.2); Theorem 1 (§5.1): on a policy
set containing an open set, unhackable non-trivial pairs are equivalent.  J(pi) = <R, occupancy(pi)> is linear in R,
so R2 = 2 R1 (or any positive affine map, or potential shaping) is nonconstant, equivalent and unhackable.
"""
import numpy as np

rng = np.random.default_rng(20261128)
S, A, G = 3, 2, 0.9
P = rng.dirichlet(np.ones(S), size=(S, A))  # P[s, a] -> distribution over s'
mu0 = np.ones(S) / S


def occupancy(pi):  # pi[s, a]
    Ppi = np.einsum("sa,sat->st", pi, P)
    d_s = np.linalg.solve(np.eye(S) - G * Ppi.T, (1 - G) * mu0)
    return d_s[:, None] * pi


pis = rng.dirichlet(np.ones(A), size=(3000, S))
occ = np.array([occupancy(p) for p in pis])


def J(R):
    return np.einsum("nsa,sa->n", occ, R)


def hackable_pairs(R1, R2, tol=1e-12):
    j1, j2 = J(R1), J(R2)
    d1 = j1[:, None] - j1[None, :]
    d2 = j2[:, None] - j2[None, :]
    return int(np.sum((d1 < -tol) & (d2 > tol)))


R1 = rng.normal(size=(S, A))
phi = rng.normal(size=S)
shaped = R1 + (G * np.einsum("sat,t->sa", P, phi) - phi[:, None])  # expected potential-based shaping
cases = {
    "R2 = 2 R1 (nonconstant, equivalent)": 2 * R1,
    "R2 = 3 R1 + 5 (positive affine)": 3 * R1 + 5,
    "R2 = R1 + potential shaping": shaped,
    "R2 = constant (trivial)": np.full((S, A), 1.7),
    "R2 = R1 + small perturbation (proxy)": R1 + 0.05 * rng.normal(size=(S, A)),
    "R2 = R1 with one (s, a) entry dropped": np.where(np.arange(S * A).reshape(S, A) == 0, 0.0, R1),
}
n_pairs = len(pis) * (len(pis) - 1) // 2
for name, R2 in cases.items():
    h = hackable_pairs(R1, R2)
    print(f"{name:42s}: hackable policy pairs {h:>9,} of {n_pairs:,} unordered pairs; J2 range {np.ptp(J(R2)):.4f}")
print("-> 'unhackable' fails for every non-equivalent nontrivial proxy here; it never fails for equivalent ones.")
print("   The correct statement is 'unhackable and nontrivial on an open policy set => equivalent', not '=> constant'.")
