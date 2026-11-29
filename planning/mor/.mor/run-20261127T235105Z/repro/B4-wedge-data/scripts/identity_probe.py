"""Probe two C020 candidate identities across all Form 2 filers (auditor-A4).

Usage: python3 -I identity_probe.py <ferc2_xbrl.sqlite>
(1) p.520 receipts - deliveries - LAUF (does the gas account foot by construction?)
(2) sum of p.508 station fuel (non-total rows) vs p.520 compressor fuel, annual rows.
Uses the latest publication per entity-year.
"""
import sqlite3
import sys

con = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
cur = con.cursor()
ANN = "substr(start_date,6,5)='01-01' AND substr(end_date,6,5)='12-31'"
for y in range(2021, 2026):
    y = str(y)
    rows = cur.execute(f"""
      SELECT entity_id, quantity_of_natural_gas_received_by_utility, quantity_of_natural_gas_delivered_by_utility,
             gas_account_gas_losses_and_gas_unaccounted_for_gas_account,
             quantity_of_natural_gas_delivered_by_utility_gas_used_for_compressor_station_fuel, publication_time
      FROM gas_account_natural_gas_520_duration
      WHERE {ANN} AND substr(start_date,1,4)=? AND system_name_axis!='total'
        AND quantity_of_natural_gas_received_by_utility IS NOT NULL
      ORDER BY entity_id, publication_time""", (y,)).fetchall()
    latest = {}
    for e, rcv, dlv, lauf, fuel, pub in rows:
        latest.setdefault(e, {})
        latest[e].setdefault(pub, []).append((rcv, dlv, lauf, fuel))
    n = foot = nofoot = multi = 0
    big = []
    p520fuel = {}
    for e, bypub in latest.items():
        recs = bypub[max(bypub)]
        if len(recs) > 1:
            multi += 1
        rcv = sum(r[0] or 0 for r in recs)
        dlv = sum(r[1] or 0 for r in recs)
        lauf = sum(r[2] or 0 for r in recs)
        p520fuel[e] = sum(r[3] or 0 for r in recs)
        n += 1
        resid = rcv - dlv - lauf
        if abs(resid) <= 1:
            foot += 1
        else:
            nofoot += 1
            big.append((e, round(resid), round(resid / rcv * 100, 3) if rcv else None))
    # p.508 station fuel
    st = cur.execute(f"""
      SELECT entity_id, publication_time, sum(gas_for_compressor_fuel)
      FROM compressor_stations_508_duration
      WHERE {ANN} AND substr(start_date,1,4)=? AND name_and_location_of_compressor_station_axis!='total'
      GROUP BY entity_id, publication_time""", (y,)).fetchall()
    st_latest = {}
    for e, pub, s in st:
        if e not in st_latest or pub > st_latest[e][0]:
            st_latest[e] = (pub, s or 0)
    m = eq = 0
    diffs = []
    for e, (pub, s) in st_latest.items():
        if e in p520fuel and p520fuel[e] > 0:
            m += 1
            d = s - p520fuel[e]
            if abs(d) <= 1:
                eq += 1
            else:
                diffs.append((e, round(d), round(d / p520fuel[e] * 100, 1)))
    diffs.sort(key=lambda x: -abs(x[2]))
    print(f"{y}: p.520 filers={n} (multi-system={multi}); recv-deliv-LAUF==0: {foot}; nonzero: {nofoot} {sorted(big, key=lambda x: -abs(x[1]))[:6]}")
    print(f"      p.508 station-fuel sum vs p.520 fuel: matched={m}, equal={eq}, differ={len(diffs)}; largest % diffs: {diffs[:6]}")
