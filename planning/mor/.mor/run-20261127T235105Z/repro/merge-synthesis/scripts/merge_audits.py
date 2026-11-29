#!/usr/bin/env python3
"""Prompt 5 canonical audit merger for MOR run 20261127T235105Z.

Reads the canonical MOR_CLAIMS.jsonl and every audit/*.jsonl record, folds each
audit outcome into its own claim ID, and writes MOR_CLAIMS.next.jsonl.
It refuses (non-zero exit, no output) if any claim lacks an audit record, has
more than one, if an audit names an unknown claim, or if the auditor matches any
author role or assignment recorded on the claim (including merged provenance).

Usage: python3 -I merge_audits.py <mor_project_dir> <run_id>
"""
import json
import re
import sys
from pathlib import Path

project = Path(sys.argv[1])
rid = sys.argv[2]
run = project / ".mor" / f"run-{rid}"

case = (project / "MOR_CASE.md").read_text(encoding="utf-8")
case_eids = set(re.findall(r"^\|\s*(E\d{3,})\b", case, re.M))

claims = [json.loads(l) for l in (project / "MOR_CLAIMS.jsonl").read_text(encoding="utf-8").splitlines() if l.strip()]
ids = [c["claim_id"] for c in claims]

audits = {}
problems = []
for p in sorted((run / "audit").glob("*.jsonl")):
    for n, line in enumerate(p.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        a = json.loads(line)
        a["__src__"] = f"{p.name}:{n}"
        if a.get("run_id") != rid:
            problems.append(f"{p.name}:{n} run_id mismatch")
        if a["claim_id"] not in ids:
            problems.append(f"{p.name}:{n} unknown claim {a['claim_id']}")
        audits.setdefault(a["claim_id"], []).append(a)

for cid in ids:
    if cid not in audits:
        problems.append(f"{cid}: no audit record")
    elif len(audits[cid]) > 1:
        problems.append(f"{cid}: {len(audits[cid])} audit records")

for c in claims:
    a = audits.get(c["claim_id"], [None])[0]
    if a is None:
        continue
    authors = {c.get("author_role"), c.get("assignment_id")}
    authors |= set(c.get("merged_author_roles") or [])
    authors |= set(c.get("merged_assignment_ids") or [])
    if a["auditor"] in authors:
        problems.append(f"{c['claim_id']}: auditor {a['auditor']} is an author")

if problems:
    print("REFUSING TO MERGE:", *problems, sep="\n  ")
    sys.exit(2)


def eids_in(items):
    out = []
    for it in items if isinstance(items, list) else [items]:
        for e in re.findall(r"\bE\d{3,}\b", str(it)):
            if e in case_eids and e not in out:
                out.append(e)
    return out


def dedupe(xs):
    out = []
    for x in xs:
        if x not in out:
            out.append(x)
    return out


out_rows = []
empty_ev = []
for c in claims:
    a = audits[c["claim_id"]][0]
    r = dict(c)
    # provenance of overwritten pre-audit values
    r["pre_audit_status"] = c["status"]
    r["pre_audit_statement"] = c["statement"]
    r["pre_audit_evidence_refs"] = c["evidence_refs"]
    r["pre_audit_independence_groups"] = c.get("independence_groups", [])
    if "alternative_or_defeater_check" in c:
        r["pre_audit_alternative_or_defeater_check"] = c["alternative_or_defeater_check"]
    r["pre_audit_uncertainty"] = c.get("uncertainty")

    # fold audit outcome
    r["status"] = a["outcome"]
    if a.get("corrected_statement"):
        r["statement"] = a["corrected_statement"]
    r["auditor"] = a["auditor"]
    r["audit_record_refs"] = [a["audit_id"]]
    inspected = eids_in(a.get("evidence_inspected", []))
    if inspected:
        r["evidence_refs"] = inspected
    else:
        empty_ev.append(c["claim_id"])  # keep pre-audit refs; audit inspected only non-indexed paths
    r["audit_evidence_inspected"] = a.get("evidence_inspected", [])
    r["audit_execution_performed"] = a.get("execution_performed")
    r["independence_groups"] = dedupe(a.get("independence_assessment") or c.get("independence_groups", []))
    r["alternative_or_defeater_check"] = a["alternative_or_defeater_check"]
    pre_rr = c.get("resolution_or_reversal")
    r["resolution_or_reversal"] = (
        (f"Reversal condition (pre-audit): {pre_rr} " if pre_rr else "")
        + f"Audit resolution ({a['audit_id']}): {a['resolution_analysis']}"
    )
    r["uncertainty"] = a["remaining_uncertainty"]
    r["audit_decision_impact"] = a.get("decision_impact")
    r["audit_timestamp_utc"] = a.get("audit_timestamp_utc")
    r["disposition_reason"] = c.get("disposition_reason")
    out_rows.append(r)

dest = project / "MOR_CLAIMS.next.jsonl"
with dest.open("w", encoding="utf-8") as fh:
    for r in out_rows:
        fh.write(json.dumps(r, ensure_ascii=False) + "\n")

counts = {}
for r in out_rows:
    counts[r["status"]] = counts.get(r["status"], 0) + 1
print("wrote", dest, len(out_rows), "claims", counts)
print("claims whose audit inspected no indexed E-id (pre-audit refs kept):", empty_ev or "none")
