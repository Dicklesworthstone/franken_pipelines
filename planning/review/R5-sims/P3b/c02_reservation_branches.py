"""C-02: the conditional reservation-fee rule of 18 CFR 284.7(e). numpy only; python3 -I c02_reservation_branches.py

284.7(e), read 2026-11-28 (official 2025 CFR PDF and eCFR versioner, edition 2026-11-24): a pipeline MAY impose a
reservation fee; except for pipelines subject to Subpart C, IF charged it must recover all attributable fixed
costs unless the Commission permits some fixed costs in the volumetric portion of a two-part rate; it may not
recover variable or unattributable fixed costs; "Except as provided in this paragraph" no minimum bill.
[HYP inputs] FC_firm = $120M/yr, VC = $30M/yr, contracted MDQ = 1.0 MMDth/d, projected volume 300 MMDth/yr.
"""
import numpy as np

FC, VC, MDQ, Qp = 120e6, 30e6, 1.0e6, 300e6


def design(theta):
    """theta = share of attributable fixed cost the Commission permits in the usage rate (0 = SFV default)."""
    r_res = (1 - theta) * FC / (12 * MDQ)        # $/Dth-month
    r_use = (VC + theta * FC) / Qp               # $/Dth
    revenue = r_res * 12 * MDQ + r_use * Qp
    vc_in_res = 0.0                              # by construction; a design putting VC here is refused
    return r_res, r_use, revenue, vc_in_res


for name, theta in (("default two-part (SFV)", 0.0), ("Commission-authorized volumetric share 25%", 0.25)):
    r_res, r_use, rev, vc = design(theta)
    print(f"{name}: R_res {r_res:.4f} $/Dth-mo; R_use {r_use:.4f} $/Dth; revenue at projected units {rev/1e6:.3f} $M;"
          f" equals FC+VC: {abs(rev - FC - VC) < 1e-6}")
print("Subpart C: the fixed-cost allocation sentence does not apply; the transaction's own rate rule governs")
r_res, r_use, rev, _ = design(0.0)
for vol in (150e6, 300e6, 450e6):
    print(f"SFV at volume {vol/1e6:.0f} MMDth: fixed-cost recovery {r_res*12*MDQ/1e6:.1f} $M (independent of volume)")
