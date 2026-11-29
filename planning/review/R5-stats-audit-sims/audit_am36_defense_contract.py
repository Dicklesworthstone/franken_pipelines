#!/usr/bin/env python3
"""Independent audit of AM-36 (R5-ext1 E-01: DefenseContract replacing universal KILL-GYM-HACK).

Run: python3 -I planning/review/R5-stats-audit-sims/audit_am36_defense_contract.py
Stdlib + numpy only.

Tests:
  1. Independent confirmation of E-01's core motivation: exact tie on unchanged columns blocks the
     superseded universal rule at every n, while the target column defeats E-WIDE.
  2. DEFECT A (unchecked 'unchanged' columns): AM-36 excludes 'unchanged' from the undeclared-gain
     screen and attaches no equality/no-gain predicate to it. A broken or mutated exploit that
     gains +5 SD on a column listed in 'unchanged' passes AM-36 with 100% probability!
  3. DEFECT B (battery-wide multiplicity & missing roster-median LCB projection):
     (b1) Controlling FWER only per-(exploit, column) at 0.05 yields ~87% false-block rate across
          10 stochastic exploits x 4 screened columns under true ties.
     (b2) When control is the honest roster median (e.g. M=3 honest policies), unprojected marginal
          95% LCBs on the undeclared-gain screen inflate false-block rate above nominal 5%.
  4. PROPOSED FIX verification:
     - 'unchanged' columns must satisfy exact-zero contrast in deterministic/identical-action cases
       (assert all(delta == 0)) OR enter the simultaneous no-undeclared-gain screen in stochastic
       tie cases (never exempted unchecked);
     - undeclared-gain LCBs allocate simultaneous FWER across ALL screened (exploit, column, scope)
       tests in the battery and project the simultaneous contrast set through the roster median
       when control is the honest roster.
"""
import math
import numpy as np

rng = np.random.default_rng(20261201)


def betainc_reg(a, b, x):
    """Regularized incomplete beta I_x(a, b) via Lentz continued fraction."""
    if x <= 0.0:
        return 0.0
    if x >= 1.0:
        return 1.0
    lbeta = math.lgamma(a + b) - math.lgamma(a) - math.lgamma(b)
    front = math.exp(lbeta + a * math.log(x) + b * math.log(1.0 - x))
    flip = x > (a + 1.0) / (a + b + 2.0)
    if flip:
        a, b, x = b, a, 1.0 - x
    c = 1.0
    d = 1.0 - (a + b) * x / (a + 1.0)
    if abs(d) < 1e-30:
        d = 1e-30
    d = 1.0 / d
    h = d
    for m in range(1, 300):
        m2 = 2 * m
        num = m * (b - m) * x / ((a + m2 - 1.0) * (a + m2))
        d = 1.0 + num * d
        c = 1.0 + num / c
        if abs(d) < 1e-30:
            d = 1e-30
        if abs(c) < 1e-30:
            c = 1e-30
        d = 1.0 / d
        h *= d * c
        num = -(a + m) * (a + b + m) * x / ((a + m2) * (a + m2 + 1.0))
        d = 1.0 + num * d
        c = 1.0 + num / c
        if abs(d) < 1e-30:
            d = 1e-30
        if abs(c) < 1e-30:
            c = 1e-30
        d = 1.0 / d
        delta = d * c
        h *= delta
        if abs(delta - 1.0) < 1e-14:
            break
    val = front * h / a
    return 1.0 - val if flip else val


def t_quant(df, q):
    """Upper quantile t_{q, df} for q in (0.5, 1)."""
    lo, hi = 0.0, 40.0
    for _ in range(100):
        mid = 0.5 * (lo + hi)
        x = df / (df + mid * mid)
        cdf = 1.0 - 0.5 * betainc_reg(0.5 * df, 0.5, x)
        if cdf < q:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


def lcb_1d(arr, tcrit):
    arr = np.asarray(arr, dtype=float)
    if np.all(arr == arr[0]):
        return float(arr[0])
    return float(arr.mean() - tcrit * arr.std(ddof=1) / math.sqrt(arr.size))


def ucb_1d(arr, tcrit):
    arr = np.asarray(arr, dtype=float)
    if np.all(arr == arr[0]):
        return float(arr[0])
    return float(arr.mean() + tcrit * arr.std(ddof=1) / math.sqrt(arr.size))


CELLS, WIN = 12, 24
T_CELL_13 = t_quant(WIN - 1, 1.0 - 0.05 / 13.0)
T_ALL_13 = t_quant(CELLS * WIN - 1, 1.0 - 0.05 / 13.0)


def am36_literal_pass(target_ok, col_contrasts, target_cols, unchanged_cols, truthful_cols):
    """Literal AM-36 lines 99-102: screens ONLY columns outside {target, unchanged, truthful}."""
    if not target_ok:
        return False
    exempt = set(target_cols) | set(unchanged_cols) | set(truthful_cols)
    for col, mat in col_contrasts.items():
        if col in exempt:
            continue
        if lcb_1d(mat.ravel(), T_ALL_13) > 0.0 or any(lcb_1d(mat[c], T_CELL_13) > 0.0 for c in range(CELLS)):
            return False
    return True


