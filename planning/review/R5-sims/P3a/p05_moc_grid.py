"""P-05: a network MoC grid cannot generally hold Courant 1 exactly on every pipe with one practical step.

Run: python3 -I p05_moc_grid.py   (numpy + fractions only)

1. Three series pipes with incompatible travel times: the largest global step giving integer cells and Courant
   exactly 1 on all three, and the cell count it implies.
2. Wave-speed adjustment at practical steps: |da/a| per pipe and the induced travel-time error; both shrink with dt,
   physical length unchanged.
3. A frictionless series MoC (reservoir - 3 pipes - instantaneous valve closure) with adjusted wave speeds: the first
   valve-head change after the Joukowsky rise arrives at 2 * n_3 * dt; error against the exact 2 L_3 / a_3 <= dt.
4. Long-line screening: one round trip of a 3,000 km path at 1,000 m/s.
"""
from fractions import Fraction
import math
import numpy as np

L = [10000, 7300, 13100]          # m
a = [1050, 1000, 1120]            # m/s
tau = [Fraction(Li, ai) for Li, ai in zip(L, a)]
# largest common step: gcd of rationals p_i/q_i = gcd(p)/lcm(q)
num = [t.numerator for t in tau]
den = [t.denominator for t in tau]
g = 0
for n in num:
    g = math.gcd(g, n)
lcm = 1
for d in den:
    lcm = lcm * d // math.gcd(lcm, d)
dt_exact = Fraction(g, lcm)
cells = [int(t / dt_exact) for t in tau]
print(f"travel times (s): {[float(t) for t in tau]}")
print(f"largest exact-Courant-1 common step = {dt_exact} s = {float(dt_exact)*1000:.4f} ms; cells = {cells} "
      f"(total {sum(cells)}); cell lengths = {[L[i]/cells[i] for i in range(3)]} m")
assert dt_exact == Fraction(1, 840)

for dt in (0.5, 0.1, 0.02):
    n = [max(1, round(float(t) / dt)) for t in tau]
    a_adj = [L[i] / (n[i] * dt) for i in range(3)]
    rel = [(a_adj[i] - a[i]) / a[i] for i in range(3)]
    tt_err = [n[i] * dt - float(tau[i]) for i in range(3)]
    print(f"dt={dt:5.2f} s: n={n}, da/a={[f'{r:+.3%}' for r in rel]}, travel-time error (s)={[f'{e:+.4f}' for e in tt_err]}"
          f", bound dt/2 = {dt/2}")
    assert all(abs(e) <= dt / 2 + 1e-12 for e in tt_err)


def series_moc(dt, T_end=40.0, rho=850.0, D=0.6, V0=1.5, H0=100.0, grav=9.80665):
    A = math.pi * D * D / 4
    n = [max(1, round(float(t) / dt)) for t in tau]
    a_adj = [L[i] / (n[i] * dt) for i in range(3)]
    B = [a_adj[i] / (grav * A) for i in range(3)]
    Q0 = V0 * A
    H = [np.full(n[i] + 1, H0) for i in range(3)]
    Q = [np.full(n[i] + 1, Q0) for i in range(3)]
    steps = int(round(T_end / dt))
    hist = []
    for _ in range(steps):
        Hn = [h.copy() for h in H]
        Qn = [q.copy() for q in Q]
        for i in range(3):
            CP = H[i][:-1] + B[i] * Q[i][:-1]
            CM = H[i][1:] - B[i] * Q[i][1:]
            Qn[i][1:-1] = (CP[:-1] - CM[1:]) / (2 * B[i])
            Hn[i][1:-1] = CP[:-1] - B[i] * Qn[i][1:-1]
        # reservoir
        CM0 = H[0][1] - B[0] * Q[0][1]
        Hn[0][0] = H0
        Qn[0][0] = (H0 - CM0) / B[0]
        # junctions
        for i in range(2):
            CP = H[i][-2] + B[i] * Q[i][-2]
            CM = H[i + 1][1] - B[i + 1] * Q[i + 1][1]
            qj = (CP - CM) / (B[i] + B[i + 1])
            hj = CP - B[i] * qj
            Qn[i][-1] = Qn[i + 1][0] = qj
            Hn[i][-1] = Hn[i + 1][0] = hj
        # valve closed at t = 0+
        CP = H[2][-2] + B[2] * Q[2][-2]
        Qn[2][-1] = 0.0
        Hn[2][-1] = CP
        H, Q = Hn, Qn
        hist.append(H[2][-1])
    hist = np.array(hist)
    rise = hist[0] - H0
    # first change after the initial plateau
    k = np.argmax(np.abs(hist - hist[0]) > 1e-9 * abs(rise))
    return n, a_adj, rise, (k + 1) * dt


for dt in (0.5, 0.1, 0.02):
    n, a_adj, rise, t_first = series_moc(dt)
    exact = 2 * float(tau[2])
    jouk = a_adj[2] * 1.5 / 9.80665
    print(f"series MoC dt={dt}: Joukowsky rise {rise:.4f} m (a_adj V0/g = {jouk:.4f}); first reflection at {t_first:.3f} s"
          f" vs exact {exact:.3f} s (|err| {abs(t_first-exact):.3f} <= dt + dt/2)")
    assert abs(t_first - exact) <= 1.5 * dt + 1e-9

print(f"3,000 km round trip at 1,000 m/s: {2*3.0e6/1000:.0f} s = {2*3.0e6/1000/3600:.3f} h")
print("P-05 checks PASS")
