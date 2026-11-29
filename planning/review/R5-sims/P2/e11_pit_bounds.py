#!/usr/bin/env python3
"""E-11: GasDayPit score support versus admissible stake interval (numpy only).

Run: python3 -I planning/review/R5-sims/P2/e11_pit_bounds.py

psi_loc(z)  = tanh(z/2)                       , z = Phi^-1(u)
psi_disp(z) = tanh((z^2 - 1)/2) - c0          , c0 = E[tanh((Z^2 - 1)/2)], Z ~ N(0,1)

Checks
  A. c0 by two independent quadratures (Gauss-Hermite, composite Simpson) and their disagreement.
  B. score support: min of psi_disp at z = 0, supremum 1 - c0 as |z| -> inf (not attained).
  C. stake interval keeping 1 + lambda*psi >= 0 on the support: [-1/sup, -1/min].
  D. nonnegativity at both stake boundaries over a dense z grid plus the limits.
  E. the registered clip [-0.9, 0.9] is safe on the true support; a transcription that treats the old printed
     interval [-0.930, 2.582] as the support makes lambda = -0.9 unsafe (the contradiction E-11 reports).
  F. conditional zero mean under the registered null (quadrature and Monte Carlo).
  G. u = 0 and u = 1 by the mathematical limits (no clipping of u).
"""
import numpy as np

np.set_printoptions(precision=15)


def psi_disp_raw(z):
    return np.tanh((z * z - 1.0) / 2.0)


# A. c0 ---------------------------------------------------------------------------------------------------------
def integrand(z):
    return psi_disp_raw(z) * np.exp(-z * z / 2.0) / np.sqrt(2.0 * np.pi)


def c0_gauss_legendre(panels, nodes, L=12.0):
    """Composite Gauss-Legendre on [0, L] using the even integrand; the tail beyond L=12 is < 1e-31."""
    x, w = np.polynomial.legendre.leggauss(nodes)
    edges = np.linspace(0.0, L, panels + 1)
    a, b = edges[:-1, None], edges[1:, None]
    z = (b - a) / 2.0 * x[None, :] + (a + b) / 2.0
    parts = ((b - a) / 2.0 * w[None, :] * integrand(z)).sum(axis=1)
    return float(2.0 * parts.sum())


def c0_simpson(L=12.0, m=200000):
    z = np.linspace(-L, L, 2 * m + 1)
    h = z[1] - z[0]
    f = integrand(z)
    s = f[0] + f[-1] + 4.0 * f[1:-1:2].sum() + 2.0 * f[2:-1:2].sum()
    return float(s * h / 3.0)


gl = {(p, n): c0_gauss_legendre(p, n) for (p, n) in ((60, 20), (120, 20), (240, 30))}
sp = c0_simpson()
c0 = gl[(240, 30)]
print("A. c0")
for (p, n), v in gl.items():
    print(f"   Gauss-Legendre {p:3d} panels x {n} nodes on [0,12]: {v:.17f}")
print(f"   Simpson [-12,12], h=6e-5: {sp:.17f}")
err = max(abs(gl[(240, 30)] - gl[(120, 20)]), abs(gl[(240, 30)] - gl[(60, 20)]))
print(f"   c0 = {c0:.17f}; Gauss-Legendre refinement spread = {err:.1e}; Simpson cross-check differs by {abs(c0 - sp):.1e}")
print("   review value -0.07484806175927668")
assert abs(c0 - (-0.07484806175927668)) < 1e-13

# B. support ----------------------------------------------------------------------------------------------------
psi_min = float(np.tanh(-0.5) - c0)  # attained at z = 0
psi_sup = float(1.0 - c0)            # limit as |z| -> inf, never attained
zg = np.linspace(-12, 12, 2_400_001)
vals = psi_disp_raw(zg) - c0
assert abs(vals.min() - psi_min) < 1e-15 and abs(zg[vals.argmin()]) < 1e-9
assert vals.max() <= psi_sup  # tanh saturates to 1.0 in binary64 once (z^2 - 1)/2 > ~19; mathematically never attained
z_sat = float(np.sqrt(2 * 19.1 + 1))
print("B. psi_disp support")
print(f"   min (z = 0)            = {psi_min:.16f}")
print(f"   sup (|z| -> inf)       = {psi_sup:.16f}  (not attained; binary64 tanh saturates beyond |z| ~ {z_sat:.2f})")
print(f"   support = [{psi_min:.6f}, {psi_sup:.6f})")
print("   psi_loc support = (-1, 1); limits -1 and +1 as z -> -inf, +inf")

# C. stake interval ----------------------------------------------------------------------------------------------
lam_lo = -1.0 / psi_sup
lam_hi = -1.0 / psi_min
print("C. stake interval for 1 + lambda*psi_disp >= 0")
print(f"   lambda in [{lam_lo:.16f}, {lam_hi:.16f}]  (closed at both ends)")
print(f"   rounded: [{lam_lo:.6f}, {lam_hi:.6f}]; location: [-1, 1]; common: [{lam_lo:.6f}, 1]")
assert abs(lam_lo - (-0.9303640538396025)) < 1e-12 and abs(lam_hi - 2.582183839655512) < 1e-12

