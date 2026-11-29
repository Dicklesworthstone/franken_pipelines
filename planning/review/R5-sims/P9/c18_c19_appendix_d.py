#!/usr/bin/env python3
"""R5 C-18 and C-19 (P9 side, Appendix D.0, D.3, D.5): exact VOI by rational enumeration.

Run: python3 -I planning/review/R5-sims/P9/c18_c19_appendix_d.py   (numpy and the standard library only)

Inputs are the Appendix D cards' [HYP, illustrative] values. Exact enumeration has no Monte Carlo error, so the
numerical status of a card is the exact sign of net VOI. Parameter robustness, model adequacy and materiality are
reported separately.
"""
from fractions import Fraction as F

import numpy as np


def best(rows, probs):
    return max(sum(p * v for p, v in zip(probs, r)) for r in rows)


def evsi(rows, prior, acc):
    """Two states, symmetric binary signal with accuracy acc."""
    ev0 = best(rows, prior)
    tot = F(0)
    for lik in ((acc, 1 - acc), (1 - acc, acc)):
        joint = [prior[0] * lik[0], prior[1] * lik[1]]
        tot += max(joint[0] * r[0] + joint[1] * r[1] for r in rows)
    return tot - ev0, ev0


# D.3 OpenSeasonStage: high (0.55) +180 if built, low -150; no-build 0; pure signal accuracy 0.9; cost 2 + delay 3.
rows3 = [(F(180), F(-150)), (F(0), F(0))]
prior3 = (F(55, 100), F(45, 100))
g3, ev3 = evsi(rows3, prior3, F(9, 10))
evpi3 = prior3[0] * 180 - ev3
print(f"D.3 EV(build now) = {float(ev3)}; EVPI = {float(evpi3)}; EVSI(pure signal, a=0.9) = {float(g3)}; "
      f"net = {float(g3 - 5)}")
assert ev3 == F(63, 2) and evpi3 == F(135, 2) and g3 == F(1017, 20)

# D.5 AcquisitionBid.
syn = F(6, 10) * 80 + F(4, 10) * 20             # 56
q = F(15, 100)
acc = F(9, 10)
row_ask = (1000 + syn - 1050, 1000 + syn - 1050 - 150)
row_low = (F(2, 5) * (syn), F(2, 5) * (syn - 150))
rows5 = [row_ask, row_low, (F(0), F(0))]
g5, ev5 = evsi(rows5, (1 - q, q), acc)
evpi5 = (1 - q) * row_low[0] - ev5
net5 = g5 - 3
print(f"D.5 EV(bid lower) = {float(ev5)}; EVPI = {float(evpi5)}; EVSI = {g5} = {float(g5)}; net = {net5} = {float(net5)}")
assert ev5 == F(67, 5) and evpi5 == F(141, 25) and g5 == F(793, 250) and net5 == F(43, 250)
print("D.5 NumericalStatus: exact, SE 0, net EVSI Positive (+0.172)")

# Parameter robustness: net EVSI as a function of diligence accuracy and cost.
a_star = None
for a in np.linspace(0.80, 0.99, 19001):
    g, _ = evsi(rows5, (1 - q, q), F(a).limit_denominator(10**7))
    if g >= 3 and a_star is None:
        a_star = a
print(f"D.5 accuracy at which net EVSI reaches 0 (cost 3.00): {a_star:.4f}")
a_exact = F(2204, 2468)  # EVSI = 24.68a - 19.04 for a >= 0.7715
assert abs(float(a_exact) - 0.893031) < 1e-6
for a in (F(88, 100), F(9, 10), F(92, 100)):
    g, _ = evsi(rows5, (1 - q, q), a)
    print(f"   accuracy {float(a):.2f}: net EVSI = {float(g - 3):+.4f}")
lo, _ = evsi(rows5, (1 - q, q), F(88, 100))
hi, _ = evsi(rows5, (1 - q, q), F(92, 100))
assert lo - 3 < 0 < hi - 3
print("   over the illustrative accuracy interval [0.88, 0.92] the sign straddles zero: ParameterRobustness = not robust")
print(f"   materiality: net 0.172 is {float(net5 / ev5):.2%} of the chosen alternative's EV 13.4")

# C-19 adverse selection: liability-bearing sellers always accept the low bid; marginal acceptance stays 0.4.
p_acc_L = F(1)
p_acc_C = (F(2, 5) - q * p_acc_L) / (1 - q)
ev_low_as = (1 - q) * p_acc_C * syn + q * p_acc_L * (syn - 150)
post_L = q * p_acc_L / F(2, 5)
print(f"C-19 adverse selection: P(accept|clean) = {float(p_acc_C):.6f}; EV(bid lower) = {float(ev_low_as):+.4f}; "
      f"P(liability | accepted) = {float(post_L):.4f} vs flip 56/150 = {56 / 150:.4f}")
assert p_acc_C == F(5, 17) and ev_low_as == F(-1, 10) and post_L == F(3, 8)
print("OK")
