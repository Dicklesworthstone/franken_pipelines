import numpy as np


pairs = np.triu_indices(5, 1)


def signs(scores, tolerance):
    d = scores[pairs[0]] - scores[pairs[1]]
    return np.where(np.abs(d) > tolerance, np.sign(d), 0)


def tau(s, t):
    denominator = np.linalg.norm(s) * np.linalg.norm(t)
    return (s @ t) / denominator if denominator else np.nan


f = np.array([0.00, 0.75, 1.50, 4.0, 6.0])
g = np.array([0.00, 1.50, 0.75, 4.0, 6.0])
s, t = signs(f, 1), signs(g, 1)
assert (s[0], s[4], s[1]) == (0, 0, -1)
print(f"five-policy exact fixture: AB={s[0]:.0f}, BC={s[4]:.0f}, AC={s[1]:.0f}; no ordinary tie block satisfies all three")
print(f"declared pairwise tolerance τ={tau(s,t):.3f}, transitive collapse τ={tau(signs(np.array([0,0,0,4,6]),0), signs(np.array([0,0,0,4,6]),0)):.3f}")

# Enumerate a finite joint confidence set; only whole score vectors are
# enumerated. An all-practical-ties compatible state cannot qualify.
f_set = [f - 0.05, f + 0.05, np.linspace(0, 0.9, 5)]
values = np.array([tau(signs(f_case, 1), t) for f_case in f_set])
assert np.isnan(values[-1]) and (values[:-1] >= 0.6).all()
print(f"compatible joint states={values.size}, finite min={np.nanmin(values):.3f}, undefined={np.isnan(values).sum()}; withhold")
