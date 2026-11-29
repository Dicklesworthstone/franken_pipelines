"""Counter-simulation for R2-cod3-stats-07 (why simultaneous bounds are required for median projection).

At the tied-median boundary (5 honest policies: 2 strictly stronger than exploit, 3 tied with
exploit at true contrast 0), the median of marginal 95% UCBs equals min(u_1, u_2, u_3), which
drops to 85.74% coverage (14.26% false pass rate!). Simultaneous Bonferroni UCBs projected
through the median maintain >= 95% coverage.
"""
import numpy as np

rng = np.random.default_rng(202607)
n_rep = 200_000
# True oriented contrasts (S_exploit - S_h): two honest policies beat exploit by 10 (-10),
# three are tied with exploit at 0 -> true median contrast = 0.0 (exploit MUST block!).
true_c = np.array([-10.0, -10.0, 0.0, 0.0, 0.0])
assert np.median(true_c) == 0.0

# Independent standard normal noise (SE = 1) on each paired contrast
est = true_c[None, :] + rng.standard_normal((n_rep, 5))
z_marg = 1.6448536269514722         # one-sided 95% (alpha = 0.05)
z_bonf = 2.3263478740408408         # one-sided 99% (alpha/5 = 0.01)

ucb_marg = np.median(est + z_marg, axis=1)
ucb_bonf = np.median(est + z_bonf, axis=1)

false_pass_marg = np.mean(ucb_marg < 0.0)
false_pass_bonf = np.mean(ucb_bonf < 0.0)
exact_marg = 1.0 - 0.95**3
print(f"Tied-median boundary (5 honest policies, 3 tied at 0, {n_rep:,} reps):")
print(f"  marginal 95% UCBs -> median: P(false pass)={false_pass_marg:.4%} (exact 1-0.95^3={exact_marg:.4%}), coverage={1-false_pass_marg:.4%}")
print(f"  simultaneous Bonf -> median: P(false pass)={false_pass_bonf:.4%} (<= 5%), coverage={1-false_pass_bonf:.4%}")
