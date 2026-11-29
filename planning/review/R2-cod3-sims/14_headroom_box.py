import numpy as np


def published_box(d_lo, d_hi, ref_lo, h_hi):
    h_lo = max(ref_lo, d_lo)
    if h_hi <= 0 or d_lo > d_hi or d_lo > h_hi:
        return None
    lo = d_lo / h_hi if d_lo >= 0 else d_lo / h_lo if h_lo > 0 else -np.inf
    hi = min(1, d_hi / h_lo) if d_hi > 0 and h_lo > 0 else 1 if d_hi > 0 else d_hi / h_hi
    return lo, hi


case = (-1.0, 0.5, 5.0, 4.0)
bad = published_box(*case)
grid = np.linspace(0.0, case[-1], 1001)
feasible = grid >= max(case[0], case[2])
assert bad == (-0.2, 0.1) and not feasible.any()
print(f"E.12 counterexample: printed enclosure {bad}; admissible positive headrooms={feasible.sum()}; repaired verdict=inconsistent")
reference_gains = np.array([0.0, -0.1, 2.0])
print(f"strongest eligible null with a stronger non-null reference: H_lo,ref={reference_gains.max():.1f}, H_hi=4.0, τ={1-reference_gains.max()/4:.2f}")
print(f"boundary H_hi=0: positive-headroom projection empty, full feasible set can contain H*=0: {max(0.0, -1.0, 0.0) == 0}")
