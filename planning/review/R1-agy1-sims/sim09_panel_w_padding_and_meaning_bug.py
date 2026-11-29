#!/usr/bin/env python3
"""
sim09_panel_w_padding_and_meaning_bug.py
Demonstrates three Panel W & KILL-GYM-MEANING flaws:
  1. Deterministic-arm padding on shared exogenous seeds:
     - K.6 4-arm order (N-LP, A, B, null): the ONLY 2 stochastic LLMs swap completely, yet W_reseed = 0.90 PASSES!
     - T1 8-arm toy (5 deterministic + 3 LLM): all 3 LLMs completely reverse (6,7,8 -> 8,7,6), yet W_reseed = 0.9524 PASSES!
  2. Large-k scale distortion: at k=10, #1 swapping with #5 still gives W = 0.903 >= 0.90!
  3. §52.3 KILL-GYM-MEANING boolean bug: 'Not (W_mem < 0.6 while W_reseed >= 0.9)'
     PASSES a pure-noise gym (W_mem = 0.2, W_reseed = 0.4)!
  4. Neutral-cell fragility at k=4: two statistically indistinguishable neutral pairs
     flip by pure noise in 1/12 cells and block an order whose 6 implied pairs all passed.
NumPy + Python stdlib only.
"""
import numpy as np


def kendall_w(rank_lists):
    """Tie-corrected Kendall's W for m lists of k arms (shape m x k, values 1..k)."""
    R = np.asarray(rank_lists, dtype=float)
    m, k = R.shape
    R_sum = R.sum(axis=0)
    mean_r = m * (k + 1.0) / 2.0
    S = float(np.sum((R_sum - mean_r) ** 2))
    T_sum = 0.0
    for i in range(m):
        _, counts = np.unique(R[i], return_counts=True)
        T_sum += float(np.sum(counts ** 3 - counts))
    denom = m * m * (k ** 3 - k) - m * T_sum
    if m < 2 or denom <= 0.0:
        return np.nan
    return 12.0 * S / denom


def main():
    rng = np.random.default_rng(20261128)
    print("=== sim09: Panel W Deterministic Padding, k-Scale Distortion & KILL-GYM-MEANING Bug ===")

    # 1a. K.6 4-arm order (N-LP, A, B, null): A and B completely swap between Run 1 & Run 2
    w_k6_all = kendall_w([[1, 2, 3, 4], [1, 3, 2, 4]])
    w_k6_stoch = kendall_w([[1, 2], [2, 1]])  # stochastic LLMs alone: total reversal!
    print(f"1a. K.6 4-arm order (2 det + 2 LLM), LLMs completely swap:")
    print(f"    Current W_reseed (all 4 arms) = {w_k6_all:.4f} >= 0.90 (PASSES!)")
    print(f"    Stochastic-only W (A, B)      = {w_k6_stoch:.4f} (CAUGHT: total reversal!)")

    # 1b. T1 8-arm toy (5 deterministic + 3 LLM): all 3 LLMs completely reverse (6,7,8 -> 8,7,6)
    w_t1_all = kendall_w([[1, 2, 3, 4, 5, 6, 7, 8], [1, 2, 3, 4, 5, 8, 7, 6]])
    w_t1_llm = kendall_w([[1, 2, 3], [3, 2, 1]])
    print(f"1b. T1 8-arm toy (5 det + 3 LLM), 3 LLMs completely reverse (6,7,8 -> 8,7,6):")
    print(f"    Current W_reseed (all 8 arms) = {w_t1_all:.4f} >= 0.90 (PASSES!)")
    print(f"    Stochastic-only W (3 LLMs)    = {w_t1_llm:.4f} (CAUGHT: total reversal!)")

    # 2. Large-k distortion: k=10, rank #1 drops to rank #5 (and #5 rises to #1)!
    w_k10 = kendall_w([[1, 2, 3, 4, 5, 6, 7, 8, 9, 10], [5, 2, 3, 4, 1, 6, 7, 8, 9, 10]])
    print(f"2.  Large-k (k=10): #1 swaps with #5 -> W_reseed = {w_k10:.4f} >= 0.90 (PASSES despite #1->#5 flip!)")

    # 3. §52.3 KILL-GYM-MEANING boolean bug on a pure-noise gym
    # Pure white-noise payoffs across 12 members x 8 arms x 20 seeds (zero signal!)
    n_mc = 2000
    pass_s52_bug = 0
    pass_fixed = 0
    for _ in range(n_mc):
        # Independent white noise in Run 1 and Run 2 (independent exo seeds)
        scores_r1 = rng.standard_normal((12, 8))
        scores_r2 = rng.standard_normal((12, 8))
        ranks_r1 = np.argsort(np.argsort(-scores_r1, axis=1), axis=1) + 1
        ranks_r2 = np.argsort(np.argsort(-scores_r2, axis=1), axis=1) + 1
        w_mem = kendall_w(ranks_r1)
        w_res = float(np.mean([kendall_w([ranks_r1[m], ranks_r2[m]]) for m in range(12)]))
        # §52.3 literal pass rule: Not (W_mem < 0.6 while W_reseed >= 0.9)
        if not (w_mem < 0.6 and w_res >= 0.9):
            pass_s52_bug += 1
        # Fixed rule: MUST satisfy W_mem >= 0.6 AND W_reseed >= 0.9
        if w_mem >= 0.6 and w_res >= 0.9:
            pass_fixed += 1
    print(f"3.  Pure-noise gym (zero signal, {n_mc} reps):")
    print(f"    §52.3 literal pass rule 'Not(W_mem<0.6 & W_res>=0.9)': PASSES {pass_s52_bug/n_mc:.2%} (BROKEN!)")
    print(f"    Fixed pass rule 'W_mem>=0.6 AND W_res>=0.9':           PASSES {pass_fixed/n_mc:.2%} (FIXED!)")

    # 4. Neutral-cell fragility at k=4:
    # 10 cells have strong clear separation (1 > 2 > 3 > 4 -> all 6 implied pairs pass Rule 3!).
    # 2 cells are hard neutral cells where (1,2) tie and (3,4) tie in true mean.
    # Current D-21 requires W_reseed >= 0.9 in EVERY locked qualified cell -> fails if BOTH tied pairs
    # swap in EITHER of the 2 neutral cells!
    block_count = 0
    for _ in range(n_mc):
        blocked = False
        for _cell in range(2):
            # In Run 1 and Run 2, pairs (1,2) and (3,4) have independent coin-flip order
            s1 = [10 + rng.normal(0, 1), 10 + rng.normal(0, 1), 0 + rng.normal(0, 1), 0 + rng.normal(0, 1)]
            s2 = [10 + rng.normal(0, 1), 10 + rng.normal(0, 1), 0 + rng.normal(0, 1), 0 + rng.normal(0, 1)]
            r1 = np.argsort(np.argsort(-np.array(s1))) + 1
            r2 = np.argsort(np.argsort(-np.array(s2))) + 1
            if kendall_w([r1, r2]) < 0.9 - 1e-12:
                blocked = True
        if blocked:
            block_count += 1
    print(f"4.  Neutral-cell fragility at k=4 (10 strong cells + 2 tied-pair neutral cells):")
    print(f"    Valid 4-arm order blocked by pure noise in neutral cells: {block_count/n_mc:.2%} (exact=43.75%)")


if __name__ == "__main__":
    main()
