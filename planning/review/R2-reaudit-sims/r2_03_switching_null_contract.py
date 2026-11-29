"""Counter-simulation for R2-cod3-stats-03 (switching null out-of-sample & contract parity).

Shows:
1. Unlike 03_crossing_nulls.py (which fits on the confirmation cells themselves), a switch
   trained on discovery data that misclassifies even 1 of 12 confirmation cells still leaves
   a certified local dominator and still triggers AM-01 withholding.
2. If a switching null uses any extra information outside the candidate's observation contract,
   V_switch > V_opt makes true headroom H* = V_opt - V_null < 0, breaking D-21's H* >= 0 constraint.
"""
import numpy as np

# 1. Out-of-sample misclassification on 1 of 12 confirmation cells
regime_conf = np.repeat([0, 1], 6)
static_vals = np.where(regime_conf[None, :] == np.arange(2)[:, None], 10.0, 0.0)
# Discovery-trained switch gets 11/12 right, misses cell 11 (picks static null 0 instead of 1)
pred_conf = regime_conf.copy()
pred_conf[-1] = 0
switch_vals = static_vals[pred_conf, np.arange(12)]
hw = 0.05
local_dom = ((static_vals - switch_vals) > hw).any(axis=0)
print(f"Out-of-sample 11/12 accuracy: dominated cells={int(local_dom.sum())}/12 -> AM-01 withholds={bool(local_dom.any())}")

# 2. Extra-information switching null breaks H* >= 0
# Hidden regime: candidate & V_opt (observing nothing) earn max(5, 5) = 5.0.
# A switching null peeking at a non-candidate feature earns 10.0.
V_opt = 5.0
V_switch_extra = 10.0
H_star = V_opt - V_switch_extra
assert H_star < 0
print(f"Extra-info switching null: V_opt={V_opt:.1f}, V_switch={V_switch_extra:.1f}, H*=V_opt-V_null={H_star:+.1f} (< 0: breaks D-21 H*>=0)")
