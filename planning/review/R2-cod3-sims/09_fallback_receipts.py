import numpy as np


rng = np.random.default_rng(2609)
n = 10_000
start = np.arange(n)
y = rng.integers(0, 2, n)
split = n // 2
frozen_rule = np.full(n, 0.5)
late_rule = frozen_rule.copy()
late_rule[:split] = y[:split]
registration = np.full(n, split - 0.5)
timely = registration < start
assert timely.sum() == split
def skill(p, outcome):
    return 1 - np.mean((p - outcome) ** 2) / 0.25

print(f"cohort dates={n}, dates predating late commitment={(~timely).sum()}")
print(f"late fallback applied to all dates: Brier skill={skill(late_rule,y):+.3f}; pre-window frozen fallback={skill(frozen_rule,y):+.3f}; fresh common cohort dates only={skill(late_rule[timely],y[timely]):+.3f}")

perfect_ref_loss = np.mean((y - y) ** 2)
imperfect_loss = np.mean((0.5 - y) ** 2)
assert perfect_ref_loss == 0 and imperfect_loss == 0.25
print(f"zero reference mean loss: raw agent loss={imperfect_loss:.2f}, raw reference loss={perfect_ref_loss:.2f}; skill undefined")
