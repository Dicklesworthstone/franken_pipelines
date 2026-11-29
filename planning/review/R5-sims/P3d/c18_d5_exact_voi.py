#!/usr/bin/env python3
"""R5 C-18: Appendix D.5 by exact rational enumeration, and the separate parameter-robustness status.

Run: python3 -I planning/review/R5-sims/P3d/c18_d5_exact_voi.py

D.5 inputs (P9 Appendix D.5, read 2026-11-28): ask 1,050; standalone value 1,000; synergies 80 (P = 0.6) or 20,
so 56 expected; hidden liability 150 with P = 0.15; a lower bid of 1,000 is accepted with P = 0.4, independent of the
liability; diligence accuracy 0.9 both ways; diligence cost 3.00; walk away (DoNothing) = 0.
"""
from fractions import Fraction as F

import numpy as np

STANDALONE, ASK, LOW_BID, LIAB = F(1000), F(1050), F(1000), F(150)
SYN = F(6, 10) * 80 + F(4, 10) * 20          # 56
P_ACCEPT = F(2, 5)
COST = F(3)


def payoffs(q):
    """Return {alternative: (value if no liability, value if liability)} for liability prior q (unused here)."""
    bid_ask = (STANDALONE + SYN - ASK, STANDALONE + SYN - ASK - LIAB)
    bid_low = (P_ACCEPT * (STANDALONE + SYN - LOW_BID), P_ACCEPT * (STANDALONE + SYN - LOW_BID - LIAB))
    walk = (F(0), F(0))
    return {"bid_ask": bid_ask, "bid_low": bid_low, "walk": walk}


def ev_no_info(q):
    p = payoffs(q)
    return max((1 - q) * v0 + q * v1 for v0, v1 in p.values())


def ev_with_signal(q, a):
    """Symmetric signal with accuracy a: 'clean' or 'liability'."""
    p = payoffs(q)
    total = F(0)
    for p_noliab, p_liab in (((1 - q) * a, q * (1 - a)), ((1 - q) * (1 - a), q * a)):  # joint probs per signal
        total += max(p_noliab * v0 + p_liab * v1 for v0, v1 in p.values())
    return total


def evpi(q):
    p = payoffs(q)
    return (1 - q) * max(v[0] for v in p.values()) + q * max(v[1] for v in p.values()) - ev_no_info(q)


q0, a0 = F(3, 20), F(9, 10)
p = payoffs(q0)
print({k: (float(v[0]), float(v[1]), float((1 - q0) * v[0] + q0 * v[1])) for k, v in p.items()})
ev0 = ev_no_info(q0)
evsi = ev_with_signal(q0, a0) - ev0
net = evsi - COST
print(f"EV(best, no info) = {ev0} = {float(ev0)}; EVPI = {evpi(q0)} = {float(evpi(q0))}")
print(f"gross EVSI = {evsi} = {float(evsi):.6f}; net EVSI = {net} = {float(net):.6f}")
assert ev0 == F(67, 5) and evpi(q0) == F(141, 25)
assert evsi == F(793, 250) and net == F(43, 250)
# Exact enumeration: there is no Monte Carlo sampling error, so numerical SE = 0 and the sign is resolved.
numerical_se = 0
assert net > 2 * numerical_se
print("NumericalStatus: Exact (SE = 0); sign of net EVSI: Positive")

# The pre-R5 D.0 rule assumed SE = 0.1 and called D.5 Indeterminate because 0.172 < 0.2:
assert net < 2 * F(1, 10)
print("pre-R5 D.0 rule with an assumed SE of 0.1 -> Indeterminate (the defect C-18 removes)")

# ParameterRobustness: net EVSI as a function of diligence accuracy and of the liability prior.
a_star = None
for a in np.linspace(0.80, 1.00, 2001):
    n = float(ev_with_signal(q0, F(a).limit_denominator(10**6)) - ev0 - COST)
    if n >= 0 and a_star is None:
        a_star = a
# closed form on the D.5 branch: net(a) = 24.68 a - 22.04
a_zero = F(2204, 2468)
assert ev_with_signal(q0, a_zero) - ev0 - COST == 0
print(f"net EVSI crosses zero at accuracy a = {float(a_zero):.6f} (grid first non-negative {a_star:.4f})")

q_zero = None
for q in (F(k, 10000) for k in range(1000, 2001)):
    n = ev_with_signal(q, a0) - ev_no_info(q) - COST
    if n >= 0:
        q_zero = q
        break
# closed form on the D.5 branch (bid lower optimal without information): net(q) = 36.08 q - 5.24
q_exact = F(524, 3608)
assert ev_with_signal(q_exact, a0) - ev_no_info(q_exact) - COST == 0
print(f"net EVSI crosses zero at liability prior q = {float(q_exact):.6f} (grid first non-negative {float(q_zero)})")

for lo, hi, name in ((F(17, 20), F(19, 20), "accuracy"), (F(22, 25), F(23, 25), "accuracy (P9 D.5 interval)")):
    n_lo = ev_with_signal(q0, lo) - ev0 - COST
    n_hi = ev_with_signal(q0, hi) - ev0 - COST
    print(f"{name} interval [{float(lo)}, {float(hi)}]: net EVSI {float(n_lo):+.4f} .. {float(n_hi):+.4f}")
    assert n_lo < 0 < n_hi
for lo, hi in ((F(1, 10), F(1, 5)),):
    n_lo = ev_with_signal(lo, a0) - ev_no_info(lo) - COST
    n_hi = ev_with_signal(hi, a0) - ev_no_info(hi) - COST
    print(f"liability-prior interval [{float(lo)}, {float(hi)}]: net EVSI {float(n_lo):+.4f} .. {float(n_hi):+.4f}")
    assert n_lo < 0 < n_hi
print("ParameterRobustness over either registered interval: NotRobust (sign changes); NumericalStatus stays Exact")

# D.3 / §26.5 pure-signal example re-checked exactly (KA-DEC-01 values), for the side-by-side fixture.
prior, acc, hi_v, lo_v = F(55, 100), F(9, 10), F(180), F(-150)
ev_build = prior * hi_v + (1 - prior) * lo_v
p_high_sig = prior * acc + (1 - prior) * (1 - acc)
ev_season = max(F(0), prior * acc * hi_v + (1 - prior) * (1 - acc) * lo_v) + \
    max(F(0), prior * (1 - acc) * hi_v + (1 - prior) * acc * lo_v)
evsi_d3 = ev_season - max(ev_build, F(0))
print(f"D.3 pure signal: EV(FID now) = {float(ev_build)}, P('high') = {float(p_high_sig)}, EVSI = {float(evsi_d3)}")
assert ev_build == F(63, 2) and evsi_d3 == F(1017, 20)  # 50.85
print("C-18 checks: OK")
