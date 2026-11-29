#!/usr/bin/env python3
"""R5 P-01, P-03, P-04, P-11, P-13, P-16, P-22 and A-02 (P9 side, Appendix E): checks of the corrected rows.

Run: python3 -I planning/review/R5-sims/P9/appendix_e_checks.py   (numpy and the standard library only)
All physical inputs are [HYP, illustrative]; the outputs check algebra, not any asset.
"""
import math

import numpy as np

g = 9.80665

# --- P-01: elevation datum shift in a single control volume ---------------------------------------------------
# Stored energy (convention printed in E.1): m(e + u^2/2). Flux: mdot(h + u^2/2 + g z). Shift z -> z + c.
m_dot_in, m_dot_out, dt = 240.0, 230.0, 1800.0     # kg/s, kg/s, s: inventory grows by 18,000 kg
dm = (m_dot_in - m_dot_out) * dt
c = 100.0                                           # m datum shift
d_flux_energy = (m_dot_in - m_dot_out) * g * c * dt  # extra net energy inflow from the shifted gz in the flux
cv, m = 1700.0, 3.126e6                              # J/(kg K), kg (E.4 example inventory)
print(f"P-01 printed form: a {c:.0f} m datum shift changes the stored-energy budget by {d_flux_energy:.4e} J "
      f"(about {d_flux_energy / (m * cv) * 1e3:.2f} mK of mean temperature) while inventory changes by {dm:.0f} kg")
# Convention 1 (store e + u^2/2 + g z): stored energy also shifts by g c dm, so the budgets cancel.
assert abs(d_flux_energy - g * c * dm) < 1e-6
print("P-01 convention 1: storage shift g*c*dm equals flux shift; the predicted temperature is datum-free")

# --- P-03: laminar combined product and the old s(m) regularization ---------------------------------------------
D, mu = 0.8763, 1.1e-5
def f_lam(md):
    Re = 4 * abs(md) / (math.pi * D * mu)
    return 64.0 / Re
eps = 1e-3 * 234.1
for md in (1e-9, -1e-9):
    phi = f_lam(md) * md * abs(md)
    old = f_lam(md) * math.sqrt(md * md + eps * eps) * md
    print(f"P-03 mdot = {md:+.0e}: phi = f*m|m| = {phi:+.4e}  (16*pi*D*mu*m = {16 * math.pi * D * mu * md:+.4e}); "
          f"old f*s(m)*m = {old:+.4e}")
jump = 2 * 16 * math.pi * D * mu * eps
print(f"P-03 old regularization jumps by {jump:.4e} across zero (2 x 16*pi*D*mu*eps); phi has slope "
      f"16*pi*D*mu = {16 * math.pi * D * mu:.4e} at zero")

# --- P-04: liquid passive resistance under reversal --------------------------------------------------------------
rho, f, L, Dl, K = 850.0, 0.015, 50e3, 0.6, 5.0
for u in (1.5, -1.5):
    dp_old = (f * L / Dl + K) * rho * u ** 2 / 2
    dp_new = (f * L / Dl + K) * rho * u * abs(u) / 2
    A = math.pi * Dl ** 2 / 4
    print(f"P-04 u = {u:+.1f}: u^2 form dp = {dp_old / 1e6:+.4f} MPa, dissipation {dp_old * u * A / 1e3:+.1f} kW; "
          f"u|u| form dp = {dp_new / 1e6:+.4f} MPa, dissipation {dp_new * u * A / 1e3:+.1f} kW")
u_star_old = -1.5 * math.sqrt(f / 8)
print(f"P-04 transmix: u* = u*sqrt(f/8) = {u_star_old:+.4f} m/s at reversal gives K_T < 0; |u|*sqrt(f/8) = "
      f"{abs(u_star_old):.4f}")

# --- P-11: base compressibility and endpoint temperatures --------------------------------------------------------
Zb = 0.998
print(f"P-11 omitting Z_b = {Zb} overstates the standard volume by {(1 / Zb - 1) * 100:.4f}%")
V, pb, Tb = 6977.0, 101325.0, 288.706   # m3 (about 246,384 ft3), Pa, K
p1, Z1, T1, p2, Z2, T2 = 6.307e6, 0.87, 288.706, 101325.0, 1.0, 278.15
full = V * (Zb * Tb / pb) * (p1 / (Z1 * T1) - p2 / (Z2 * T2))
printed_T1 = V * (Tb / T1) * (p1 / Z1 - p2 / Z2) / pb
print(f"P-11 with T2 = 278.15 K and Z_b = 0.998: V_b = {full:,.0f} m3; printed single-T form = {printed_T1:,.0f} m3 "
      f"({(printed_T1 / full - 1) * 100:+.3f}%)")

