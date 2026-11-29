"""C-07: physical blend weights versus monetary settlement quantities. numpy only; python3 -I c07_qbank_basis.py

Fixture (plan §18.3.5): equal standard volumes at 800 and 1,000 kg/m3, 0% and 2% sulfur by mass.
A linear per-barrel value schedule v(S) = -k * S(%) $/bbl is applied on the filed billing basis (bbl).
"""
import numpy as np

V = np.array([1000.0, 1000.0])          # bbl at standard conditions
rho = np.array([800.0, 1000.0])         # kg/m3
S = np.array([0.0, 2.0])                # sulfur, % by mass
BBL_M3 = 0.158987294928                 # m3 per bbl (exact definition 42 US gal)
m = V * BBL_M3 * rho                    # kg
k = 0.50                                # $/bbl per 1 % sulfur [HYP schedule]

S_mass = np.sum(m * S) / np.sum(m)      # physically conserved: sulfur mass / total mass
S_vol = np.sum(V * S) / np.sum(V)       # naive volume-weighted average
print(f"blend sulfur by mass {S_mass:.6f} %; volume-weighted {S_vol:.6f} %")

v = lambda s: -k * s
QB_bbl = V * (v(S) - v(S_mass))         # settlement quantity bbl x $/bbl differential
print("per-shipper QB ($):", np.round(QB_bbl, 4), " sum:", round(float(QB_bbl.sum()), 4))
print("closed form -k*(sum V*S - sum V * S_mass) =", round(-k * (np.sum(V * S) - np.sum(V) * S_mass), 4))
QB_same = V * (v(S) - v(S_vol))
print("same additive measure (volume blend, volume settlement): sum", round(float(QB_same.sum()), 10),
      "but blend quality is physically wrong by", round(S_mass - S_vol, 6), "pp")
k_kg = 0.50 / (BBL_M3 * 900.0)          # $/kg per 1 % sulfur (illustrative mass-basis schedule)
QB_mass = m * (-k_kg * S - (-k_kg * S_mass))
print("mass blend with mass-basis settlement: sum", round(float(QB_mass.sum()), 10))

# dimensional check: kg x $/bbl is not money
units = {"w_mass": "kg", "price": "$/bbl"}
ok = units["price"].split("/")[1] == units["w_mass"]
print("kg x $/bbl admissible as money:", ok)

# density-and-sulfur vector: density blends by volume, API derived from blended density
rho_blend = np.sum(V * rho) / np.sum(V)
api = lambda r: 141.5 / (r / 999.016) - 131.5
print(f"blend density {rho_blend:.1f} kg/m3; API of blend {api(rho_blend):.3f}; mean of APIs {np.mean(api(rho)):.3f}")
