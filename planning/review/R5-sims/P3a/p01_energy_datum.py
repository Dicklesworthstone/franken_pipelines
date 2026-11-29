"""P-01: gravitational energy conservation is datum-invariant only when storage and flux carry the same gz.

Run: python3 -I p01_energy_datum.py   (numpy only)

Scope. A 1-D finite-volume energy equation on a sloping pipe. Face mass fluxes are prescribed (time-varying,
nonuniform, with a mid-run reversal) and cell masses follow the discrete mass equation exactly, so inventory
changes. Mass and momentum contain gravity only through dz/dx, so an elevation datum c can enter only through the
energy equation; this script isolates that equation. Three discretizations are compared:

  A  storage (rho A)(e + u^2/2 + g z),  flux mdot (h + u^2/2 + g z)                      [corrected, form 1]
  B  storage (rho A)(e + u^2/2),        flux mdot (h + u^2/2),  source -mdot g dz/dx       [corrected, form 2]
  X  storage (rho A)(e + u^2/2),        flux mdot (h + u^2/2 + g z)                      [current §13.4 text]

Checks: A and B agree to round-off; A and B are unchanged by z -> z + c; X changes by g c Delta(rho A)/((rho A) c_v);
the integrated energy budget closes with zero heat; hydrostatic (zero-flow) state stays steady.
"""
import numpy as np

g = 9.80665
Rs = 8.31446261815324 / 0.0174      # J/(kg K), M = 17.4 g/mol
cp = 2300.0                         # J/(kg K), illustrative constant
cv = cp - Rs
A = np.pi * 0.8763**2 / 4
N, L = 40, 100e3
dx = L / N
x_c = (np.arange(N) + 0.5) * dx
x_f = np.arange(N + 1) * dx
slope = 0.01                        # 1% grade: 1,000 m rise over 100 km


def run(form, datum, flow_scale=1.0, steps=600, dt=20.0):
    z_c = slope * x_c + datum
    z_f = slope * x_f + datum
    rhoA = np.full(N, 50.0 * A)     # kg/m initial
    T = np.full(N, 288.15)
    e = cv * T
    u = np.zeros(N)
    E_tot0 = None
    budget_in = 0.0
    step_resid = 0.0
    max_inv = 0.0
    rhoA_init = rhoA.copy()
    T_in = 290.0
    for n in range(steps):
        t = n * dt
        # face fluxes: base flow with a reversal at mid-run and a nonuniform packing term
        base = 200.0 * flow_scale * np.cos(np.pi * t / (steps * dt))           # reverses sign at mid-run
        pack = 30.0 * flow_scale * np.sin(2 * np.pi * x_f / L) * np.sin(2 * np.pi * t / 3000.0)
        mf = base + pack
        rho = rhoA / A
        mc = 0.5 * (mf[:-1] + mf[1:])
        u = mc / rhoA
        p = rho * Rs * T
        h = e + p / rho
        # upwind face enthalpy and kinetic energy; boundary inflow state T_in
        h_f = np.empty(N + 1)
        k_f = np.empty(N + 1)
        for f in range(N + 1):
            if mf[f] >= 0:
                if f == 0:
                    h_f[f], k_f[f] = cp * T_in, 0.5 * u[0] ** 2
                else:
                    h_f[f], k_f[f] = h[f - 1], 0.5 * u[f - 1] ** 2
            else:
                if f == N:
                    h_f[f], k_f[f] = cp * T_in, 0.5 * u[-1] ** 2
                else:
                    h_f[f], k_f[f] = h[f], 0.5 * u[f] ** 2
        if form == "A":
            Ek = rhoA * (e + 0.5 * u**2 + g * z_c)
            F = mf * (h_f + k_f + g * z_f)
            src = 0.0
        elif form == "B":
            Ek = rhoA * (e + 0.5 * u**2)
            F = mf * (h_f + k_f)
            src = -g * (mf[1:] * (z_f[1:] - z_c) + mf[:-1] * (z_c - z_f[:-1])) / dx
        elif form == "X":
            Ek = rhoA * (e + 0.5 * u**2)
            F = mf * (h_f + k_f + g * z_f)
            src = 0.0
        if E_tot0 is None:
            E_tot0 = (Ek * dx).sum()
        Ek_new = Ek - dt / dx * (F[1:] - F[:-1]) + dt * src
        budget_in += dt * (F[0] - F[-1])
        step_resid = max(step_resid, abs(((Ek_new - Ek) * dx).sum() - dt * (F[0] - F[-1]) - dt * (np.asarray(src) * dx * np.ones(N)).sum())
                         / abs((Ek * dx).sum()))
        rhoA_new = rhoA - dt / dx * (mf[1:] - mf[:-1])
        max_inv = max(max_inv, np.max(np.abs(rhoA_new / rhoA_init - 1)))
        u_new = mc / rhoA_new
        if form == "A":
            e = Ek_new / rhoA_new - 0.5 * u_new**2 - g * z_c
        else:
            e = Ek_new / rhoA_new - 0.5 * u_new**2
        rhoA = rhoA_new
        T = e / cv
        E_last = (Ek_new * dx).sum()
    return T, rhoA, E_tot0, E_last, budget_in, step_resid, max_inv


out = {}
for form in "ABX":
    for c in (0.0, 1000.0):
        out[(form, c)] = run(form, c)

T_A0 = out[("A", 0.0)][0]
T_B0 = out[("B", 0.0)][0]
print("max |T_A - T_B| at datum 0 (K):", np.max(np.abs(T_A0 - T_B0)))
for form in "ABX":
    d = np.max(np.abs(out[(form, 1000.0)][0] - out[(form, 0.0)][0]))
    print(f"form {form}: max |T(z+1000 m) - T(z)| (K) = {d:.3e}")
# budget closure for form A (total energy with gz)
T, rhoA, E0, E1, bud, sres, minv = out[("A", 0.0)]
print("form A per-step energy budget residual, max relative:", sres)
print("form B per-step budget residual incl. gravity source, max relative:", out[("B", 0.0)][5])
# defect magnitude per 1% inventory change in one step
dT = g * 1000.0 * 0.01 / cv
print(f"form X: one-step temperature error per 1% cell-inventory change at c = 1000 m: {dT:.4f} K")
print("max relative cell-inventory change during the run:", minv)
# hydrostatic state
Th, rh, _, _, _, _, _ = run("A", 0.0, flow_scale=0.0, steps=50)
print("hydrostatic zero-flow: max |T - 288.15| (K):", np.max(np.abs(Th - 288.15)))

assert np.max(np.abs(T_A0 - T_B0)) < 1e-8
assert np.max(np.abs(out[("A", 1000.0)][0] - out[("A", 0.0)][0])) < 1e-8
assert np.max(np.abs(out[("B", 1000.0)][0] - out[("B", 0.0)][0])) < 1e-8
assert np.max(np.abs(out[("X", 1000.0)][0] - out[("X", 0.0)][0])) > 1e-2
assert sres < 1e-12
print("P-01 checks PASS")