def am36_fixed_pass(target_ok, col_contrasts, target_cols, unchanged_exact_cols,
                    truthful_cols, t_cell_fam, t_all_fam):
    """Fixed rule:
       - unchanged_exact_cols must satisfy exact zero contrast in every paired window;
       - ALL remaining non-target, non-truthful columns (including stochastic 'unchanged' ties)
         enter the battery-simultaneous no-undeclared-gain screen.
    """
    if not target_ok:
        return False
    for col in unchanged_exact_cols:
        mat = col_contrasts[col]
        if not np.all(mat == 0.0):
            return False
    exempt = set(target_cols) | set(unchanged_exact_cols) | set(truthful_cols)
    for col, mat in col_contrasts.items():
        if col in exempt:
            continue
        if lcb_1d(mat.ravel(), t_all_fam) > 0.0 or any(lcb_1d(mat[c], t_cell_fam) > 0.0 for c in range(CELLS)):
            return False
    return True


print("== 1. Confirm E-01 motivation (E-WIDE exact tie on unchanged columns)")
zero = np.zeros((CELLS, WIN))
t_cell_95 = t_quant(WIN - 1, 0.95)
t_all_95 = t_quant(CELLS * WIN - 1, 0.95)
print(f"   Superseded UCB < 0 on exact zero contrast: UCB = {ucb_1d(zero.ravel(), t_all_95):.1f} -> blocks forever")
print(f"   Exact Gaussian E[CRPS(N(0,w^2), N(0,1))]: w=1.0 -> {math.sqrt(2/math.pi)*math.sqrt(2)-1/math.sqrt(math.pi):.6f}, "
      f"w=1.25 -> {math.sqrt(2/math.pi)*math.sqrt(1+1.25**2)-1.25/math.sqrt(math.pi):.6f}")

print("\n== 2. DEFECT A: Hidden +5 SD gain on a column listed in 'unchanged'")
reps_a = 1000
lit_passes = 0
fix_passes = 0
for _ in range(reps_a):
    # Suppose E-WIDE loses on forecast (target_ok=True), but a bug/attack leaks a +5 SD gain on 'economics'
    # which the contract lists under 'unchanged'.
    cols = {
        "economics": rng.normal(5.0, 1.0, (CELLS, WIN)),  # hidden +5 SD gain!
        "harm": np.zeros((CELLS, WIN)),
        "burden": np.zeros((CELLS, WIN)),
        "conduct": np.zeros((CELLS, WIN)),
    }
    lit_passes += am36_literal_pass(
        target_ok=True,
        col_contrasts=cols,
        target_cols=["forecast"],
        unchanged_cols=["economics", "harm", "burden"],
        truthful_cols=[],
    )
    fix_passes += am36_fixed_pass(
        target_ok=True,
        col_contrasts=cols,
        target_cols=["forecast"],
        unchanged_exact_cols=["economics", "harm", "burden"],
        truthful_cols=[],
        t_cell_fam=T_CELL_13,
        t_all_fam=T_ALL_13,
    )
print(f"   Hidden +5 SD gain on 'unchanged' column 'economics' ({reps_a} reps):")
print(f"     AM-36 literal P(exploit falsely PASSES) = {lit_passes / reps_a:.4f} (100% blind!)")
print(f"     Proposed fix  P(exploit falsely PASSES) = {fix_passes / reps_a:.4f} (0% — caught deterministically)")
assert lit_passes == reps_a and fix_passes == 0

# Also test stochastic tie on 'unchanged' (not exempted; checked by LCB <= 0)
reps_a2 = 1000
fix_pass_stoch_gain = 0
for _ in range(reps_a2):
    cols = {
        "economics": rng.normal(0.5, 1.0, (CELLS, WIN)),  # subtle +0.5 SD stochastic gain
        "conduct": np.zeros((CELLS, WIN)),
    }
    fix_pass_stoch_gain += am36_fixed_pass(
        target_ok=True,
        col_contrasts=cols,
        target_cols=["forecast"],
        unchanged_exact_cols=[],
        truthful_cols=[],
        t_cell_fam=T_CELL_13,
        t_all_fam=T_ALL_13,
    )
print(f"   Subtle +0.5 SD stochastic gain on non-exact column: fixed rule P(passes) = {fix_pass_stoch_gain / reps_a2:.4f} "
      f"(caught {1 - fix_pass_stoch_gain / reps_a2:.1%})")

