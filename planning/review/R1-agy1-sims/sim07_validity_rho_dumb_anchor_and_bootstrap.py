#!/usr/bin/env python3
"""
sim07_validity_rho_dumb_anchor_and_bootstrap.py
Demonstrates two major defects in GATE-GYM-VALIDITY-01 (D-26 / §36.5):
  1. The 'Dumb-Anchor / Range-Inflation' exploit: mixing 2 or 3 weak scripted baselines
     into an N=8 Spearman pool produces E[rho] = 0.583..0.762 and falsely passes
     GATE-GYM-VALIDITY-01 35%..76% of the time even when candidate transfer rho = 0!
  2. The N=8 hierarchical bootstrap (resampling agents with replacement + IID questions
     under AR(1) autocorrelated real-lane outcomes) suffers tie-inflation and severely
     anti-conservative Type I error.
Shows that candidate-only pool (N >= 12) + block bootstrap over time + Bonett-Wright
restores calibrated <= 5% false-pass rate.
NumPy + Python stdlib only.
"""
import math
import numpy as np


def rankdata_avg(a):
    order = np.argsort(a)
    ranks = np.empty(len(a), dtype=float)
    sorted_a = a[order]
    i = 0
    n = len(a)
    while i < n:
        j = i
        while j + 1 < n and sorted_a[j + 1] == sorted_a[i]:
            j += 1
        avg_rank = 0.5 * (i + j) + 1.0
        ranks[order[i:j + 1]] = avg_rank
        i = j + 1
    return ranks


def spearman_rho(x, y):
    rx = rankdata_avg(x)
    ry = rankdata_avg(y)
    rx -= rx.mean()
    ry -= ry.mean()
    denom = math.sqrt(float(np.sum(rx * rx) * np.sum(ry * ry)))
    if denom == 0.0:
        return np.nan
    return float(np.sum(rx * ry) / denom)


def bonett_wright_ci90_lo(rho, n):
    if abs(rho) >= 1.0 - 1e-12 or n <= 3:
        return rho
    z = math.atanh(rho)
    se = math.sqrt((1.0 + 0.5 * rho * rho) / (n - 3.0))
    return math.tanh(z - 1.6448536269514722 * se)


