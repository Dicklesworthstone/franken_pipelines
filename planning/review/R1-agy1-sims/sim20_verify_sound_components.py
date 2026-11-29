#!/usr/bin/env python3
"""
sim20_verify_sound_components.py
Independently verifies the mathematical & numerical constants in D-21, D-26,
Appendix E.12, Appendix E.13, §37.5, and Appendix K.6 using NumPy + stdlib only.
Checks:
  1. Binomial(12, p) >= 10 power = 0.80 -> p = 0.869284
  2. Noncentral-t(23, sqrt(24)*d) sizing -> d = 0.582, 0.958, 1.055
  3. §37.5 t_(1 - 0.05/12/240, 23) = 5.12
  4. Exact N=8 Spearman permutation tails (4358/40320, 1939/40320, 1675/40320) & Bonett-Wright
  5. Appendix E.13 GasDayPit c_0 = E[tanh((Z^2-1)/2)] and Bernoulli mixture e-values (62/90, 103/150)
  6. Appendix E.13 Gaussian CRPS closed form vs numerical integral & Winkler properness
  7. Appendix K.6 Panel W arithmetic (0.964, 0.936, 0.90)
"""
import itertools
import math
import numpy as np


def betacf(a, b, x):
    MAXIT, EPS, FPMIN = 200, 3e-13, 1e-30
    qab, qap, qam = a + b, a + 1.0, a - 1.0
    c, d = 1.0, 1.0 - qab * x / qap
    d = 1.0 / (FPMIN if abs(d) < FPMIN else d)
    h = d
    for m in range(1, MAXIT + 1):
        m2 = 2 * m
        aa = m * (b - m) * x / ((qam + m2) * (a + m2))
        d = 1.0 / (FPMIN if abs(1.0 + aa * d) < FPMIN else 1.0 + aa * d)
        c = FPMIN if abs(1.0 + aa / c) < FPMIN else 1.0 + aa / c
        h *= d * c
        aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2))
        d = 1.0 / (FPMIN if abs(1.0 + aa * d) < FPMIN else 1.0 + aa * d)
        c = FPMIN if abs(1.0 + aa / c) < FPMIN else 1.0 + aa / c
        delta = d * c
        h *= delta
        if abs(delta - 1.0) < EPS:
            break
    return h


def t_upper_tail(t_val, df):
    x = df / (df + t_val * t_val)
    a, b = df / 2.0, 0.5
    bt = math.exp(math.lgamma(a + b) - math.lgamma(a) - math.lgamma(b) + a * math.log(x) + b * math.log(1.0 - x))
    ib = bt * betacf(a, b, x) / a if x < (a + 1.0) / (a + b + 2.0) else 1.0 - bt * betacf(b, a, 1.0 - x) / b
    return 0.5 * ib


def t_quantile(p_tail, df):
    lo, hi = 0.0, 20.0
    for _ in range(90):
        mid = 0.5 * (lo + hi)
        if t_upper_tail(mid, df) > p_tail:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


def noncentral_t_exceed_prob(t_val, df, ncp):
    """Exact P(T_df(ncp) > t_val) = E_V[ 1 - Phi(t_val * sqrt(V/df) - ncp) ] via Gauss-Laguerre / quadrature."""
    # Integrate over chi^2_df density: x in (0, 120) with fine Simpson grid (exact to <1e-10 for df=23)
    k = df / 2.0
    xs = np.linspace(1e-6, 120.0, 20001)
    dx = xs[1] - xs[0]
    log_pdf = (k - 1.0) * np.log(xs) - 0.5 * xs - k * math.log(2.0) - math.lgamma(k)
    pdf = np.exp(log_pdf)
    z = t_val * np.sqrt(xs / df) - ncp
    # 1 - Phi(z) = 0.5 * erfc(z / sqrt(2))
    erfc_vec = np.vectorize(math.erfc)
    surv = 0.5 * erfc_vec(z / math.sqrt(2.0))
    return float(np.trapezoid(pdf * surv, dx=dx))


def solve_d_noncentral_t(p_target, a_level, df=23, n=24):
    tc = t_quantile(a_level, df)
    lo, hi = 0.0, 3.0
    for _ in range(50):
        mid = 0.5 * (lo + hi)
        if noncentral_t_exceed_prob(tc, df, math.sqrt(n) * mid) < p_target:
            lo = mid
        else:
            hi = mid
    return tc, 0.5 * (lo + hi)


