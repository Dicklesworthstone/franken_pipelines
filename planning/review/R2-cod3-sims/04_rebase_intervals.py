import numpy as np


# Independent estimates with true contrasts zero. z is the one-sided 95%
# standard normal quantile. A linked confidence set can do better than a box.
rng = np.random.default_rng(2104)
n = 200_000
ub_s, lp_s = rng.standard_normal((2, n))
z = 1.6448536269514722
z_joint = 1.959963984540054
rates = [np.mean(ub_s + z - lp_s >= 0), np.mean(ub_s - lp_s + np.sqrt(2) * z >= 0),
         np.mean(ub_s + z_joint - (lp_s - z_joint) >= 0)]
assert rates[0] < 0.90 and rates[1] > 0.945 and rates[2] > 0.99
print(f"upper coverage, {n:,} draws: point shift {rates[0]:.3%}, joint paired contrast {rates[1]:.3%}, simultaneous endpoint box {rates[2]:.3%}")

lp_lo = np.array([40, 38, 45, 42, 50, 48, 2, 36, 44, 41, -1, 47], float)
h = np.array([0.1] * 10 + [0.6, 0.1])
lp_hi = lp_lo + 2 * h
relax_hi = np.array([70, 66, 80, 75, 90, 88, 60, 64, 79, 74, 55, 85], float)
a = np.array([(22, 34), (20, 31), (26, 38), (24, 36), (30, 44), (29, 42), (10, 20), (19, 30),
              (25, 37), (23, 35), (9, 19), (28, 41)], float)
a_run2_lo = np.array([21, 19, 27, 23, 31, 28, 9, 18, 24, 22, np.nan, 27])
b = np.array([(15, 14), (16, 15), (12, 13), (11, 10), (10, 4.1), (9, 3.9), (4, 4.5), (17, 16),
              (12, 11), (12, 12), (np.nan, np.nan), (26, 24)], float)
ab_lo = np.array([(2.5, 4.1), (-3, -2), (8, 7), (7, 3.2), (13, 12), (13, 14),
                  (-2, -1.5), (-5.5, -7), (6, 5), (4.5, 5.2), (np.nan, np.nan), (-8.5, -7.9)])
new_h = relax_hi - lp_lo
new_a = a - np.column_stack([lp_hi, lp_lo])
new_a2 = np.column_stack([a_run2_lo - lp_hi, a_run2_lo + (a[:, 1] - a[:, 0]) - lp_lo])
new_b = b - lp_hi[:, None]
threshold = 0.05 * new_h

# Treat the original relaxation endpoints as exact conservative ceilings.
# The LP gap is the only source with nonzero auxiliary half-width in this
# constructed example, and all stochastic intervals are simultaneous.
qualified = h <= 0.1 * threshold
fwd = (new_a[:, 0] >= threshold) & (new_a2[:, 0] >= threshold) & qualified
rev = ((new_a[:, 1] <= -threshold) | (new_a2[:, 1] <= -threshold)) & qualified
assert fwd.sum() == 1 and rev.sum() == 10 and qualified.sum() == 11
b_upper = np.column_stack([new_a[:, 1], new_a2[:, 1]]) - ab_lo
b_reverse = (b_upper <= -threshold[:, None]).any(axis=1) & qualified
print(f"K.6 endpoint-box illustration: Q={qualified.sum()}, A forward intersection={fwd.sum()}, A reverse union={rev.sum()}, B max LCB={np.nanmax(new_b):.2f}, B reverse union={b_reverse.sum()}")
print("cell H_hi hurdle A1_lo A1_hi A2_lo A2_hi B1_lo B2_lo G_endpoint")
for i in range(12):
    g = (new_a[i, 0] if fwd[i] else new_a[i, 1]) / new_h[i] if qualified[i] else np.nan
    values = [new_h[i], threshold[i], *new_a[i], *new_a2[i], *new_b[i], g]
    print(f"{i+1:2d} " + " ".join(f"{v:.3f}" for v in values))


def untied_w(second):
    rank_sum = np.arange(1, 5) + np.asarray(second)
    return 12 * np.square(rank_sum - 5).sum() / (4 * (4**3 - 4))


print(f"four arms, one adjacent swap W={untied_w([2,1,3,4]):.2f}, two disjoint W={untied_w([2,1,4,3]):.2f}, two overlapping W={untied_w([2,3,1,4]):.2f}")
