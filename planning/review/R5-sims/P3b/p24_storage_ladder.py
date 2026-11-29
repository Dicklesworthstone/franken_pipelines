"""P-24: storage fidelity rungs. numpy only; python3 -I p24_storage_ladder.py

[HYP inputs] Two fields with 10 Bcf of working gas each.
- Depleted field: base gas 10 Bcf; constant Z, so reservoir pressure is proportional to total gas,
  p_r = 2,000 psia at full; flowing bottomhole pressure 800 psia; backpressure law q = C (p_r^2 - p_wf^2)^n,
  n = 0.8, with C set so q = 0.30 Bcf/d at full.
- Salt cavern: base gas 3 Bcf; deliverability 1.0 Bcf/d whatever the inventory above base.
Ten-day cold-snap window, explicit daily steps.
"""
import numpy as np

WG = 10.0


def depleted_rate(I_work):
    base = 10.0
    pr = 2000.0 * (base + I_work) / (base + WG)
    pwf, n = 800.0, 0.8
    C = 0.30 / (2000.0**2 - pwf**2) ** n
    return C * max(pr**2 - pwf**2, 0.0) ** n


def withdraw(rate_fn, days, I0=WG):
    I, out = I0, 0.0
    for _ in range(days):
        q = min(rate_fn(I), I)
        I -= q
        out += q
    return out


d = withdraw(depleted_rate, 10)
s = withdraw(lambda I: 1.0, 10)
print(f"10-day window withdrawal: depleted {d:.4f} Bcf; salt {s:.4f} Bcf")
spike = 5.0  # $/Dth premium over the season average during the window
print(f"window value at a $5/Dth premium: depleted {d*1e6*spike/1e6:.3f} $M; salt {s*1e6*spike/1e6:.3f} $M")

# ratchet: each of two holders is within its own tariff ratchet; the field's physical rate binds the sum
MSQ, MDWQ = 5.0, 0.25          # each holder: 5 Bcf, 0.25 Bcf/d at x >= 0.5
x = 0.8                        # both holders 80% full -> field working inventory 8 Bcf
g = 1.0 if x >= 0.5 else 0.6
holder_req = 2 * MDWQ * g
print(f"each holder's ratchet allows {MDWQ*g:.2f}; aggregate request {holder_req:.2f} Bcf/d; "
      f"field physical deliverability at 8 Bcf {depleted_rate(8.0):.4f} Bcf/d; aggregate feasible: {holder_req <= depleted_rate(8.0)}")