# --- P-13: alarm threshold versus detectable size ---------------------------------------------------------------
def Phi(x):
    return 0.5 * math.erfc(-x / math.sqrt(2))
def zq(p):
    lo, hi = -10.0, 10.0
    for _ in range(200):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if Phi(mid) < p else (lo, mid)
    return (lo + hi) / 2
za, zb = zq(0.999), zq(0.95)
print(f"P-13 alpha 0.001: threshold {za:.4f} sigma; detectable at power 0.95 {za + zb:.4f} sigma; "
      f"power at the threshold {1 - Phi(0):.2f}")
assert abs(za + zb - 4.7351) < 1e-3
# Correlated errors do not average as 1/sqrt(n).
n, rho_c = 24, 0.5
var_mean = (1 + (n - 1) * rho_c) / n
print(f"P-13 n = {n} equicorrelated samples, rho = {rho_c}: sd of the mean = {math.sqrt(var_mean):.3f} sigma "
      f"(1/sqrt(n) would give {1 / math.sqrt(n):.3f})")

# --- P-16: 1 - prod(1 - p) is the union only under independence ------------------------------------------------
p = 0.01
print(f"P-16 two features p = {p}: independent union {1 - (1 - p) ** 2:.6f}; comonotone union {p:.6f}; "
      f"disjoint union {2 * p:.6f}")

# --- P-22: sin(pi*tau/2) need not be PSD; nominal labels must not be ordered -------------------------------------
tau = np.array([[1, 0.5, 0.5], [0.5, 1, -0.5], [0.5, -0.5, 1]])
R = np.sin(np.pi * tau / 2)
ev = np.linalg.eigvalsh(R)
print(f"P-22 pairwise tau (0.5, 0.5, -0.5) -> R eigenvalues {np.round(ev, 4)}; PSD = {bool(ev.min() >= 0)}")
assert ev.min() < 0
w, Q = np.linalg.eigh(R)
Rp = Q @ np.diag(np.clip(w, 1e-6, None)) @ Q.T
dd = np.sqrt(np.diag(Rp))
Rp = Rp / np.outer(dd, dd)
print(f"P-22 eigenvalue-clip projection: Frobenius distance {np.linalg.norm(Rp - R):.4f} (a receipt records this)")
rng = np.random.default_rng(20261128)
N = 400_000
zz = rng.multivariate_normal([0, 0], [[1, 0.6], [0.6, 1]], size=N)
cats_p = np.array([0.5, 0.3, 0.2])
low_wall = zz[:, 1] < np.quantile(zz[:, 1], 0.1)
def joint(order):
    cut = np.quantile(zz[:, 0], np.cumsum(cats_p[list(order)])[:-1])
    code = np.searchsorted(cut, zz[:, 0])
    lab = np.array(order)[code]
    return np.array([np.mean((lab == k) & low_wall) for k in range(3)])
j1, j2 = joint((0, 1, 2)), joint((2, 0, 1))
print(f"P-22 P(category k, low wall) under label order A {np.round(j1, 4)} vs order B {np.round(j2, 4)}: "
      f"renaming nominal labels changes the joint law")
assert np.abs(j1 - j2).max() > 0.01

# --- A-02: storage derivative with pressure-dependent Z ----------------------------------------------------------
R_u, M, T = 8.314462618, 0.0174, 288.15
B = -2.0e-8                       # 1/Pa, so Z(7 MPa) = 0.86
p_ = 7.0e6
Z = 1 + B * p_
drho_full = (M / (Z * R_u * T)) * (1 - (p_ / Z) * B)
drho_constZ = M / (Z * R_u * T)
print(f"A-02 at 7 MPa, Z = {Z:.2f}: d(rho)/dp = {drho_full:.4e}; constant-Z coefficient {drho_constZ:.4e} "
      f"({(drho_constZ / drho_full - 1) * 100:+.1f}%)")
h = 1.0
num = ((p_ + h) * M / ((1 + B * (p_ + h)) * R_u * T) - (p_ - h) * M / ((1 + B * (p_ - h)) * R_u * T)) / (2 * h)
assert abs(num / drho_full - 1) < 1e-6
print("OK")
