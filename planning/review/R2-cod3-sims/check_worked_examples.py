import numpy as np


discount = 1.07 ** -np.arange(1, 101, dtype=float)
prices = [(0.40, 3), (0.34, 10), (0.40, 5)]
pv = lambda rate, d: 365 * rate * d.sum()
tariff = np.array([pv(rate, discount[:term]) for rate, term in prices])
early = tariff[2] + 0.6 * pv(0.30, discount[5:10])
print(f"K.5 X/Y/Z PV per Dth-d = {np.round(tariff,2).tolist()}; alternative total = ${early/5:.2f}M")


def expected_renewal_pv(term, horizon=100):
    free = np.zeros(horizon + 6)
    free[term + 1] = 1.0
    pv_renewal = 0.0
    for year in range(term + 1, horizon + 1):
        mass_sign = 0.95 * free[year]
        free[year + 5] += mass_sign
        free[year + 1] += 0.05 * free[year]
        pv_renewal += mass_sign * pv(0.40, discount[year-1:min(year+4, horizon)])
    return pv_renewal


x_minus_y = (tariff[0] + expected_renewal_pv(3) - tariff[1] - expected_renewal_pv(10)) / 5
print(f"K.5 exact finite-year expected renewal, X−Y = {x_minus_y:+.2f}M; truncate = {(tariff[0]-pv(0.34,discount[:3]))/5:+.2f}M; binding only = {(tariff[0]-tariff[1])/5:+.2f}M")


nodes, weights = np.polynomial.legendre.leggauss(128)


def t_tail(t, df=23):
    # Substitute x = sqrt(df)*tan(theta) in the Student density integral.
    lo, hi = np.arctan(t / np.sqrt(df)), np.pi / 2
    scale = (hi - lo) / 2
    numerator = scale * (weights @ np.cos((hi + lo) / 2 + scale * nodes) ** (df - 1))
    norm = np.pi / 2 * (weights @ np.cos(np.pi / 2 * nodes) ** (df - 1))
    return numerator / norm


cuts = []
for share in (0.8, 0.5):
    level = share * 0.05 / (12 * 240)
    lo, hi = 0.0, 12.0
    for _ in range(60):
        mid = (lo+hi)/2
        if t_tail(mid) > level:
            lo = mid
        else:
            hi = mid
    cuts.append((lo+hi)/2)

h = np.array([10.6, 10.4, 9.4, 9.2, 8.4, 8.2, 11.0, 10.8, 10.2, 9.8, 8.8, 8.6])
cost = np.array([0.03] * 8 + [0.07, 0.07, 0.03, 0.03])
a = np.array([3.0, 2.9, 4.5, 4.4, 4.9, 4.8, 2.9, 2.8, 2.5, 2.1, 4.6, 4.6])
ab = np.array([-3.1, -2.9, 2.8, 2.1, 4.5, 4.6, -3.1, -2.9, 0.6, 0.5, 4.1, 4.3])
se_a = np.array([0.309, 0.309, 0.289, 0.289, 0.289, 0.289, 0.328, 0.328, 0.309, 0.309, 0.309, 0.309])
se_ab = np.array([0.270, 0.270, 0.250, 0.270, 0.250, 0.250, 0.289, 0.289, 0.270, 0.270, 0.270, 0.270])
found = []
for eta in (0.10, 0.05):
    qualified = cost <= 0.1*eta*h
    a_forward = np.count_nonzero(qualified & (a-cuts[0]*se_a >= eta*h))
    b_forward = np.count_nonzero(qualified & (a-ab-cuts[0]*se_a >= eta*h))
    found.append((qualified.sum(), a_forward, b_forward))
    print(f"§37.5 eta={eta:.2f}: Q={qualified.sum()}, A forward={a_forward}, B forward={b_forward}")
assert found == [(12,10,4), (10,10,5)]
print(f"§37.5 t={cuts[0]:.4f}/{cuts[1]:.4f}; cell 8 LCBs={2.8-0.328*cuts[0]:.3f}/{2.8-0.328*cuts[1]:.3f}; A/B={np.sum(ab-cuts[0]*se_ab >= 0.10*h)}/{np.sum(-ab-cuts[0]*se_ab >= 0.10*h)} forward/reverse")
print(f"§37.5 calls/arm={12*24*72*2:,}; core-hours/reference={100_000*12*3*6/3600:,.0f}")

# Exact exchangeable null for the reduced Spearman example in E.13.
perms = np.empty((1,0), dtype=int)
for _ in range(8):
    prefixes = np.repeat(perms, 8, axis=0)
    candidates = np.tile(np.arange(8), len(perms))
    unused = ~(prefixes == candidates[:, None]).any(axis=1)
    perms = np.column_stack([prefixes[unused], candidates[unused]])
sq = ((perms - np.arange(8)) ** 2).sum(axis=1)
print(f"E.13 independent-agent sizing: n={len(perms):,}, inclusive tails={[(sq<=b).sum().item() for b in (42,30,28)]}")

# AM-05 truth table for the fixed toy, using representative W values.
cases = [(0.6,0.7,0.9),(0.59,0.7,0.9),(0.59,0.7,0.89),(0.59,np.nan,0.95)]
def toy(a,b,reseed_min):
    if not np.isfinite([a,b,reseed_min]).all() or reseed_min < 0.9:
        return "unqualified"
    return "kill" if min(a,b)<0.6 else "pass"

print(f"AM-05 bilateral W fixture: {[toy(*c) for c in cases]}")
