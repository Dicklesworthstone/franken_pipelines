"""Independent PUDL ferc2_xbrl checks (auditor-A4, B4-wedge-data).

Usage: python3 -I pudl_checks.py <ferc2_xbrl.sqlite> <cer_summary.out.json>
Opens the database read-only. Prints coverage counts, avg-vs-peak counts under two
delivery definitions, the four pipelines' balance ratios, and CER boundary shares.
"""
import json
import sqlite3
import sys

db, cerjson = sys.argv[1], sys.argv[2]
con = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
cur = con.cursor()
YEARS = [str(y) for y in range(2021, 2026)]
ANNUAL = "substr(start_date,6,5)='01-01' AND substr(end_date,6,5)='12-31' AND substr(start_date,1,4)=substr(end_date,1,4)"

print("== Form 2 filers in identification (distinct entity_id by report_year)")
for y in YEARS:
    n = cur.execute("SELECT count(DISTINCT entity_id) FROM identification_001_duration WHERE report_year=? AND filing_name LIKE '%form2_%'", (int(y),)).fetchone()[0]
    nall = cur.execute("SELECT count(DISTINCT entity_id) FROM identification_001_duration WHERE report_year=?", (int(y),)).fetchone()[0]
    print(y, "form2-named:", n, "all:", nall)

print("== p.520 annual coverage")
for y in YEARS:
    q = f"SELECT count(DISTINCT entity_id) FROM gas_account_natural_gas_520_duration WHERE {ANNUAL} AND substr(start_date,1,4)=?"
    any_row = cur.execute(q, (y,)).fetchone()[0]
    recv = cur.execute(q + " AND quantity_of_natural_gas_received_by_utility IS NOT NULL", (y,)).fetchone()[0]
    recv_pos = cur.execute(q + " AND quantity_of_natural_gas_received_by_utility > 0", (y,)).fetchone()[0]
    lauf = cur.execute(q + " AND gas_account_gas_losses_and_gas_unaccounted_for_gas_account IS NOT NULL", (y,)).fetchone()[0]
    print(y, "any annual row:", any_row, "recv not null:", recv, "recv>0:", recv_pos, "LAUF not null:", lauf)

print("== p.508 2021-2025 station rows with certificated HP")
for y in YEARS:
    q = f"""SELECT count(DISTINCT entity_id) FROM compressor_stations_508_duration
            WHERE {ANNUAL} AND substr(start_date,1,4)=? AND name_and_location_of_compressor_station_axis!='total'"""
    allr = cur.execute(q, (y,)).fetchone()[0]
    hp = cur.execute(q + " AND certificated_horsepower_for_each_compressor_station > 0", (y,)).fetchone()[0]
    print(y, "entities with station rows:", allr, "with HP>0:", hp)

print("== monthly coverage of p.520 / p.299 (distinct month starts)")
for t in ["gas_account_natural_gas_520_duration", "monthly_quantity_revenue_data_by_rate_schedule_transportation_299_duration"]:
    rows = cur.execute(f"SELECT substr(start_date,6,2), count(*) FROM {t} WHERE substr(start_date,1,7)=substr(end_date,1,7) GROUP BY 1 ORDER BY 1").fetchall()
    print(t, rows)

print("== avg (p.520 annual deliveries / days) vs p.518 single-day peak total")
for col, label in [("quantity_of_natural_gas_delivered_by_utility_deliveries_of_gas_transported_for_others", "transported_for_others"),
                   ("quantity_of_natural_gas_delivered_by_utility", "total_deliveries")]:
    for y in YEARS:
        days = 366 if int(y) % 4 == 0 else 365
        rows = cur.execute(f"""
            WITH d AS (SELECT entity_id, max({col}) v FROM gas_account_natural_gas_520_duration
                       WHERE {ANNUAL} AND substr(start_date,1,4)=? GROUP BY entity_id),
                 p AS (SELECT entity_id, max(volumes_of_gas_transported) pk
                       FROM transmission_system_peak_deliveries_single_day_peak_deliveries_518_duration
                       WHERE {ANNUAL} AND substr(start_date,1,4)=? AND transmission_system_deliveries_to_axis='total'
                         AND peak_delivery_day_type_axis LIKE '%SingleDay%' GROUP BY entity_id)
            SELECT d.entity_id, d.v, p.pk FROM d JOIN p USING(entity_id) WHERE d.v>0 AND p.pk>0""", (y, y)).fetchall()
        r365 = [(e, v / 365.0 / pk) for e, v, pk in rows]
        rdays = [(e, v / days / pk) for e, v, pk in rows]
        sel = {e: round(r, 3) for e, r in r365 if e in ("C000626", "C000516", "C000118", "C000640")}
        print(label, y, "matched:", len(rows), "n>1 (/365):", sum(r > 1 for _, r in r365),
              "n>1 (/days):", sum(r > 1 for _, r in rdays), "selected:", sel)

print("== four-pipeline balance ratios (annual, original filings deduplicated by max publication_time)")
cer = json.load(open(cerjson))
kp = {"C000626": ("foothills", "Monchy"), "C000516": ("foothills", "Kingsgate"),
      "C000118": ("alliance", "Border"), "C000640": ("westcoast", "Huntingdon Export")}
for e in kp:
    for y in YEARS:
        r = cur.execute(f"""SELECT quantity_of_natural_gas_received_by_utility, quantity_of_natural_gas_delivered_by_utility,
               quantity_of_natural_gas_delivered_by_utility_gas_used_for_compressor_station_fuel,
               gas_account_gas_losses_and_gas_unaccounted_for_gas_account,
               quantity_of_natural_gas_received_by_utility_gas_received_from_shippers_as_compressor_station_fuel,
               quantity_of_natural_gas_received_by_utility_gas_received_from_shippers_as_lost_and_unaccounted_for,
               quantity_of_natural_gas_received_by_utility_gas_of_others_received_for_transmission, publication_time
               FROM gas_account_natural_gas_520_duration WHERE entity_id=? AND {ANNUAL} AND substr(start_date,1,4)=?
               AND system_name_axis!='total' ORDER BY publication_time DESC LIMIT 1""", (e, y)).fetchone()
        recv, deliv, fuel, lauf, retf, retl, rtrans, pub = r
        c = cer[f"{kp[e][0]}|{kp[e][1]}|{y}"]
        share = c["sum_dth"] / recv * 100
        share_net = c["sum_dth"] / rtrans * 100 if rtrans else None
        resid = (retf or 0) - (fuel + lauf) if retf is not None else None
        resid_incl_retl = ((retf or 0) + (retl or 0)) - (fuel + lauf)
        print(e, y, f"CERshare={share:.2f}%", f"CERshare_vs_recv_for_transmission={share_net:.2f}%" if share_net else "",
              f"LAUF%={lauf / recv * 100:.4f}", f"fuel%={fuel / recv * 100:.3f}",
              f"retfuel-(fuel+LAUF)={resid}", f"(retfuel+retLAUF)-(fuel+LAUF)={resid_incl_retl}", "pub", pub)
