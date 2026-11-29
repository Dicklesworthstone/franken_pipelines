"""R5 A-02: §43 must consume the canonical EquationSet (P5 §43.2).

Numpy-only. Run: python3 -I planning/review/R5-sims/P5/a02_storage_derivative.py

1. Checks d(rho)/dp = (M/(Z R T)) * [1 - (p/Z) dZ/dp] against a central difference, and shows
   the size of the error made by the superseded coefficient A/(Z R T) when Z depends on p.
   Z(p) is the Papay correlation with Sutton pseudo-critical properties for a gas of specific
   gravity 0.6. It is an ILLUSTRATIVE correlation, not GERG-2008 and not a plan FACT.
2. Shows the mass error of a constant (lagged) storage coefficient against the conservative
   storage difference S(x^{n+1}) - S(x^n) over one fill step.
3. Preservation check (review "keep" list, P3a §13.9 KA-HYD-01): the constant-Z, constant-f
   box residual telescopes in p^2, so the closed-form flow is exact at any element count.
"""
import numpy as np

R_U = 8.31446261815324  # J/(mol K)
M = 0.0174              # kg/mol (P3a §13.9 case)
T = 288.15              # K

# Sutton pseudo-criticals for SG = 0.6 (degR, psia) -> K, Pa
SG = 0.6
TPC = (169.2 + 349.5 * SG - 74.0 * SG**2) * 5.0 / 9.0
PPC = (756.8 - 131.0 * SG - 3.6 * SG**2) * 6894.757293168361


def z_papay(p):
    pr, tr = p / PPC, T / TPC
    return 1.0 - 3.52 * pr * np.exp(-2.260 * tr) + 0.274 * pr**2 * np.exp(-1.878 * tr)


def dz_dp(p):
    pr, tr = p / PPC, T / TPC
    return (-3.52 * np.exp(-2.260 * tr) + 2.0 * 0.274 * pr * np.exp(-1.878 * tr)) / PPC


def rho(p):
    return p * M / (z_papay(p) * R_U * T)


def part1():
    print("== 1. Storage derivative at fixed T and composition (illustrative Papay Z)")
    print(f"pseudo-critical T = {TPC:.2f} K, p = {PPC/1e6:.4f} MPa")
    for p_mpa in (2.0, 4.0, 5.5, 7.0, 10.0):
        p = p_mpa * 1e6
        h = 1.0  # Pa
        fd = (rho(p + h) - rho(p - h)) / (2 * h)
        z = z_papay(p)
        exact = (M / (z * R_U * T)) * (1.0 - (p / z) * dz_dp(p))
        superseded = M / (z * R_U * T)
        rel_fd = abs(exact - fd) / abs(fd)
        under = (exact - superseded) / exact
        print(f"p = {p_mpa:5.1f} MPa  Z = {z:.4f}  (p/Z)dZ/dp = {(p / z) * dz_dp(p):+.4f}  "
              f"formula vs FD rel err = {rel_fd:.2e}  superseded coefficient low by {100 * under:5.2f}%")
        assert rel_fd < 1e-6
    return None


def part2():
    print("\n== 2. One fill step 5.5 -> 7.0 MPa: conservative storage difference vs constant coefficient")
    A_L = 1.0  # per unit pipe volume (m^3)
    p0, p1 = 5.5e6, 7.0e6
    dm_true = A_L * (rho(p1) - rho(p0))
    z0 = z_papay(p0)
    dm_lag_exact_deriv = A_L * (M / (z0 * R_U * T)) * (1 - (p0 / z0) * dz_dp(p0)) * (p1 - p0)
    dm_lag_superseded = A_L * (M / (z0 * R_U * T)) * (p1 - p0)
    print(f"S(x1) - S(x0)               = {dm_true:.6f} kg per m^3")
    print(f"lagged exact derivative     = {dm_lag_exact_deriv:.6f}  rel err {100*(dm_lag_exact_deriv-dm_true)/dm_true:+.3f}%")
    print(f"lagged superseded A/(ZRT)   = {dm_lag_superseded:.6f}  rel err {100*(dm_lag_superseded-dm_true)/dm_true:+.3f}%")
    return None


def part3():
    print("\n== 3. Preserved: constant-Z box residual telescopes in p^2 (P3a §13.9 case)")
    L, D, p1, p2, Z, f = 100e3, 0.8763, 7.0e6, 5.5e6, 0.88, 0.009
    c2 = Z * R_U * T / M
    mdot = np.sqrt((p1**2 - p2**2) * np.pi**2 * D**5 / (16 * f * c2 * L))
    print(f"closed-form mdot = {mdot!r} kg/s")
    assert abs(mdot - 234.10364487134223) < 1e-9
    A = np.pi * D**2 / 4
    for n in (1, 2, 16, 128):
        Le = L / n
        p = p1
        worst = 0.0
        for _ in range(n):
            pj = np.sqrt(p**2 - Le * f * mdot**2 * c2 / (D * A**2))
            rho_bar = (p + pj) / (2 * c2)
            resid = pj - p + Le * f * mdot**2 / (2 * D * A**2 * rho_bar)
            worst = max(worst, abs(resid) / p1)
            p = pj
        print(f"N = {n:4d}: outlet {p:.6f} Pa (target {p2:.1f}), max |element residual|/p1 = {worst:.1e}, "
              f"outlet rel err = {abs(p - p2)/p2:.1e}")
        assert abs(p - p2) / p2 < 1e-12 and worst < 1e-12
    return None


if __name__ == "__main__":
    part1()
    part2()
    part3()
    print("\nALL ASSERTIONS PASSED")
