"""C-03: separate time bases; interval rights; recall at an intraday instant. numpy only; python3 -I c03_timebasis.py

Sources read 2026-11-28: EIA glossary 'Barrels per calendar day' (24-hour period); Texas Eastern-ConEd FT-1
Exhibit B (TETLP_2021_1101_NC_ConEd.pdf): 1/20 of SDQ for two 3-hour periods, 1/27 in the 8 hours between,
day-end average hourly take equal to 1/24 of SDQ, and no capacity on any Gas Day above MDQ.
"""
import numpy as np

print("== PhysicalDuration: 1,000 Dth per 86,400 s over gas days of 23, 24 and 25 hours")
for h in (23, 24, 25):
    print(h, "h:", round(1000 * h / 24, 3), "Dth")
print("== GasDay quantity 10,000 Dth under a labelled uniform profile, per hour")
for h in (23, 24, 25):
    print(h, "h:", round(10000 / h, 3), "Dth/h")
print("== CalendarDay (oil): 585 kb/d over February 2027 (28 d) and March 2027 (31 d), MMbbl")
print(585e3 * 28 / 1e6, 585e3 * 31 / 1e6)

print("== Texas Eastern Exhibit B profile, SDQ = 1")
swing = 6 / 20
between = 8 / 27
for h in (24, 23, 25):
    total = h / 24                      # day-end average hourly take = 1/24 of SDQ
    rest_hours = h - 14
    rest = (total - swing - between) / rest_hours
    print(f"{h} h day: clause total {total:.6f} SDQ; residual {rest_hours} h at {rest:.6f} SDQ/h (1/{1/rest:.2f});"
          f" exceeds MDQ when SDQ = MDQ: {total > 1}")

print("== Recall at hour 12 of a 24-hour gas day: root 2,400 Dth/d, child released 2,400, recall q' = 1,200 from t=12")
H, t = 24, 12
child = np.array([2400 / H] * t + [(2400 - 1200) / H] * (H - t))
parent = 2400 / H - child
print("child day total", child.sum(), "; parent exercisable gain", parent.sum(),
      "; child + parent per interval <= root:", bool(np.all(child + parent <= 2400 / H + 1e-12)))
print("a whole-day scalar of 1,200 leaves the child nothing after the", child[:t].sum(), "already flowed, removing its",
      child[t:].sum(), "Dth remaining right; keeping the child at 2,400 while crediting the parent gives",
      2400 + parent.sum(), "> root 2,400")

print("== EPSQ regression (plan §17.3.3): E_next = E_j + (S_j - E_j) * dh / T_j")
e = 0.0
for S_j, T_j, dh in ((12000, 24, 5), (12000, 19, 4), (15000, 15, 4)):
    e = e + (S_j - e) * dh / T_j
    print(round(e, 6))
print("Order 809 fn 132:", 400 + 100 * 16)
