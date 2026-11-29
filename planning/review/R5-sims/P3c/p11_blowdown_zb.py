"""P-11: base compressibility and endpoint temperatures in the physical blowdown estimate.

Reproduces the §24.3 worked case and checks the corrected closed form against a mole-inventory difference.
numpy-only (plus math). Run: python3 -I p11_blowdown_zb.py
"""
import math

import numpy as np

R = 10.7316  # psia ft3 / (lbmol R)
F2R = 459.67

# Geometry: 10 mi of 30 in x 0.375 in
D_i_ft = (30.0 - 2 * 0.375) / 12.0
L_ft = 10 * 5280.0
V = math.pi / 4 * D_i_ft**2 * L_ft
p_b, T_b = 14.7, 60.0 + F2R
print("== 1. Worked case as printed (Z_b = 1, one temperature)")
print(f"   D_i = {D_i_ft * 12:.2f} in, V = {V:,.0f} ft3")


def v_printed(p1, Z1, p2, Z2, T=T_b):
    return V * (T_b / T) * (p1 / Z1 - p2 / Z2) / p_b


def v_corrected(p1, Z1, T1, p2, Z2, T2, Zb):
    return V * (Zb * T_b / p_b) * (p1 / (Z1 * T1) - p2 / (Z2 * T2))


p1, p2 = 914.7, 14.7
v_nonideal = v_printed(p1, 0.87, p2, 1.0)
v_ideal = v_printed(p1, 1.0, p2, 1.0)
v_pull = v_printed(314.7, 0.95, p2, 1.0)
purge = V * 1.0 * p2 / p_b  # remaining gas at 14.7 psia, 60 F, Z = 1
print(f"   unpurged 900 psig, Z1=0.87, Z2=1: {v_nonideal / 1e6:.4f} MMscf")
print(f"   Z1 = 1: {v_ideal / 1e6:.4f} MMscf ({(v_ideal / v_nonideal - 1) * 100:.2f}%)")
print(f"   pulldown 300 psig, Z1=0.95: {v_pull / 1e6:.4f} MMscf, reduction {(1 - v_pull / v_nonideal) * 100:.2f}%")
print(f"   non-GHG purge adds {purge / 1e6:.4f} MMscf -> {(v_nonideal + purge) / 1e6:.2f} and {(v_pull + purge) / 1e6:.2f}")
print(f"   CH4 mass at 95 mol% and 0.0192 kg/ft3: {v_nonideal * 0.95 * 0.0192 / 1e3:.1f} t")

print("== 2. Omitting Z_b (endpoint Z values held fixed)")
Zb = 0.998
print(f"   1/Z_b - 1 at Z_b = {Zb}: {(1 / Zb - 1) * 100:.4f}% overstatement")
v_zb = v_corrected(p1, 0.87, T_b, p2, 1.0, T_b, Zb)
print(f"   worked case with Z_b = 0.998, Z2 = 1: {v_zb / 1e6:.4f} MMscf (printed {v_nonideal / 1e6:.4f})")
v_cons = v_corrected(p1, 0.87, T_b, p2, Zb, T_b, Zb)
print(f"   consistent endpoint at base state (Z2 = Z_b = 0.998): {v_cons / 1e6:.4f} MMscf")

print("== 3. Closed form against the mole-inventory difference (nonunit Z_b, unequal endpoint temperatures)")
cases = [
    (914.7, 0.87, 70.0 + F2R, 14.7, 0.998, 20.0 + F2R, 0.998),
    (914.7, 0.87, 60.0 + F2R, 314.7, 0.95, 35.0 + F2R, 0.9978),
    (1214.7, 0.84, 90.0 + F2R, 64.7, 0.99, 10.0 + F2R, 0.9981),
]
worst = 0.0
for (pa, Za, Ta, pz, Zz, Tz, zb) in cases:
    n1 = pa * V / (Za * R * Ta)
    n2 = pz * V / (Zz * R * Tz)
    v_moles = (n1 - n2) * zb * R * T_b / p_b  # moles at base state p_b, T_b, Z_b
    v_cf = v_corrected(pa, Za, Ta, pz, Zz, Tz, zb)
    v_old = V * (T_b / Ta) * (pa / Za - pz / Zz) / p_b  # printed form with T = T1 for both endpoints
    rel = abs(v_cf / v_moles - 1)
    worst = max(worst, rel)
    print(f"   p1={pa}, T1={Ta - F2R:.0f}F, p2={pz}, T2={Tz - F2R:.0f}F, Zb={zb}: moles {v_moles / 1e6:.5f}, closed form "
          f"{v_cf / 1e6:.5f}, printed-one-T {v_old / 1e6:.5f} MMscf ({(v_old / v_moles - 1) * 100:+.3f}%)")
print(f"   worst closed-form relative difference: {worst:.2e}")
v_ex = v_corrected(914.7, 0.87, 70.0 + F2R, 14.7, 0.998, 20.0 + F2R, 0.998)
print(f"   illustrative row for KA-BLOW-03: 900 psig at 70 F (Z1 0.87) to 14.7 psia at 20 F (Z2 0.998), Z_b 0.998: "
      f"{v_ex / 1e6:.4f} MMscf")

print("== 4. Distributed state: integrated inventory versus the closed form at section-average state")
# 10 mi with linear pressure 914.7 -> 700 psia and temperature 80 -> 55 F; Z(p) = 1 - 1.42e-4 * p (illustrative)
x = np.linspace(0, 1, 200_001)
p = 914.7 - 214.7 * x
T = (80.0 - 25.0 * x) + F2R
Z = 1 - 1.42e-4 * p
n_int = np.trapezoid(p / (Z * T), x) * V / R
pm, Tm = p.mean(), T.mean()
Zm = 1 - 1.42e-4 * pm
n_avg = pm * V / (Zm * R * Tm)
print(f"   integrated inventory {n_int:,.2f} lbmol; uniform-average closed form {n_avg:,.2f} lbmol; "
      f"difference {(n_avg / n_int - 1) * 100:+.4f}%")

print("== 5. Non-GHG purge: displaced natural gas by component (95% CH4, 3% C2H6, 2% N2 by mole)")
yi = np.array([0.95, 0.03, 0.02])
n_res = p2 * V / (Zb * R * T_b)
print(f"   residual moles at 14.7 psia, 60 F, Z = {Zb}: {n_res:,.3f} lbmol -> by component {np.round(n_res * yi, 3)}; "
      f"sum check {abs((n_res * yi).sum() - n_res):.1e}")
