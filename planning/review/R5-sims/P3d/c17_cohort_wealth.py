#!/usr/bin/env python3
"""R5 C-17: capital-program value for a fixed initial ownership cohort, against "PV per unit".

Run: python3 -I planning/review/R5-sims/P3d/c17_cohort_wealth.py

Toy entity: enterprise value 1,000, no debt, 100 units held by the initial cohort; intrinsic value 10 per unit.
"""
from fractions import Fraction as F

EV0, N0 = F(1000), F(100)


def cohort_wealth(ev, debt, units_out, cohort_units_left, cash_to_cohort):
    """Initial cohort's wealth: its retained units at equity value per unit, plus cash it received."""
    equity_per_unit = (ev - debt) / units_out
    return cohort_units_left * equity_per_unit + cash_to_cohort, equity_per_unit


base, _ = cohort_wealth(EV0, 0, N0, N0, 0)
assert base == 1000

# (a) Fair-value buyback: 10 units at 10, paid from 100 of enterprise cash.
w, epu = cohort_wealth(EV0 - 100, 0, N0 - 10, N0 - 10, F(100))
print(f"(a) fair-value buyback: equity/unit {float(epu)}, cohort wealth {float(w)} (delta {float(w - base)})")
assert epu == 10 and w == base

# (b) Below-value buyback: 10 units at 8.
w, epu = cohort_wealth(EV0 - 80, 0, N0 - 10, N0 - 10, F(80))
cont_gain = (N0 - 10) * (epu - 10)
exit_loss = 10 * (8 - 10)
print(f"(b) buyback at 8: equity/unit {float(epu):.4f}; continuing holders {float(cont_gain):+.1f}; exiting holders "
      f"{exit_loss:+d}; aggregate delta {float(w - base)}")
assert w == base and cont_gain == 20 and exit_loss == -20

# (c) Debt-financed distribution of 200 (fair-value debt): EV unchanged, debt 200.
w, epu = cohort_wealth(EV0, F(200), N0, N0, F(200))
naive_per_unit = EV0 / N0 + 2                     # enterprise PV per unit plus the distribution, debt omitted
print(f"(c) debt-financed distribution: equity/unit {float(epu)}, cohort wealth {float(w)}; "
      f"enterprise-PV-per-unit view {float(naive_per_unit)} (spurious +{float(naive_per_unit/10 - 1):.0%})")
assert w == base and naive_per_unit == 12

# (d) Debt-financed fair-value buyback of 10 units at 10.
w, epu = cohort_wealth(EV0, F(100), N0 - 10, N0 - 10, F(100))
naive = EV0 / (N0 - 10)
print(f"(d) debt-financed buyback: equity/unit {float(epu)}, cohort wealth {float(w)}; enterprise PV per unit "
      f"{float(naive):.4f} if the new debt claim is omitted")
assert w == base and epu == 10 and round(float(naive), 2) == 11.11

# (e) Fair-value issue of 10 units at 10, proceeds invested at zero NPV: neutral before costs.
w_issue = (N0) * ((EV0 + 100) / (N0 + 10))
assert w_issue == base
print(f"(e) fair-value issue: cohort wealth {float(w_issue)} (neutral before costs)")
print("C-17 checks: OK")
