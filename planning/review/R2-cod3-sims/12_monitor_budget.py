import numpy as np


alpha = 0.05
h = 7
rng = np.random.default_rng(1012)
n = 200_000
u = rng.random((n, 2 * h))
# A one-increment e-process takes the boundary with reciprocal probability
# and zero otherwise. This is an exact generic test of error allocation.
for split in (h, 2 * h):
    boundary = split / alpha
    crosses = (u <= 1 / boundary).any(axis=1)
    exact = -np.expm1(2 * h * np.log1p(-1 / boundary))
    print(f"{2*h} tests, threshold {boundary:.0f}: exact FWER={exact:.3%}, simulated={crosses.mean():.3%}")

# For a Bernoulli(1/2) target, nonrandom PIT is 0.5 or 1. The location
# score is 0 or 1. Randomizing within each CDF jump gives uniform PIT.
y = rng.integers(0, 2, n)
pit = 0.5 * (y + rng.random(n))
assert abs(pit.mean() - 0.5) < 0.002
print(f"Bernoulli correct law: conventional PIT mean={np.mean(0.5*(y+1)):.4f}; randomized PIT mean={pit.mean():.4f}; nonrandom location score mean={y.mean():.4f}")


def coverage_evalue(k, n):
    # B(k+1,n-k+1) = [ (n+1) choose(n,k) ]^-1.
    j = np.arange(1, k + 1)
    log_choose = np.log((n + 1 - j) / j).sum()
    return np.exp(-np.log(n + 1) - log_choose - k*np.log(0.8) - (n-k)*np.log(0.2))


print(f"coverage e-value check: 62/90={coverage_evalue(62,90):.3f}, 103/150={coverage_evalue(103,150):.3f}")
