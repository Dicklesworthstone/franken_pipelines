"""C-12: contracted, conditional and forecast-uncontracted value components. numpy only; python3 -I c12_value_components.py

[HYP inputs] A 100 thousand Dth/d expansion, 80 under executed firm agreements at a $0.40/Dth-d reservation
equivalent, and a 20 walk-up tranche sold as interruptible at $0.30/Dth. Walk-up demand: a 60% chance per day,
from year 2 (one-year ramp delay). Ten-year horizon, 8% annual discount, 365 days a year.
"""
import numpy as np

years = np.arange(1, 11)
df = 1.08 ** -years
contracted = 80e3 * 0.40 * 365 * np.ones(10)
walk = 20e3 * 0.30 * 365 * 0.60 * (years >= 2)
pv_c = float(np.sum(contracted * df)) / 1e6
pv_w = float(np.sum(walk * df)) / 1e6
print(f"PV contracted {pv_c:.3f} $M; PV forecast uncontracted {pv_w:.3f} $M; total {pv_c + pv_w:.3f} $M")
print(f"zero-demand stress: total {pv_c:.3f} $M (forecast component {0.0:.3f})")
print(f"setting the forecast to zero discards {pv_w / (pv_c + pv_w) * 100:.2f}% of expected value")
# identical expected cash flows under two classifications: total unchanged, contracted subtotal differs
pv_reclass_contracted = pv_c + pv_w
print(f"same flows classified as contracted: total {pv_reclass_contracted:.3f}; contracted subtotal differs by {pv_w:.3f}")
print(f"financing coverage counts contracted only: {pv_c:.3f} $M in both views of the forecast tranche")
