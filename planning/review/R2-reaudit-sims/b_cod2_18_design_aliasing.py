"""Counter-simulation for R2-cod2-18: full-factorial cell explosion, aliased-axis confounding, and estimable contrasts."""
import numpy as np

# 1. Six axes listed in §31.3 (Fidelity 2, Regulator 3, Approver 2, Market 2, Counterparty 2, Hazard 3)
levels_all_6 = [2, 3, 2, 2, 2, 3]
full_6_cells = int(np.prod(levels_all_6))
min_binary_6_cells = 2 ** 6

# 2. M=12 factorial over 3 active axes (2 fidelity x 3 regulator x 2 approver)
#    Build coded design matrix for intercept + fidelity + regulator(2 df) + approver
rows = []
for f in (-1.0, 1.0):
    for r in (0, 1, 2):
        r1 = 1.0 if r == 1 else (-1.0 if r == 0 else 0.0)
        r2 = 1.0 if r == 2 else (-1.0 if r == 0 else 0.0)
        for a in (-1.0, 1.0):
            rows.append([1.0, f, r1, r2, a])
X_active = np.array(rows)
rank_active = int(np.linalg.matrix_rank(X_active))

# 3. Confounding when an undeclared 4th axis (Market) is aliased identically onto Fidelity
#    True DGP: pure Market effect = -4.0, true Fidelity effect = 0.0
market_aliased = X_active[:, 1].copy()  # aliased 1:1 with Fidelity
y_obs = 10.0 + 0.0 * X_active[:, 1] + (-4.0) * market_aliased
beta_hat, _, _, _ = np.linalg.lstsq(X_active, y_obs, rcond=None)
X_with_aliased = np.column_stack([X_active, market_aliased])
rank_aliased = int(np.linalg.matrix_rank(X_with_aliased))

print(f"All 6 axes >=2 levels: min binary factorial={min_binary_6_cells} cells, plan levels={full_6_cells} cells (impossible at M=12)")
print(f"3 active axes (2x3x2=12): design cols={X_active.shape[1]}, rank={rank_active} (full rank -> active contrasts identifiable)")
print(f"Aliased 4th axis (Market=Fidelity): cols={X_with_aliased.shape[1]}, rank={rank_aliased} (rank-deficient -> unidentifiable)")
print(f"Pure Market effect (-4.0, true Fidelity=0.0): estimated Fidelity effect={beta_hat[1]:+.2f} (100% misattributed!)")
