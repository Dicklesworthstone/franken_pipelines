import numpy as np


across = np.array([[0.60, 0.70], [0.59, 0.70], [0.59, np.nan], [0.59, 0.70]])
within = np.full((4, 12), 0.90)
within[-1, 4] = 0.89
stable = (within >= 0.90).all(axis=1)
low = (across < 0.60).any(axis=1)
valid = np.isfinite(across).all(axis=1) & np.isfinite(within).all(axis=1)
literal_kill = low & stable
fixed = np.where(~valid | ~stable, "unqualified", np.where(low, "kill", "pass"))
assert literal_kill[2] and fixed[2] == "unqualified"
print(f"pass/kill/missing/unstable fixtures: literal kill={literal_kill.tolist()}, valid-first disposition={fixed.tolist()}")
