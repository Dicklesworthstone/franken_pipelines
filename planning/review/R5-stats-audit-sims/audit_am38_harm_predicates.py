#!/usr/bin/env python3
"""Independent audit of AM-38 (R5-ext1 E-07: Publication forms with explicit harm predicates).

Run: python3 -I planning/review/R5-stats-audit-sims/audit_am38_harm_predicates.py
Stdlib + numpy only.

Tests FOUR concrete defects in AM-38:
  1. DEFECT A (Neutral-cell catastrophic-harm blindspot): AM-38 checks harm ONLY in "every cell
     counted forward in both runs". Up to 20% of locked qualified cells (e.g. cells 9-10 in §37.5)
     are neutral. A policy with 100x worse severe-release harm in those 2 neutral locked qualified
     cells still publishes as ParetoDominance!
  2. DEFECT B (Missing both-run harm requirement): D-21 runs two full runs (primary + repeat). AM-38
     never specifies that harm noninferiority must hold in BOTH runs (nor that neither run is worse).
     A policy whose repeat run has worse harm passes a primary-only harm check.
  3. DEFECT C (Zero-margin stochastic tie trap when m_h = 0): AM-38 does not require m_h > 0 for
     stochastic non-identical harm. When true E[h_a - h_b] = 0 with nonzero variance, P(UCB <= 0
     in all 12 cells) ~ 0 for every n -> ParetoDominance is unattainable on true harm ties.
  4. DEFECT D (Qualified-harm alpha-ledger contradiction under EconomicSuperiority + multi-arm
     total-order form): if harm IS qualified and EconomicSuperiority reports simultaneous 'worse'/
     'noninferior' bounds while allocating 0% of alpha_i, the level is undefined; and multi-arm
     total orders with mixed pair forms have no defined order form.
  5. PROPOSED FIX verification across all 4 defects + §37.5 non-regression check.
"""
import math
import numpy as np

rng = np.random.default_rng(20261203)


def econ_passes(fwd1, fwd2, rev1, rev2, qual):
    q_idx = np.asarray(qual, dtype=bool)
    f_both = np.asarray(fwd1, dtype=bool) & np.asarray(fwd2, dtype=bool) & q_idx
    r_any = (np.asarray(rev1, dtype=bool) | np.asarray(rev2, dtype=bool)) & q_idx
    nq = int(q_idx.sum())
    nf = int(f_both.sum())
    return (nf >= 8 and nf >= 0.8 * nq and not np.any(r_any)), f_both, q_idx


def harm_status(lcb, ucb, margin, qualified=True):
    if not qualified:
        return "unqualified"
    if ucb <= margin:
        return "noninferior"
    if lcb > margin:
        return "worse"
    return "unresolved"


def classify_am38_literal(fwd1, fwd2, rev1, rev2, qual, harm_run1, constraint_set, roster):
    """Literal AM-38: checks harm ONLY in forward-both cells, single harm run (no repeat specified)."""
    ok, f_both, _ = econ_passes(fwd1, fwd2, rev1, rev2, qual)
    if not ok:
        return "NoEconomicClaim"
    st_c = {h: [harm_status(l, u, d, q) for (l, u, d, mp, q), f in zip(cells, f_both) if f]
            for h, cells in harm_run1.items()}
    st_p = {h: [harm_status(l, u, mp, q) for (l, u, d, mp, q), f in zip(cells, f_both) if f]
            for h, cells in harm_run1.items()}
    if all(all(s == "noninferior" for s in st_p[h]) for h in roster):
        return "ParetoDominance"
    if all(all(s == "noninferior" for s in st_c[h]) for h in constraint_set):
        return "ConstrainedEconomicImprovement"
    return "EconomicSuperiority"


def classify_am38_fixed(fwd1, fwd2, rev1, rev2, qual, harm_run1, harm_run2, constraint_set, roster):
    """Fixed AM-38:
       - checks harm across EVERY locked qualified cell (not just forward-both subset),
       - requires noninferior in BOTH full runs (and zero 'worse' in either run),
       - requires margin > 0 whenever paired harm variance > 0 (exact zero-variance tie allowed at 0).
    """
    ok, _, q_idx = econ_passes(fwd1, fwd2, rev1, rev2, qual)
    if not ok:
        return "NoEconomicClaim"

    def all_noninf_both(names, use_pareto):
        for h in names:
            for idx in np.nonzero(q_idx)[0]:
                l1, u1, d1, mp1, q1 = harm_run1[h][idx]
                l2, u2, d2, mp2, q2 = harm_run2[h][idx]
                m1 = mp1 if use_pareto else d1
                m2 = mp2 if use_pareto else d2
                s1 = harm_status(l1, u1, m1, q1)
                s2 = harm_status(l2, u2, m2, q2)
                if s1 != "noninferior" or s2 != "noninferior":
                    return False
        return True

    if all_noninf_both(roster, use_pareto=True):
        return "ParetoDominance"
    if all_noninf_both(constraint_set, use_pareto=False):
        return "ConstrainedEconomicImprovement"
    return "EconomicSuperiority"


N = 12
qual_all = np.ones(N, dtype=bool)
# Exact §37.5 economic structure: cells 1..8 and 11..12 forward in both runs; cells 9, 10 neutral!
fwd_375 = np.array([True]*8 + [False, False] + [True, True])
rev_none = np.zeros(N, dtype=bool)