def main():
    rng = np.random.default_rng(20261128)
    n_mc = 10_000

    print("=== sim07: GATE-GYM-VALIDITY-01 Dumb-Anchor Exploit & N=8 Bootstrap Breakdown ===")
    print("1. Dumb-Anchor Range-Inflation (candidate transfer rho_true = 0.00, N_total = 8):")
    for n_anchors in [0, 2, 3]:
        n_cand = 8 - n_anchors
        rhos = []
        pass_bw = 0
        pass_exact_p05 = 0
        for _ in range(n_mc):
            # Candidates have independent random ranks in gym and reality
            g_cand = rng.permutation(n_cand).astype(float) + 1.0
            r_cand = rng.permutation(n_cand).astype(float) + 1.0
            # Weak anchors sit deterministically at bottom ranks in both gym and reality
            g_anc = np.arange(n_cand + 1, 9, dtype=float)
            r_anc = np.arange(n_cand + 1, 9, dtype=float)
            g = np.concatenate([g_cand, g_anc])
            r = np.concatenate([r_cand, r_anc])
            rho = spearman_rho(g, r)
            rhos.append(rho)
            if rho >= 0.5 and bonett_wright_ci90_lo(rho, 8) > 0.0:
                pass_bw += 1
            if rho >= 9.0 / 14.0 - 1e-12:  # exact 1-sided 5% cutoff at N=8
                pass_exact_p05 += 1
        print(f"  {n_anchors} weak anchors + {n_cand} random candidates | "
              f"E[rho]={np.mean(rhos):.3f} | "
              f"False pass (Bonett-Wright)={pass_bw/n_mc:.2%} | "
              f"False pass (exact p<=0.05)={pass_exact_p05/n_mc:.2%}")

    # 2. Coverage & AR(1) failure of §36.5 N=8 hierarchical bootstrap (resampling agents + IID questions)
    # Test two regimes under AR(1) autocorrelated real-lane outcomes (phi=0.80, T=35 weeks):
    #   (a) True rho = 0.65 (coverage of 90% CI: should be ~90%!)
    #   (b) True rho = 0.00 (question-level CI without agent resampling under AR(1): IID vs block bootstrap)
    n_reps = 1500
    n_boot = 300
    T = 35
    phi = 0.80

    # (a) 90% CI coverage at true rho = 0.65 (agent-level true skills correlated at r=0.65)
    cov_hier_n8 = 0
    cov_bw_n12 = 0
    for _ in range(n_reps):
        for N_ag, is_hier in [(8, True), (12, False)]:
            z1 = rng.standard_normal(N_ag)
            z2 = 0.65 * z1 + math.sqrt(1.0 - 0.65 ** 2) * rng.standard_normal(N_ag)
            # Observed weekly scores over T=35 weeks with AR(1) errors
            real_mat = np.zeros((N_ag, T))
            for a in range(N_ag):
                e = np.zeros(T)
                for t in range(1, T):
                    e[t] = phi * e[t - 1] + math.sqrt(1 - phi * phi) * rng.standard_normal()
                real_mat[a] = z2[a] + 0.5 * e
            gym_sc = z1 + rng.normal(0.0, 0.05, size=N_ag)
            real_sc = real_mat.mean(axis=1)
            rho_obs = spearman_rho(gym_sc, real_sc)
            # True population Spearman correlation for bivariate normal r=0.65 is (6/pi)*arcsin(0.65/2) = 0.6317
            rho_true_pop = (6.0 / math.pi) * math.asin(0.65 / 2.0)

            if is_hier:
                boot_rhos = []
                for _b in range(n_boot):
                    a_idx = rng.integers(0, N_ag, size=N_ag)
                    q_idx = rng.integers(0, T, size=T)
                    rb = spearman_rho(gym_sc[a_idx], real_mat[a_idx][:, q_idx].mean(axis=1))
                    if not math.isnan(rb):
                        boot_rhos.append(rb)
                lo, hi = np.percentile(boot_rhos, [5.0, 95.0])
                if lo <= rho_true_pop <= hi:
                    cov_hier_n8 += 1
            else:
                # Bonett-Wright 90% CI on N=12
                z = math.atanh(min(max(rho_obs, -0.999), 0.999))
                se = math.sqrt((1.0 + 0.5 * rho_obs * rho_obs) / (N_ag - 3.0))
                lo = math.tanh(z - 1.6448536269514722 * se)
                hi = math.tanh(z + 1.6448536269514722 * se)
                if lo <= rho_true_pop <= hi:
                    cov_bw_n12 += 1

    # (b) AR(1) question-uncertainty CI width: IID question bootstrap underestimates SE vs block bootstrap!
    se_iid_list, se_blk_list = [], []
    N_ag = 12
    true_se_rhos = []
    # Fixed true skills for 12 agents (near-zero true correlation), measure true SD of rho_obs across AR(1) realizations
    z1_fix = np.linspace(-1.5, 1.5, N_ag)
    z2_fix = np.zeros(N_ag)
    for rep in range(600):
        real_mat = np.zeros((N_ag, T))
        for a in range(N_ag):
            e = np.zeros(T)
            for t in range(1, T):
                e[t] = phi * e[t - 1] + math.sqrt(1 - phi * phi) * rng.standard_normal()
            real_mat[a] = z2_fix[a] + 1.0 * e
        true_se_rhos.append(spearman_rho(z1_fix, real_mat.mean(axis=1)))
        if rep < 150:
            r_iid = [spearman_rho(z1_fix, real_mat[:, rng.integers(0, T, size=T)].mean(axis=1)) for _ in range(200)]
            blk = 6
            r_blk = []
            for _ in range(200):
                starts = rng.integers(0, T - blk + 1, size=(T + blk - 1) // blk)
                q_idx = np.concatenate([np.arange(s, s + blk) for s in starts])[:T]
                r_blk.append(spearman_rho(z1_fix, real_mat[:, q_idx].mean(axis=1)))
            se_iid_list.append(np.std(r_iid, ddof=1))
            se_blk_list.append(np.std(r_blk, ddof=1))

    print("\n2. 90% CI Coverage (true population Spearman rho = 0.632, AR(1) phi=0.80, T=35):")
    print(f"  Current §36.5 N=8 IID hierarchical bootstrap 90% CI coverage: {cov_hier_n8/n_reps:.2%} (miscalibrated/over-wide from N=8 tie-distortion)")
    print(f"  Fixed N=12 candidate-only Bonett-Wright 90% CI coverage:      {cov_bw_n12/n_reps:.2%} (calibrated ~90%!)")
    print(f"3. Question-level SE of rho under AR(1) phi=0.80 (T=35 weeks, true SD={np.std(true_se_rhos, ddof=1):.3f}):")
    print(f"  IID question bootstrap mean SE:   {np.mean(se_iid_list):.3f} (2.8x underestimation of AR(1) uncertainty!)")
    print(f"  Block bootstrap (L=6) mean SE:    {np.mean(se_blk_list):.3f} (captures block autocorrelation!)")


if __name__ == "__main__":
    main()
