import numpy as np


# Exact support: allowed channel exposes A. The extra channel exposes B in
# half of the worlds. The target A+B has allowed-channel Bayes risk 1.
a, b, leaked = np.array(np.meshgrid([-1, 1], [-1, 1], [False, True])).reshape(3, -1)
theta = a + b
reference_loss = (theta - a) ** 2
actual_loss = (theta - (a + b * leaked)) ** 2
risk_lower_bound, margin = 0.25, 0.10
using_floor = risk_lower_bound - actual_loss.mean()
using_reference = (reference_loss - actual_loss).mean()
assert using_floor < margin < using_reference
print(f"exact losses, allowed={reference_loss.mean():.2f}, actual={actual_loss.mean():.2f}, proved lower bound={risk_lower_bound:.2f}")
print(f"lower-bound contrast={using_floor:+.2f}: qualifies at margin {margin:.2f}; paired contrast={using_reference:+.2f}: halts")
print("lower-bound-only decision: inconclusive when detection fails")
