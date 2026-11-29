#!/usr/bin/env python3
"""R5 C-13: the realized build-multiple denominator and the KILL-OSN-MULT aggregation rule.

Run: python3 -I planning/review/R5-sims/P3d/c13_build_multiple.py
numpy plus the stdlib only. Every figure the plan quotes for C-13 is printed and asserted here.
"""
from fractions import Fraction as F

import numpy as np


def old_formula(C, M, E, s):
    """The pre-R5 §27.6 definition: (C*M)/(E*s), E already sanctioned first-full-year EBITDA."""
    return (C * M) / (E * s)


def realized_multiple(capital, ebitda):
    """R5 definition: realized in-scope capital / realized in-scope normalized EBITDA."""
    return capital / ebitda


# 1. The review's counterexample: sanctioned capex 400, sanctioned EBITDA 80 (already at 80% subscription),
#    no overrun (M = 1), realized subscription still 80%.
C, E, M, s = F(400), F(80), F(1), F(4, 5)
sanction = C / E
old = old_formula(C, M, E, s)
new = realized_multiple(C * M, E)  # unchanged economics: realized EBITDA = sanctioned EBITDA
print(f"sanctioned multiple 400/80 = {sanction} = {float(sanction):.2f}x")
print(f"old formula (C*M)/(E*s) with unchanged s = 0.8: {old} = {float(old):.2f}x  (subscription applied twice)")
print(f"R5 formula realized capital / realized EBITDA: {new} = {float(new):.2f}x")
assert sanction == 5 and old == F(25, 4) and float(old) == 6.25 and new == 5

# 2. Subscription sensitivity on scalable contribution margin, fixed costs separate.
#    Sanction: contribution margin CM = 100 at s_sanction = 0.8, fixed costs FC = 20, EBITDA 80.
CM, FC, s_sanc = F(100), F(20), F(4, 5)
for s_real in (F(4, 5), F(3, 5)):
    ebitda_ref = CM * (s_real / s_sanc) - FC           # R5 reference-denominator sensitivity
    ebitda_prop = (CM - FC) * (s_real / s_sanc)        # naive: EBITDA proportional to utilization
    print(f"s_real = {float(s_real):.1f}: EBITDA = CM*s_real/s_sanc - FC = {float(ebitda_ref):.2f} -> "
          f"{float(C / ebitda_ref):.4f}x; naive proportional EBITDA {float(ebitda_prop):.2f} -> "
          f"{float(C / ebitda_prop):.4f}x; old formula {float(old_formula(C, 1, E, s_real)):.4f}x")
assert C / (CM * F(3, 5) / s_sanc - FC) == F(400, 55)
assert round(float(F(400, 55)), 2) == 7.27
assert round(float(old_formula(C, 1, E, F(3, 5))), 2) == 8.33
assert round(float(C / ((CM - FC) * F(3, 4))), 2) == 6.67

# 3. Aggregation: mean of ratios, ratio of totals and median answer different questions.
#    Completed projects (capital, normalized EBITDA); one cancelled project with sunk capital and no EBITDA.
completed = np.array([[100.0, 20.0], [100.0, 4.0], [200.0, 40.0]])
cancelled_capital = 50.0
ratios = completed[:, 0] / completed[:, 1]
mean_of_ratios = ratios.mean()
ratio_of_totals = completed[:, 0].sum() / completed[:, 1].sum()
median = np.median(ratios)
all_in = (completed[:, 0].sum() + cancelled_capital) / completed[:, 1].sum()
print(f"project multiples {ratios.tolist()}")
print(f"mean of ratios {mean_of_ratios:.4f}x; ratio of totals {ratio_of_totals:.4f}x; median {median:.4f}x; "
      f"all-in ratio with cancelled capital {all_in:.4f}x; cancelled capital {cancelled_capital}")
assert abs(mean_of_ratios - 35 / 3) < 1e-12        # 11.67x: would fire an "average > 8x" kill
assert abs(ratio_of_totals - 6.25) < 1e-12         # 6.25x: would not
assert median == 5.0
assert abs(all_in - 450 / 64) < 1e-12              # 7.03x
print("C-13 checks: OK")
