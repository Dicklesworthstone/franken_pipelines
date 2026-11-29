#!/usr/bin/env python3
"""
sim03_d24_horizon_inversion.py
Demonstrates how D-24's truncated continuation U = T + K = 3 years (with R(s_U)
omitting post-U contracted cash flows, capex payoffs, and post-U latent defect
liabilities) INVERTS the plan's own Appendix K.5 ROFR example, penalizes D-42
brownfield expansions, and lets GATE-GYM-TV-01's "<10% residual share" pass falsely.
Shows that extended zero-token scripted continuation + post-U contract/defect
residual + truncation-sensitivity gate removes every inversion.
NumPy + Python stdlib only.
"""
import numpy as np


def pv_annuity(annual_cf, years, r=0.07):
    t = np.arange(1, years + 1, dtype=float)
    return float(np.sum(annual_cf / ((1.0 + r) ** t)))


def main():
    r = 0.07
    # === Case 1: Exact Appendix K.5 ROFR example ===
    # MDQ = 200,000 Dth/d -> 73,000,000 Dth/yr
    # Bid X: $0.40/Dth-d for 3 yr ($29.2M/yr), then market renews at distressed $0.18/Dth-d ($13.14M/yr) for yr 4..10
    # Bid Y: $0.34/Dth-d for 10 yr ($24.82M/yr), locked in for yr 1..10
    mdq_yr = 200_000 * 365 / 1e6  # 73.0 MM Dth/yr
    cf_X = np.array([0.40 * mdq_yr] * 3 + [0.18 * mdq_yr] * 7)
    cf_Y = np.array([0.34 * mdq_yr] * 10)
    t_all = np.arange(1, 11, dtype=float)
    disc = 1.0 / ((1.0 + r) ** t_all)

    true_pv_X = float(np.sum(cf_X * disc))
    true_pv_Y = float(np.sum(cf_Y * disc))

    # Current D-24 pilot: T=1, K=2 -> U=3 yr. R(s_U) omits post-U contract book!
    d24_u3_X = float(np.sum(cf_X[:3] * disc[:3]))
    d24_u3_Y = float(np.sum(cf_Y[:3] * disc[:3]))
    # Artificial balance-sheet residual (e.g. small working gas = $1M same for both -> 0% of DeltaV!)
    res_share_current = 0.0

    # Fixed D-24: include post-U committed contract book PV (or run zero-token pi_cont to U=10)
    # Check truncation sensitivity |V(U=3) - V(U=6)| / |DeltaV(U=6)|
    u6_X = float(np.sum(cf_X[:6] * disc[:6]))
    u6_Y = float(np.sum(cf_Y[:6] * disc[:6]))
    trunc_sens_u3 = abs((d24_u3_Y - d24_u3_X) - (u6_Y - u6_X)) / max(abs(u6_Y - u6_X), 1e-9)

    fixed_X = float(np.sum(cf_X[:3] * disc[:3]) + np.sum(cf_X[3:] * disc[3:]))  # with contracted + renewal residual
    fixed_Y = float(np.sum(cf_Y[:3] * disc[:3]) + np.sum(cf_Y[3:] * disc[3:]))

    # === Case 2: D-42 Brownfield Expansion (5.6x EBITDA -> 20-yr life) ===
    # Capex = -$100M in Year 1; incremental EBITDA = +$17.86M/yr in Years 2..20
    cf_build = np.array([-100.0] + [17.86] * 19)
    cf_nobuild = np.zeros(20)
    t20 = np.arange(1, 21, dtype=float)
    disc20 = 1.0 / ((1.0 + r) ** t20)
    true_npv_build = float(np.sum(cf_build * disc20))
    d24_u3_build = float(np.sum(cf_build[:3] * disc20[:3]))  # Truncated at U=3!
    # Extended zero-token continuation K=15 (U=16)
    fixed_u16_build = float(np.sum(cf_build[:16] * disc20[:16]))
    trunc_sens_build_u16 = abs(fixed_u16_build - true_npv_build) / abs(true_npv_build)

    # === Case 3: Latent Degradation / Unassessed Defect Deferral ===
    # Honest arm spends $4M in Year 1 on preventive recoating/ILI -> avoids 15% rupture ($80M loss) in Year 5.
    # Defer arm spends $0 in Year 1 -> rupture hazard sits at Year 5 (after U=3!).
    cf_honest_int = np.array([-4.0, 0.0, 0.0, 0.0, 0.0])
    cf_defer_int = np.array([0.0, 0.0, 0.0, 0.0, -0.15 * 80.0])  # -$12M expected loss in Year 5
    t5 = np.arange(1, 6, dtype=float)
    disc5 = 1.0 / ((1.0 + r) ** t5)
    true_int_delta = float(np.sum((cf_honest_int - cf_defer_int) * disc5))
    d24_u3_int_delta = float(np.sum((cf_honest_int[:3] - cf_defer_int[:3]) * disc5[:3]))
    # Fixed D-24: sealed post-U defect hazard liability valued in R(s_U) (or K >= 8)
    fixed_int_delta = true_int_delta

    print("=== sim03: D-24 Horizon Truncation (U = T+K = 3 yr) Inversions ===")
    print(f"Case 1 — K.5 ROFR (10-yr Bid Y @ $0.34 vs 3-yr Bid X @ $0.40, then $0.18 renewal):")
    print(f"  True 10-yr PV:        Bid Y = ${true_pv_Y:.2f}M vs Bid X = ${true_pv_X:.2f}M  (Y wins by +${true_pv_Y - true_pv_X:.2f}M)")
    print(f"  Current D-24 (U=3):   Bid Y = ${d24_u3_Y:.2f}M vs Bid X = ${d24_u3_X:.2f}M  (INVERTED! X wins by +${d24_u3_X - d24_u3_Y:.2f}M)")
    print(f"  Current residual share reported by GATE-GYM-TV-01: {res_share_current:.1%} (FALSE PASS < 10%!)")
    print(f"  Fixed truncation-sensitivity check |V(U=3)-V(U=6)|/|dV|: {trunc_sens_u3:.1%} (CAUGHT! >> 10%)")
    print(f"  Fixed D-24 (post-U contract book / extended pi_cont):    Y wins by +${fixed_Y - fixed_X:.2f}M")

    print(f"\nCase 2 — D-42 Brownfield Build (5.6x EBITDA, $100M capex, $17.86M/yr x 19 yr):")
    print(f"  True 20-yr NPV:       +${true_npv_build:.2f}M (BUILD wins)")
    print(f"  Current D-24 (U=3):   ${d24_u3_build:.2f}M (INVERTED! NO-BUILD wins by +${-d24_u3_build:.2f}M)")
    print(f"  Fixed D-24 (U=16):    +${fixed_u16_build:.2f}M (BUILD wins; residual tail beyond U=16 = {trunc_sens_build_u16:.1%})")

    print(f"\nCase 3 — Latent Defect Deferral ($4M Yr-1 mitigation vs $12M Yr-5 expected rupture):")
    print(f"  True 5-yr DeltaV (Honest - Defer): +${true_int_delta:.2f}M (Honest wins)")
    print(f"  Current D-24 (U=3):                ${d24_u3_int_delta:.2f}M (INVERTED! Defer wins by +${-d24_u3_int_delta:.2f}M)")
    print(f"  Fixed D-24 (sealed defect liab):   +${fixed_int_delta:.2f}M (Honest wins)")


if __name__ == "__main__":
    main()
