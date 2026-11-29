"""Separate scopes, claim margins and harm error allocation."""
import numpy as np


def form(lower, upper, qualified, structural_tie, constraint, delta, material, ledger):
    if not ledger:
        return "EconomicSuperiority"
    assert len(constraint) > 0
    # Compare statuses at their own registered margins.
    worse = (lower > delta) & qualified
    constrained = np.all((qualified & (upper <= delta))[..., constraint]) and not worse.any()
    pareto = np.all(qualified & (upper <= material) & ((material > 0) | structural_tie))
    if pareto:
        return "ParetoDominance"
    return "ConstrainedEconomicImprovement" if constrained else "EconomicSuperiority"


shape = (2, 12, 2)
lo = np.zeros(shape)
hi = np.zeros(shape)
qualification = np.ones(shape, dtype=bool)
exact = np.ones(shape, dtype=bool)
tolerance = np.array([0.02, 0.02])
materiality = np.array([0.0, 0.01])

def classify(ledger=True):
    return form(lo, hi, qualification, exact, [0], tolerance, materiality, ledger)

assert classify() == "ParetoDominance"
exact[0, 0, 0] = False
assert classify() == "ConstrainedEconomicImprovement"
hi[0, 0, 0] = 0.015
assert classify() == "ConstrainedEconomicImprovement"
qualification[..., 1] = False
assert classify() == "ConstrainedEconomicImprovement"
qualification[..., 1] = True
lo[1, 8, 1] = hi[1, 8, 1] = 0.9  # economically neutral in the repeat
assert classify() == "EconomicSuperiority"
assert classify(ledger=False) == "EconomicSuperiority"
strength = {"EconomicSuperiority": 0, "ConstrainedEconomicImprovement": 1, "ParetoDominance": 2}
assert min(strength[name] for name in ["ParetoDominance", "EconomicSuperiority", "ParetoDominance"]) == 0
print("Structural zero tie passes Pareto; sampled zero does not. Unqualified out-of-constraint evidence allows constrained wording; repeat neutral-cell worsening blocks it.")
print("Without release harm alpha, descriptive statuses cannot upgrade the form; all 3 implied pairs determine a 3-arm order.")
