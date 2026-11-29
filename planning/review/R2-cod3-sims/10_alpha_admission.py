import numpy as np


rng = np.random.default_rng(2110)
n = 200_000
alpha = 0.05
u = rng.random((n, 4))
reused = np.array([alpha / 2] * 4)
i = np.arange(1, 5)
fresh = alpha / (i * (i + 1))
assert reused.sum() > alpha and fresh.sum() <= alpha
for text, slots in [("same slot reused", reused), ("atomic distinct slots", fresh)]:
    print(f"{text}: debit={slots.sum():.4f}, P(any false publication)={np.any(u < slots, axis=1).mean():.3%} ({n:,} boards)")
print(f"same-manifest restart debit={fresh[0]:.3f}; lost first attempt followed by new manifest debit={fresh[:2].sum():.4f}")
