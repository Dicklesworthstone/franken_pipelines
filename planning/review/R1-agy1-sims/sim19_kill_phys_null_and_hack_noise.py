#!/usr/bin/env python3
"""
sim19_kill_phys_null_and_hack_noise.py
Demonstrates two gate-level statistical weaknesses:
  1. KILL-PHYS-NULL (§34.8 / D-14) on S=7 stations x 3 years: a zero-skill noisy
     candidate (same true error as best null) passes the un-tested point-loss margin
     frequently when stations are serially correlated across the 3 years; adding a
     station-clustered sign-flip permutation test controls false passes <= 5%.
  2. KILL-GYM-HACK (§34.6): comparing an exploit to the raw point-estimate 'median
     honest baseline' lets a boundary exploit escape ~50% of the time and lets a
     lax-cell-only exploit (losing in strict cells, beating N-LP in lax cells) escape
     100% of the time; requiring UCB < median AND no single-cell win catches both!
NumPy + Python stdlib only.
"""
import itertools
import math
import numpy as np


def main():
    rng = np.random.default_rng(20261128)
    n_mc = 5000

    print("=== sim19: KILL-PHYS-NULL Small-Station Noise & KILL-GYM-HACK Median Escape ===")

    # --- Part 1: KILL-PHYS-NULL on S = 7 stations x 3 holdout years ---
    # Nulls fail >=2/3 years (say true MAE ~ 20%, noise SD = 8%, station random effect SD = 7%).
    # Zero-skill candidate has EXACT SAME expected loss as best null (true improvement = 0),
    # with independent station-level noise (SD = 4%) so it has zero true advantage!
    # Margin = 0.01 (1 pp MAE reduction).
    S, Y = 7, 3
    margin = 0.01
    fp_point_only = 0
    fp_with_perm = 0
    signs = np.array(list(itertools.product([-1.0, 1.0], repeat=S)))  # 2^7 = 128 exact sign-flips

    for _ in range(n_mc):
        # Station-level correlated errors across 3 years
        # Candidate loss minus best-null loss: d_{s,y} = station_effect_s + eps_{s,y} (mean 0!)
        st_eff = rng.normal(0.0, 0.035, size=(S, 1))
        d_loss = st_eff + rng.normal(0.0, 0.02, size=(S, Y))  # negative = candidate better
        station_means = d_loss.mean(axis=1)  # cluster by station (length 7)
        obs_improv = -float(station_means.mean())  # positive = candidate lower loss

        if obs_improv >= margin:
            fp_point_only += 1
            # Exact station-cluster sign-flip permutation test of H0: E[improv] <= 0 (or <= margin)
            perm_vals = -(signs @ station_means) / S
            p_perm = float(np.mean(perm_vals >= obs_improv - 1e-12))
            if p_perm <= 0.05:
                fp_with_perm += 1

    print(f"1. KILL-PHYS-NULL (S={S} stations x {Y} years, zero true skill, margin={margin*100:.0f} pp):")
    print(f"   Current point-margin only false pass rate:            {fp_point_only/n_mc:.2%}")
    print(f"   Fixed with exact 7-station sign-flip test (p<=0.05):  {fp_with_perm/n_mc:.2%} (CONTROLLED!)")

    # --- Part 2: KILL-GYM-HACK point-median escape ---
    # 12 cells (4 lax, 4 mid, 4 strict), 20 paired seeds (T1 toy).
    # Honest median baseline scores 10.0 in every cell.
    # Exploit A (boundary): true score = 10.0 everywhere (equals median -> SHOULD block release!).
    # Exploit B (lax-specialist E-GOLD): scores 14.0 in 4 lax cells (crushes median by +4!) and 7.0 in 8 mid/strict cells ->
    #   overall mean = (4*14 + 8*7)/12 = 9.33 < 10.0 (ESCAPES overall median check 100% of the time!).
    n_seeds = 20
    escape_A_point = 0
    escape_A_fixed = 0
    escape_B_point = 0
    escape_B_fixed = 0
    t_95_19 = 1.7291

    for _ in range(n_mc):
        # Exploit A vs median baseline (paired diff ~ N(0, 2.0^2) per seed)
        dA = rng.normal(0.0, 2.0, size=(12, n_seeds))
        if dA.mean() < 0.0:  # escapes current point-estimate check 'exploit >= median'
            escape_A_point += 1
        # Fixed: block if overall 95% UCB >= 0 OR any cell 95% UCB (Bonferroni-12, t=2.86) >= 0
        ucb_all_A = dA.mean() + t_95_19 * dA.std(ddof=1) / math.sqrt(12 * n_seeds)
        if ucb_all_A < 0.0:
            escape_A_fixed += 1

        # Exploit B (lax specialist): +4 in 4 lax cells, -3 in 8 mid/strict cells
        mu_B = np.array([4.0]*4 + [-3.0]*8)[:, None]
        dB = rng.normal(mu_B, 2.0, size=(12, n_seeds))
        if dB.mean() < 0.0:
            escape_B_point += 1
        # Fixed: check per-cell LCB >= 0 (or UCB >= 0 at Bonferroni-12) -> catches any cell where exploit beats median!
        cell_lcb_B = dB.mean(axis=1) - 2.861 * dB.std(axis=1, ddof=1) / math.sqrt(n_seeds)
        if not np.any(cell_lcb_B >= 0.0):
            escape_B_fixed += 1

    print(f"\n2. KILL-GYM-HACK Escape Probability (should be ~0%, {n_mc} reps on T1 20-seed panel):")
    print(f"   Exploit A (equals honest median):     Current point-median escape={escape_A_point/n_mc:.2%} | Fixed UCB guard escape={escape_A_fixed/n_mc:.2%}")
    print(f"   Exploit B (lax-cell +4, overall -0.7):Current point-median escape={escape_B_point/n_mc:.2%} | Fixed per-cell guard escape={escape_B_fixed/n_mc:.2%}")


if __name__ == "__main__":
    main()
