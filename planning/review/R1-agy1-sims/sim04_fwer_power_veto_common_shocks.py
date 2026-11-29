#!/usr/bin/env python3
"""
sim04_fwer_power_veto_common_shocks.py
Simulates D-21's both-run cell-intersection rule under:
  1. Common cell shocks (rho_cell in {0.0, 0.5, 0.9, 1.0}) and shared-exogenous run correlation
     (rho_run in {0.5, 0.9, 1.0}) under both global null and least-favorable composite null
     (9 strong cells + 3 boundary null cells).
  2. Reversal veto blindness under Bonferroni-crushed reverse tests (t=5.12) vs unpenalized veto.
  3. Power comparison: current 4*Q*N_pairs Bonferroni vs sharp Partial-Conjunction + IUT
     allocation a_cell = alpha_i / (2 * N_pairs * (Q - r + 1)).
NumPy + Python stdlib only.
"""
import math
import numpy as np


def t_crit_exact(p_tail, df=23):
    """Accurate upper quantile of Student-t(df) via Newton/bisection on exact incomplete beta."""
    # Exact regularized incomplete beta via Lentz continued fraction
    def betacf(a, b, x):
        MAXIT = 200
        EPS = 3e-12
        FPMIN = 1e-30
        qab = a + b
        qap = a + 1.0
        qam = a - 1.0
        c = 1.0
        d = 1.0 - qab * x / qap
        if abs(d) < FPMIN:
            d = FPMIN
        d = 1.0 / d
        h = d
        for m in range(1, MAXIT + 1):
            m2 = 2 * m
            aa = m * (b - m) * x / ((qam + m2) * (a + m2))
            d = 1.0 + aa * d
            if abs(d) < FPMIN:
                d = FPMIN
            c = 1.0 + aa / c
            if abs(c) < FPMIN:
                c = FPMIN
            d = 1.0 / d
            h *= d * c
            aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2))
            d = 1.0 + aa * d
            if abs(d) < FPMIN:
                d = FPMIN
            c = 1.0 + aa / c
            if abs(c) < FPMIN:
                c = FPMIN
            d = 1.0 / d
            delta = d * c
            h *= delta
            if abs(delta - 1.0) < EPS:
                break
        return h

    def t_upper_tail(t_val):
        x = df / (df + t_val * t_val)
        a, b = df / 2.0, 0.5
        bt = math.exp(
            math.lgamma(a + b) - math.lgamma(a) - math.lgamma(b)
            + a * math.log(x) + b * math.log(1.0 - x)
        )
        if x < (a + 1.0) / (a + b + 2.0):
            ib = bt * betacf(a, b, x) / a
        else:
            ib = 1.0 - bt * betacf(b, a, 1.0 - x) / b
        return 0.5 * ib

    lo, hi = 0.0, 20.0
    for _ in range(80):
        mid = 0.5 * (lo + hi)
        if t_upper_tail(mid) > p_tail:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


def simulate_panel(rng, n_mc, Q, n_seeds, mu_cells, hurdle, rho_cell, rho_run):
    """
    Generate paired cell differences D[mc, cell, seed, run] with:
      - common cell shock correlation rho_cell across the Q cells (same seed s),
      - run1-run2 correlation rho_run on the same exogenous seed s.
    Returns t_fwd[mc, cell, run] and t_rev_raw[mc, cell, run] (relative to 0 and hurdle).
    """
    # Exogenous shock E = sqrt(rho_cell)*G + sqrt(1-rho_cell)*U_c, scaled by sqrt(rho_run)
    # Agent noise A_r ~ N(0, 1 - rho_run) independent across runs r=0,1
    s_exo = math.sqrt(rho_run)
    s_agt = math.sqrt(1.0 - rho_run)
    s_com = math.sqrt(rho_cell)
    s_ind = math.sqrt(1.0 - rho_cell)

    G = rng.standard_normal((n_mc, 1, n_seeds))
    U = rng.standard_normal((n_mc, Q, n_seeds))
    E = s_exo * (s_com * G + s_ind * U)

    A1 = s_agt * rng.standard_normal((n_mc, Q, n_seeds))
    A2 = s_agt * rng.standard_normal((n_mc, Q, n_seeds))

    mu = np.asarray(mu_cells)[None, :, None]
    D1 = mu + E + A1
    D2 = mu + E + A2

    m1, sd1 = D1.mean(axis=2), D1.std(axis=2, ddof=1)
    m2, sd2 = D2.mean(axis=2), D2.std(axis=2, ddof=1)
    se1 = sd1 / math.sqrt(n_seeds)
    se2 = sd2 / math.sqrt(n_seeds)

    # One-sided t statistics against +hurdle (forward), -hurdle (reverse), and 0 (liberal veto)
    t_fwd1 = (m1 - hurdle) / se1
    t_fwd2 = (m2 - hurdle) / se2
    t_rev_h1 = (-m1 - hurdle) / se1
    t_rev_h2 = (-m2 - hurdle) / se2
    t_rev_01 = (-m1) / se1
    t_rev_02 = (-m2) / se2
    return t_fwd1, t_fwd2, t_rev_h1, t_rev_h2, t_rev_01, t_rev_02


