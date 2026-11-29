"""cc3 item 01: strongest-null qualification deadlock and the re-auditor's fix.

Checks, on a toy that follows FINAL D-21 rule 1/rule 2 literally:
  A. Old rule (qualify iff bracket certifies H*>0 and eta*H_hi <= H_lo,ref) when the
     selected null is the strongest member of the reference library.
  B. Fixed rule (qualify on valid H_hi>0 + auxiliary precision; hurdle eta*H_hi relative
     to the strongest null): per-cell false-vote rate at the hurdle boundary, and the
     KILL-RLPIPE pass rate for a candidate equal to N-LP (should be ~0).
  C. Power of the fixed rule as relaxation looseness L = H_hi/H* grows: cells with
     eta*L > (candidate gain share) are structurally neutral and stay in the denominator.
Python 3 + numpy only; deterministic seed.
"""
import math
import numpy as np

rng = np.random.default_rng(20261128)


def betacf(a, b, x, itmax=400, eps=3e-16):
    qab, qap, qam = a + b, a + 1.0, a - 1.0
    c, d = 1.0, 1.0 - qab * x / qap
    d = 1.0 / (d if abs(d) > 1e-300 else 1e-300)
    h = d
    for m in range(1, itmax + 1):
        m2 = 2 * m
        aa = m * (b - m) * x / ((qam + m2) * (a + m2))
        d = 1.0 + aa * d; d = 1.0 / (d if abs(d) > 1e-300 else 1e-300)
        c = 1.0 + aa / c if abs(c) > 1e-300 else 1e300
        h *= d * c
        aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2))
        d = 1.0 + aa * d; d = 1.0 / (d if abs(d) > 1e-300 else 1e-300)
        c = 1.0 + aa / c if abs(c) > 1e-300 else 1e300
        de = d * c
        h *= de
        if abs(de - 1.0) < eps:
            break
    return h


def betai(a, b, x):
    if x <= 0: return 0.0
    if x >= 1: return 1.0
    lbt = math.lgamma(a + b) - math.lgamma(a) - math.lgamma(b) + a * math.log(x) + b * math.log(1 - x)
    if x < (a + 1) / (a + b + 2):
        return math.exp(lbt) * betacf(a, b, x) / a
    return 1.0 - math.exp(lbt) * betacf(b, a, 1 - x) / b


def t_sf(t, nu):
    x = nu / (nu + t * t)
    p = 0.5 * betai(nu / 2, 0.5, x)
    return p if t >= 0 else 1 - p


def t_isf(p, nu):
    lo, hi = 0.0, 200.0
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        if t_sf(mid, nu) > p: lo = mid
        else: hi = mid
    return 0.5 * (lo + hi)


n_cells, n_seeds, eta = 12, 24, 0.05
alpha1 = 0.025
a = alpha1 / 240.0                    # per-component level, conservative split as in Plan 37.5
tcrit = t_isf(a, n_seeds - 1)
z_aux = 4.0                            # auxiliary bound critical value (illustrative)
print(f"per-component a={a:.3e}, t_(1-a,23)={tcrit:.4f}")

# True per-cell values (arbitrary units). Library: SCRIPT, TARIFFMAX, POS, LP. LP strongest.
base = rng.uniform(0.8, 1.2, n_cells)
lib_true = np.stack([0.0 * base, 1.0 * base, -1.0 * base, 4.0 * base], axis=1)   # SCRIPT, TMAX, POS, LP
lp = 3
H_star_over_lp = 8.0 * base           # true headroom above the strongest null (LP)
sd = 2.0                              # paired SD of a confirmation difference


def selected_null_index(n_rep):
    # independent pilot evidence: 200 seeds per policy, SD 2 -> nearly always picks LP
    pilot = lib_true[None, :, :] + rng.normal(0, 2.0 / math.sqrt(200), (n_rep, n_cells, 4))
    return np.argmax(pilot.mean(axis=1), axis=1)


n_rep = 4000
sel = selected_null_index(n_rep)
print(f"A. pilot selects N-LP as strongest eligible null in {np.mean(sel == lp):.2%} of replicates")

