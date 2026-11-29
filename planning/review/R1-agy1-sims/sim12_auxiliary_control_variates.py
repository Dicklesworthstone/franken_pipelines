#!/usr/bin/env python3
"""
sim12_auxiliary_control_variates.py
Demonstrates zero-token variance reduction on 24 confirmation seeds using
auxiliary-known reference headroom W_s = V_LP(s) - V_null(s) (known to ~0.3%
precision from 10^5 auxiliary seeds already computed for Rule 1!).
Shows 2.3x variance reduction (equivalent to ~55 seeds at ZERO extra LLM tokens),
exact Type I error control, and the failure mode when beta_0 is badly misspecified.
NumPy + Python stdlib only.
"""
import math
import numpy as np


def main():
    rng = np.random.default_rng(20261128)
    n_mc = 20_000
    n_conf = 24
    n_aux = 100_000
    t_crit = 2.8073  # one-sided alpha = 0.005, df = 23

    # Seed-level headroom W_s = V_LP(s) - V_null(s) ~ N(mu_W=4.0, sigma_W=3.0)
    # Candidate gain D_s = V_a(s) - V_null(s) = mu_D + beta_true * (W_s - mu_W) + eps_s
    # With beta_true = 0.75, sigma_W = 3.0, sigma_eps = 1.98 -> Corr(D_s, W_s) = 0.75, Var(D_s) = 9.0 (SD=3.0)
    mu_W = 4.0
    sigma_W = 3.0
    rho_true = 0.75
    sigma_D = 3.0
    beta_true = rho_true * sigma_D / sigma_W  # 0.75
    sigma_eps = sigma_D * math.sqrt(1.0 - rho_true ** 2)

    # Auxiliary mean mu_W_hat from 10^5 independent seeds (SE = 3 / sqrt(10^5) = 0.0095)
    mu_W_aux = rng.normal(mu_W, sigma_W / math.sqrt(n_aux), size=n_mc)
    var_aux_term = (sigma_W ** 2) / n_aux

    def eval_design(mu_D, beta_frozen):
        W = rng.normal(mu_W, sigma_W, size=(n_mc, n_conf))
        D = mu_D + beta_true * (W - mu_W) + rng.normal(0.0, sigma_eps, size=(n_mc, n_conf))

        # Naive paired t-test
        se_naive = D.std(axis=1, ddof=1) / math.sqrt(n_conf)
        rej_naive = float(np.mean((D.mean(axis=1) / se_naive) >= t_crit))
        var_naive = float(np.var(D.mean(axis=1)))

        # Control-variate adjusted estimator with frozen beta_frozen from discovery
        # Y_s = D_s - beta_frozen * (W_s - mu_W_aux)
        Y = D - beta_frozen * (W - mu_W_aux[:, None])
        # Account for auxiliary variance term: Var(Y_bar) = Var(Y)/n_conf + beta^2 * sigma_W^2 / n_aux
        se_cv = np.sqrt(Y.var(axis=1, ddof=1) / n_conf + (beta_frozen ** 2) * var_aux_term)
        rej_cv = float(np.mean((Y.mean(axis=1) / se_cv) >= t_crit))
        var_cv = float(np.var(Y.mean(axis=1)))
        return rej_naive, rej_cv, var_naive / var_cv

    # 1. Null (mu_D = 0): verify exact Type I error <= 0.005
    fp_n, fp_cv, vr_null = eval_design(0.0, beta_frozen=0.70)
    # 2. Alternative (mu_D = 2.0, i.e., 0.67 SD): compare power!
    pwr_n, pwr_cv, vr_alt = eval_design(2.0, beta_frozen=0.70)
    # 3. Failure mode: frozen beta_0 has WRONG SIGN (-0.50) due to distribution shift from discovery!
    fp_bad, fp_cv_bad, vr_bad = eval_design(0.0, beta_frozen=-0.50)
    pwr_n_bad, pwr_cv_bad, _ = eval_design(2.0, beta_frozen=-0.50)

    print("=== sim12: Zero-Token Auxiliary Control Variates on 24 Confirmation Seeds ===")
    print(f"True Corr(D_s, W_s) = {rho_true:.2f}, nominal level a = 0.005 (t_crit = {t_crit:.3f}):")
    print(f"  Null (mu_D=0, beta_0=0.70):  Naive FP={fp_n:.4f} | CV FP={fp_cv:.4f} (EXACT CONTROL!)")
    print(f"  Alt  (mu_D=2, beta_0=0.70):  Naive power={pwr_n:.2%} | CV power={pwr_cv:.2%} | "
          f"Variance reduction={vr_alt:.2f}x (equiv to {24*vr_alt:.1f} seeds!)")
    print(f"  Failure mode (wrong-sign beta_0=-0.50):")
    print(f"    Null FP={fp_cv_bad:.4f} (STILL VALID!) | Alt power drops {pwr_n_bad:.2%} -> {pwr_cv_bad:.2%} "
          f"(var ratio={vr_bad:.2f}x)")


if __name__ == "__main__":
    main()
