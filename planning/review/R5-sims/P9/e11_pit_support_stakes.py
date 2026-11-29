#!/usr/bin/env python3
"""R5 E-11 (P9 side, Appendix E.13): PIT score support versus admissible stake interval.

Run: python3 -I planning/review/R5-sims/P9/e11_pit_support_stakes.py   (numpy only)

psi_loc(z) = tanh(z/2); psi_disp(z) = tanh((z^2 - 1)/2) - c0, c0 = E[tanh((Z^2 - 1)/2)], Z ~ N(0, 1).
Checks the support of each score, the stake interval keeping 1 + lambda*psi >= 0, and that the printed
"dispersion [-0.930, 2.582]" is the stake interval, not the support.
"""
import numpy as np

# c0 by Gauss-Hermite (probabilists' weight exp(-z^2/2)) at two orders, plus a trapezoid cross-check.
def c0_hermite(n):
    x, w = np.polynomial.hermite_e.hermegauss(n)
    return float((w * np.tanh((x * x - 1) / 2)).sum() / np.sqrt(2 * np.pi))


def c0_trap(L=14.0, m=2_800_001):
    z = np.linspace(-L, L, m)
    f = np.tanh((z * z - 1) / 2) * np.exp(-z * z / 2) / np.sqrt(2 * np.pi)
    return float(np.trapezoid(f, z)) if hasattr(np, "trapezoid") else float(np.trapz(f, z))


c_h1, c_h2, c_t = c0_hermite(200), c0_hermite(300), c0_trap()
c0 = c_t
print(f"c0: Hermite-200 {c_h1:.16f}  Hermite-300 {c_h2:.16f}  trapezoid {c_t:.16f}")
assert abs(c_t - (-0.07484806175927668)) < 1e-12

psi_min = np.tanh(-0.5) - c0          # attained at z = 0
psi_sup = 1.0 - c0                     # limit |z| -> inf, not attained
lam_lo, lam_hi = -1.0 / psi_sup, -1.0 / psi_min
print(f"psi_disp support = [{psi_min:.16f}, {psi_sup:.16f})")
print(f"dispersion stake interval = [{lam_lo:.16f}, {lam_hi:.16f}]")
assert abs(psi_min - (-0.3872690955007331)) < 1e-12 and abs(psi_sup - 1.0748480617592766) < 1e-12
assert abs(lam_lo - (-0.9303640538396025)) < 1e-12 and abs(lam_hi - 2.582183839655512) < 1e-12

z = np.linspace(-40, 40, 4_000_001)
psi = np.tanh((z * z - 1) / 2) - c0
for lam in (lam_lo, lam_hi, -0.9, 0.9):
    print(f"  min over grid of 1 + {lam:+.6f}*psi_disp = {float((1 + lam * psi).min()):.3e}")
    assert (1 + lam * psi).min() >= -1e-12
# The contradiction: treating the printed stake interval as the support.
bad = 1 + (-0.9) * 2.582
print(f"if psi could reach 2.582 (printed 'support'), 1 + (-0.9)(2.582) = {bad:.4f} < 0")
assert bad < 0
# Location score: support (-1, 1); stakes [-1, 1].
pl = np.tanh(z / 2)
print(f"psi_loc range on grid: [{pl.min():.6f}, {pl.max():.6f}] -> stakes [-1, 1]")
# Zero mean under the null (quadrature).
x, w = np.polynomial.hermite_e.hermegauss(300)
m_disp = float((w * (np.tanh((x * x - 1) / 2) - c0)).sum() / np.sqrt(2 * np.pi))
m_loc = float((w * np.tanh(x / 2)).sum() / np.sqrt(2 * np.pi))
print(f"E[psi_disp] = {m_disp:.2e}; E[psi_loc] = {m_loc:.2e}")
assert abs(m_disp) < 1e-9 and abs(m_loc) < 1e-12
print("OK")
