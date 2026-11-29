#!/usr/bin/env python3
"""Cross-check status/type labels in the MOR report against the canonical ledger.
Usage: python3 -I check_report.py <MOR_CLAIMS.jsonl> <report.md>"""
import json
import re
import sys

rows = {json.loads(l)["claim_id"]: json.loads(l) for l in open(sys.argv[1], encoding="utf-8") if l.strip()}
t = open(sys.argv[2], encoding="utf-8").read()
pre = t.split("### Canonical claim index")[0]
bad = 0
ST = r"(VERIFIED|PARTIALLY_SUPPORTED|HYPOTHESIS)"

for m in re.finditer(r"^\| (C\d{3}) \| " + ST + r" \|", pre, re.M):
    if rows[m.group(1)]["status"] != m.group(2):
        print("TABLE", m.group(0)); bad += 1

for line in pre.splitlines():
    if line.startswith("**Status:**"):
        for st, ids in re.findall(ST + r"\s*\(([^)]*)\)", line):
            for c in re.findall(r"C\d{3}", ids):
                if rows[c]["status"] != st:
                    print("HDR", c, st, rows[c]["status"]); bad += 1

for m in re.finditer(r"(C\d{3})[, ]+(?:is |are )?" + ST + r"\b", pre):
    if rows[m.group(1)]["status"] != m.group(2):
        print("PROSE", m.group(0), rows[m.group(1)]["status"]); bad += 1

for m in re.finditer(r"^### (C\d{3})[^\n]*\n\n\*\*Status:\*\* " + ST + r" ·", pre, re.M):
    if rows[m.group(1)]["status"] != m.group(2):
        print("H1", m.group(1), m.group(2)); bad += 1

sec = pre.split("### Audited design commitments")[1].split("## Conditions")[0]
table_ids = re.findall(r"^\| (C\d{3}) \|", sec, re.M)
for c in table_ids:
    if rows[c]["claim_type"] != "design_option":
        print("NOT DESIGN OPTION", c, rows[c]["claim_type"]); bad += 1

recs = [c for c, r in rows.items() if r["claim_type"] == "recommendation"]
inrep = re.findall(r"\*\*Canonical recommendation claim:\*\* (C\d{3})", pre)
print("R-blocks", inrep, "missing recommendation claims:", sorted(set(recs) - set(inrep)))
dos = [c for c, r in rows.items() if r["claim_type"] == "design_option"]
print("design options absent from table:", sorted(set(dos) - set(table_ids)))
print("label mismatches:", bad)
