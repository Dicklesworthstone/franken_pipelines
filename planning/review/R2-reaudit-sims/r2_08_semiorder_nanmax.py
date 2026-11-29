"""Counter-simulation for R2-cod3-stats-08 (compatible tau_delta nanmax false-withdrawal edge case).

Demonstrates:
1. If a confidence set contains both a discordant coherent state (tau = -0.50) and a zero-norm
   all-ties state (tau = NaN), applying nanmax(taus) < 0.2 falsely triggers WITHDRAWAL instead of
   withholding as inconclusive.
2. Shows coherent score-vector semiorders exclude cyclic sign triples that naive pair-wise
   interval selection can admit.
"""
import numpy as np

pairs = np.triu_indices(5, 1)

def signs(scores, tol):
    d = scores[pairs[0]] - scores[pairs[1]]
    return np.where(np.abs(d) > tol, np.sign(d), 0)

def tau_delta(s, t):
    denom = np.linalg.norm(s) * np.linalg.norm(t)
    return float((s @ t) / denom) if denom > 0 else np.nan

# Family 2 has clear ordering; Family 1 confidence set includes a discordant state AND an all-ties state.
g = np.array([0.0, 2.0, 4.0, 6.0, 8.0])
t = signs(g, 1.0)
f_discord = np.array([8.0, 6.0, 4.0, 2.0, 0.0])  # opposite order -> tau = -1.0
f_all_tie = np.array([0.0, 0.2, 0.4, 0.6, 0.8])  # all |d| <= 1.0 -> zero norm -> NaN

vals = np.array([tau_delta(signs(f_discord, 1.0), t), tau_delta(signs(f_all_tie, 1.0), t)])
naive_withdraw = float(np.nanmax(vals)) < 0.2
safe_withdraw = (not np.isnan(vals).any()) and (float(vals.max()) < 0.2)
assert naive_withdraw and (not safe_withdraw)
print(f"Compatible taus={vals.tolist()}: naive nanmax<0.2 withdraws={naive_withdraw}; "
      f"zero-norm-safe withdraws={safe_withdraw} (verdict=withhold/inconclusive)")

# Coherent semiorder check: A<B (0), B<C (0), A<C (-1) is coherent; A>B (+1), B>C (+1), A<C (-1) is impossible.
rng = np.random.default_rng(202608)
rand_f = rng.uniform(-5, 5, size=(50_000, 3))
s01 = np.where(np.abs(rand_f[:, 0] - rand_f[:, 1]) > 1.0, np.sign(rand_f[:, 0] - rand_f[:, 1]), 0)
s12 = np.where(np.abs(rand_f[:, 1] - rand_f[:, 2]) > 1.0, np.sign(rand_f[:, 1] - rand_f[:, 2]), 0)
s02 = np.where(np.abs(rand_f[:, 0] - rand_f[:, 2]) > 1.0, np.sign(rand_f[:, 0] - rand_f[:, 2]), 0)
cyclic = ((s01 == 1) & (s12 == 1) & (s02 == -1)).sum()
intrans_tie = ((s01 == 0) & (s12 == 0) & (s02 == -1)).sum()
assert cyclic == 0 and intrans_tie > 0
print(f"50,000 random 3-vectors (tol=1): cyclic (+1,+1,-1)={cyclic}, semiorder (0,0,-1)={intrans_tie}")
