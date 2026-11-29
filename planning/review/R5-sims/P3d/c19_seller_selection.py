#!/usr/bin/env python3
"""R5 C-19: seller selection and conditional diligence, on Appendix D.5's numbers.

Run: python3 -I planning/review/R5-sims/P3d/c19_seller_selection.py

D.5 assumes the low bid (1,000) is accepted with P = 0.4 independent of the hidden liability (150, prior 0.15);
expected synergies 56. Here acceptance may depend on the seller's private type.
"""
from fractions import Fraction as F

SYN, LIAB, q = F(56), F(150), F(3, 20)
GAIN_CLEAN, GAIN_LIAB = SYN, SYN - LIAB          # value of the low bid when accepted: +56 or -94


def ev_low_bid(p_acc_clean, p_acc_liab):
    return (1 - q) * p_acc_clean * GAIN_CLEAN + q * p_acc_liab * GAIN_LIAB


# 1. Independent acceptance reproduces D.5.
ev_ind = ev_low_bid(F(2, 5), F(2, 5))
print(f"independent acceptance 0.4: EV(bid lower) = {float(ev_ind)}")
assert ev_ind == F(67, 5)

# 2. Adverse selection with the same marginal acceptance rate 0.4: every liability-bearing seller accepts.
p_liab = F(1)
p_clean = (F(2, 5) - q * p_liab) / (1 - q)        # keeps P(accept) = 0.4
assert (1 - q) * p_clean + q * p_liab == F(2, 5)
ev_adv = ev_low_bid(p_clean, p_liab)
post_liab = q * p_liab / F(2, 5)
print(f"adverse selection (P(accept|liability) = 1, P(accept|clean) = {float(p_clean):.4f}): "
      f"P(liability | accepted) = {float(post_liab)}, EV(bid lower) = {float(ev_adv)}")
assert post_liab == F(3, 8) and ev_adv == F(-1, 10)  # walking (0) now beats bidding lower

# 3. The extreme the review names: only liability-bearing sellers accept.
ev_only_liab = ev_low_bid(F(0), F(1))
print(f"only liability-bearing sellers accept: EV(bid lower) = {float(ev_only_liab)}")
assert ev_only_liab == F(-141, 10)

# 4. Diligence that arrives after the bid is irrevocable cannot change the bid: its EVSI for the bid decision is 0.
ev_bid_now = max(ev_ind, F(0))
ev_bid_with_late_diligence = max(ev_ind, F(0))    # the action is fixed before the signal arrives
assert ev_bid_with_late_diligence - ev_bid_now == 0
print("diligence after an irrevocable bid: EVSI for the bid decision = 0")

# 5. An indemnity is a claim with collection risk: an escrow of 100 against the 150 liability, collectible with
#    probability 0.5 when the seller is distressed (assumed correlated with the liability state).
escrow, p_collect = F(100), F(1, 2)
recovered = p_collect * min(escrow, LIAB)
ev_with_escrow = (1 - q) * F(2, 5) * GAIN_CLEAN + q * F(2, 5) * (GAIN_LIAB + recovered)
print(f"escrow 100 collectible w.p. 0.5 in the liability state: EV(bid lower) = {float(ev_with_escrow)} "
      f"(full-collection assumption would give {float((1 - q) * F(2,5) * GAIN_CLEAN + q * F(2,5) * (GAIN_LIAB + escrow))})")
assert ev_with_escrow == F(67, 5) + q * F(2, 5) * 50
print("C-19 checks: OK")