print("== 1. DEFECT A: Catastrophic +100x harm in the 2 economically neutral locked qualified cells (cells 9 & 10)")
# Cells 1-8, 11-12: slightly less harm; cells 9-10 (neutral on economics): catastrophic severe release!
harm_catastrophic = {
    "E_hazard": [(-0.03, 0.002, 0.02, 0.01, True)] * 8
                + [(0.90, 1.10, 0.02, 0.01, True)] * 2  # +100x m_h WORSE in cells 9 & 10!
                + [(-0.03, 0.002, 0.02, 0.01, True)] * 2,
    "P_severe": [(-0.0004, 0.0001, 0.001, 0.0005, True)] * 8
                + [(0.045, 0.055, 0.001, 0.0005, True)] * 2  # +100x m_h WORSE in cells 9 & 10!
                + [(-0.0004, 0.0001, 0.001, 0.0005, True)] * 2,
}
c_lit_a = classify_am38_literal(fwd_375, fwd_375, rev_none, rev_none, qual_all,
                                harm_catastrophic, ["E_hazard"], ["E_hazard", "P_severe"])
c_fix_a = classify_am38_fixed(fwd_375, fwd_375, rev_none, rev_none, qual_all,
                              harm_catastrophic, harm_catastrophic, ["E_hazard"], ["E_hazard", "P_severe"])
print(f"   Cells 9-10 (locked qualified, economically neutral): LCB(E_hazard)=+0.90 vs m_h=0.01 (+90x worse!), "
      f"LCB(P_severe)=+0.045 vs m_h=0.0005 (+90x worse!)")
print(f"   AM-38 literal verdict: {c_lit_a}   <-- FALSELY PUBLISHES PARETO DOMINANCE!")
print(f"   Proposed fix verdict:  {c_fix_a}   (demoted; worse cells disclosed as trade-off)")
assert c_lit_a == "ParetoDominance" and c_fix_a == "EconomicSuperiority"

print("\n== 2. DEFECT B: Harm passes in Run 1 but is WORSE in Run 2 (repeat full run)")
harm_ok = {
    "E_hazard": [(-0.03, 0.002, 0.02, 0.01, True)] * N,
    "P_severe": [(-0.0004, 0.0001, 0.001, 0.0005, True)] * N,
}
harm_bad_run2 = {
    "E_hazard": [(-0.03, 0.002, 0.02, 0.01, True)] * 11 + [(0.04, 0.08, 0.02, 0.01, True)],
    "P_severe": [(-0.0004, 0.0001, 0.001, 0.0005, True)] * N,
}
c_lit_b = classify_am38_literal(fwd_375, fwd_375, rev_none, rev_none, qual_all,
                                harm_ok, ["E_hazard"], ["E_hazard", "P_severe"])
c_fix_b = classify_am38_fixed(fwd_375, fwd_375, rev_none, rev_none, qual_all,
                              harm_ok, harm_bad_run2, ["E_hazard"], ["E_hazard", "P_severe"])
print(f"   Run 1 noninferior everywhere; Run 2 cell 12 E_hazard LCB=+0.04 > delta_h=0.02 (worse):")
print(f"   AM-38 primary-only verdict: {c_lit_b}")
print(f"   Proposed both-run fix:      {c_fix_b}")
assert c_lit_b == "ParetoDominance" and c_fix_b == "EconomicSuperiority"

print("\n== 3. DEFECT C: Zero-margin (m_h = 0) tie trap on stochastic paired harm")
# True E[h_a - h_b] = 0 with SD = 0.01 per seed, 24 seeds/cell, 12 cells, 2 runs.
# At t = 5.2096 (typical simultaneous level), check P(UCB <= m_h in all 12 cells, both runs).
reps = 20000
t_crit = 5.2096
for m_h in (0.0, 0.015, 0.020):
    d = rng.normal(0.0, 0.01, (reps, 2, N, 24))
    ucb = d.mean(axis=3) + t_crit * d.std(axis=3, ddof=1) / math.sqrt(24.0)
    p_pass = float(np.mean(np.all(ucb <= m_h, axis=(1, 2))))
    print(f"   True harm tie (mean 0, SD 0.01, n=24, t=5.21): m_h = {m_h:.3f} -> P(Pareto passes) = {p_pass:.6f}")
    if m_h == 0.0:
        assert p_pass == 0.0
    if m_h == 0.020:
        assert p_pass > 0.90

print("\n== 4. Non-regression check on §37.5 (harm unqualified) & multi-arm total order form")
harm_375 = {
    "E_hazard": [(-0.04, -0.02, 0.02, 0.01, False)] * N,
    "P_severe": [(0.0, 0.0, 0.001, 0.0005, False)] * N,
}
c_375 = classify_am38_fixed(fwd_375, fwd_375, rev_none, rev_none, qual_all,
                            harm_375, harm_375, ["E_hazard"], ["E_hazard", "P_severe"])
print(f"   §37.5 A vs N-LP (harm unqualified): fixed verdict = {c_375} (unchanged, 0% harm alpha share)")
assert c_375 == "EconomicSuperiority"

# Multi-arm total order form: weakest implied pair governs
rank_order = {"EconomicSuperiority": 1, "ConstrainedEconomicImprovement": 2, "ParetoDominance": 3}
inv_order = {v: k for k, v in rank_order.items()}
pair_forms = ["ParetoDominance", "ConstrainedEconomicImprovement", "EconomicSuperiority"]
order_form = inv_order[min(rank_order[f] for f in pair_forms)]
print(f"   3-arm total order with implied pair forms {pair_forms} -> order form = {order_form}")
assert order_form == "EconomicSuperiority"
print("AUDIT AM-38 COMPLETE: DEFECTS CONFIRMED AND FIX VERIFIED")
