"""Counter-simulation for R2-cod2-09: asymmetric one-arm validity-domain exit in confirmation vs pre-lock auxiliary."""
import numpy as np

rng = np.random.default_rng(20261128)
n_cells = 12
n_seeds = 24

# Candidate A loses on average (-1.5) vs null N (0.0), with heavy downside tails on 25% of seeds
# Asymmetric exit: ONLY candidate A exits validity domain on the worst 25% of seeds; null N stays valid!
# True paired deltas: 75% at +0.6, 25% at -7.8 -> true mean = 0.75*0.6 + 0.25*(-7.8) = -1.50
deltas = np.tile(np.array([0.6] * 18 + [-7.8] * 6), (n_cells, 1))
invalid_a = deltas < 0.0  # A exits validity domain on the 6 catastrophic seeds per cell

mean_true = deltas.mean(axis=1)
mean_drop_weight_zero = np.array([deltas[c, ~invalid_a[c]].mean() for c in range(n_cells)])
mean_zero_fill = np.where(invalid_a, 0.0, deltas).mean(axis=1)

# Pre-lock auxiliary invalidity in 1 of 12 cells (e.g., cell 11 has 1 invalid solver call out of 100,000)
aux_valid_cells = np.ones(n_cells, dtype=bool)
aux_valid_cells[10] = False  # cell 11 fails pre-lock qualification (F74)
q_f74 = int(aux_valid_cells.sum())
q_overbroad_abort = 0  # if pre-lock aux invalidity triggered whole-release withholding

print(f"Asymmetric one-arm validity exit (A exits on 6/24 worst seeds/cell, null stays valid):")
print(f"  true complete paired mean/cell:         {mean_true[0]:+.3f} (cells > +0.5: {(mean_true > 0.5).sum()}/{n_cells})")
print(f"  GYM-E4 'weight zero' (drop invalid):    {mean_drop_weight_zero[0]:+.3f} (cells > +0.5: {(mean_drop_weight_zero > 0.5).sum()}/{n_cells} -> FALSE PASS!)")
print(f"  zero-fill invalid pair payoff:          {mean_zero_fill[0]:+.3f} (cells > +0.5: {(mean_zero_fill > 0.5).sum()}/{n_cells})")
print(f"  locked contract (keep denom, withhold): locked_cells={n_cells}, missing_pairs={int(invalid_a.sum())}, rank=WITHHELD")
print(f"Pre-lock auxiliary invalidity in 1/12 cells:")
print(f"  F74 cell-level disqualification:        qualified_cells={q_f74}/{n_cells} (release proceeds on 11 locked cells)")
print(f"  overbroad whole-release withholding:    qualified_cells={q_overbroad_abort}/{n_cells} (unnecessary release abort)")