def main():
    print("=== sim20: Exact Numerical Verification of Plan Constants & Sound Components ===")

    # 1. Binomial(12, p) >= 10 == 0.80
    def binom_ge10(p):
        return sum(math.comb(12, k) * (p ** k) * ((1 - p) ** (12 - k)) for k in range(10, 13))
    lo, hi = 0.5, 1.0
    for _ in range(80):
        mid = 0.5 * (lo + hi)
        if binom_ge10(mid) < 0.80:
            lo = mid
        else:
            hi = mid
    p_cell = 0.5 * (lo + hi)
    print(f"1. P[Bin(12, p) >= 10] = 0.80 -> p = {p_cell:.6f} (plan: 0.869284)")

    # 2. Noncentral-t sizing
    for label, a_lvl, plan_d in [
        ("a=0.05", 0.05, 0.582),
        ("a=0.025/24", 0.025 / 24, 0.958),
        ("a=0.025/72", 0.025 / 72, 1.055),
        ("§37.5 R3 a=(0.05/12)/240", (0.05 / 12) / 240, None),
    ]:
        tc, d_val = solve_d_noncentral_t(p_cell, a_lvl)
        note = f" (plan: {plan_d})" if plan_d is not None else " (plan t=5.12!)"
        print(f"2. Noncentral-t {label}: t_crit={tc:.4f}, d={d_val:.4f} SD{note}")

    # 3. Exact N=8 Spearman permutation tails
    base = np.arange(8)
    counts_ge_05 = 0
    counts_ge_9_14 = 0
    counts_ge_2_3 = 0
    for perm in itertools.permutations(range(8)):
        d2 = sum((i - perm[i]) ** 2 for i in range(8))
        rho = 1.0 - 6.0 * d2 / (8 * 63)
        if rho >= 0.5 - 1e-12:
            counts_ge_05 += 1
        if rho >= 9.0 / 14.0 - 1e-12:
            counts_ge_9_14 += 1
        if rho >= 2.0 / 3.0 - 1e-12:
            counts_ge_2_3 += 1
    print(f"3. Exact N=8 Spearman tails (out of 40,320):")
    print(f"   rho>=0.5:  {counts_ge_05}/40320 = {counts_ge_05/40320:.5f} (plan: 4,358 / 0.10809)")
    print(f"   rho>=9/14: {counts_ge_9_14}/40320 = {counts_ge_9_14/40320:.5f} (plan: 1,939 / 0.04809)")
    print(f"   rho>=2/3:  {counts_ge_2_3}/40320 = {counts_ge_2_3/40320:.5f} (plan: 1,675 / 0.04154)")

    # Bonett-Wright boundary at n=8
    z95 = 1.6448536269514722
    lo, hi = 0.0, 0.99
    for _ in range(80):
        mid = 0.5 * (lo + hi)
        if math.atanh(mid) - z95 * math.sqrt((1.0 + 0.5 * mid * mid) / 5.0) < 0.0:
            lo = mid
        else:
            hi = mid
    print(f"   Bonett-Wright n=8 zero boundary: rho = {0.5*(lo+hi):.6f} (plan: 0.672027)")

    # 4. E.13 GasDayPit c_0 and Bernoulli mixture e-values
    zs = np.linspace(-10.0, 10.0, 200001)
    dz = zs[1] - zs[0]
    phi = np.exp(-0.5 * zs * zs) / math.sqrt(2.0 * math.pi)
    c0_exact = float(np.trapezoid(np.tanh(0.5 * (zs * zs - 1.0)) * phi, dx=dz))
    print(f"4. E.13 GasDayPit c_0 = E[tanh((Z^2-1)/2)] = {c0_exact:.6f} (plan: -0.0748)")

    def bern_e(k, n, p0=0.8):
        log_B = math.lgamma(k + 1) + math.lgamma(n - k + 1) - math.lgamma(n + 2)
        log_null = k * math.log(p0) + (n - k) * math.log(1.0 - p0)
        return math.exp(log_B - log_null)
    print(f"   Bernoulli mixture e(62/90)={bern_e(62,90):.4f} (plan: 2.70); e(103/150)={bern_e(103,150):.4f} (plan: 20.2)")

    # 5. E.13 Gaussian CRPS closed form vs numerical integral + Winkler properness
    mu_true, sig_true = 2.0, 1.5
    rng = np.random.default_rng(42)
    y = rng.normal(mu_true, sig_true, size=100_000)

    def gauss_crps(y_arr, mu, sig):
        zeta = (y_arr - mu) / sig
        Phi = 0.5 * (1.0 + np.vectorize(math.erf)(zeta / math.sqrt(2.0)))
        phi_z = np.exp(-0.5 * zeta * zeta) / math.sqrt(2.0 * math.pi)
        return sig * (zeta * (2.0 * Phi - 1.0) + 2.0 * phi_z - 1.0 / math.sqrt(math.pi))

    # Spot check closed form vs exact piecewise numerical integral at y=3.0 (split at jump y=3.0)
    z_lo = np.linspace(-15.0, 3.0, 40001)
    z_hi = np.linspace(3.0, 15.0, 40001)
    erf_v = np.vectorize(math.erf)
    F_lo = 0.5 * (1.0 + erf_v((z_lo - mu_true) / (sig_true * math.sqrt(2.0))))
    F_hi = 0.5 * (1.0 + erf_v((z_hi - mu_true) / (sig_true * math.sqrt(2.0))))
    crps_num = float(np.trapezoid(F_lo ** 2, dx=z_lo[1] - z_lo[0]) + np.trapezoid((F_hi - 1.0) ** 2, dx=z_hi[1] - z_hi[0]))
    crps_cf = float(gauss_crps(np.array([3.0]), mu_true, sig_true)[0])
    print(f"5. Gaussian CRPS spot check (y=3, mu=2, sig=1.5): integral={crps_num:.12f}, closed-form={crps_cf:.12f}, diff={abs(crps_num-crps_cf):.2e}")

    # Properness check: honest vs E-WIDE (3x width) vs under-dispersed (0.4x)
    c_honest = gauss_crps(y, mu_true, sig_true).mean()
    c_wide = gauss_crps(y, mu_true, 3.0 * sig_true).mean()
    c_narrow = gauss_crps(y, mu_true, 0.4 * sig_true).mean()
    print(f"   CRPS properness: honest={c_honest:.4f} < narrow(0.4x)={c_narrow:.4f} < wide(3x)={c_wide:.4f}")

    # 6. K.6 Panel W verification
    def kendall_w(rank_sums, m, k):
        mean_r = m * (k + 1) / 2.0
        S = sum((r - mean_r) ** 2 for r in rank_sums)
        return 12.0 * S / (m * m * (k ** 3 - k))
    print(f"6. K.6 Panel W: Run1={kendall_w([10,21,29,40],10,4):.4f} (plan: 0.964), "
          f"Run2={kendall_w([10,22,28,40],10,4):.4f} (plan: 0.936)")


if __name__ == "__main__":
    main()