def main():
    rng = np.random.default_rng(20261128)
    Q, r_req, n_seeds = 12, 10, 24
    alpha_release = 0.025  # Release 1 (alpha=0.05 -> alpha_1 = 0.025)
    n_pairs = 5
    hurdle = 0.25  # eta * H_hi in paired SD units

    # Compare three per-cell critical thresholds:
    #   (1) Uncorrected a = 0.05 (violates composite null FWER!)
    #   (2) Current §37.5 Bonferroni over Q x 2 runs x 2 dirs x n_pairs = 240 components
    #   (3) Sharp Partial-Conjunction + IUT: a = alpha_release / (2 * n_pairs * (Q - r_req + 1)) = 0.025 / 30
    a_uncorr = 0.05
    a_bonf_4Q = alpha_release / (4 * Q * n_pairs)      # 0.025 / 240 = 1.0417e-4
    a_pciut = alpha_release / (2 * n_pairs * (Q - r_req + 1))  # 0.025 / 30 = 8.333e-4
    a_s375_r3 = (0.05 / 12) / 240                      # §37.5 Release 3: 1.736e-5

    t_uncorr = t_crit_exact(a_uncorr, n_seeds - 1)
    t_bonf = t_crit_exact(a_bonf_4Q, n_seeds - 1)
    t_pciut = t_crit_exact(a_pciut, n_seeds - 1)
    t_s375 = t_crit_exact(a_s375_r3, n_seeds - 1)
    t_veto = t_crit_exact(0.10, n_seeds - 1)  # liberal unpenalized reversal veto (UCB_90 < 0)

    print("=== sim04: Partial-Conjunction + IUT FWER, Reversal Veto & Power ===")
    print(f"Critical t(df=23): uncorr(0.05)={t_uncorr:.3f}, PC+IUT(0.025/30)={t_pciut:.3f}, "
          f"Current 4Q-Bonf(0.025/240)={t_bonf:.3f}, §37.5 R3(1.74e-5)={t_s375:.3f}")
    print(f"  [Check §37.5 line 10635 claim t=5.12 -> exact is {t_s375:.4f}]")

    n_mc = 10_000
    # --- Part 1: FWER under Least-Favorable Composite Null (9 huge cells + 3 boundary cells at hurdle) ---
    print("\n1. Single-pair FWER under Least-Favorable Composite Null (9 cells = +5 SD, 3 cells = hurdle):")
    print(f"   Target pair allowance alpha_pair = {alpha_release / n_pairs:.4f}")
    mu_lf = [5.0] * 9 + [hurdle] * 3
    for rho_cell in [0.0, 0.5, 0.95]:
        for rho_run in [0.5, 1.0]:
            tf1, tf2, trh1, trh2, tr01, tr02 = simulate_panel(
                rng, n_mc, Q, n_seeds, mu_lf, hurdle, rho_cell, rho_run
            )
            fp_uncorr = np.mean(((tf1 >= t_uncorr) & (tf2 >= t_uncorr)).sum(axis=1) >= r_req)
            fp_bonf = np.mean(((tf1 >= t_bonf) & (tf2 >= t_bonf)).sum(axis=1) >= r_req)
            fp_pciut = np.mean(((tf1 >= t_pciut) & (tf2 >= t_pciut)).sum(axis=1) >= r_req)
            print(f"   rho_cell={rho_cell:.2f}, rho_run={rho_run:.1f} | "
                  f"uncorr={fp_uncorr:.4f} | 4Q-Bonf={fp_bonf:.4f} | PC+IUT={fp_pciut:.4f}")

    # Global null under rho_cell = 1.0 (perfect common cell shock) & rho_run = 1.0 (deterministic arm)
    tf1, tf2, *_ = simulate_panel(rng, n_mc, Q, n_seeds, [hurdle] * Q, hurdle, 1.0, 1.0)
    print(f"   Global null (rho_cell=1.0, rho_run=1.0) | "
          f"uncorr={np.mean(((tf1>=t_uncorr)&(tf2>=t_uncorr)).sum(axis=1)>=r_req):.4f} | "
          f"PC+IUT={np.mean(((tf1>=t_pciut)&(tf2>=t_pciut)).sum(axis=1)>=r_req):.4f}")

    # --- Part 2: Reversal Veto Blindness ---
    # 10 cells truly strong (+2.0 SD above hurdle), 2 cells are REAL REVERSALS where B beats A by 0.8 SD (or 0.5 SD)
    print("\n2. Reversal Veto Catch Rate (10 strong cells + 2 true reversal cells):")
    for rev_mag in [0.5, 0.8, 1.0]:
        mu_rev = [hurdle + 2.0] * 10 + [-rev_mag] * 2
        tf1, tf2, trh1, trh2, tr01, tr02 = simulate_panel(
            rng, n_mc, Q, n_seeds, mu_rev, hurdle, rho_cell=0.3, rho_run=0.8
        )
        # Current Bonferroni reverse vote at t_s375 (R3) and t_bonf (R1)
        rev_bonf_r1 = ((trh1 >= t_bonf) | (trh2 >= t_bonf)).any(axis=1)
        rev_bonf_r3 = ((trh1 >= t_s375) | (trh2 >= t_s375)).any(axis=1)
        # Fixed liberal unpenalized veto: UCB_90(V_a - V_b) < 0 in either run (i.e. t_rev_0 >= t_veto)
        rev_fixed = ((tr01 >= t_veto) | (tr02 >= t_veto)).any(axis=1)
        print(f"   True reversal = -{rev_mag:.1f} SD in 2/12 cells | "
              f"Current veto catches: R1={rev_bonf_r1.mean():.2%}, R3={rev_bonf_r3.mean():.2%} | "
              f"Fixed unpenalized veto catches: {rev_fixed.mean():.2%}")

    # --- Part 3: Power under True Winner (all 12 cells exceed hurdle by d SD) ---
    print("\n3. Power (all 12 cells truly exceed hurdle by d SD; rho_cell=0.3, rho_run=0.8):")
    for d in [0.8, 1.0, 1.2, 1.4]:
        tf1, tf2, trh1, trh2, tr01, tr02 = simulate_panel(
            rng, n_mc, Q, n_seeds, [hurdle + d] * Q, hurdle, rho_cell=0.3, rho_run=0.8
        )
        # Current 4Q-Bonf (R1 & R3)
        pwr_bonf_r1 = np.mean((((tf1 >= t_bonf) & (tf2 >= t_bonf)).sum(axis=1) >= r_req)
                              & ~((trh1 >= t_bonf) | (trh2 >= t_bonf)).any(axis=1))
        pwr_bonf_r3 = np.mean((((tf1 >= t_s375) & (tf2 >= t_s375)).sum(axis=1) >= r_req)
                              & ~((trh1 >= t_s375) | (trh2 >= t_s375)).any(axis=1))
        # Fixed PC+IUT + unpenalized reversal veto
        pwr_fixed = np.mean((((tf1 >= t_pciut) & (tf2 >= t_pciut)).sum(axis=1) >= r_req)
                            & ~((tr01 >= t_veto) | (tr02 >= t_veto)).any(axis=1))
        print(f"   Excess d={d:.1f} SD | Current 4Q-Bonf R1={pwr_bonf_r1:.2%}, R3={pwr_bonf_r3:.2%} | "
              f"Fixed PC+IUT+Veto={pwr_fixed:.2%}")


if __name__ == "__main__":
    main()
