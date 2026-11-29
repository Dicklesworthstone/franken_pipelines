"""C-09: make-up credits as vintaged lots, versus the scalar bank. numpy only; python3 -I c09_makeup_vintages.py

[HYP inputs] MVC 100 units a period; deficiency fee $2.00/unit; a credit offsets the fee on excess volume at the
fee basis of its origin lot; make-up window 3 periods after origin; FIFO priority. Credits arise on payment.
"""
import numpy as np

MVC, FEE, WINDOW = 100.0, 2.00, 3


def scalar_bank(V):
    bank, used = 0.0, []
    for v in V:
        u = min(bank, max(0.0, v - MVC))
        bank = bank + max(0.0, MVC - v) - u
        used.append(u)
    return np.array(used)


def lot_bank(V, paid=None):
    lots, used = [], []   # each lot: [origin, remaining, fee_basis]
    for p, v in enumerate(V):
        lots = [l for l in lots if p - l[0] <= WINDOW and l[1] > 0]  # expire
        excess = max(0.0, v - MVC)
        u = 0.0
        for l in lots:  # FIFO
            d = min(l[1], excess - u)
            l[1] -= d
            u += d
        used.append(u)
        if v < MVC and (paid is None or paid[p]):
            lots.append([p, MVC - v, FEE])
    return np.array(used)


# A: deficiency early, recovery after expiry; B: same deficiency late, recovery inside the window
VA = [60, 100, 100, 100, 100, 140]
VB = [100, 100, 60, 100, 100, 140]
for name, V in (("A", VA), ("B", VB)):
    s, l = scalar_bank(V), lot_bank(V)
    print(name, "bank before recovery: 40 units; scalar credits used", s.sum(), "-> $", FEE * s.sum(),
          "; vintaged", l.sum(), "-> $", FEE * l.sum())
paid = [False, True, True, True, True, True]
print("unpaid deficiency invoice in A, recovery in period 2:", lot_bank([60, 140, 100, 100, 100, 100], paid).sum(),
      "units credited (scalar gives", scalar_bank([60, 140, 100, 100, 100, 100]).sum(), ")")
