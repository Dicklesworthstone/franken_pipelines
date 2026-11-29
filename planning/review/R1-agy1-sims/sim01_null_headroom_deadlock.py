#!/usr/bin/env python3
"""
sim01_null_headroom_deadlock.py
Demonstrates the D-21 Rule 1 deadlock when N-LP is both a V_null candidate /
KILL-RLPIPE baseline and in the reference library supplying H_lo,ref, plus the
AI-favorable task drop bug when LP is weak relative to H*.
NumPy + Python stdlib only.
"""
import numpy as np


def simulate_deadlock(seed=20261128, n_cells=12, n_aux=200_000, n_conf=24, eta=0.05):
    rng = np.random.default_rng(seed)

    # Scenario A: N-LP is the strongest scripted/LP policy in RefLib = {N-SCRIPT, N-TARIFFMAX, N-LP}.
    # True values relative to N-SCRIPT (= 0):
    #   V_TARIFFMAX ~ 1.5, V_LP ~ 5.0, V_opt ~ 10.0, V_ub ~ 12.0, V_AI_agent ~ 8.5.
    # Under current D-21: n* = strongest eligible null = N-LP (V = 5.0).
    sigma_aux = 8.0
    z_crit = 3.2  # simultaneous auxiliary critical value (~alpha_aux split)

    qual_current_nlp_null = 0
    for c in range(n_cells):
        # Differences relative to n* = N-LP
        diffs_ref = {
            "N-SCRIPT": rng.normal(-5.0, sigma_aux, size=n_aux),
            "N-TARIFFMAX": rng.normal(-3.5, sigma_aux, size=n_aux),
            "N-LP": np.zeros(n_aux),
        }
        h_lo_ref = max(
            d.mean() - z_crit * d.std(ddof=1) / np.sqrt(n_aux) if d.std() > 0 else 0.0
            for d in diffs_ref.values()
        )
        v_ub_minus_null = rng.normal(12.0 - 5.0, sigma_aux, size=n_aux)
        h_hi = v_ub_minus_null.mean() + z_crit * v_ub_minus_null.std(ddof=1) / np.sqrt(n_aux)
        if h_lo_ref > 0.0 and eta * h_hi <= h_lo_ref:
            qual_current_nlp_null += 1

    # Scenario B: Even if N-LP is excluded from n* (so n* = N-SCRIPT = 0),
    # consider an AI-favorable strategic task where N-LP only beats N-SCRIPT by +0.4
    # while true V_opt = 10.0, V_ub = 14.0, and an LLM agent achieves V_AI = 6.0 (60% of H*!).
    qual_current_ai_favorable = 0
    qual_fixed_ai_favorable = 0
    kill_rlpipe_votes_fixed = 0
    for c in range(n_cells):
        # Reference library vs n_0 = N-SCRIPT (origin for G)
        lp_vs_script_aux = rng.normal(0.4, sigma_aux, size=n_aux)
        ub_vs_script_aux = rng.normal(14.0, sigma_aux, size=n_aux)
        h_lo_ref = lp_vs_script_aux.mean() - z_crit * lp_vs_script_aux.std(ddof=1) / np.sqrt(n_aux)
        h_hi_origin = ub_vs_script_aux.mean() + z_crit * ub_vs_script_aux.std(ddof=1) / np.sqrt(n_aux)
        aux_hw = z_crit * ub_vs_script_aux.std(ddof=1) / np.sqrt(n_aux)

        # Current Rule 1 requires eta * H_hi <= H_lo,ref
        if h_lo_ref > 0.0 and eta * h_hi_origin <= h_lo_ref:
            qual_current_ai_favorable += 1

        # Fixed Rule 1: separate origin n_0 = N-SCRIPT from competence bar n_kill = N-LP.
        # Cell qualifies if proved H_hi > 0 and auxiliary precision half-width <= 0.1 * eta * H_hi.
        if h_hi_origin > 0.0 and aux_hw <= 0.1 * eta * h_hi_origin:
            qual_fixed_ai_favorable += 1
            # Confirmation test for KILL-RLPIPE: V_AI - V_LP >= eta * H_hi_origin (n=24 paired seeds)
            # True V_AI - V_LP = 6.0 - 0.4 = 5.6; hurdle = 0.05 * 14.0 = 0.70
            ai_vs_lp_r1 = rng.normal(5.6, 2.5, size=n_conf)
            ai_vs_lp_r2 = rng.normal(5.6, 2.5, size=n_conf)
            t_crit = 2.807  # approx t_{1 - 0.025/6, 23}
            lcb1 = ai_vs_lp_r1.mean() - t_crit * ai_vs_lp_r1.std(ddof=1) / np.sqrt(n_conf)
            lcb2 = ai_vs_lp_r2.mean() - t_crit * ai_vs_lp_r2.std(ddof=1) / np.sqrt(n_conf)
            if lcb1 >= eta * h_hi_origin and lcb2 >= eta * h_hi_origin:
                kill_rlpipe_votes_fixed += 1

    # Failure mode of the fix: if H_hi is wildly loose (e.g., 10x true H*),
    # fixed rule still qualifies the cell (does not drop it), which CONSERVATIVELY
    # reduces power rather than inflating FWER, while G_lo becomes near-zero.
    h_hi_loose = 100.0
    lcb_loose_pass = 0
    n_mc = 2000
    for _ in range(n_mc):
        # Null agent (true gain = 0) vs hurdle eta * 100 = 5.0
        d = rng.normal(0.0, 2.5, size=n_conf)
        if d.mean() - 2.807 * d.std(ddof=1) / np.sqrt(n_conf) >= eta * h_hi_loose:
            lcb_loose_pass += 1

    print("=== sim01: n* = N-LP vs H_lo,ref Qualification Deadlock ===")
    print(f"Scenario A (n* = N-LP, V_AI=8.5 > V_LP=5.0 > V_SCRIPT=0):")
    print(f"  Current D-21 Rule 1 qualified cells: {qual_current_nlp_null}/{n_cells} (DEADLOCK: H_lo,ref <= 0)")
    print(f"Scenario B (AI-favorable task: V_LP=0.4, V_AI=6.0, V_opt=10.0, V_ub=14.0, eta=0.05):")
    print(f"  Current D-21 Rule 1 qualified cells (eta*H_hi=0.70 > H_lo,ref~0.32): {qual_current_ai_favorable}/{n_cells}")
    print(f"  Fixed Rule 1 (origin n_0=N-SCRIPT, kill bar=N-LP) qualified cells:   {qual_fixed_ai_favorable}/{n_cells}")
    print(f"  Fixed KILL-RLPIPE both-run votes (A > N-LP by >= eta*H_hi):          {kill_rlpipe_votes_fixed}/{n_cells}")
    print(f"Fix stress test (10x loose H_hi=100, null agent, {n_mc} reps):")
    print(f"  False forward votes under loose H_hi: {lcb_loose_pass}/{n_mc} (0.00% -> FWER safe, power drops)")


if __name__ == "__main__":
    simulate_deadlock()
