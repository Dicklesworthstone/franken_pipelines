#!/usr/bin/env python3
"""E-17 / X-03: a decision-sufficiency certificate on the Prover confounding fixture (numpy only).

Run: python3 -I planning/review/R5-sims/P2/e17_decision_sufficiency.py

Illustrative [DESIGN] values in $k over the decision horizon. A 0.2% monthly imbalance (KA-MEAS-01 scale) fits each
world equally well: the common receipt bias and the loss rate enter only through lambda + b_R - rho*b_D (Section 14.9).
Worlds: bias (common receipt-meter bias), leak (physical loss), timing (an accounting accrual that reverses).
Actions: a0 do nothing; a1 witness calibration of the receipt meter, then a targeted survey only if the meter
clears; a2 untargeted leak survey first.

Certificate on world set W: a* is certified when, in every w in W, V(a*, w) - max_{b != a*} V(b, w) >= margin > 0.
Otherwise report the optimal-action set and the world partition that separates its members.
"""
import numpy as np

A = ["a0 do nothing", "a1 verify, then targeted survey", "a2 untargeted survey"]
W = ["bias", "leak", "timing"]
cal, survey, recov, loss, found, delay = 40.0, 150.0, 540.0, 300.0, 400.0, 20.0
p_targeted, p_untargeted = 0.9, 0.5
V = np.array([
    # bias                   leak                                                   timing
    [0.0,                    -loss,                                                 0.0],
    [-cal + recov,           -cal - survey + p_targeted * found - loss - delay,     -cal - survey],
    [-survey,                -survey + p_untargeted * found - loss,                 -survey],
])
print("Value table ($k):")
for i, a in enumerate(A):
    print(f"   {a:34s}" + "".join(f"{V[i, j]:9.1f}" for j in range(3)))


def certify(V, worlds):
    cols = [W.index(w) for w in worlds]
    sub = V[:, cols]
    best = sub.argmax(axis=0)
    opt_set = sorted(set(best.tolist()))
    if len(opt_set) == 1:
        a = opt_set[0]
        others = np.delete(sub, a, axis=0)
        margin = float((sub[a] - others.max(axis=0)).min())
        return a, margin, opt_set
    return None, None, opt_set


a, m, s = certify(V, ["bias", "leak"])
print(f"W1 = {{bias, leak}}: certified {A[a]!r}, lower bound on advantage = {m:.1f} over every alternative and world")
assert a == 1 and abs(m - 100.0) < 1e-9

# an observation that identifies the cause within W1 has entropy 1 bit at a 50/50 prior but zero decision value
prior = np.array([0.5, 0.5])
sub = V[:, :2]
evpi = float(prior @ sub.max(axis=0) - (sub @ prior).max())
print(f"   identifying bias vs leak: entropy reduction 1.000 bit at 50/50, EVPI = {evpi:.1f} (no decision value)")
assert abs(evpi) < 1e-12

a, m, s = certify(V, ["bias", "leak", "timing"])
print(f"W2 = W1 + timing: no certificate; optimal-action set = {[A[i] for i in s]}")
print("   separating partition: timing versus {bias, leak}")
assert a is None and s == [0, 1]

# illustrative uniform prior over W2, only to show a focused VOI ranking (the certificate itself is probability-free)
pr = np.ones(3) / 3
base = float((V @ pr).max())
evpi2 = float(pr @ V.max(axis=0) - base)
# observation T reveals timing versus not-timing
post_not = np.array([0.5, 0.5, 0.0])
ev_T = pr[2] * V[:, 2].max() + (1 - pr[2]) * (V @ post_not).max()
# observation C reveals bias versus {leak, timing}
post_lt = np.array([0.0, 0.5, 0.5])
ev_C = pr[0] * V[:, 0].max() + (1 - pr[0]) * (V @ post_lt).max()
print(f"   uniform prior: max_a E V = {base:.2f}, EVPI = {evpi2:.2f}, EVSI(timing test) = {ev_T - base:.2f}, "
      f"EVSI(bias test) = {ev_C - base:.2f}")
assert abs((ev_T - base) - evpi2) < 1e-9

# changing a hard constraint (no survey crew in the horizon) invalidates the old certificate
V2 = V.copy()
V2[1, 1] = -cal - loss                    # a1 can only calibrate; the leak continues
V2[2, :] = -np.inf                        # a2 infeasible
a, m, s = certify(V2, ["bias", "leak"])
print(f"W1 with 'no survey crew': certificate becomes {('none; set ' + str([A[i] for i in s])) if a is None else A[a]}")
assert a is None
print("OK")