# A. Old qualification: H_lo,ref = max simultaneous LCB of V_pi - V_null over the library.
aux_se = 0.02
qualified_old = np.zeros((n_rep, n_cells), bool)
for r in range(n_rep):
    nidx = sel[r]
    diffs = lib_true - lib_true[:, [nidx]]             # true V_pi - V_null per cell
    lcb = diffs + rng.normal(0, aux_se, diffs.shape) - z_aux * aux_se
    lcb[:, nidx] = 0.0                                # the null against itself is exactly 0
    H_lo_ref = lcb.max(axis=1)
    H_true = lib_true[:, lp] + H_star_over_lp - lib_true[:, nidx]
    L = 2.5
    H_hi = H_true * L
    qualified_old[r] = (H_lo_ref > 0) & (eta * H_hi <= H_lo_ref)
print(f"A. old rule: mean qualified cells per release = {qualified_old.sum(1).mean():.3f} of 12; "
      f"releases with >=8 qualified cells = {np.mean(qualified_old.sum(1) >= 8):.2%}")


def run_votes(gain_true, hurdle, n_rep):
    """Two full runs sharing exogenous seeds: run-to-run correlation rho=0.6 of cell means."""
    se = sd / math.sqrt(n_seeds)
    z_common = rng.normal(0, 1, (n_rep, n_cells))
    rho = 0.6
    m1 = gain_true + se * z_common
    m2 = gain_true + se * (rho * z_common + math.sqrt(1 - rho ** 2) * rng.normal(0, 1, (n_rep, n_cells)))
    # studentised with estimated SD (chi-square 23 df)
    s1 = sd * np.sqrt(rng.chisquare(23, (n_rep, n_cells)) / 23)
    s2 = sd * np.sqrt(rng.chisquare(23, (n_rep, n_cells)) / 23)
    f1 = m1 - tcrit * s1 / math.sqrt(n_seeds) >= hurdle
    f2 = m2 - tcrit * s2 / math.sqrt(n_seeds) >= hurdle
    r1 = -m1 - tcrit * s1 / math.sqrt(n_seeds) >= hurdle
    r2 = -m2 - tcrit * s2 / math.sqrt(n_seeds) >= hurdle
    return f1, f2, r1, r2


# B. Fixed rule, all 12 cells qualify (valid H_hi > 0, precision met). Hurdle relative to LP.
L = 2.5
H_hi_fix = H_star_over_lp * L
hurdle = eta * H_hi_fix
f1, f2, r1, r2 = run_votes(hurdle, hurdle, 20000)    # gain exactly at the hurdle
print(f"B. fixed rule, gain = hurdle: per-cell run-1 false forward vote = {f1.mean():.3e} (nominal a={a:.3e})")
f1, f2, r1, r2 = run_votes(np.zeros(n_cells), hurdle, 20000)   # candidate == N-LP in truth
inter = (f1 & f2).sum(1)
kill_pass = (inter >= np.maximum(8, 0.8 * 12)) & (~(r1.any(1) | r2.any(1)))
print(f"B. candidate equal to N-LP: KILL-RLPIPE pass rate = {kill_pass.mean():.4%} (any forward cell: {(f1|f2).any(1).mean():.4%})")

# C. Power versus looseness for a candidate capturing share s of true headroom above LP.
print("C. power of the fixed rule (both-run >=80% of 12 cells and >=8, zero reverse)")
print("   looseness L=H_hi/H*  share s  hurdle/H*  cells attainable  P(pass)")
for Lc in (1.5, 3.0, 6.0, 10.0, 20.0):
    for s in (0.3, 0.6):
        h_c = eta * H_star_over_lp * Lc
        g = s * H_star_over_lp
        f1, f2, r1, r2 = run_votes(g, h_c, 4000)
        inter = (f1 & f2).sum(1)
        ok = (inter >= max(8, math.ceil(0.8 * 12))) & (~(r1.any(1) | r2.any(1)))
        print(f"   {Lc:5.1f}               {s:4.1f}     {eta*Lc:5.2f}      {int(np.sum(g > h_c)):2d}/12          {ok.mean():7.2%}")
print("   (H* above LP = 8 x U(0.8,1.2) units, paired SD 2, 24 seeds; a cell whose hurdle exceeds the"
      " candidate's true gain can only be neutral, and with >2 such cells the 80% leg is unattainable)")
