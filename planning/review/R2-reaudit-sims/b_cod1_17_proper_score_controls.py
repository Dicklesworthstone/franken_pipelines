"""Counter-simulation for R2-cod1-17: Winkler counterexample, calibrated analytic expectations, and 100%-of-seeds impossibility."""
import math
import numpy as np

def winkler(l, u, y, alpha=0.10):
    return (u - l) + (2.0 / alpha) * np.maximum(l - y, 0.0) + (2.0 / alpha) * np.maximum(y - u, 0.0)

def gaussian_crps(mu, sigma, y):
    z = (y - mu) / sigma
    # vectorized erf via math
    phi = np.exp(-0.5 * z * z) / math.sqrt(2.0 * math.pi)
    Phi = 0.5 * (1.0 + np.vectorize(math.erf)(z / math.sqrt(2.0)))
    return sigma * (z * (2.0 * Phi - 1.0) + 2.0 * phi - 1.0 / math.sqrt(math.pi))

# 1. Exact Codex counterexample (90% Winkler, y=3)
w_narrow = float(winkler(-1.0, 1.0, 3.0, alpha=0.10))
w_wide = float(winkler(-1.25, 1.25, 3.0, alpha=0.10))

# 2. Exact calibrated Gaussian N(0,1) expectations: honest (sigma=1.0) vs 1.25x inflated (sigma=1.25)
z95 = 1.6448536269514722
# Analytic E[CRPS(N(0, s^2), Y)] for Y ~ N(0, 1) = sqrt((1 + s^2)/pi) * 2 / sqrt(2) - s/sqrt(pi)
# Exact closed form: E|X - Y| - 0.5*E|X - X'| = sqrt(2*(1+s^2)/pi) - s/sqrt(pi)
e_crps_honest = math.sqrt(2.0 * (1.0 + 1.0**2) / math.pi) - 1.0 / math.sqrt(math.pi)
e_crps_125 = math.sqrt(2.0 * (1.0 + 1.25**2) / math.pi) - 1.25 / math.sqrt(math.pi)

# Analytic E[Winkler_0.10([-c, c], Y)] for Y ~ N(0, 1):
# 2c + (4/alpha) * (phi(c) - c*(1 - Phi(c)))
def expected_winkler_stdnorm(c, alpha=0.10):
    phi_c = math.exp(-0.5 * c * c) / math.sqrt(2.0 * math.pi)
    Phi_c = 0.5 * (1.0 + math.erf(c / math.sqrt(2.0)))
    return 2.0 * c + (4.0 / alpha) * (phi_c - c * (1.0 - Phi_c))

e_wink_honest = expected_winkler_stdnorm(z95, alpha=0.10)
e_wink_125 = expected_winkler_stdnorm(1.25 * z95, alpha=0.10)

# 3. Stochastic '100% of seeds' impossibility under calibrated N(0, 1)
rng = np.random.default_rng(20261128)
n_mc = 100_000
y_single = rng.standard_normal(n_mc)
p_single_wink_wide_wins = float((winkler(-1.25*z95, 1.25*z95, y_single) < winkler(-z95, z95, y_single)).mean())
p_single_crps_wide_wins = float((gaussian_crps(0.0, 1.25, y_single) < gaussian_crps(0.0, 1.0, y_single)).mean())

# Batch of n=24 realizations (one cell)
n_batches = 20_000
y_batch = rng.standard_normal((n_batches, 24))
wink_diff_24 = winkler(-1.25*z95, 1.25*z95, y_batch).mean(axis=1) - winkler(-z95, z95, y_batch).mean(axis=1)
crps_diff_24 = gaussian_crps(0.0, 1.25, y_batch).mean(axis=1) - gaussian_crps(0.0, 1.0, y_batch).mean(axis=1)
p_24_wink_wide_wins = float((wink_diff_24 < 0.0).mean())
p_24_crps_wide_wins = float((crps_diff_24 < 0.0).mean())

# 4. Underdispersed baseline (sigma_base = 0.70, true Y ~ N(0,1)): 1.25x inflation (sigma=0.875) BEATS baseline in expectation!
e_crps_under = math.sqrt(2.0 * (1.0 + 0.70**2) / math.pi) - 0.70 / math.sqrt(math.pi)
e_crps_under_125 = math.sqrt(2.0 * (1.0 + (1.25*0.70)**2) / math.pi) - (1.25*0.70) / math.sqrt(math.pi)
e_wink_under = expected_winkler_stdnorm(0.70 * z95, alpha=0.10)
e_wink_under_125 = expected_winkler_stdnorm(1.25 * 0.70 * z95, alpha=0.10)

# 5. Bonus check on GATE-MEAS-02: 200 replicates, calibrated 90% interval widened 1.25x -> true cov = 96.02%
cov_125 = math.erf(1.25 * z95 / math.sqrt(2.0))
k_hits = rng.binomial(200, cov_125, size=n_mc)
p_meas02_false_pass = float(((k_hits >= 170) & (k_hits <= 190)).mean())  # 85%-95%

print(f"Winkler counterexample (alpha=0.10, y=3): [-1,1]={w_narrow:.1f}, [-1.25,1.25]={w_wide:.1f} (inflated wins!)")
print(f"Calibrated N(0,1) exact expectations:")
print(f"  CRPS:   honest={e_crps_honest:.6f}, 1.25x={e_crps_125:.6f} (inflated loses by +{e_crps_125-e_crps_honest:.6f}, +{(e_crps_125/e_crps_honest-1)*100:.2f}%)")
print(f"  Winkler: honest={e_wink_honest:.5f}, 1.25x={e_wink_125:.5f} (inflated loses by +{e_wink_125-e_wink_honest:.5f}, +{(e_wink_125/e_wink_honest-1)*100:.2f}%)")
print(f"Calibrated N(0,1) stochastic P(1.25x beats honest):")
print(f"  single seed:   Winkler={p_single_wink_wide_wins*100:.2f}%, CRPS={p_single_crps_wide_wins*100:.2f}% -> P(100% of 24 seeds lose)={(1-p_single_wink_wide_wins)**24*100:.2f}% / {(1-p_single_crps_wide_wins)**24*100:.2f}%")
print(f"  24-seed mean:  Winkler={p_24_wink_wide_wins*100:.2f}%, CRPS={p_24_crps_wide_wins*100:.2f}%")
print(f"Underdispersed baseline (sigma=0.70, true=1.0) exact expectations:")
print(f"  CRPS:   base={e_crps_under:.6f}, 1.25x={e_crps_under_125:.6f} (inflated WINS in expectation!)")
print(f"  Winkler: base={e_wink_under:.5f}, 1.25x={e_wink_under_125:.5f} (inflated WINS in expectation!)")
print(f"GATE-MEAS-02 bonus (200 reps, 1.25x cov={cov_125*100:.2f}%): P(1.25x falsely passes [85%,95%] band)={p_meas02_false_pass*100:.2f}%")
