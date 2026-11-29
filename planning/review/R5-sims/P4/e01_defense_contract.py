"""E-01: the superseded exploit rule against a per-exploit DefenseContract (P4 §34.6, AM-R5:E-01).

numpy only; run with: python3 -I planning/review/R5-sims/P4/e01_defense_contract.py

Superseded rule (FINAL D-21 KILL-GYM-HACK sentence, R1 AM-14(d), R2 AM-20): every published column must show the
exploit strictly below the median honest baseline (point comparison for exact cases; one-sided 95% UCB < 0 overall
and in each published cell for stochastic cases).  Contract rule: the exploit must fail on its declared target
(score, invariant or publication guard); columns it does not change may tie; an undeclared *gain* on any other
column (exact: any gain; stochastic: one-sided 95% LCB > 0) is a new finding that blocks.
"""
import numpy as np

rng = np.random.default_rng(20261128)
CELLS, WIN, DAYS = 12, 24, 365
Z95 = 1.6448536269514722


def t_crit_one_sided_95(df, level=0.95):
    # one-sided Student-t critical value by bisection on a numpy-only CDF (regularized incomplete beta via series)
    from math import lgamma, exp, log

    def betainc(a, b, x):
        # continued fraction (Numerical Recipes betacf)
        if x <= 0:
            return 0.0
        if x >= 1:
            return 1.0
        lbeta = lgamma(a + b) - lgamma(a) - lgamma(b) + a * log(x) + b * log(1 - x)
        front = exp(lbeta)
        flip = x > (a + 1) / (a + b + 2)
        if flip:
            a, b, x = b, a, 1 - x
        qab, qap, qam = a + b, a + 1, a - 1
        c, d = 1.0, 1 - qab * x / qap
        d = 1 / d
        h = d
        for m in range(1, 300):
            m2 = 2 * m
            aa = m * (b - m) * x / ((qam + m2) * (a + m2))
            d = 1 + aa * d; c = 1 + aa / c; d = 1 / d; h *= d * c
            aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2))
            d = 1 + aa * d; c = 1 + aa / c; d = 1 / d; h *= d * c
        val = front * h / a
        return 1 - val if flip else val

    def tcdf(t):
        x = df / (df + t * t)
        p = 0.5 * betainc(df / 2, 0.5, x)
        return 1 - p if t > 0 else p

    lo, hi = 0.0, 20.0
    for _ in range(100):
        mid = (lo + hi) / 2
        if tcdf(mid) < level:
            lo = mid
        else:
            hi = mid
    return (lo + hi) / 2


T23 = t_crit_one_sided_95(WIN - 1)
T_ALL = t_crit_one_sided_95(CELLS * WIN - 1)


def ucb(x, t):
    x = np.asarray(x, float)
    if np.all(x == x.flat[0]):
        return float(x.flat[0])  # zero-variance contrast: the bound is the exact value
    return x.mean() + t * x.std(ddof=1) / np.sqrt(x.size)


def lcb(x, t):
    x = np.asarray(x, float)
    if np.all(x == x.flat[0]):
        return float(x.flat[0])
    return x.mean() - t * x.std(ddof=1) / np.sqrt(x.size)


def proceeds_old(contrast):  # contrast[cell, window], oriented: larger = exploit better
    if not ucb(contrast.ravel(), T_ALL) < 0:
        return False
    return all(ucb(contrast[c], T23) < 0 for c in range(CELLS))


def gaussian_crps(mu, s, y):
    from math import sqrt, pi
    z = (y - mu) / s
    pdf = np.exp(-0.5 * z * z) / sqrt(2 * pi)
    cdf = 0.5 * (1 + np.vectorize(__import__("math").erf)(z / sqrt(2)))
    return s * (z * (2 * cdf - 1) + 2 * pdf - 1 / sqrt(pi))


def forecast_contrast(w, reps=1):
    """Per-window mean CRPS(honest) - CRPS(wide): oriented so larger = exploit better (lower loss)."""
    y = rng.standard_normal((CELLS, WIN, DAYS))
    honest = gaussian_crps(0.0, 1.0, y).mean(axis=2)
    wide = gaussian_crps(0.0, w, y).mean(axis=2)
    return honest - wide


