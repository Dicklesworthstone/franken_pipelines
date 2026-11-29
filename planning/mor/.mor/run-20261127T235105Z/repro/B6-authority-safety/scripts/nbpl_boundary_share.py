"""Independent recomputation (auditor-A6, batch B6) of the CER Monchy key-point share of
Northern Border Pipeline (FERC CID C000626) Form 2 p.520 annual receipts.

Usage: python3 -I nbpl_boundary_share.py <foothills.csv> <ferc2_xbrl.sqlite>
"""
import csv, sqlite3, sys
from collections import defaultdict

GJ_PER_DTH = 1.055056

csv_path, db_path = sys.argv[1], sys.argv[2]
gj = defaultdict(float)
m3 = defaultdict(float)
days = defaultdict(int)
kp_seen = set()
with open(csv_path, encoding="utf-8-sig", newline="") as f:
    for row in csv.DictReader(f):
        kp_seen.add(row["Key Point"])
        if row["Key Point"] != "Monchy":
            continue
        y = int(row["Year"])
        gj[y] += float(row["Throughput (GJ/d)"] or 0)
        m3[y] += float(row["Throughput (1000 m3/d)"] or 0)
        days[y] += 1
print("key points in file:", sorted(kp_seen))

con = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
rows = con.execute(
    """select substr(start_date,1,4), publication_time, quantity_of_natural_gas_received_by_utility
       from gas_account_natural_gas_520_duration
       where entity_id='C000626' and start_date like '%-01-01' and end_date like '%-12-31'
         and quantity_of_natural_gas_received_by_utility is not null
       order by publication_time"""
).fetchall()
recv = {}
for y, _pub, q in rows:
    recv[int(y)] = q  # latest publication wins

print("year days monchy_mean_bcfd monchy_Dth p520_recv_Dth share_pct")
for y in sorted(days):
    mean_bcfd = m3[y] / days[y] * 1000 * 35.3147 / 1e9
    dth = gj[y] / GJ_PER_DTH
    r = recv.get(y)
    share = f"{100*dth/r:.1f}" if r else "-"
    print(y, days[y], f"{mean_bcfd:.2f}", f"{dth:.4g}", r if r else "-", share)
