"""C-22 / X-04 / C-01: a transparent two-node convex market-clearing fixture. numpy only; python3 -I c22_market_clearing.py

[HYP inputs] Q in thousand Dth/d. Inverse supply at the source hub h: P_h = 1.5 + 0.002 Q. Inverse demand at the
sink hub k: P_k = 6.0 - 0.004 Q. Link variable cost u = $0.10/Dth (fuel ignored). Competitive clearing:
Q* = min(K, Q_free), basis = P_k - P_h, scarcity rent = basis - u.
"""
import numpy as np

a_s, b_s, a_d, b_d, u = 1.5, 0.002, 6.0, 0.004, 0.10
Q_free = (a_d - a_s - u) / (b_s + b_d)


def clear(K):
    Q = min(K, Q_free)
    Ph, Pk = a_s + b_s * Q, a_d - b_d * Q
    return Q, Ph, Pk, Pk - Ph, Pk - Ph - u


def surplus(K, alpha=0.0):
    """Consumer, producer and congestion surplus ($k/d). A negotiated formula passes a share alpha of the
    scarcity rent to the owner; the holder keeps the rest. Recourse payments are transfers and are omitted."""
    Q, Ph, Pk, basis, sc = clear(K)
    CS = 0.5 * b_d * Q * Q
    PS = 0.5 * b_s * Q * Q
    rent = sc * Q
    return dict(CS=CS, PS=PS, owner=alpha * rent, holder=(1 - alpha) * rent, total=CS + PS + rent)


print(f"unconstrained flow {Q_free:.3f}")
for K in (500, 600, 700, 800, 900):
    Q, Ph, Pk, b, sc = clear(K)
    print(f"K={K}: Q={Q:.2f} P_h={Ph:.4f} P_k={Pk:.4f} basis={b:.4f} scarcity={sc:.4f}")

Q0, *_, sc0 = clear(500)
Q1, *_, sc1 = clear(600)
print("== 100 of new capacity on the binding link")
print(f"price-taker rent on new capacity (basis held at K=500): {100 * sc0:.1f} $k/d")
print(f"cleared rent on new capacity: {100 * sc1:.1f} $k/d; overstatement {(sc0 / sc1 - 1) * 100:.1f}%")
print(f"incumbent holders' rent on 500: {500 * sc0:.1f} -> {500 * sc1:.1f} $k/d")
*_, sc2 = clear(700)
print(f"a competing 100 (K=700): our 100 earns {100 * sc2:.1f} $k/d")
print("== monotone check: scarcity weakly decreasing in K:",
      bool(np.all(np.diff([clear(K)[4] for K in np.linspace(100, 1200, 221)]) <= 1e-12)))
print("== nonbinding expansion 800 -> 900 leaves prices unchanged:", clear(800)[1:3] == clear(900)[1:3])
print("== a basis-linked negotiated formula changes shares, not total surplus")
for alpha in (0.0, 0.5, 1.0):
    s = surplus(500, alpha=alpha)
    print(f"alpha={alpha}: owner {s['owner']:.1f} holder {s['holder']:.1f} CS {s['CS']:.1f} PS {s['PS']:.1f} total {s['total']:.1f}")
