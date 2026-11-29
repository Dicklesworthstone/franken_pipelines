"""P-22 (P6 §49.4): validity of the mixed-attribute Gaussian copula.

Run: python3 -I planning/review/R5-sims/P6/p22_copula_validity.py   (numpy + stdlib math only)

Checks
  A. The entrywise map R_ij = sin(pi*tau_ij/2) applied to pairwise Kendall tau values that each come from a
     different complete-case subset (pairwise missingness) gives a matrix that is not positive semidefinite.
     Higham's alternating projection finds the nearest correlation matrix; we report the projection receipt
     (min eigenvalue before/after, Frobenius and max-entry distance) and the change in every pairwise
     lower-lower 5% tail probability.
  B. Even with complete data, where the empirical Kendall matrix is itself PSD (a Gram matrix of sign vectors),
     the sin transform can be indefinite (Zhao, Roeder and Liu 2014). A seeded search finds an instance.
  C. A nominal category drawn by inverse-CDF thresholds on a correlated latent Gaussian changes its joint law
     with a continuous attribute when its labels are reordered: E[x | label A] depends on the arbitrary order.
"""
import math
import numpy as np

PHI = np.vectorize(lambda z: 0.5 * (1.0 + math.erf(z / math.sqrt(2.0))))


def phi(z):
    return np.exp(-0.5 * np.asarray(z) ** 2) / math.sqrt(2.0 * math.pi)


def ninv(p):
    """Inverse standard normal CDF by bisection on math.erf (stdlib only)."""
    lo, hi = -12.0, 12.0
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        if 0.5 * (1.0 + math.erf(mid / math.sqrt(2.0))) < p:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


def nearest_correlation(a, tol=1e-14, maxit=10000):
    """Higham (2002) alternating projections with Dykstra's correction; unit diagonal, PSD."""
    y = a.copy()
    ds = np.zeros_like(a)
    for _ in range(maxit):
        r = y - ds
        w, v = np.linalg.eigh((r + r.T) / 2.0)
        x = (v * np.maximum(w, 0.0)) @ v.T
        ds = x - r
        y_new = x.copy()
        np.fill_diagonal(y_new, 1.0)
        if np.linalg.norm(y_new - y, "fro") < tol:
            y = y_new
            break
        y = y_new
    return y


def lowlow_tail(rho, q=0.05, n=200001):
    """P(Z1 < z_q, Z2 < z_q) for a standard bivariate normal with correlation rho (1-D quadrature)."""
    a = ninv(q)
    x = np.linspace(-12.0, a, n)
    s = math.sqrt(1.0 - rho * rho)
    f = phi(x) * PHI((a - rho * x) / s)
    return float(np.trapezoid(f, x)) if hasattr(np, "trapezoid") else float(np.trapz(f, x))


def section_a():
    print("A. pairwise Kendall tau from different complete-case subsets")
    tau = np.array([[1.0, 0.6, 0.6], [0.6, 1.0, -0.2], [0.6, -0.2, 1.0]])
    r = np.sin(np.pi * tau / 2.0)
    np.fill_diagonal(r, 1.0)
    w = np.linalg.eigvalsh(r)
    print("  R = sin(pi*tau/2) off-diagonals:", np.round([r[0, 1], r[0, 2], r[1, 2]], 6))
    print("  eigenvalues of R:", np.round(w, 6), " min =", round(float(w.min()), 6))
    print("  det(R) =", round(float(np.linalg.det(r)), 6))
    try:
        np.linalg.cholesky(r)
        print("  Cholesky: succeeded (unexpected)")
    except np.linalg.LinAlgError:
        print("  Cholesky: fails (R is not a valid correlation matrix)")
    p = nearest_correlation(r)
    wp = np.linalg.eigvalsh(p)
    print("  projected off-diagonals:", np.round([p[0, 1], p[0, 2], p[1, 2]], 6))
    print("  projected min eigenvalue:", f"{wp.min():.3e}", " diag max |1-d|:", f"{np.abs(np.diag(p)-1).max():.1e}")
    print("  receipt: Frobenius distance =", round(float(np.linalg.norm(p - r, 'fro')), 6),
          " max |entry change| =", round(float(np.abs(p - r).max()), 6))
    for (i, j) in [(0, 1), (0, 2), (1, 2)]:
        t0, t1 = lowlow_tail(r[i, j]), lowlow_tail(p[i, j])
        print(f"  pair ({i+1},{j+1}) P(both < 5% quantile): before {t0:.6f}  after {t1:.6f}  "
              f"(independence 0.002500)")


def kendall_matrix(x):
    n, d = x.shape
    s = np.sign(x[:, None, :] - x[None, :, :])  # n x n x d
    iu = np.triu_indices(n, 1)
    v = s[iu]  # pairs x d
    return (v.T @ v) / v.shape[0]


def section_b():
    print("B. complete data: empirical Kendall matrix PSD, sin transform indefinite")
    d, n = 10, 12
    for seed in range(1, 2000):
        rng = np.random.default_rng(seed)
        g = rng.standard_normal((n, d))
        x = g + 0.8 * rng.standard_normal((n, 1)) * np.sign(rng.standard_normal((1, d)))
        t = kendall_matrix(x)
        r = np.sin(np.pi * t / 2.0)
        mt, mr = np.linalg.eigvalsh(t).min(), np.linalg.eigvalsh(r).min()
        if mr < -1e-9:
            print(f"  seed {seed} (d={d}, n={n}): min eig Kendall = {mt:.3e} (>= 0), "
                  f"min eig sin-transform = {mr:.6f} (< 0)")
            return
    print("  no indefinite instance found in the seed range")


def section_c():
    print("C. nominal label order changes the joint law (latent rho = 0.6; P(A,B,C) = 0.3, 0.4, 0.3)")
    rho = 0.6

    def cond_mean(lo, hi):
        plo = 0.0 if lo == -math.inf else float(PHI(lo))
        phi_lo = 0.0 if lo == -math.inf else float(phi(lo))
        phi_hi = 0.0 if hi == math.inf else float(phi(hi))
        phi_hi_cdf = 1.0 if hi == math.inf else float(PHI(hi))
        return rho * (phi_lo - phi_hi) / (phi_hi_cdf - plo)

    t30, t40, t70 = ninv(0.3), ninv(0.4), ninv(0.7)
    abc = {"A": cond_mean(-math.inf, t30), "B": cond_mean(t30, t70), "C": cond_mean(t70, math.inf)}
    bac = {"B": cond_mean(-math.inf, t40), "A": cond_mean(t40, t70), "C": cond_mean(t70, math.inf)}
    print("  order A<B<C: E[x|A]=%.6f E[x|B]=%.6f E[x|C]=%.6f" % (abc["A"], abc["B"], abc["C"]))
    print("  order B<A<C: E[x|A]=%.6f E[x|B]=%.6f E[x|C]=%.6f" % (bac["A"], bac["B"], bac["C"]))
    print("  same labels, same marginal probabilities, different physical distribution: "
          "E[x|A] moves by %.6f" % (bac["A"] - abc["A"]))


if __name__ == "__main__":
    section_a()
    section_b()
    section_c()
