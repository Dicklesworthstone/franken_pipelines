"""C-15 (P6 §49.7) and the §49.5 side of P-02.

Run: python3 -I planning/review/R5-sims/P6/c15_rights_and_p02_hoop.py   (numpy only)

C-15 a. Concentration from raw path rows double-counts a right that appears on two rows.
C-15 b. A renewal rule "same shipper and path under a new contract id within a quarter" misses same-id extensions
        and name changes, so naive churn overstates exits (seeded synthetic panel with known rates).
P-02.   Hoop stress of the plan's own example (30 in, 0.250 in, X52, 1,440 psig) and the Class 4 design pressure.
"""
import numpy as np

print("C-15 a. HHI from path rows versus rights")
rows = [("A", "right-1", "path-1", 100.0), ("A", "right-1", "path-2", 100.0), ("B", "right-2", "path-1", 100.0)]
raw = {}
for holder, _, _, mdq in rows:
    raw[holder] = raw.get(holder, 0.0) + mdq
tot = sum(raw.values())
s_raw = np.array([raw["A"], raw["B"]]) / tot
rights = {}
for holder, rid, _, mdq in rows:
    rights[(holder, rid)] = mdq  # one entitlement per right, counted once
per_holder = {}
for (holder, _), mdq in rights.items():
    per_holder[holder] = per_holder.get(holder, 0.0) + mdq
tot_r = sum(per_holder.values())
s_r = np.array([per_holder["A"], per_holder["B"]]) / tot_r
print(f"  raw-row shares A={s_raw[0]:.6f} B={s_raw[1]:.6f}  HHI={np.sum(s_raw**2):.6f}")
print(f"  right-level shares A={s_r[0]:.6f} B={s_r[1]:.6f}  HHI={np.sum(s_r**2):.6f}")

print("C-15 b. naive renewal rule on a synthetic panel (seed 20261128)")
rng = np.random.default_rng(20261128)
n = 200_000
p_cont, e_same_id, m_rename = 0.70, 0.40, 0.10
cont = rng.random(n) < p_cont
same_id = cont & (rng.random(n) < e_same_id)
renamed = cont & (rng.random(n) < m_rename)
naive_renew = cont & ~same_id & ~renamed  # new id, same shipper name, same path
print(f"  true continuation {cont.mean():.4f}; naive renewal {naive_renew.mean():.4f} "
      f"(analytic {p_cont*(1-e_same_id)*(1-m_rename):.4f}); naive churn {1-naive_renew.mean():.4f} "
      f"vs true exit {1-cont.mean():.4f}")

print("P-02 hoop stress and design pressure (Barlow, thin wall)")
D, t, smys, p = 30.0, 0.250, 52_000.0, 1_440.0
hoop = p * D / (2.0 * t)
p_class4 = 2.0 * smys * t / D * 0.40
print(f"  hoop stress at 1,440 psig: {hoop:,.0f} psi = {hoop/smys:.4f} x SMYS")
print(f"  Class 4 design pressure (F=0.40, E=T=1): {p_class4:.2f} psig")
