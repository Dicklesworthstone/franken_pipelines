"""cc3 item 03: post-U contract value and an asymmetry in the re-auditor's residual list.

K.5-style recontracting on 200,000 Dth/d, annual cash in arrears, r = 7%, T = 1, K = 2, U = 3.
  X: 3-year contract at $0.40, then the capacity is remarketed under a sealed renewal law
     (each year while vacant, a 5-year contract at market rate m is signed with prob q).
  Y: 10-year contract at $0.34, then remarketed under the same law.
  Y': 10-year contract at a deep discount ($0.20), then the same law.
Valuations compared with a 100-year full-cash reference ("truth"):
  (i)   truncation at U (the misimplementation the plan's contract-book row permits),
  (ii)  re-auditor residual read literally: post-U cash of outstanding binding contracts,
        committed projects and exposures; uncontracted capacity contributes nothing,
  (iii) symmetric residual: every post-U capacity unit, contracted or not, valued under the
        same sealed renewal law (equivalently, continuation to a horizon where the tail is
        immaterial or the paired states coalesce).
Python 3 + numpy only; deterministic seed.
"""
import numpy as np

rng = np.random.default_rng(3)
cap, r, U, H = 200_000, 0.07, 3, 100
disc = 1.0 / (1 + r) ** np.arange(1, H + 1)
n_paths = 20000


def remarket_cash(start_year, m, q):
    """Expected per-year rate path (USD/Dth-day) from start_year (1-based) to H."""
    rate = np.zeros((n_paths, H))
    free_from = np.full(n_paths, start_year)
    for y in range(start_year, H + 1):
        idx = free_from == y
        sign = idx & (rng.random(n_paths) < q)
        nosign = idx & ~sign
        for k in range(5):
            yy = y + k
            if yy <= H:
                rate[sign, yy - 1] = m
        free_from[sign] = y + 5
        free_from[nosign] = y + 1
    return rate.mean(axis=0)


def arm(contract_rate, term, m, q):
    path = np.zeros(H)
    path[:term] = contract_rate
    path += remarket_cash(term + 1, m, q) * (np.arange(1, H + 1) > term)
    return path


def value(path, method, term):
    cash = path * 365 * cap * disc
    if method == "truth" or method == "symmetric":
        return cash.sum() / 1e6
    if method == "truncate":
        return cash[:U].sum() / 1e6
    if method == "binding_only":           # booked to U + post-U cash of binding contracts only
        contracted = np.zeros(H, bool)
        contracted[:term] = True
        return (cash[:U].sum() + cash[U:][contracted[U:]].sum()) / 1e6
    raise ValueError(method)


print("K.5 check: X 3yr@0.40 PV = %.2fM, Y 10yr@0.34 PV = %.2fM" % (
    (0.40 * 365 * cap * disc[:3]).sum() / 1e6, (0.34 * 365 * cap * disc[:10]).sum() / 1e6))
print(" m     q    | truth X-Y | truncate X-Y | binding-only X-Y | symmetric X-Y | truth X-Y' | binding-only X-Y'")
for m, q in ((0.40, 0.95), (0.40, 0.70), (0.36, 0.95), (0.30, 0.95), (0.40, 0.40)):
    X = arm(0.40, 3, m, q)
    Y = arm(0.34, 10, m, q)
    Yd = arm(0.20, 10, m, q)
    out = []
    for meth in ("truth", "truncate", "binding_only", "symmetric"):
        out.append(value(X, meth, 3) - value(Y, meth, 10))
    t2 = value(X, "truth", 3) - value(Yd, "truth", 10)
    b2 = value(X, "binding_only", 3) - value(Yd, "binding_only", 10)
    print(f" {m:.2f}  {q:.2f} | {out[0]:+9.2f} | {out[1]:+12.2f} | {out[2]:+16.2f} | {out[3]:+13.2f} | {t2:+10.2f} | {b2:+17.2f}")
print("Sign errors: truncation always prefers X; binding-only always prefers the long contract,")
print("including the $0.20 discount contract, whenever its rate is positive.")
