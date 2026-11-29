"""P-09, A-01, A-02 and P-23 checks.  Run: python3 -I p09_a01_a02_p23_checks.py   (numpy + math only)

P-09  GERG-2008 reducing-function pair terms are asymmetric: the term x_i x_j b g (x_i + x_j)/(b^2 x_i + x_j) is
      invariant under an i<->j swap only with b -> 1/b (g unchanged). Values: NIST GERG2008.cpp CH4-N2 pair
      (bvij 0.998721377, gvij 1.013950311, btij 0.99809883, gtij 0.979273013), read 2026-11-28.
A-01  The review's close counterexample: zero physical residual with a 10 Dth retention is rejected by a
      G = U - r_U R band rule; a 10 Dth physical residual matched by 10 Dth retention passes it.
A-02  (a) d rho/d p at fixed T, x equals (M/(Z R T)) [1 - (p/Z) dZ/dp]  (finite-difference check, PR methane);
      (b) PRESERVED: the constant-Z, constant-f horizontal box residual reproduces 234.10364487134223 kg/s at
          1, 2, 16 and 128 elements; the trapezoidal inventory error at 16 elements is about -1.9e-5.
P-23  Constant 50/50 receipt split: the two bias columns are identical, so more identical months add no rank;
      one anchor on the missing direction restores it.
"""
import math
import numpy as np

# ---------------- P-09 ----------------
def pair_term(xi, xj, b, gm):
    return xi * xj * b * gm * (xi + xj) / (b * b * xi + xj)


bT, gT = 0.99809883, 0.979273013
xi, xj = 0.85, 0.15
t_ij = pair_term(xi, xj, bT, gT)
t_swapped_recip = pair_term(xj, xi, 1 / bT, gT)
t_swapped_naive = pair_term(xj, xi, bT, gT)
print(f"P-09 CH4-N2 T_r pair term: ordered {t_ij:.12f}; swapped with 1/beta {t_swapped_recip:.12f}; "
      f"swapped reusing beta {t_swapped_naive:.12f} (rel diff {t_swapped_naive/t_ij-1:+.3e})")
assert abs(t_swapped_recip - t_ij) < 1e-15 and abs(t_swapped_naive / t_ij - 1) > 1e-4

# ---------------- A-01 ----------------
R_, D_, F_, dLP, retained, band = 1000.0, 990.0, 0.0, 10.0, 10.0, 3.0
U = R_ - D_ - F_ - dLP
G = U - retained
title = R_ - D_ - retained
print(f"A-01 case 1: physical U = {U}, title closure = {title}, G = U - r_U R = {G} -> band rule "
      f"{'rejects' if abs(G) > band else 'accepts'}; physical balance {'passes' if abs(U) <= band else 'fails'}")
assert U == 0 and title == 0 and abs(G) > band
U2 = 1000.0 - 980.0 - 0.0 - 10.0
G2 = U2 - 10.0
print(f"A-01 case 2: physical U = {U2} (beyond band {band}), retention 10 -> G = {G2}: band rule "
      f"{'rejects' if abs(G2) > band else 'accepts'} although the physical residual needs investigation")
assert abs(U2) > band and abs(G2) <= band

# ---------------- A-02 (a) ----------------
Rg = 8.31446261815324
Tc, pc, w, M = 190.564, 4.5992e6, 0.01142, 0.016043


def Z_pr(p, T):
    k = 0.37464 + 1.54226 * w - 0.26992 * w * w
    a = 0.45724 * Rg * Rg * Tc * Tc / pc * (1 + k * (1 - math.sqrt(T / Tc))) ** 2
    b = 0.07780 * Rg * Tc / pc
    A = a * p / (Rg * T) ** 2
    B = b * p / (Rg * T)
    r = np.roots([1.0, -(1 - B), A - 3 * B * B - 2 * B, -(A * B - B * B - B ** 3)])
    return r[np.abs(r.imag) < 1e-10].real.max()


def rho(p, T):
    return p * M / (Z_pr(p, T) * Rg * T)


