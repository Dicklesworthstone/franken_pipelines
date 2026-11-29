#!/usr/bin/env python3
"""R5 C-11: ReturnOnRateBase versus EarnedEquityReturn, and the ID-swap mutation.

Run: python3 -I planning/review/R5-sims/P3d/c11_return_metrics.py
"""
from fractions import Fraction as F


def return_on_rate_base(op_income, rate_base):
    return op_income / rate_base


def earned_equity_return(op_income, debt_return, rate_base, equity_share):
    return (op_income - debt_return) / (rate_base * equity_share)


rb, eq, oi, debt = F(100), F(1, 2), F(10), F(5, 2)
ror = return_on_rate_base(oi, rb)
eer = earned_equity_return(oi, debt, rb, eq)
print(f"ReturnOnRateBase = 10/100 = {float(ror):.2%}")
print(f"EarnedEquityReturn = (10 - 2.5)/(100 * 0.5) = {float(eer):.2%}")
assert ror == F(1, 10) and eer == F(3, 20)

# The pre-R5 §25.7 row named "Return on rate base" computed the equity construction:
legacy = (oi - debt) / (rb * eq)
assert legacy == eer and legacy != ror
print(f"pre-R5 'Return on rate base' row = {float(legacy):.2%}: the equity construction under a total-capital name")

# ID-swap mutation: a consumer that requires a same-basis benchmark must refuse the swapped value.
REGISTRY = {"ReturnOnRateBase": {"basis": "total_capital"}, "EarnedEquityReturn": {"basis": "equity"}}


def admit(metric_id, value_basis, benchmark_basis):
    """A comparison is admitted only if the metric's registered basis matches both the value and the benchmark."""
    reg = REGISTRY[metric_id]["basis"]
    return reg == value_basis == benchmark_basis


assert admit("EarnedEquityReturn", "equity", "equity")
assert not admit("ReturnOnRateBase", "equity", "equity")      # swapped ID on an equity value: refused
assert not admit("EarnedEquityReturn", "total_capital", "total_capital")
print("C-11 checks: OK")
