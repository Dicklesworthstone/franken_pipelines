#!/usr/bin/env python3
"""
sim06_two_run_vs_nested_budget.py
Compares token budgets, exogenous-fluke protection, and statistical power under
the 500M token cap at the plan's realistic 20,000 tokens/call estimate:
  (A) Current D-21: 12 cells x 24 seeds x 72 calls x 2 same-exo runs = 829.4M (OVER CAP!)
  (B) Monthly+event cadence (32 calls/yr) x 24 seeds x 2 same-exo runs = 368.6M
  (C) Monthly+event cadence (32 calls/yr) x Nested design: 32 independent exo seeds
      + 8 repeated seeds (40 total episode-runs/cell) = 307.2M (UNDER CAP + HIGHER POWER!)
NumPy + Python stdlib only.
"""
import math
import numpy as np


def main():
    rng = np.random.default_rng(20261128)
    tok_per_call = 20_000
    n_cells = 12
    cap = 500_000_000

    tok_current = n_cells * 24 * 72 * 2 * tok_per_call
    tok_same32 = n_cells * 24 * 32 * 2 * tok_per_call
    tok_nested32 = n_cells * (32 + 8) * 32 * tok_per_call  # 32 indep exo seeds, 8 of them repeated once

    print("=== sim06: Token Budget (at 20,000 tok/call) & Nested Variance-Component Power ===")
    print(f"  (A) Current D-21 (2x24 same-exo, 72 calls):   {tok_current:>11,} tok ({'PASS' if tok_current<=cap else 'FAIL > 500M CAP'})")
    print(f"  (B) Same-exo 2x24, 32 calls (monthly+events): {tok_same32:>11,} tok ({'PASS' if tok_same32<=cap else 'FAIL'})")
    print(f"  (C) Nested 32 indep + 8 repeat, 32 calls:     {tok_nested32:>11,} tok ({'PASS' if tok_nested32<=cap else 'FAIL'}; {cap-tok_nested32:,} retry reserve)")

    # Power & variance comparison across agent-noise ratios sigma_A / sigma_E
    # Fix total variance sigma_E^2 + sigma_A^2 = 1.0, true excess over hurdle d = 0.75 SD,
    # per-cell level a = 0.0025 (PC+IUT for 1-2 pairs -> t_{0.9975, 23}=3.104, t_{0.9975, 31}=3.022).
    n_mc = 15_000
    d_true = 0.75
    t_23 = 3.104
    t_31 = 3.022

    print("\nSingle-cell power (true excess d = 0.75 total SD, level a = 0.0025):")
    for frac_A in [0.0, 0.1, 0.3, 0.5]:
        s_A = math.sqrt(frac_A)
        s_E = math.sqrt(1.0 - frac_A)

        # (B) Same-exogenous 2x24 both-run intersection
        E_b = rng.normal(0.0, s_E, size=(n_mc, 24))
        D1_b = d_true + E_b + rng.normal(0.0, s_A, size=(n_mc, 24))
        D2_b = d_true + E_b + rng.normal(0.0, s_A, size=(n_mc, 24))
        t1_b = D1_b.mean(axis=1) / (D1_b.std(axis=1, ddof=1) / math.sqrt(24))
        t2_b = D2_b.mean(axis=1) / (D2_b.std(axis=1, ddof=1) / math.sqrt(24))
        pwr_same = np.mean((t1_b >= t_23) & (t2_b >= t_23))
        # Also measure Run-1 vs Run-2 agreement on a FALSE-POSITIVE Run 1 (null d=0)!
        E_null = rng.normal(0.0, s_E, size=(n_mc, 24))
        N1 = E_null + rng.normal(0.0, s_A, size=(n_mc, 24))
        N2 = E_null + rng.normal(0.0, s_A, size=(n_mc, 24))
        tn1 = N1.mean(axis=1) / (N1.std(axis=1, ddof=1) / math.sqrt(24))
        tn2 = N2.mean(axis=1) / (N2.std(axis=1, ddof=1) / math.sqrt(24))
        r1_pos = tn1 >= 1.714  # 5% false alarm in Run 1
        cond_r2_pass = np.mean(tn2[r1_pos] >= 1.714) if r1_pos.any() else 0.0

        # (C) Nested 32 independent exo seeds + 8 nested repeats (for sigma_A^2 diagnostic)
        E_c = rng.normal(0.0, s_E, size=(n_mc, 32))
        D_c = d_true + E_c + rng.normal(0.0, s_A, size=(n_mc, 32))
        # Nested repeat on first 8 seeds gives unbiased estimate of sigma_A^2 = 0.5 * mean((D1-D2)^2)
        D_c_rep = d_true + E_c[:, :8] + rng.normal(0.0, s_A, size=(n_mc, 8))
        sigma_a_hat_sq = 0.5 * np.mean((D_c[:, :8] - D_c_rep) ** 2, axis=1)
        # Primary inference uses all 32 independent seeds (exact t_{31}, zero exo-repeat waste!)
        t_c = D_c.mean(axis=1) / (D_c.std(axis=1, ddof=1) / math.sqrt(32))
        pwr_nested = np.mean(t_c >= t_31)
        # Null FWER of nested 32-seed test at a=0.0025
        N_c = rng.normal(0.0, s_E, size=(n_mc, 32)) + rng.normal(0.0, s_A, size=(n_mc, 32))
        fp_nested = np.mean((N_c.mean(axis=1) / (N_c.std(axis=1, ddof=1) / math.sqrt(32))) >= t_31)

        print(f"  sigma_A^2/total={frac_A:.1f} | Same-exo 2x24 power={pwr_same:.2%} "
              f"(P(R2 FP | R1 FP)={cond_r2_pass:.1%}) | "
              f"Nested 32+8 power={pwr_nested:.2%} (null FP={fp_nested:.4f}, E[s_A^2]={sigma_a_hat_sq.mean():.2f})")


if __name__ == "__main__":
    main()