p, T = 7.0e6, 288.15
h = 10.0
drdp_fd = (rho(p + h, T) - rho(p - h, T)) / (2 * h)
Z = Z_pr(p, T)
dZdp = (Z_pr(p + h, T) - Z_pr(p - h, T)) / (2 * h)
drdp_formula = M / (Z * Rg * T) * (1 - p / Z * dZdp)
drdp_constZ = M / (Z * Rg * T)
print(f"A-02a at 7 MPa, 288.15 K: d rho/d p FD = {drdp_fd:.9e}, formula = {drdp_formula:.9e}, "
      f"constant-Z coefficient = {drdp_constZ:.9e} (off by {drdp_constZ/drdp_fd-1:+.2%})")
assert abs(drdp_formula / drdp_fd - 1) < 1e-6

# ---------------- A-02 (b): PRESERVED constant-Z box telescoping ----------------
L, D, p1, p2, Tk, Zc, Mk, f = 100e3, 0.8763, 7.0e6, 5.5e6, 288.15, 0.88, 0.0174, 0.009
A = math.pi * D * D / 4
c2 = Zc * Rg * Tk / Mk
m_exact = math.sqrt((p1 * p1 - p2 * p2) * math.pi ** 2 * D ** 5 / (16 * f * c2 * L))
print(f"A-02b closed-form flow = {m_exact!r} kg/s")


def box_flow(n):
    # nodal pressures from the box residual: p_j - p_i + dx f m^2/(2 D A^2 rhobar) = 0, rhobar = (p_i+p_j)/(2 c2)
    dx = L / n

    def resid(m):
        pi = p1
        for _ in range(n):
            # solve p_j^2 = p_i^2 - dx f m^2 c2/(D A^2) (the box residual times (p_i + p_j))
            pi = math.sqrt(pi * pi - dx * f * m * m * c2 / (D * A * A))
        return pi - p2

    lo, hi = 100.0, 400.0
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        if resid(mid) > 0:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


for n in (1, 2, 16, 128):
    mb = box_flow(n)
    # direct residual check of the midpoint box equation at the solved flow
    dx = L / n
    ps = [p1]
    for _ in range(n):
        ps.append(math.sqrt(ps[-1] ** 2 - dx * f * mb * mb * c2 / (D * A * A)))
    res = max(abs(ps[k + 1] - ps[k] + dx * f * mb * mb / (2 * D * A * A * ((ps[k] + ps[k + 1]) / (2 * c2))))
              for k in range(n))
    print(f"A-02b n={n:4d}: box flow {mb!r}, rel diff {mb/m_exact-1:+.1e}, max box residual {res:.1e} Pa")
    assert abs(mb / m_exact - 1) < 1e-13

# trapezoidal inventory error at 16 elements
n = 16
xs = np.linspace(0, L, n + 1)
pn = np.sqrt(p1 * p1 - (p1 * p1 - p2 * p2) * xs / L)
m_box = sum(A * (L / n) / 2 * (pn[k] + pn[k + 1]) / c2 for k in range(n))
pbar = 2 / 3 * (p1 + p2 - p1 * p2 / (p1 + p2))
m_cont = A * L * pbar / c2
print(f"A-02b inventory: continuum {m_cont:.2f} kg, box(16) {m_box:.2f} kg, rel {m_box/m_cont-1:+.2e}")
assert abs(m_box / m_cont - 1 + 1.9e-5) < 0.1e-5

# ---------------- P-23 ----------------
months = 24
Rtot = np.full(months, 1.0e6)
s1 = np.full(months, 0.5)
X = np.column_stack([s1 * Rtot, (1 - s1) * Rtot])        # bias columns of receipt meters 1 and 2
print(f"P-23 constant 50/50: rank of 2 bias columns over {months} months = {np.linalg.matrix_rank(X)}")
X48 = np.vstack([X, X])
print(f"P-23 doubling the identical months: rank = {np.linalg.matrix_rank(X48)}")
anchor = np.array([[1.0, 0.0]]) * 1.0e6                    # witnessed calibration of meter 1
print(f"P-23 one anchor on meter 1: rank = {np.linalg.matrix_rank(np.vstack([X, anchor]))}")
assert np.linalg.matrix_rank(X) == 1 and np.linalg.matrix_rank(X48) == 1
assert np.linalg.matrix_rank(np.vstack([X, anchor])) == 2
print("P-09/A-01/A-02/P-23 checks PASS")
