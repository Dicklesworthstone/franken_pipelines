#!/usr/bin/env python3
"""Write the KA-RB-03 published-number fixtures in crates/fpline-regscreen/tests/fixtures/keystone.

Inputs:
- CER_CSV: one response from
  https://www.cer-rec.gc.ca/open/energy/throughput-capacity/keystone-throughput-and-capacity.csv
- ZENODO_DIR: record.json from https://zenodo.org/api/records/21965243 (Catalyst
  Cooperative, "PUDL Raw FERC Form 6", public domain) and, for each of
  ferc6-2020.zip and ferc6-xbrl-2021.zip to ferc6-xbrl-2025.zip, the file at
  ZENODO_DIR/dl-<name without .zip>/<name>. Each archive must match its md5 in record.json.

Outputs in OUT_DIR:
- keystone-2020-2025-excerpt.csv: the header and every 2020 to 2025 record, byte-exact,
  with its .json sidecar (full response SHA-256, byte count, retrieval time, record spans).
- form6-line11.json: Form 6 Page 700 line 11 for Keystone, 2020 to 2025, read from the archives.

  python3 -I scripts/keystone_published_fixture.py CER_CSV RETRIEVED_UTC ZENODO_DIR OUT_DIR

Never uses the network. RETRIEVED_UTC is when CER_CSV was fetched; it is recorded, not checked.
"""

import hashlib
import json
import re
import struct
import sys
import zipfile
from pathlib import Path

URL = "https://www.cer-rec.gc.ca/open/energy/throughput-capacity/keystone-throughput-and-capacity.csv"
RETRIEVED = sys.argv[2]
YEARS = {b"2020", b"2021", b"2022", b"2023", b"2024", b"2025"}

full = Path(sys.argv[1]).read_bytes()
out = Path(sys.argv[4])
assert full.startswith(b"\xef\xbb\xbf")
end_header = full.index(b"\r\n") + 2
pieces = [full[:end_header]]
records = []
pos = end_header
number = 0
while pos < len(full):
    nxt = full.index(b"\r\n", pos) + 2
    line = full[pos:nxt - 2]
    number += 1
    fields = line.split(b",")
    if fields[2] in YEARS:
        product = line.rsplit(b'",', 1)[1].split(b",")[4].decode()
        records.append({"original_data_record": number, "span": [pos, nxt],
                        "date": fields[0].decode(), "product": product})
        pieces.append(full[pos:nxt])
    pos = nxt
excerpt = b"".join(pieces)
assert len(records) == 216, len(records)
(out / "keystone-2020-2025-excerpt.csv").write_bytes(excerpt)
sidecar = {
    "url": URL,
    "retrieved_utc": RETRIEVED,
    "retrieved_utc_basis": "local file modification time of the single GET; not publication evidence",
    "sha256": hashlib.sha256(full).hexdigest(),
    "bytes": len(full),
    "kind": "actual-byte excerpt; not a complete official snapshot",
    "publisher": "Canada Energy Regulator",
    "licence_reference": "https://open.canada.ca/en/open-government-licence-canada",
    "publication_vintage": "unproven; retrieval and HTTP metadata are not independent publication evidence",
    "header_span": [0, end_header],
    "excerpt_sha256": hashlib.sha256(excerpt).hexdigest(),
    "excerpt_bytes": len(excerpt),
    "records": records,
}
(out / "keystone-2020-2025-excerpt.json").write_text(json.dumps(sidecar, indent=1) + "\n")
print(len(excerpt), sidecar["excerpt_sha256"], records[0], records[-1])


# Form 6 Page 700 line 11
root = Path(sys.argv[3])
record = json.loads((root / "record.json").read_text())
md5 = {f["key"]: f["checksum"] for f in record["files"]}


def archive(name):
    path = root / f"dl-{name[:-4]}" / name
    data = path.read_bytes()
    assert "md5:" + hashlib.md5(data).hexdigest() == md5[name], name
    return zipfile.ZipFile(path), md5[name]


def dbf(z, member):
    b = z.read(member)
    count, header, width = struct.unpack("<IHH", b[4:12])
    fields, o = [], 32
    while b[o] != 0x0D:
        fields.append((b[o:o + 11].split(b"\0")[0].decode(), chr(b[o + 11]), b[o + 16]))
        o += 32
    for i in range(count):
        row = b[header + i * width:header + (i + 1) * width]
        if row[:1] == b"*":
            continue
        p, out = 1, {}
        for name, kind, size in fields:
            raw = row[p:p + size]
            p += size
            out[name] = struct.unpack("<i", raw)[0] if kind == "I" else raw.decode("latin-1").strip()
        yield out


