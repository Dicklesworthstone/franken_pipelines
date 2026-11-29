"""Counter-simulation for R2-cod3-stats-01 (AM-08 leak test bound direction).

Verifies:
1. A proved lower bound B <= L_floor can falsely qualify a leaking channel (confirming Codex).
2. A valid upper bound U >= L_floor (e.g., an honest estimator's MSE) is conservative for
   qualification (never falsely qualifies a leak), BUT causes 100% false halts if misused
   for leak detection on a zero-leak channel — proving why both directions must stay
   explicitly separated and why honest RMSE / frequentist CRLB must remain banned as lower bounds.
"""
import numpy as np

rng = np.random.default_rng(202601)
n_rep, n_eval = 20_000, 400
# True allowed-channel Bayes risk L_floor = 1.0 (theta ~ N(0, 1) given allowed obs).
# Weak honest estimator has MSE U = 1.5 >= L_floor.
# Proved lower bound (e.g., loose van Trees) has B = 0.25 <= L_floor.
L_floor, U_honest, B_lower, margin = 1.0, 1.5, 0.25, 0.10
z95 = 1.6448536269514722

for label, L_actual in (("zero-leak channel (L_actual=1.00)", 1.00),
                        ("leaking channel   (L_actual=0.50)", 0.50)):
    # Sampled squared errors on actual channel: L_actual * chi2(1) has mean L_actual, sd sqrt(2)*L_actual.
    losses = L_actual * (rng.standard_normal((n_rep, n_eval)) ** 2)
    mean_loss = losses.mean(axis=1)
    se_loss = losses.std(ddof=1, axis=1) / np.sqrt(n_eval)

    # Qualification: one-sided 95% UCB on (bound - L_actual) < margin
    qual_lower = (B_lower - mean_loss + z95 * se_loss) < margin
    qual_upper = (U_honest - mean_loss + z95 * se_loss) < margin
    qual_exact = (L_floor - mean_loss + z95 * se_loss) < margin

    # Detection: one-sided 95% LCB on (bound - L_actual) > 0 (i.e. actual < bound)
    halt_lower = (B_lower - mean_loss - z95 * se_loss) > 0
    halt_upper = (U_honest - mean_loss - z95 * se_loss) > 0
    halt_exact = (L_floor - mean_loss - z95 * se_loss) > 0

    print(f"== {label} (margin={margin:.2f}, n={n_eval}, {n_rep:,} reps)")
    print(f"   P(qualify): using B_lower={qual_lower.mean():.4%}, exact L_floor={qual_exact.mean():.4%}, U_upper={qual_upper.mean():.4%}")
    print(f"   P(halt)   : using B_lower={halt_lower.mean():.4%}, exact L_floor={halt_exact.mean():.4%}, U_upper={halt_upper.mean():.4%}")
