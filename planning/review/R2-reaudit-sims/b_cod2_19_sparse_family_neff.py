"""Counter-simulation for R2-cod2-19: repeated updates of 1 annual target vs family-level n_eff and D-26 floor."""
import numpy as np

rng = np.random.default_rng(20261128)
n_reps = 100_000

# 1. Single annual target (July oil multiplier) submitted 52 times weekly -> 1 true outcome, 52 correlated observations
#    Under null (true skill = 0), forecast updates have high correlation r=0.95 (dominated by the 1 shared annual target)
n_updates = 52
z_target = rng.standard_normal((n_reps, 1))
z_noise = rng.standard_normal((n_reps, n_updates))
# Standard normal score diffs with pairwise corr r=0.95
r_corr = 0.95
x_updates = np.sqrt(r_corr) * z_target + np.sqrt(1.0 - r_corr) * z_noise
# Naive t-test treating 52 weekly updates as 52 independent resolutions (two-sided 5%, z=1.96)
t_naive = x_updates.mean(axis=1) / (x_updates.std(axis=1, ddof=1) / np.sqrt(n_updates))
false_pos_naive = float((np.abs(t_naive) > 1.96).mean())

# 2. Autocorrelated monthly series (n=12/yr, AR(1) phi=0.5) vs D-26 n_eff >= 35
phi = 0.50
n_monthly = 12
n_eff_monthly = n_monthly * (1.0 - phi) / (1.0 + phi)

# Power to detect medium skill (d=0.50 SD, one-sided alpha=0.05, z_crit=1.64485)
z_crit = 1.6448536269514722
d_eff = 0.50
def norm_cdf(x):
    # Abramowitz & Stegun / erf via math
    import math
    return 0.5 * (1.0 + math.erf(x / math.sqrt(2.0)))

pow_35 = 1.0 - norm_cdf(z_crit - d_eff * np.sqrt(35.0))
pow_12 = 1.0 - norm_cdf(z_crit - d_eff * np.sqrt(12.0))
pow_neff4 = 1.0 - norm_cdf(z_crit - d_eff * np.sqrt(n_eff_monthly))

# 3. Participant-count inflation check: 10 agents x 4 quarterly targets = 40 participant-resolutions, but family n = 4
n_agents, n_quarters = 10, 4
print(f"Annual target submitted 52x (r={r_corr:.2f}, true skill=0):")
print(f"  naive n=52 false-positive rate (nominal 5%): {false_pos_naive*100:.2f}% (target-dedup n_eff=1 < 35 -> descriptive)")
print(f"Monthly series (n={n_monthly}/yr, AR(1) phi={phi:.2f}): n_eff={n_eff_monthly:.1f} (< 35 -> descriptive)")
print(f"Power at d={d_eff:.2f} (1-sided 5%): n=35 -> {pow_35*100:.1f}%, n=12 -> {pow_12*100:.1f}%, n_eff={n_eff_monthly:.0f} -> {pow_neff4*100:.1f}%")
print(f"Unit drift check: {n_agents} agents x {n_quarters} quarterly targets = {n_agents*n_quarters} participant-resolutions, family n={n_quarters} (< 35)")
