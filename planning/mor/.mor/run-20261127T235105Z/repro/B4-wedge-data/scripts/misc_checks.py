"""Misc re-derivations (auditor-A4): R4 GB-24 analog arithmetic; CER Kingsgate vs GTN EBB Timely TSQ.
Usage: python3 -I misc_checks.py <dl_cer dir> <dl_web dir>
"""
import csv, json, math, os, sys
# R4 §4.10 GB-24 analog
rec, dlv, fuel, dlp = 10_000_000, 9_850_000, 120_000, 10_000
sd = {'rec': rec * 0.005, 'dlv': dlv * 0.0025, 'fuel': fuel * 0.02, 'lp': 20_000}
a = {'rec': 1, 'dlv': -1, 'fuel': -1, 'lp': -1}
r = rec - dlv - fuel - dlp
S = sum(v ** 2 for v in sd.values())
print('r', r, 'AΣAT', S, 'sigma', round(math.sqrt(S)), 'chi2', round(r * r / S, 4))
print('WLS moves', {k: round(-a[k] * sd[k] ** 2 * r / S, 1) for k in sd})
print('stake $/yr', 20_000 * 12 * 3)
# CER vs EBB
cer = {}
with open(os.path.join(sys.argv[1], 'foothills-throughput-and-capacity.csv'), newline='', encoding='utf-8-sig') as f:
    for row in csv.DictReader(f):
        if row['Key Point'] == 'Kingsgate':
            cer[row['Date']] = (float(row['Throughput (1000 m3/d)']), float(row['Throughput (GJ/d)']))
for fn in sorted(os.listdir(sys.argv[2])):
    if not fn.startswith('gtn_hoac_'):
        continue
    d = json.load(open(os.path.join(sys.argv[2], fn)))['data']['Content']
    if not d:
        continue
    x = d[0]
    mm, dd, yy = x['GasDay'].split()[0].split('/')
    key = f'{yy}-{mm}-{dd}'
    tsq = float(x['TotalScheduledQuantity'].replace(',', ''))
    if key in cer:
        m3, gj = cer[key]
        dth = gj / 1.055056
        print(key, 'EBB TSQ(Timely, Dth)', tsq, 'CER Dth', round(dth), 'diff%', round((tsq - dth) / dth * 100, 2),
              'EBB DC', x['DesignCapacity'], 'implied EBB MMBtu per 1000 m3', round(tsq / m3, 2))
