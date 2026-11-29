"""P-06 and P-07 demonstrations.  Run: python3 -I p06_p07_checks.py   (numpy only)

P-06  A Peng-Robinson stand-in EOS (k_ij = 0) replaces GERG so the effect of tabulation is isolated:
      (a) a bilinear density table in (p, T) that holds density closely gives piecewise-constant (d rho/d p)_T,
          larger errors in the isothermal wave speed sqrt((dp/drho)_T), and a jump across every cell edge;
      (b) a two-cluster composition table (CH4 + C2H6, cluster representatives) gives a parcel crossing the cluster
          boundary an artificial mass step, compared with a 0.2%-of-throughput loss signal.
      The numbers are properties of the stand-in and grid, not of GERG-2008.
P-07  (a) equal Q/N is not equal surge margin when two parallel units have different surge lines;
      (b) two station models with identical fuel on the historical 50/50 dispatch give opposite-signed fuel changes
          for the same load shift.
"""
import numpy as np

R = 8.31446261815324
comp = {  # Tc K, pc Pa, omega, M kg/mol
    "CH4": (190.564, 4.5992e6, 0.01142, 0.016043),
    "C2H6": (305.32, 4.8722e6, 0.0995, 0.030069),
}


def pr_Z(p, T, x):
    names = list(x)
    a_i, b_i = [], []
    for nme in names:
        Tc, pc, w, _ = comp[nme]
        k = 0.37464 + 1.54226 * w - 0.26992 * w * w
        a_i.append(0.45724 * R * R * Tc * Tc / pc * (1 + k * (1 - np.sqrt(T / Tc))) ** 2)
        b_i.append(0.07780 * R * Tc / pc)
    xs = np.array([x[n] for n in names])
    a_i, b_i = np.array(a_i), np.array(b_i)
    am = sum(xs[i] * xs[j] * np.sqrt(a_i[i] * a_i[j]) for i in range(len(xs)) for j in range(len(xs)))
    bm = float(xs @ b_i)
    A = am * p / (R * T) ** 2
    B = bm * p / (R * T)
    coeffs = [1.0, -(1 - B), A - 3 * B * B - 2 * B, -(A * B - B * B - B ** 3)]
    roots = np.roots(coeffs)
    real = roots[np.abs(roots.imag) < 1e-10].real
    return real.max()          # vapour-like root for supercritical gas


def rho_mass(p, T, x, xz=None):
    M = sum(x[n] * comp[n][3] for n in x)
    Z = pr_Z(p, T, xz if xz is not None else x)
    return p * M / (Z * R * T)


# ---------------- P-06 (a) ----------------
xm = {"CH4": 1.0}
pg = np.arange(1.0e6, 10.0e6 + 1, 1.0e6)
Tg = np.arange(260.0, 320.0 + 1, 10.0)
tab = np.array([[rho_mass(p, T, xm) for T in Tg] for p in pg])


def bilin(p, T):
    i = min(np.searchsorted(pg, p) - 1, len(pg) - 2)
    j = min(np.searchsorted(Tg, T) - 1, len(Tg) - 2)
    i, j = max(i, 0), max(j, 0)
    s = (p - pg[i]) / (pg[i + 1] - pg[i])
    t = (T - Tg[j]) / (Tg[j + 1] - Tg[j])
    r = (1 - s) * (1 - t) * tab[i, j] + s * (1 - t) * tab[i + 1, j] + (1 - s) * t * tab[i, j + 1] + s * t * tab[i + 1, j + 1]
    drdp = ((1 - t) * (tab[i + 1, j] - tab[i, j]) + t * (tab[i + 1, j + 1] - tab[i, j + 1])) / (pg[i + 1] - pg[i])
    return r, drdp


rng = np.random.default_rng(20261128)
P = rng.uniform(2.0e6, 9.0e6, 4000)
T = rng.uniform(265.0, 315.0, 4000)
e_rho, e_w = [], []
for p, t in zip(P, T):
    r_true = rho_mass(p, t, xm)
    h = 1.0
    drdp_true = (rho_mass(p + h, t, xm) - rho_mass(p - h, t, xm)) / (2 * h)
    r_tab, drdp_tab = bilin(p, t)
    e_rho.append(abs(r_tab / r_true - 1))
    e_w.append(abs(np.sqrt(1 / drdp_tab) / np.sqrt(1 / drdp_true) - 1))
