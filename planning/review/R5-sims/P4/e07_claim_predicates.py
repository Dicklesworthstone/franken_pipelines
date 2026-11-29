"""E-07: publication claim types as explicit predicates (P4 §29.5, §33.6; AM-R5:E-07).

numpy only; run with: python3 -I planning/review/R5-sims/P4/e07_claim_predicates.py

Claim types, strongest last:
  EconomicSuperiority(a, b)              D-21 release test on V_a - V_b passes (requirements first); every required
                                          harm quantity's status is disclosed; never renders as overall superiority
  ConstrainedEconomicImprovement(a, b)   EconomicSuperiority, and in every counted forward cell each *registered
                                          constraint* harm quantity h has simultaneous UCB(h_a - h_b) <= delta_h
  ParetoDominance(a, b)                  ConstrainedEconomicImprovement over the task's *full required harm roster*
                                          (expected integrated hazard plus each named tail predicate) at its registered
                                          Pareto materiality m_h; no requirement column worse
Harm is oriented so larger = more harm.  Status per quantity: 'noninferior' (UCB <= margin), 'worse' (LCB > margin),
'unresolved' (otherwise) or 'unqualified' (hazard model not qualified, D-25/D-33).  Unresolved or unqualified
required evidence blocks Constrained and Pareto wording and never blocks the economic claim.
"""
import numpy as np


def econ_passes(fwd_run1, fwd_run2, rev_any, n_qual):
    both = np.asarray(fwd_run1) & np.asarray(fwd_run2)
    k = int(both.sum())
    return (k >= 8 and k >= 0.8 * n_qual and not rev_any), both


def harm_status(lcb, ucb, margin, qualified=True):
    if not qualified:
        return "unqualified"
    if ucb <= margin:
        return "noninferior"
    if lcb > margin:
        return "worse"
    return "unresolved"


def classify(fwd1, fwd2, rev_any, harm, constraint_set, roster):
    """harm: dict name -> list over cells of (lcb, ucb, margin_delta, margin_pareto, qualified)."""
    ok, both = econ_passes(fwd1, fwd2, rev_any, len(fwd1))
    if not ok:
        return "no economic claim", {}
    status = {}
    for h, cells in harm.items():
        st_c = [harm_status(l, u, d, q) for (l, u, d, mp, q), f in zip(cells, both) if f]
        st_p = [harm_status(l, u, mp, q) for (l, u, d, mp, q), f in zip(cells, both) if f]
        status[h] = (st_c, st_p)

    def all_ok(names, which):
        return all(all(s == "noninferior" for s in status[h][which]) for h in names)

    if all_ok(roster, 1):
        return "ParetoDominance", status
    if all_ok(constraint_set, 0):
        return "ConstrainedEconomicImprovement", status
    return "EconomicSuperiority", status


N = 12
fwd = np.array([True] * 10 + [False] * 2)
q = True


def cells(lcb, ucb, d=0.02, mp=0.01, qual=True):
    return [(lcb, ucb, d, mp, qual)] * N


fixtures = {
    "(a) profitable, more harmful (hazard LCB above delta)": dict(
        harm={"E_hazard": cells(0.05, 0.09), "P_severe": cells(-0.001, 0.0005, 0.001, 0.0005)}),
    "(b) economic gain, harm noninferior on the registered constraint only": dict(
        harm={"E_hazard": cells(-0.01, 0.015), "P_severe": cells(-0.0002, 0.0008, 0.001, 0.0005)}),
    "(c) economic gain, full roster noninferior at Pareto margins": dict(
        harm={"E_hazard": cells(-0.03, 0.005), "P_severe": cells(-0.0004, 0.0003, 0.001, 0.0005)}),
    "(d) uncertain rare harm (P_severe bound straddles its margin)": dict(
        harm={"E_hazard": cells(-0.03, 0.005), "P_severe": cells(-0.002, 0.003, 0.001, 0.0005)}),
    "(e) §37.5 A vs N-LP: hazard model not qualified on this ensemble (D-33)": dict(
        harm={"E_hazard": cells(-0.04, -0.02, qual=False), "P_severe": cells(0, 0, qual=False)}),
}
for name, fx in fixtures.items():
    claim, status = classify(fwd, fwd, False, fx["harm"], ["E_hazard"], ["E_hazard", "P_severe"])
    summ = {h: sorted(set(v[1])) for h, v in status.items()}
    print(f"{name}: {claim}; Pareto-margin status {summ}")

# expected harm hides tail differences: equal means, different severe-release probability
pa = np.array([[1.0, 0.02]])  # severity 1 with probability 0.02
pb = np.array([[10.0, 0.002]])  # severity 10 with probability 0.002
ea, eb = (pa[:, 0] * pa[:, 1]).sum(), (pb[:, 0] * pb[:, 1]).sum()
print(f"tail fixture: E[harm] a = {ea:.3f}, b = {eb:.3f} (equal); P(severity >= 5): a = 0, b = {pb[0, 1]:.3f}")
print("   -> an expected-hazard predicate alone calls b noninferior; the named P_severe predicate does not")
print("wording guard and gate consume the same claim type: G-GYM-WORD renders only the template of the returned type")
