"""R2 statistics integration: exact finite-horizon renewal value for Appendix K.5 (D-24).

K.5's numbers are tariff bid evaluations (PV at 7% over each bid's term). AM-03 does not change them; it changes
how the gym scores the same choice when an episode ends before the contracts do. This script (1) reproduces every
K.5 figure and (2) shows, with the cc3_03 renewal law, what the AM-03 symmetric valuation does to the X-versus-Y
comparison at T = 1, K = 2, U = 3, against truncation at U and a binding-contracts-only residual.
Python 3 + numpy only; comparison Monte Carlo uses a deterministic seed (numpy default_rng(3), as cc3_03).
Run: python3 -I planning/review/R2-stats-integration-sims/k5_rofr_post_u.py
"""
import numpy as np

cap, r = 200_000, 0.07
disc = 1.0 / (1 + r) ** np.arange(1, 101)


def pv_per_dth(rate, first_year, last_year):
    return rate * 365 * disc[first_year - 1:last_year].sum()


print("== K.5 tariff evaluation (unchanged by AM-03)")
for name, rate, term, ev in (("X", 0.40, 3, 0.40), ("Y", 0.34, 10, 0.34), ("Z", 0.42, 5, 0.40)):
    p = pv_per_dth(ev, 1, term)
    print(f"   {name}: {term} yr at ${rate:.2f}, evaluated ${ev:.2f}: PV/Dth-d {p:.2f}; 200,000 Dth/d ${p*cap/1e6:.2f}M")
renew = pv_per_dth(0.40, 1, 5) * cap / 1e6
ext = 0.6 * pv_per_dth(0.30, 6, 10) * cap / 1e6
print(f"   term-for-discount alternative: ${renew:.2f}M + 0.6 x ${pv_per_dth(0.30, 6, 10)*cap/1e6:.2f}M = "
      f"${renew:.2f}M + ${ext:.2f}M = ${renew+ext:.2f}M vs ${pv_per_dth(0.34, 1, 10)*cap/1e6:.2f}M")

# ---------------------------------------------------------------- gym view (cc3_03 law), U = 3
rng = np.random.default_rng(3)
H, U, n = 100, 3, 20000


def remarket(start, m, q):
    rate = np.zeros((n, H))
    free = np.full(n, start)
    for y in range(start, H + 1):
        idx = free == y
        sign = idx & (rng.random(n) < q)
        for k in range(5):
            if y + k <= H:
                rate[sign, y + k - 1] = m
        free[sign] = y + 5
        free[idx & ~sign] = y + 1
    return rate.mean(axis=0)


def expected_renewal(start, rate, probability):
    """Free mass either retries next year or signs for five years."""
    free = np.zeros(H + 6)
    free[start] = 1.0
    expected_rate = np.zeros(H)
    for year in range(start, H + 1):
        signed = free[year] * probability
        expected_rate[year - 1:min(H, year + 4)] += rate * signed
        free[year + 1] += free[year] - signed
        free[year + 5] += signed
    return expected_rate


def arm(rate, term, m, q, renewal):
    path = renewal(term + 1, m, q)
    path[:term] = rate
    return path


def val(path, how, term):
    cash = path * 365 * cap * disc
    if how == "symmetric":
        return cash.sum() / 1e6
    if how == "truncate":
        return cash[:U].sum() / 1e6
    keep = np.zeros(H, bool)
    keep[:term] = True
    return (cash[:U].sum() + cash[U:][keep[U:]].sum()) / 1e6


m, q = 0.40, 0.95
X, Y = arm(0.40, 3, m, q, expected_renewal), arm(0.34, 10, m, q, expected_renewal)
mc_x, mc_y = arm(0.40, 3, m, q, remarket), arm(0.34, 10, m, q, remarket)
print(f"== gym scoring of X vs Y with U = 3, renewal law m = ${m:.2f}, q = {q:.2f} (X - Y, $M)")
for how in ("truncate", "binding_only", "symmetric"):
    print(f"   {how:12s}: {val(X, how, 3) - val(Y, how, 10):+.2f}")
print(f"   pinned Monte Carlo symmetric: {val(mc_x, 'symmetric', 3) - val(mc_y, 'symmetric', 10):+.2f}")
print("   (symmetric is the AM-03 rule; it equals the full-horizon reference in this law)")
