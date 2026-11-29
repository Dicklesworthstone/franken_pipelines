#!/usr/bin/env python3
"""E-02: coverage accounting for support-mapping operators (numpy only).

Run: python3 -I planning/review/R5-sims/P2/e02_support_coverage.py

Supports are sets of gas days (integers). Additive union sums values over the union of supports, never counts an
overlap twice, and reports measured coverage; pointwise intersection keeps only shared support.
"""
import numpy as np


def additive_union(claims):
    """claims: list of (days array, values array). Overlapping days must agree (one value per day)."""
    days = {}
    for d, v in claims:
        for di, vi in zip(d.tolist(), v.tolist()):
            if di in days and days[di] != vi:
                raise ValueError(f"conflicted day {di}")
            days[di] = vi
    sup = np.array(sorted(days))
    return sup, float(sum(days.values()))


mon = (np.array([0]), np.array([410_000.0]))
tue = (np.array([1]), np.array([395_000.0]))
sup, tot = additive_union([mon, tue])
print(f"A. Monday + Tuesday: support {sup.tolist()}, total {tot:,.0f} Dth (intersection would be empty)")
wk1 = (np.arange(0, 4), np.array([410e3, 395e3, 402e3, 399e3]))
wk2 = (np.arange(2, 6), np.array([402e3, 399e3, 405e3, 401e3]))
sup, tot = additive_union([wk1, wk2])
print(f"B. overlapping days 2-3 counted once: support {sup.tolist()}, total {tot:,.0f} Dth "
      f"(naive sum {wk1[1].sum() + wk2[1].sum():,.0f})")
year = 365
feb = np.arange(31, 59)  # 2027-02-01..2027-02-28 as day-of-year 31..58
measured = np.setdiff1d(np.arange(year), feb)
print(f"C. annual sum missing February 2027: measured coverage {measured.size}/{year} = {measured.size / year:.4f}; "
      "the missing 28 days stay missing unless an imputation is qualified")
pointwise = np.intersect1d(np.arange(0, 24), np.arange(6, 30))
print(f"D. flow x heating value needs shared support: hours {pointwise.min()}-{pointwise.max()} "
      f"({pointwise.size} h) of the two 24 h inputs")
print("OK")
