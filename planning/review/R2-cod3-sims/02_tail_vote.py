import numpy as np


directional_lcb = np.array([1.50] * 9 + [1.091] + [0.80] * 2)
hurdle = np.full(12, 1.08)
tail_lo = np.array([0.0] * 9 + [-0.025] + [0.0] * 2)


def forward_count(lower):
    # Both full runs share these exact synthetic endpoints.
    return int(np.count_nonzero(lower >= hurdle))


before = forward_count(directional_lcb)
after = forward_count(directional_lcb + tail_lo)
assert (before, after) == (10, 9)
print(f"both-run forwards: partial point treatment {before}/12, tail-aware {after}/12; required 10")
print(f"decisive cell LCB {directional_lcb[9]:.3f} -> {(directional_lcb + tail_lo)[9]:.3f}, hurdle {hurdle[9]:.3f} ($M)")
rate_signs = np.array([0.04, 0.02, 0.01])
print(f"bare three-rate signs {np.sign(rate_signs).astype(int).tolist()}, worst admissible signs {np.sign(rate_signs - 0.025).astype(int).tolist()}")
