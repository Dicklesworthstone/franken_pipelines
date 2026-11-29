"""C-08: linefill title lots. numpy only; python3 -I c08_linefill_lots.py

[HYP inputs] A 100-mile line of 24-inch nominal pipe with a 23.25-inch inside diameter; crude at $60/bbl.
Plains 2025 10-K note "Inventory, Linefill and Long-term Inventory" (SEC R16.htm, read 2026-11-28): linefill in
owned assets at historical cost; 15,112 thousand bbl of crude linefill carried at $898M at 2025-12-31.
"""
import numpy as np

ID_ft = 23.25 / 12
area = np.pi / 4 * ID_ft**2                  # ft2
bbl_per_mile = area * 5280 / 5.614583333     # ft3 per bbl = 42 gal * 231 in3 / 1728
V = 100 * bbl_per_mile
print(f"linefill {bbl_per_mile:.1f} bbl/mile; 100 miles {V:,.0f} bbl; carrier-funded at $60: ${V*60/1e6:.2f}M")
lots = {"shipper A": 0.40 * V, "carrier": 0.45 * V, "affiliate JV": 0.15 * V}
print("title lots sum to physical inventory:", abs(sum(lots.values()) - V) < 1e-6)
ret = lots.pop("shipper A")
print(f"shipper A exits: return obligation {ret:,.0f} bbl; replacement needed to keep the line full {ret:,.0f} bbl")
print(f"Plains weighted carrying value: ${898e6/15112e3:.2f}/bbl")
