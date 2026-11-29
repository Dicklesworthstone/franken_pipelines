"""Counter-simulation for R2-cod2-07: paired window seeds vs per-episode seeds and aux/confirm independence."""
import numpy as np

rng = np.random.default_rng(20261128)
n_reps = 50_000
n_seeds = 24
rho = 0.85  # correlation induced by shared exogenous window shocks
delta = 0.60  # true paired gain over hurdle (in arm SD units)
t_crit = 5.2096  # §37.5 two-run directional threshold (df=23)

# 1. CRN paired window seeds (common exogenous shock Z across arms) vs independent per-episode seeds
z_shared = rng.standard_normal((n_reps, n_seeds))
e_a = rng.standard_normal((n_reps, n_seeds))
e_b = rng.standard_normal((n_reps, n_seeds))

# Each arm payoff has variance 1: sqrt(rho)*Z + sqrt(1-rho)*eps
y_a_crn = delta + np.sqrt(rho) * z_shared + np.sqrt(1.0 - rho) * e_a
y_b_crn = np.sqrt(rho) * z_shared + np.sqrt(1.0 - rho) * e_b
diff_crn = y_a_crn - y_b_crn

# Per-episode independent exogenous seeds destroy pairing (rho -> 0)
z_b_indep = rng.standard_normal((n_reps, n_seeds))
y_b_indep = np.sqrt(rho) * z_b_indep + np.sqrt(1.0 - rho) * e_b
diff_indep = y_a_crn - y_b_indep

def cell_power(diffs):
    means = diffs.mean(axis=1)
    ses = diffs.std(axis=1, ddof=1) / np.sqrt(diffs.shape[1])
    t_stat = means / ses
    return float((t_stat >= t_crit).mean()), float(diffs.std(axis=1, ddof=1).mean())

p_crn, sd_crn = cell_power(diff_crn)
p_indep, sd_indep = cell_power(diff_indep)

# 2. Auxiliary/confirmation seed reuse check (reusing confirmation roots in aux creates correlation)
# Under null (delta=0), reusing same 24 roots for auxiliary H_hi estimate and scored DeltaV introduces spurious correlation
w_shared = rng.standard_normal((n_reps, n_seeds))
aux_reuse = 10.0 + w_shared.mean(axis=1)
score_reuse = w_shared.mean(axis=1)
corr_reuse = float(np.corrcoef(aux_reuse, score_reuse)[0, 1])

w_indep = rng.standard_normal((n_reps, n_seeds))
aux_indep = 10.0 + w_indep.mean(axis=1)
corr_indep = float(np.corrcoef(aux_indep, score_reuse)[0, 1])

print(f"Paired window CRN (rho={rho:.2f}, n={n_seeds}, t_crit={t_crit:.4f}): paired_SD={sd_crn:.4f}, cell_power={p_crn*100:.2f}%")
print(f"Per-episode indep seeds (rho=0.00):                              paired_SD={sd_indep:.4f}, cell_power={p_indep*100:.2f}%")
print(f"Variance ratio indep/CRN = {(sd_indep/sd_crn)**2:.2f}x (exact {1.0/(1.0-rho):.2f}x)")
print(f"Aux-vs-confirm mean corr: reused_roots={corr_reuse:+.4f} (violates D-21 aux independence), separate_roots={corr_indep:+.4f}")
