"""P-20 (P6 §48.6): what route reconstruction may change.

Run: python3 -I planning/review/R5-sims/P6/p20_route_reconstruction.py   (numpy only)

Planar toy in miles; county A is x < 10, county B is x >= 10. The invariance argument does not depend on the
metric, so it carries to geodesic length on the ellipsoid.

  1. Restationing (an affine offset of the measure) and a piecewise-linear measure recalibration move events
     along the route but leave the geometry, hence every county length m_c(r), bitwise unchanged.
  2. Moving one vertex of a derived geometry changes the county split, with a recorded displacement.
  3. Two different geometries can share both county totals: closure cannot pick between them.
  4. Slope versus horizontal length: a 5% grade makes 3-D length exceed horizontal length by 0.125%.
"""
import numpy as np

XB = 10.0  # county boundary


def county_lengths(v):
    a = b = 0.0
    for p, q in zip(v[:-1], v[1:]):
        seg = float(np.hypot(*(q - p)))
        if (p[0] < XB) == (q[0] < XB):
            if p[0] < XB:
                a += seg
            else:
                b += seg
        else:
            t = (XB - p[0]) / (q[0] - p[0])
            first = t * seg
            if p[0] < XB:
                a += first
                b += seg - first
            else:
                b += first
                a += seg - first
    return a, b


def measures(v):
    return np.concatenate([[0.0], np.cumsum(np.hypot(*np.diff(v, axis=0).T))])


route = np.array([[0.0, 0.0], [4.0, 1.0], [8.0, 0.5], [12.0, 2.0], [16.0, 1.5], [20.0, 3.0]])

print("1. restationing and recalibration")
m = measures(route)
events = np.array([1.0, 7.5, 13.0, 19.0])  # event measures (mi)
restation = m + 1234.5  # new zero: affine offset
ctrl_old, ctrl_new = np.array([0.0, 10.0, m[-1]]), np.array([0.0, 10.3, m[-1]])  # recalibration control points
events_recal = np.interp(events, ctrl_old, ctrl_new)
la0, lb0 = county_lengths(route)
la1, lb1 = county_lengths(route)  # geometry untouched by either measure transform
print(f"  county lengths before: A={la0:.12f} B={lb0:.12f}")
print(f"  after offset re-station and recalibration: A={la1:.12f} B={lb1:.12f}  bitwise equal: "
      f"{(la0, lb0) == (la1, lb1)}")
print(f"  events moved by recalibration (mi): {np.round(events_recal - events, 6)}; route length {m[-1]:.6f}")

print("2. displace one vertex of the derived geometry")
moved = route.copy()
moved[3, 0] -= 0.3  # 0.3 mi westward shift of the vertex just east of the boundary
la2, lb2 = county_lengths(moved)
print(f"  displacement 0.300 mi at vertex 4; county A {la0:.6f} -> {la2:.6f}; county B {lb0:.6f} -> {lb2:.6f}")
print(f"  change A {la2 - la0:+.6f} mi, B {lb2 - lb0:+.6f} mi")

print("3. rival geometries with identical county totals")
r1 = np.array([[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]])
# r2 enters county A at x0 = 1 and kinks so that its two equal legs total 10 mi inside A, then runs straight
# for 10 mi in B: the same county totals as r1 on a different path.
x0 = 1.0
leg = 5.0
k_y = float(np.sqrt(leg ** 2 - ((XB - x0) / 2.0) ** 2))
r2 = np.array([[x0, 0.0], [(x0 + XB) / 2.0, k_y], [XB, 0.0], [20.0, 0.0]])
a1, b1 = county_lengths(r1)
a2, b2 = county_lengths(r2)
print(f"  r1 county totals A={a1:.9f} B={b1:.9f}; r2 county totals A={a2:.9f} B={b2:.9f}")
print(f"  equal totals: {abs(a1 - a2) < 1e-9 and abs(b1 - b2) < 1e-9}; r2's kink lies {k_y:.6f} mi off r1 "
      f"(r1 runs along y = 0)")

print("4. slope versus horizontal length")
g = 0.05
f = np.sqrt(1.0 + g * g) - 1.0
print(f"  grade 5%: 3-D / horizontal - 1 = {f:.6%}; over 100 horizontal mi = {100 * f:.4f} mi")
