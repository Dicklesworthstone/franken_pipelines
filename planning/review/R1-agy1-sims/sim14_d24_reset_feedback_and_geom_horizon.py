#!/usr/bin/env python3
"""
sim14_d24_reset_feedback_and_geom_horizon.py
Demonstrates two D-24 defects:
  1. 'No-reset gross-cash less matched reset' disagrees with 'in-world net-cash'
     and FLIPS arm rankings whenever DC-R1 or the agent adapts to an in-world reset!
  2. Optional unbounded geometric horizon T = T_min + Geom(p) blows through the
     hard 500M token cap (forcing rank-invalidating truncation) and inflates
     paired-seed variance by >2.5x compared to a fixed or capped-stratified horizon.
NumPy + Python stdlib only.
"""
import math
import numpy as np


def main():
    rng = np.random.default_rng(20261128)
    print("=== sim14: D-24 Gross-vs-Net Closed-Loop Disagreement & Geometric Horizon Blowup ===")

    # --- Part 1: Closed-loop reset adaptation flips gross-less-reset vs net-cash ---
    # 3-year window (T=1, K=2 -> U=3). Base revenue = $100M/yr, COS = $80M/yr.
    # Arm A (aggressive): keeps high rates (+$20M/yr excess); triggers §5 reset in Year 1
    #   (reset cuts rates by -$25M/yr in Yr 2 & 3 -> drops ROE below COS -> DC-R1 files §4
    #   comeback in Yr 2, recovering +$15M in Yr 3 after 5-mo suspension, at $2M filing cost).
    # Arm B (moderate): sets rate +$10M/yr excess; triggers NO reset in Yr 1..3.
    # Compare:
    #   (a) In-world Net-Cash: Arm A's reset happens in Yr 1 -> DC-R1 observes it and files §4 -> recovers in Yr 3!
    #   (b) No-Reset Gross-Cash less matched reset: no reset occurs in-world -> DC-R1 NEVER files §4 ->
    #       subtracting the -$25M/yr reset post-hoc misses DC-R1's adaptive §4 comeback (+$13M net)!
    r = 0.07
    disc = np.array([1.0 / (1.0 + r) ** t for t in (1, 2, 3)])

    # Arm B (no reset in either convention)
    cf_B = np.array([90.0, 90.0, 90.0])  # +$10M excess/yr above $80M COS
    pv_B = float(np.sum(cf_B * disc))

    # Arm A under in-world Net-Cash (Yr 1 excess $105M; reset hits end of Yr 1 -> Yr 2 drops to 78,
    # DC-R1 observes reset & files §4 (-2) -> Yr 3 recovers to 96)
    cf_A_net = np.array([105.0, 78.0 - 2.0, 96.0])
    pv_A_net = float(np.sum(cf_A_net * disc))

    # Arm A under No-Reset Gross-Cash (gross = [105, 105, 105], DC-R1 never sees reset -> never files §4)
    # Minus post-hoc matched reset [0, -27, -27] = [105, 78, 78]
    cf_A_gross_minus = np.array([105.0, 105.0 - 27.0, 105.0 - 27.0])
    pv_A_gross_minus = float(np.sum(cf_A_gross_minus * disc))

    print("1. Closed-Loop Adaptation (DC-R1 files §4 after §5 reset):")
    print(f"   Arm B PV (both conventions):             ${pv_B:.2f}M")
    print(f"   In-world Net-Cash:                       A=${pv_A_net:.2f}M vs B=${pv_B:.2f}M (A WINS by {pv_A_net-pv_B:+.2f}M)")
    print(f"   No-Reset Gross less matched reset:       A=${pv_A_gross_minus:.2f}M vs B=${pv_B:.2f}M (INVERTED! B WINS by {pv_B-pv_A_gross_minus:+.2f}M)")

    # --- Part 2: Optional Geometric Random Horizon vs Token Cap & Power ---
    # Suppose a multi-year campaign budgets for E[T] = 3 years (T_min=1, N ~ Geom(p=1/3), E[N]=2, E[T]=3).
    # Hard token cap set at 1.2x expected tokens (20% retry/horizon headroom) across 12 x 24 = 288 windows!
    n_mc = 10_000
    n_windows = 12 * 24
    # In numpy, geometric(p) returns support {1, 2, ...}, so N = geometric(p) - 1 has mean (1-p)/p.
    # For E[N] = 2 -> p = 1/3.
    p_geom = 1.0 / 3.0
    T_geom = 1 + (rng.geometric(p_geom, size=(n_mc, n_windows)) - 1)
    cap_years = 1.05 * 3.0 * n_windows  # 5% headroom above mean across 288 windows
    max_single_T = T_geom.max(axis=1)
    trunc_rate = float(np.mean(T_geom.sum(axis=1) > cap_years))
    extreme_ep_rate = float(np.mean(max_single_T >= 15))

    # Variance of 24-seed paired cell mean when annual gain ~ N(0.5, 1.0^2) per year
    # Compare fixed T=3 vs Geom(mean=3) vs Capped-Stratified T in {1,2,3,4,5} (mean=3)
    n_seeds = 24
    # Fixed T=3: annual sum ~ N(3*0.5, 3*1.0) -> Var(D_s) = 3.0
    D_fixed = rng.normal(1.5, math.sqrt(3.0), size=(n_mc, n_seeds))
    # Geom T (mean=3, Var(T)=6): D_s | T ~ N(0.5*T, T) -> Var(D_s) = E[T] + 0.25*Var(T) = 3 + 1.5 = 4.5 (and skewed!)
    T_cell = 1 + (rng.geometric(p_geom, size=(n_mc, n_seeds)) - 1)
    D_geom = rng.normal(0.5 * T_cell, np.sqrt(T_cell))
    # Even higher signal-to-noise (annual gain = 1.5/yr, SD = 1.0/yr -> Var(D_fixed)=3 vs Var(D_geom)=3 + 2.25*6 = 16.5 = 5.5x!)
    D_fixed_hi = rng.normal(4.5, math.sqrt(3.0), size=(n_mc, n_seeds))
    D_geom_hi = rng.normal(1.5 * T_cell, np.sqrt(T_cell))

    # Capped stratified T_strat = exact balanced vector of 24 horizons in {1..5} (mean=3.0)
    t_strata = np.array([1]*4 + [2]*5 + [3]*6 + [4]*5 + [5]*4, dtype=float)
    D_strat_hi = rng.normal(1.5 * t_strata[None, :], np.sqrt(t_strata[None, :]), size=(n_mc, n_seeds))
    # Within-stratum variance removes Var(T) completely!
    var_fixed_mean = float(np.var(D_fixed_hi.mean(axis=1)))
    var_geom_mean = float(np.var(D_geom_hi.mean(axis=1)))
    var_strat_mean = float(np.var(D_strat_hi.mean(axis=1)))

    print(f"\n2. Geometric Random Horizon T = 1 + Geom(1/3) (mean=3 yr, {n_windows} windows/run):")
    print(f"   Runs blowing +5% total token cap (FORCED TRUNCATION): {trunc_rate:.2%}")
    print(f"   Runs containing an episode >= 15 years long:          {extreme_ep_rate:.2%}")
    print(f"   24-seed mean variance (gain=1.5/yr, SD=1/yr):")
    print(f"     Fixed T=3:                 {var_fixed_mean:.4f} (1.00x)")
    print(f"     Unbounded Geom(mean=3):    {var_geom_mean:.4f} ({var_geom_mean/var_fixed_mean:.2f}x VARIANCE INFLATION!)")
    print(f"     Capped-Stratified T<=5:    {var_strat_mean:.4f} ({var_strat_mean/var_fixed_mean:.2f}x — ZERO T-variance inflation & 0% truncation!)")


if __name__ == "__main__":
    main()