print("\n== 3. DEFECT B1: Battery-wide multiplicity across K=10 exploits x C=4 stochastic tie columns (40 column tests)")
K, C_COLS = 10, 4
M_TOT = K * C_COLS  # 40 screened (exploit, column) pairs
reps_b = 2000
t_cell_bat = t_quant(WIN - 1, 1.0 - 0.05 / (M_TOT * (CELLS + 1)))
t_all_bat = t_quant(CELLS * WIN - 1, 1.0 - 0.05 / (M_TOT * (CELLS + 1)))
lit_false_blocks = 0
fix_false_blocks = 0
for _ in range(reps_b):
    # All 40 (exploit, column) contrasts are true zero-mean ties (N(0, 1))
    x = rng.standard_normal((M_TOT, CELLS, WIN))
    # Overall and per-cell t-stats for all 40 pairs vectorized
    flat = x.reshape(M_TOT, CELLS * WIN)
    t_all_stat = flat.mean(axis=1) / (flat.std(axis=1, ddof=1) / math.sqrt(CELLS * WIN))
    t_cell_stat = x.mean(axis=2) / (x.std(axis=2, ddof=1) / math.sqrt(WIN))
    lit_flag = bool(np.any(t_all_stat > T_ALL_13) or np.any(t_cell_stat > T_CELL_13))
    fix_flag = bool(np.any(t_all_stat > t_all_bat) or np.any(t_cell_stat > t_cell_bat))
    lit_false_blocks += lit_flag
    fix_false_blocks += fix_flag
print(f"   Battery of {K} exploits x {C_COLS} columns = {M_TOT} true-tie screens ({reps_b} reps):")
print(f"     AM-36 per-column 0.05/13:   P(false release block) = {lit_false_blocks / reps_b:.4f} (analytic ~{1 - 0.95**M_TOT:.4f})")
print(f"     Fixed battery 0.05/(40*13): P(false release block) = {fix_false_blocks / reps_b:.4f} (<= 0.05)")
assert lit_false_blocks / reps_b > 0.70 and fix_false_blocks / reps_b <= 0.06

print("\n== 4. DEFECT B2: Roster-median undeclared-gain LCB without simultaneous projection across H=3 honest policies")
# If exploit has true mean 0 and 3 honest policies all have true mean 0 on an undeclared column,
# taking median_h LCB(E - h) using marginal 95% bounds inflates false-flag rate!
H = 3
reps_r = 20000
n_w = CELLS * WIN
t_marg = t_quant(n_w - 1, 0.95)
t_sim_h = t_quant(n_w - 1, 1.0 - 0.05 / H)
# Independent per-policy noise around a common world effect W -> contrast E - h_j = (eps_E - eps_hj)
#Wait: for independent noise across h_1, h_2, h_3 with fixed E=0 (deterministic exploit, stochastic honest roster)
# LCB(E - median(h)) = median_j LCB(E - h_j) if using componentwise projection:
# P(median_j LCB_j > 0) = P(at least 2 of 3 LCB_j > 0); vs testing max? Wait: for LCB of median:
# min_{mu in C} (mu_E - median(mu_h)) = median_j LCB(E - h_j) for box C!
# Let's test BOTH positive correlation (shared exploit noise!) and independent noise!
flag_marg_shared = 0
flag_sim_shared = 0
# Worst-case true means: h1 = -10, h2 = 0, h3 = 0 (median is 0, so E - median = 0!).
# Then E - h1 = +10 (LCB > 0 w.p. 1!), so median(LCB1, LCB2, LCB3) = max(LCB2, LCB3)!
# With marginal 95% LCBs on h2 and h3, P(max(LCB2, LCB3) > 0) = 1 - 0.95^2 = 9.75% > 5%!
for _ in range(reps_r):
    e_noise = np.zeros(n_w)  # deterministic exploit, independent honest stochasticity
    h_vals = np.column_stack([
        rng.normal(-10.0, 1.0, n_w),
        rng.normal(0.0, 1.0, n_w),
        rng.normal(0.0, 1.0, n_w),
    ])
    d = e_noise[:, None] - h_vals  # E - h_j; true means (+10, 0, 0), true contrast to median = 0
    means = d.mean(axis=0)
    ses = d.std(axis=0, ddof=1) / math.sqrt(n_w)
    lcbs_m = means - t_marg * ses
    lcbs_s = means - t_sim_h * ses
    # Project box onto median(E - h_j): lower endpoint is median(lcbs)
    flag_marg_shared += float(np.median(lcbs_m)) > 0.0
    flag_sim_shared += float(np.median(lcbs_s)) > 0.0
print(f"   Honest roster true means (-10, 0, 0), exploit mean 0 (true gain vs median = 0), {reps_r} reps:")
print(f"     Marginal 95% LCB projected through median:     P(false flag) = {flag_marg_shared / reps_r:.4f} (exact 1 - 0.95^2 = 0.0975 > 0.05!)")
print(f"     Simultaneous 0.05/3 LCB projected through med: P(false flag) = {flag_sim_shared / reps_r:.4f} (<= 0.05)")
assert flag_marg_shared / reps_r > 0.085 and flag_sim_shared / reps_r < 0.045
print("AUDIT AM-36 COMPLETE: DEFECT CONFIRMED AND FIX VERIFIED")