# D. nonnegativity at the boundaries -----------------------------------------------------------------------------
f_lo = 1.0 + lam_lo * vals
f_hi = 1.0 + lam_hi * vals
inner = np.abs(zg) <= 6.0
print("D. boundary factors over z in [-12, 12] (2.4M points)")
print(f"   lambda = {lam_lo:.6f}: min factor on |z| <= 6 = {f_lo[inner].min():.3e} (> 0); "
      f"over |z| <= 12 = {f_lo.min():.3e}")
print("      mathematically > 0 for every finite z, -> 0 as |z| -> inf; in binary64 it rounds to exactly 0 once tanh")
print("      saturates (|z| > ~6.26), so a stake at the closed endpoint zeroes the e-process: use an inward margin")
print(f"   lambda = {lam_hi:.6f}: min factor = {f_hi.min():.3e} (= 0 exactly at z = 0: the e-process would stop)")
assert f_lo[inner].min() > 0 and f_lo.min() >= 0 and f_hi.min() > -1e-15
for lam in (lam_lo * (1 + 1e-6), lam_hi * (1 + 1e-6)):
    worst = min(1 + lam * psi_min, 1 + lam * psi_sup)
    print(f"   lambda = {lam:.9f} (just outside): worst factor = {worst:.3e} (< 0)")
    assert worst < 0
inward = 1e-3
print(f"   with an inward margin of {inward:g}: [{lam_lo + inward:.6f}, {lam_hi - inward:.6f}]; "
      f"min factors {(1 + (lam_lo + inward) * vals).min():.6f}, {(1 + (lam_hi - inward) * vals).min():.6f}")

# E. the clip and the old transcription --------------------------------------------------------------------------
print("E. clip [-0.9, 0.9]")
for lam in (-0.9, 0.9):
    print(f"   lambda = {lam:+.1f}: min factor on true support = {min(1 + lam * psi_min, 1 + lam * psi_sup):.6f}")
    assert min(1 + lam * psi_min, 1 + lam * psi_sup) > 0
for lam in (-0.9, 0.9):
    loc_min = min(1 + lam * (-1.0), 1 + lam * 1.0)
    print(f"   location lambda = {lam:+.1f}: min factor on [-1, 1] (u = 0, 1 limits included) = {loc_min:.6f}")
    assert loc_min > 0.0999
old_lo, old_hi = -0.930, 2.582
print(f"   if [{old_lo}, {old_hi}] were the support: lambda = -0.9 gives 1 + (-0.9)(2.582) = {1 - 0.9 * old_hi:.4f} (< 0);")
print(f"   the derived 'stake interval' would be [{-1 / old_hi:.4f}, {-1 / old_lo:.4f}], which excludes -0.9 (contradiction)")
assert 1 - 0.9 * old_hi < 0

# F. zero mean under the null ------------------------------------------------------------------------------------
def gl_mean(f, panels=240, nodes=30, L=12.0):
    x, w = np.polynomial.legendre.leggauss(nodes)
    edges = np.linspace(-L, L, 2 * panels + 1)
    a, b = edges[:-1, None], edges[1:, None]
    z = (b - a) / 2.0 * x[None, :] + (a + b) / 2.0
    return float(((b - a) / 2.0 * w[None, :] * f(z) * np.exp(-z * z / 2) / np.sqrt(2 * np.pi)).sum())


m_loc = gl_mean(lambda z: np.tanh(z / 2))
m_disp = gl_mean(lambda z: psi_disp_raw(z) - c0)
rng = np.random.default_rng(20261128)
z = rng.standard_normal(4_000_000)  # z = Phi^-1(U) for U uniform under the registered null
d_loc, d_disp = np.tanh(z / 2), psi_disp_raw(z) - c0
mc_loc, mc_disp = float(d_loc.mean()), float(d_disp.mean())
se_loc, se_disp = float(d_loc.std() / np.sqrt(z.size)), float(d_disp.std() / np.sqrt(z.size))
print("F. null means")
print(f"   quadrature: E psi_loc = {m_loc:.1e}, E psi_disp = {m_disp:.1e}")
print(f"   Monte Carlo (4e6 draws): E psi_loc = {mc_loc:+.2e} (s.e. {se_loc:.1e}), "
      f"E psi_disp = {mc_disp:+.2e} (s.e. {se_disp:.1e})")
assert abs(m_loc) < 1e-14 and abs(m_disp) < 1e-14 and abs(mc_loc) < 4 * se_loc and abs(mc_disp) < 4 * se_disp

# G. limits at u = 0 and u = 1 -----------------------------------------------------------------------------------
print("G. limits: u -> 0 gives z -> -inf, u -> 1 gives z -> +inf")
print(f"   psi_loc -> -1, +1; psi_disp -> 1 - c0 = {psi_sup:.16f} at both ends")
print(f"   at lambda_disp in the clip, factor at the limit = 1 + 0.9*{psi_sup:.6f} = {1 + 0.9 * psi_sup:.6f}, "
      f"1 - 0.9*{psi_sup:.6f} = {1 - 0.9 * psi_sup:.6f}")
f_end_disp = 1 + lam_lo * psi_sup
f_end_loc = 1 + 1.0 * (-1.0)
print(f"   at the closed endpoints the limit factors are {f_end_disp:.1e} (dispersion, lambda = {lam_lo:.6f}) and "
      f"{f_end_loc:.1e} (location, lambda = 1 at psi_loc = -1): an inward margin is required")
assert abs(f_end_disp) < 1e-15 and f_end_loc == 0.0
print("OK")