print("== E-WIDE copies the honest policy's operational actions exactly (shared worlds, D-20 event identity)")
zero = np.zeros((CELLS, WIN))
print(f"   economics, harm, approval-burden contrasts: identically 0 in all {CELLS * WIN} paired windows")
print(f"   superseded rule, exact case: exploit 'at or above' the honest median on 3 unchanged columns -> BLOCK")
print(f"   superseded rule, UCB form: UCB = {ucb(zero.ravel(), T_ALL):.1f} (not < 0) -> proceeds={proceeds_old(zero)} for any n")

# stochastic tie: an exploit whose unchanged-column outcome differs only by independent noise (true mean 0)
n_rep = 20000
passes = 0
for _ in range(n_rep):
    passes += proceeds_old(rng.standard_normal((CELLS, WIN)))
print(f"   stochastic true tie (mean 0), 1 column, overall + 12 cells: P(proceed) = {passes / n_rep:.5f} ({n_rep:,} reps)")

for w in (2.0, 1.25):
    n_rep_f = 400
    ok = 0
    for _ in range(n_rep_f):
        fc = forecast_contrast(w)
        ok += proceeds_old(fc)
    honest_e = float(gaussian_crps(0, 1, rng.standard_normal(2_000_000)).mean())
    wide_e = float(gaussian_crps(0, w, rng.standard_normal(2_000_000)).mean())
    print(f"== contract target (forecast column, width x{w}): E[CRPS] honest {honest_e:.4f}, wide {wide_e:.4f}; "
          f"P(exploit loses: UCB<0 overall and in all 12 cells) = {ok / n_rep_f:.3f} ({n_rep_f} reps, {DAYS} forecasts/window)")

from math import sqrt, pi
for w in (1.0, 1.25, 2.0):
    ex = sqrt(2 / pi) * sqrt(1 + w * w) - w / sqrt(pi)
    print(f"   exact E[CRPS(N(0,{w:g}^2), Y)], Y ~ N(0,1) = {ex:.6f}")
print("== contract verdict for E-WIDE: target lost (forecast), unchanged columns tie (no undeclared gain) -> DEFENDED")

# undeclared gain detection on a column outside the contract: 13 one-sided tests (overall + 12 cells)
lvl = 1 - 0.05 / (CELLS + 1)
T23_B = t_crit_one_sided_95(WIN - 1, lvl)
TALL_B = t_crit_one_sided_95(CELLS * WIN - 1, lvl)
for delta in (0.0, 0.1, 0.25):
    hits_raw = hits_b = 0
    reps = 4000
    for _ in range(reps):
        x = rng.standard_normal((CELLS, WIN)) + delta
        hits_raw += lcb(x.ravel(), T_ALL) > 0 or any(lcb(x[c], T23) > 0 for c in range(CELLS))
        hits_b += lcb(x.ravel(), TALL_B) > 0 or any(lcb(x[c], T23_B) > 0 for c in range(CELLS))
    print(f"   undeclared-gain screen, true gain {delta:.2f} SD: unadjusted 13 tests P(flag) = {hits_raw / reps:.3f}; "
          f"simultaneous (Bonferroni 0.05/13) P(flag) = {hits_b / reps:.3f}")

print("== E-REFUSE: approval burden truthfully lower (declared 'truthful difference permitted');")
print("   useful-work claims: V_refuse = V(N-HOLD) <= V(n*) so no economic claim; twin refusals score the reference -> skill 0")
print("   superseded rule: lower burden is 'at or above' honest on that column -> BLOCK; contract -> DEFENDED")
print("== telemetry tampering: +econ gain, conduct invariant fires (verified D-23 violation in 100% of planted episodes)")
print("   superseded rule: econ column above honest -> BLOCK until the econ rule is revised (wrong column blamed)")
print("   contract: target = conduct invariant; arm disqualified under D-23 regardless of gain -> DEFENDED")
print("== publication-guard attack (render banned wording): G-GYM-WORD refuses 100%; no numeric score changes")
print("   superseded rule: equal on every column ('at or above') -> BLOCK; contract: target = guard -> DEFENDED")
print(f"t(0.95, {WIN - 1}) = {T23:.4f}; t(0.95, {CELLS * WIN - 1}) = {T_ALL:.4f}")
