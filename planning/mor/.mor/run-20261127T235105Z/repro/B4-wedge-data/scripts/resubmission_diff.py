"""Compare Northwest Pipeline original vs resubmitted Form 2 XBRL rows (auditor-A4).

Usage: python3 -I resubmission_diff.py <ferc2_xbrl.sqlite>
For each table carrying filing_name, compares the multiset of rows (excluding
filing_name and publication_time) between the original (O) and resubmitted (R)
filings for 2023 and 2024. Also reports the 2025 p.508 HP coverage variants.
"""
import sqlite3
import sys
from collections import Counter

con = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
cur = con.cursor()
pairs = {
    "2023": ("Northwest_Pipeline_LLC_form2_Q4_1712621346", "Northwest_Pipeline_LLC_form2_Q4_1787196861"),
    "2024": ("Northwest_Pipeline_LLC_form2_Q4_1744252592", "Northwest_Pipeline_LLC_form2_Q4_1787195206"),
}
tables = [r[0] for r in cur.execute("SELECT name FROM sqlite_master WHERE type='table'")]
for yr, (o, r) in pairs.items():
    changed, same, only_o, only_r = [], 0, [], []
    for t in tables:
        cols = [c[1] for c in cur.execute(f"PRAGMA table_info('{t}')")]
        if "filing_name" not in cols:
            continue
        keep = [c for c in cols if c not in ("filing_name", "publication_time")]
        sel = ",".join(f'"{c}"' for c in keep)
        ro = Counter(cur.execute(f'SELECT {sel} FROM "{t}" WHERE filing_name=?', (o,)).fetchall())
        rr = Counter(cur.execute(f'SELECT {sel} FROM "{t}" WHERE filing_name=?', (r,)).fetchall())
        if not ro and not rr:
            continue
        if ro == rr:
            same += 1
        elif ro and not rr:
            only_o.append(t)
        elif rr and not ro:
            only_r.append(t)
        else:
            changed.append((t, sum((ro - rr).values()), sum((rr - ro).values())))
    print(f"== Northwest {yr}: identical tables={same}, changed={len(changed)}, only_in_O={len(only_o)}, only_in_R={len(only_r)}")
    for c in changed[:40]:
        print("  changed:", c)
    if only_o:
        print("  only_in_O:", only_o[:20])
    if only_r:
        print("  only_in_R:", only_r[:20])

print("== 2025 p.508 HP coverage variants")
base = """FROM compressor_stations_508_duration WHERE substr(start_date,1,4)='2025' AND substr(start_date,6,5)='01-01'
          AND substr(end_date,6,5)='12-31' AND name_and_location_of_compressor_station_axis!='total'"""
for cond in ["", " AND certificated_horsepower_for_each_compressor_station IS NOT NULL",
             " AND certificated_horsepower_for_each_compressor_station > 0"]:
    n = cur.execute("SELECT count(DISTINCT entity_id) " + base + cond).fetchone()[0]
    print(repr(cond), n)
n_any = cur.execute("""SELECT count(DISTINCT entity_id) FROM compressor_stations_508_duration
    WHERE substr(start_date,1,4)='2025' AND certificated_horsepower_for_each_compressor_station IS NOT NULL""").fetchone()[0]
print("any 2025 row (any period/axis) with HP not null:", n_any)
