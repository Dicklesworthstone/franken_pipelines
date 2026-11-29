"""Independent CER key-point summary (auditor-A4, B4-wedge-data).

Usage: python3 -I cer_summary.py <dl_cer dir>
Prints per key point: annual mean throughput (Bcf/d), mean capacity (Bcf/d),
annual energy sum (GJ and Dth), days, and implied heating value (MJ/m3) stats.
"""
import csv
import json
import os
import sys
from collections import defaultdict

FT3_PER_M3 = 35.3146667
GJ_PER_DTH = 1.055056

d = sys.argv[1]
out = {}
for fn in sorted(os.listdir(d)):
    if not fn.endswith('.csv'):
        continue
    with open(os.path.join(d, fn), newline='', encoding='utf-8-sig') as f:
        r = csv.DictReader(f)
        acc = defaultdict(lambda: {'n': 0, 'thr': 0.0, 'cap': 0.0, 'gj': 0.0,
                                   'hv_min': 1e9, 'hv_max': -1e9, 'hv_sum': 0.0, 'hv_n': 0,
                                   'dates': set()})
        for row in r:
            kp = row['Key Point'].strip()
            y = int(row['Year'])
            try:
                thr = float(row['Throughput (1000 m3/d)'] or 'nan')
                cap = float(row['Capacity (1000 m3/d)'] or 'nan')
                gj = float(row['Throughput (GJ/d)'] or 'nan')
            except ValueError:
                continue
            a = acc[(kp, y)]
            a['n'] += 1
            a['dates'].add(row['Date'])
            if thr == thr:
                a['thr'] += thr
            if cap == cap:
                a['cap'] += cap
            if gj == gj:
                a['gj'] += gj
            if thr and thr == thr and gj == gj and thr > 0:
                hv = gj / thr  # GJ per 1000 m3 == MJ/m3
                a['hv_min'] = min(a['hv_min'], hv)
                a['hv_max'] = max(a['hv_max'], hv)
                a['hv_sum'] += hv
                a['hv_n'] += 1
    for (kp, y), a in sorted(acc.items()):
        n = a['n']
        key = f"{fn.split('-')[0]}|{kp}|{y}"
        out[key] = {
            'rows': n,
            'distinct_dates': len(a['dates']),
            'mean_thr_bcfd': round(a['thr'] / n * 1000 * FT3_PER_M3 / 1e9, 4),
            'mean_cap_bcfd': round(a['cap'] / n * 1000 * FT3_PER_M3 / 1e9, 4),
            'sum_gj': round(a['gj'], 1),
            'sum_dth': round(a['gj'] / GJ_PER_DTH, 1),
            'mean_dthd': round(a['gj'] / GJ_PER_DTH / n, 1),
            'hv_min': round(a['hv_min'], 4) if a['hv_n'] else None,
            'hv_max': round(a['hv_max'], 4) if a['hv_n'] else None,
            'hv_mean': round(a['hv_sum'] / a['hv_n'], 4) if a['hv_n'] else None,
        }
json.dump(out, sys.stdout, indent=0)
