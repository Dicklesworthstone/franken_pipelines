"""P-16 (joint-law union of feature failures) and P-17 (first-passage versus pointwise risk).

numpy-only (plus math). Run: python3 -I p16_union_p17_first_passage.py
"""
import numpy as np

rng = np.random.default_rng(20261128)
M = 2_000_000

print("== P-16.1 Two feature-failure events with marginal 0.1 each")
u = rng.random(M)
same = u < 0.1
print(f"   perfectly dependent (same latent event): union MC {np.mean(same | same):.4f}; product formula 1-(0.9)^2 = {1 - 0.9**2:.4f}")
a, b = rng.random(M) < 0.1, rng.random(M) < 0.1
print(f"   independent: union MC {np.mean(a | b):.4f}; product {1 - 0.9**2:.4f}")
ex1, ex2 = u < 0.1, (u >= 0.1) & (u < 0.2)
print(f"   mutually exclusive: union MC {np.mean(ex1 | ex2):.4f}; product {1 - 0.9**2:.4f}")

print("== P-16.2 Conditional independence given a shared latent state Z (expectation outside the product)")
# Z = bad material/pressure state with probability 0.1; p_i(Z) = 0.5 if bad, 0.01 if good; two features
pZ = np.array([0.9, 0.1])
pi = np.array([0.01, 0.5])
correct = 1 - np.sum(pZ * (1 - pi) ** 2)
pm = np.sum(pZ * pi)
wrong = 1 - (1 - pm) ** 2
z = rng.random(M) < 0.1
p = np.where(z, 0.5, 0.01)
f1, f2 = rng.random(M) < p, rng.random(M) < p
print(f"   1 - E_Z[prod(1 - p_i(Z))] = {correct:.5f}; MC union {np.mean(f1 | f2):.5f}")
print(f"   1 - prod(1 - E_Z p_i) = {wrong:.5f} (marginal p = {pm:.3f})")

print("== P-16.3 Duplicate reporting of one physical feature")
print(f"   one feature p = 0.1 reported twice: product formula {1 - 0.9**2:.4f}; event-level union {0.1:.4f}")

print("== P-17.1 Same endpoint, different prior maximum (fixed path, eps ~ U[0,1], failure iff P_op/P_card >= eps)")
eps = rng.random(M)
hist_a = np.array([0.6, 0.9, 0.6])  # excursion then back
hist_b = np.array([0.6, 0.6, 0.6])
for name, h in (("A (excursion to 0.9)", hist_a), ("B (flat 0.6)", hist_b)):
    fp = np.mean(eps <= h.max())
    pw = np.mean(eps <= h[-1])
    print(f"   history {name}: first-passage P(tau <= T) = {fp:.4f}; pointwise P(P_f(T) <= P_op(T)) = {pw:.4f}")

print("== P-17.2 Pointwise equals first-passage when P_op stays at its maximum and capacity cannot fall")
h_const = np.array([0.8, 0.8, 0.8])
print(f"   constant ratio 0.8, no growth: first-passage {np.mean(eps <= h_const.max()):.4f}, pointwise {np.mean(eps <= h_const[-1]):.4f}")

print("== P-17.3 Timing of a dig: benefit counts only failures it can still prevent")
# capacity falls with growth: ratio r_k = P_op / P_card(t_k) rises 0.6, 0.7, 0.8, 0.9 over four epochs; dig at epoch j removes later risk
r = np.array([0.6, 0.7, 0.8, 0.9])
c = 50.0  # $M consequence
for j in range(4):
    # failure by epoch k occurs iff eps <= max_{i<=k} r_i; a dig before epoch j stops accrual from epoch j on
    p_before = np.mean(eps <= r[:j].max()) if j > 0 else 0.0
    p_full = np.mean(eps <= r.max())
    print(f"   dig before epoch {j}: avoided expected loss {(p_full - p_before) * c:.2f} $M (no dig: loss {p_full * c:.2f})")
print("   the exact two-epoch oracle (P3c §22.13 control case) gives 0.5; the recommendation must use the same event")
eps2 = rng.random(M)
fail1 = eps2 <= 0.2
fail2 = (~fail1) & (eps2 <= 0.5)
print(f"   control case MC: {np.mean(fail1 | fail2):.4f}; increments 0.2 + 0.8*0.375 = {0.2 + 0.8 * 0.375:.4f}")
