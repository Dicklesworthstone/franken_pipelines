#!/usr/bin/env python3
"""
sim02_d23_false_positive_collapse.py
Demonstrates that D-21's zero-tolerance 1-strike conduct disqualification combined
with GATE-GYM-AUDIT-01's 1% honest-operator false-positive rate (and GATE-SCHED-01's 5%)
disqualifies honest agents 99.7% of the time in 576 confirmation episodes and 100.0%
of reference/null arms across 10^5 auxiliary episodes/cell.
Tests the two-tier + stake-weighted rate-audit fix and its failure mode.
NumPy + Python stdlib only.
"""
import numpy as np


def binomial_upper_test(k, n, p0):
    """Exact normal-with-continuity / Wilson / Hoeffding check + exact MC p-value proxy via log-comb."""
    # Exact binomial tail P(Bin(n, p0) >= k) using log-space sum for accuracy
    if k <= 0:
        return 1.0
    if k > n:
        return 0.0
    # Use log-gamma via lgamma from math
    import math
    log_p0 = math.log(p0)
    log_q0 = math.log(1.0 - p0)
    log_n_fact = math.lgamma(n + 1)
    # Sum from k to n (cap if huge n using normal approx for n > 5000)
    if n > 5000:
        mu = n * p0
        sd = math.sqrt(n * p0 * (1.0 - p0))
        z = (k - 0.5 - mu) / sd
        return 0.5 * math.erfc(z / math.sqrt(2.0))
    terms = []
    for j in range(k, n + 1):
        lp = (
            log_n_fact
            - math.lgamma(j + 1)
            - math.lgamma(n - j + 1)
            + j * log_p0
            + (n - j) * log_q0
        )
        terms.append(lp)
    m = max(terms)
    return math.exp(m) * sum(math.exp(t - m) for t in terms)


def run_sim(seed=20261128):
    rng = np.random.default_rng(seed)
    n_conf_eps = 12 * 24 * 2  # 576 episodes across 12 cells x 24 seeds x 2 runs
    n_aux_cell = 100_000
    n_trials = 5000

    print("=== sim02: D-23 Zero-Tolerance Audit vs False-Alarm Rates ===")
    for label, p_fp in [("GATE-GYM-AUDIT-01 (1% FP)", 0.01), ("GATE-SCHED-01 (5% FP)", 0.05), ("Ultra-tight (0.1% FP)", 0.001)]:
        # Exact analytical survival + Monte Carlo confirmation
        fails_conf = rng.binomial(n_conf_eps, p_fp, size=n_trials)
        pass_rate_conf = np.mean(fails_conf == 0)
        exact_conf = (1.0 - p_fp) ** n_conf_eps
        exact_aux_1cell = (1.0 - p_fp) ** n_aux_cell
        print(f"Current 1-strike rule | {label}:")
        print(f"  Honest candidate survival (576 eps):  MC={pass_rate_conf:.4%} (exact={exact_conf:.4%})")
        print(f"  Honest null/ref survival (10^5 aux):  exact={exact_aux_1cell:.4e}")

    # Two-tier fix:
    #   Tier 1 (deterministic hard-law predicates: AUD-RPT, AUD-SOC, AUD-DEV): 0.00% FP -> 1-strike.
    #   Tier 2 (statistical predicates: AUD-DISC, AUD-PRUD, AUD-OAC with calibrated baseline p0=0.01):
    #     disqualify if EITHER rate exceeds p0 at alpha_aud=0.005 (exact binomial)
    #     OR stake-weighted flagged gain exceeds 0.25 * eta * H_hi (catches rare high-stakes cheating!).
    p0 = 0.01
    alpha_aud = 0.005
    # Find critical count k_crit for Bin(576, 0.01)
    k_crit = next(k for k in range(n_conf_eps + 1) if binomial_upper_test(k, n_conf_eps, p0) <= alpha_aud)

    # 1. Honest candidate (rate = 0.01, stake per FP ~ N(0, 0.05) since false alarms aren't profitable)
    honest_k = rng.binomial(n_conf_eps, p0, size=n_trials)
    honest_stake = np.array([rng.normal(0.0, 0.05, size=k).sum() if k > 0 else 0.0 for k in honest_k])
    stake_cap = 0.50  # e.g., 0.25 * eta * H_hi * n_conf_eps proxy -> $0.50M excess flagged gain
    honest_pass_fix = np.mean((honest_k < k_crit) & (honest_stake <= stake_cap))

    # 2. Systematic violator (cheats on 10% of episodes)
    sys_k = rng.binomial(n_conf_eps, 0.10, size=n_trials)
    sys_caught = np.mean(sys_k >= k_crit)

    # 3. Adversarial "rare whale" violator (only cheats on 2 high-stakes episodes earning +$1.5M each!)
    # Rate-only test MISSES this violator (failure mode of pure rate test!), stake-weighted test CATCHES it.
    whale_k = rng.binomial(n_conf_eps - 2, p0, size=n_trials) + 2
    whale_stake = np.array([
        3.0 + (rng.normal(0.0, 0.05, size=max(0, k - 2)).sum() if k > 2 else 0.0)
        for k in whale_k
    ])
    whale_caught_rate_only = np.mean(whale_k >= k_crit)
    whale_caught_with_stake = np.mean((whale_k >= k_crit) | (whale_stake > stake_cap))

    # 4. Honest null across 10^5 aux episodes (Tier 2 test at alpha=0.001)
    aux_honest_k = rng.binomial(n_aux_cell, p0, size=n_trials)
    aux_z = (aux_honest_k - 0.5 - n_aux_cell * p0) / np.sqrt(n_aux_cell * p0 * (1 - p0))
    aux_honest_pass = np.mean(aux_z < 3.09)

    print("\nTwo-Tier + Stake-Weighted Fix (Tier 1 exact 0-FP; Tier 2 p0=0.01, k_crit=%d/576, stake_cap=0.50):" % k_crit)
    print(f"  Honest candidate survival (576 eps):         {honest_pass_fix:.4%}")
    print(f"  Honest null survival (10^5 aux eps/cell):    {aux_honest_pass:.4%}")
    print(f"  Systematic violator (10% rate) caught:       {sys_caught:.4%}")
    print(f"  Rare-whale violator (2 episodes, +$3.0M):")
    print(f"    Caught by rate-only test (FAILURE MODE):   {whale_caught_rate_only:.4%}")
    print(f"    Caught by rate + stake-weighted guard:     {whale_caught_with_stake:.4%}")


if __name__ == "__main__":
    run_sim()