print(f"P-06a 1 MPa x 10 K bilinear table, methane PR stand-in: max |density error| = {max(e_rho):.3%}, "
      f"max |isothermal wave-speed error| = {max(e_w):.3%}")
# jump of d rho/d p across the cell edge at 6 MPa, 290 K
eps = 1e-3
_, dl = bilin(6.0e6 - eps, 290.0)
_, dr = bilin(6.0e6 + eps, 290.0)
print(f"P-06a jump in (d rho/d p)_T across the 6 MPa cell edge at 290 K: {dr/dl-1:+.3%}")
assert max(e_w) > max(e_rho)

# ---------------- P-06 (b) ----------------
p0, T0 = 7.0e6, 288.15
x_lo = {"CH4": 0.97, "C2H6": 0.03}   # cluster 1 representative (C2 in [0, 6%))
x_hi = {"CH4": 0.91, "C2H6": 0.09}   # cluster 2 representative (C2 in [6%, 12%))
x_a = {"CH4": 0.9401, "C2H6": 0.0599}
x_b = {"CH4": 0.9399, "C2H6": 0.0601}
m_true_a, m_true_b = rho_mass(p0, T0, x_a), rho_mass(p0, T0, x_b)
m_cl_a = rho_mass(p0, T0, x_a, xz=x_lo)
m_cl_b = rho_mass(p0, T0, x_b, xz=x_hi)
step_true = m_true_b / m_true_a - 1
step_cl = m_cl_b / m_cl_a - 1
print(f"P-06b parcel at 5.99% -> 6.01% ethane, 7 MPa, 288.15 K: true density change {step_true:+.4%}; "
      f"two-cluster table change {step_cl:+.4%}; artificial step {step_cl-step_true:+.4%} vs 0.2% loss signal")
assert abs(step_cl - step_true) > 0.002

# ---------------- P-07 (a) ----------------
s1, s2, q_over_N = 0.020, 0.026, 0.030
print(f"P-07a equal Q/N = {q_over_N}: surge margins {q_over_N/s1-1:.1%} (unit 1) and {q_over_N/s2-1:.1%} (unit 2)")
Qtot_over_N = 2 * q_over_N
q1 = Qtot_over_N * s1 / (s1 + s2)
q2 = Qtot_over_N * s2 / (s1 + s2)
print(f"P-07a equal surge margin needs Q/N = {q1:.4f}, {q2:.4f}: margins {q1/s1-1:.1%}, {q2/s2-1:.1%}")
assert abs((q_over_N / s1 - 1) - (q_over_N / s2 - 1)) > 0.1

# ---------------- P-07 (b) ----------------
Qtot, H, c = 400.0, 36.8e3, 1.0
eta0, k, d = 0.82, 2.0e-6, 40.0     # peak efficiency, curvature per (kg/s)^2, peak offset kg/s
qh = Qtot / 2


def station_fuel(q1, peaks):
    q2 = Qtot - q1
    e1 = eta0 - k * (q1 - peaks[0]) ** 2
    e2 = eta0 - k * (q2 - peaks[1]) ** 2
    return c * H * (q1 / e1 + q2 / e2)


model_A = (qh + d, qh - d)   # unit 1 efficient above the historical load, unit 2 below
model_B = (qh - d, qh + d)   # the reverse
fA_hist, fB_hist = station_fuel(qh, model_A), station_fuel(qh, model_B)
shift = 30.0
dA = station_fuel(qh + shift, model_A) - fA_hist
dB = station_fuel(qh + shift, model_B) - fB_hist
print(f"P-07b historical 50/50 fuel: model A {fA_hist:.6e}, model B {fB_hist:.6e} (relative diff {fB_hist/fA_hist-1:.1e})")
print(f"P-07b shift {shift} kg/s to unit 1: model A fuel change {dA/fA_hist:+.4%}, model B {dB/fB_hist:+.4%}")
assert abs(fB_hist / fA_hist - 1) < 1e-12 and dA < 0 < dB
print("P-06/P-07 checks PASS")