years = []
z, sum2020 = archive("ferc6-2020.zip")
base = "UPLOADERS/FORM6/working/"
names = {r["RESPONDENT"]: r["RESPONDEN2"] for r in dbf(z, base + "F6_S0_RESPONDENT_ID.DBF")}
row = [r for r in dbf(z, base + "F6_ANNUAL_COST_SERV.DBF")
       if r["RESPONDENT"] == 286 and r["REPORT_YEA"] == 2020 and r["ROW_NUMBER"] == 110]
assert len(row) == 1
years.append({
    "year": 2020, "value": row[0]["CURR_YR"].split(".")[0], "filed_token": row[0]["CURR_YR"],
    "archive": "ferc6-2020.zip", "archive_md5": sum2020,
    "member": base + "F6_ANNUAL_COST_SERV.DBF",
    "coordinate": {"respondent": 286, "respondent_name": names[286], "report_year": 2020,
                   "row_number": 110, "column": "CURR_YR", "report_period_months": row[0]["REPORT_PRD"]},
})
for year in range(2021, 2026):
    name = f"ferc6-xbrl-{year}.zip"
    z, digest = archive(name)
    members = [m for m in z.namelist() if m.startswith("South_Bow_(USA)_LP_form6_Q4_")]
    assert len(members) == 1, members
    b = z.read(members[0])
    cid = sorted(set(re.findall(rb"identifier[^>]*>(C\d{6})<", b)))
    assert cid == [b"C001060"], cid
    ns = re.search(rb'xmlns:ferc="([^"]+)"', b).group(1).decode()
    found = []
    for attrs, value in re.findall(rb"<ferc:NumberOfBarrelsReceivedAndDeliveredOutInterstate\b([^>]*)>([^<]*)<", b):
        a = {k.decode(): v.decode() for k, v in re.findall(rb'(\w+)="([^"]*)"', attrs)}
        ctx = re.search(rb'<xbrli:context id="' + re.escape(a["contextRef"].encode()) + rb'">(.*?)</xbrli:context>', b, re.S).group(1)
        period = dict((k.decode(), v.decode()) for k, v in re.findall(rb"<xbrli:(startDate|endDate)>([^<]+)<", ctx))
        unit = re.search(rb'<xbrli:unit id="' + re.escape(a["unitRef"].encode()) + rb'">(.*?)</xbrli:unit>', b, re.S).group(1)
        found.append({"value": value.decode(), "period": period, "decimals": a.get("decimals"),
                      "measures": [m.decode() for m in re.findall(rb"<xbrli:measure>([^<]+)<", unit)],
                      "dimension_members": len(re.findall(rb"explicitMember|typedMember", ctx))})
    current = [f for f in found if f["period"] == {"startDate": f"{year}-01-01", "endDate": f"{year}-12-31"}]
    prior = [f for f in found if f["period"] == {"startDate": f"{year - 1}-01-01", "endDate": f"{year - 1}-12-31"}]
    assert len(current) == 1 and len(prior) == 1
    years.append({
        "year": year, "value": current[0]["value"], "archive": name, "archive_md5": digest,
        "member": members[0], "member_sha256": hashlib.sha256(b).hexdigest(), "entity_identifier": "C001060",
        "element": "{" + ns + "}NumberOfBarrelsReceivedAndDeliveredOutInterstate",
        "period": current[0]["period"], "decimals": current[0]["decimals"], "measures": current[0]["measures"],
        "dimension_members": current[0]["dimension_members"],
        "prior_year_column": prior[0]["value"],
    })
for earlier, later in zip(years, years[1:]):
    assert later["prior_year_column"] == earlier["value"], (earlier["year"], later["year"])
doc = {
    "what": "FERC Form 6 Page 700 line 11, interstate barrels, as filed for Keystone; KA-RB-03 denominators",
    "source": "Catalyst Cooperative, PUDL Raw FERC Form 6, Zenodo record 21965243 (licence other-pd), "
              "archived FERC eCollection submissions; FERC's own site refuses scripted requests",
    "record": "https://zenodo.org/records/21965243",
    "record_publication_date": record["metadata"]["publication_date"],
    "note": "Every later filing's prior-year column equals the earlier year's value, so no year was restated.",
    "years": years,
}
(out / "form6-line11.json").write_text(json.dumps(doc, indent=1) + "\n")
print([(y["year"], y["value"]) for y in years])
