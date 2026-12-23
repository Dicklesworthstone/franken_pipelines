#!/usr/bin/env python3
"""BD-285: build the 2020 Form 2 DBF oracle (pp.110, 112, 114, 313, 508, 518, 520) from FERC's published archive.

A lab-lane tool, outside every product closure. It loads oracle_p700_dbf_handcheck.py by path for
its FoxPro table reader (two readings of every record that must agree, every value re-encoded to
its bytes, NULL flags) and applies data/fixtures/bd-285/selection-form2-dbf.toml.

    python3 -I scripts/oracle_form2_dbf_handcheck.py ARCHIVE_DIR data/fixtures/bd-285

ARCHIVE_DIR holds ferc2-2020.zip. b3sum must be on PATH.
"""
import hashlib
import importlib.util
import os
import sys
import tomllib
import zipfile
from datetime import datetime, timezone

SHARED = os.path.join(os.path.dirname(os.path.abspath(__file__)), "oracle_p700_dbf_handcheck.py")
_spec = importlib.util.spec_from_file_location("oracle_p700_dbf_handcheck", SHARED)
d = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(d)
h = d.h
Refused = d.Refused
RECORD = "23296841"


def flags(by_table):
    """by_table: {page: [records]} for one respondent's 2020 records."""
    out = {"D1-supplement": False, "D2-deleted": False, "D3-two-records-one-row": False,
           "D4-null": False, "D5-other-period": False}
    for recs in by_table.values():
        keys = {}
        for r in recs:
            out["D1-supplement"] |= (d.number(r, "SPPLMNT_NU") or 0) > 0
            out["D2-deleted"] |= r["deleted"]
            out["D5-other-period"] |= d.number(r, "REPORT_PRD") != 12
            if not r["deleted"]:
                out["D4-null"] |= any(v.get("null") for v in r["fields"].values())
                k = (d.number(r, "SPPLMNT_NU"), d.number(r, "REPORT_PRD"), d.number(r, "ROW_NUM"))
                keys[k] = keys.get(k, 0) + 1
        out["D3-two-records-one-row"] |= any(n > 1 for n in keys.values())
    return out


def main(archive_dir, out_dir):
    selection_bytes = h.slurp(os.path.join(out_dir, "selection-form2-dbf.toml"))
    selection = tomllib.loads(selection_bytes.decode())
    src = selection["source"]
    path = os.path.join(archive_dir, src["archive"])
    archive = h.slurp(path)
    md5 = hashlib.md5(archive).hexdigest()
    if md5 != src["archive_md5"]:
        raise Refused(f"archive md5 {md5} is not the rule's {src['archive_md5']}")
    rules = {x["id"]: x for x in selection["rule"]}
    year = rules["R1-cohort"]["report_year"]
    with zipfile.ZipFile(path) as z:
        names_blob = z.read(src["respondent_table"])
        blobs = {t["page"]: z.read(t["member"]) for t in src["tables"]}
    names = {}
    for r in d.records(names_blob, d.header(names_blob)):
        if not r["deleted"]:
            names.setdefault(d.number(r, "RESPONDENT"), r["fields"]["RESPONDEN2"]["value"]["v"].strip())
    cohort = []
    for prefix in rules["R1-cohort"]["names"]:
        hits = sorted(resp for resp, name in names.items() if name.casefold().startswith(prefix))
        if len(hits) != 1:
            raise Refused(f"{len(hits)} respondents are named {prefix!r}*: {hits}")
        cohort.append(hits[0])
    tables, per_resp = {}, {}
    for t in src["tables"]:
        blob = blobs[t["page"]]
        head = d.header(blob)
        tables[t["page"]] = {"page": t["page"], "member": t["member"], "member_sha256": hashlib.sha256(blob).hexdigest(),
                             "member_bytes": len(blob), "header": head}
        for r in d.records(blob, head):
            if d.number(r, "REPORT_YR") == year:
                per_resp.setdefault(d.number(r, "RESPONDENT"), {}).setdefault(t["page"], []).append(r)
    chosen, log = {}, []
    for resp in cohort:
        chosen[resp] = ["R1-cohort"]
        log.append({"rule": "R1-cohort", "respondent": resp, "name": names.get(resp),
                    "records": {p: len(v) for p, v in sorted(per_resp.get(resp, {}).items())}})
    for hazard in rules["R2-hazards"]["hazards"]:
        hit = next((resp for resp in sorted(per_resp) if resp not in cohort and flags(per_resp[resp])[hazard["id"]]), None)
        log.append({"rule": hazard["id"], "respondent": hit, "name": names.get(hit)} if hit is not None else
                   {"rule": hazard["id"], "respondent": None, "note": "no 2020 respondent has this property in these tables"})
        if hit is not None:
            chosen.setdefault(hit, []).append(hazard["id"])
    tally = {k: sum(1 for resp in per_resp if flags(per_resp[resp])[k]) for k in flags({})}
    tool_sha = hashlib.sha256(h.slurp(os.path.abspath(__file__))).hexdigest()
    shared_sha = hashlib.sha256(h.slurp(SHARED)).hexdigest()
    base_sha = hashlib.sha256(h.slurp(d.SHARED)).hexdigest()
    fixture = {
        "schema": "fpline.filing-handcheck-dbf/1",
        "oracle_id": "filing-handcheck/2-dbf-2020",
        "bead": "BD-285",
        "form": "2",
        "pages": [t["page"] for t in src["tables"]],
        "report_year": year,
        "source": {"archive": src["archive"], "archive_md5": md5, "archive_sha256": hashlib.sha256(archive).hexdigest(),
                   "respondent_member": src["respondent_table"],
                   "respondent_member_sha256": hashlib.sha256(names_blob).hexdigest()},
        "tables": [tables[t["page"]] for t in src["tables"]],
        "respondents": [{"respondent": resp, "name": names.get(resp), "selected_by": reasons,
                         "flags": {k: v for k, v in flags(per_resp.get(resp, {})).items() if v},
                         "records": {p: per_resp.get(resp, {}).get(p, []) for p in (t["page"] for t in src["tables"])}}
                        for resp, reasons in sorted(chosen.items())],
        "rule_log": log,
        "hazard_counts": dict(tally, respondents=len(per_resp)),
        "reading": {"tool": "scripts/oracle_form2_dbf_handcheck.py", "tool_sha256": tool_sha,
                    "shared_tools": {"scripts/oracle_p700_dbf_handcheck.py": shared_sha,
                                     "scripts/oracle_p700_handcheck.py": base_sha},
                    "selection_sha256": hashlib.sha256(selection_bytes).hexdigest(),
                    "method": "every record read by descriptor displacement and by declared widths in order, agreeing; every value re-encoded to its bytes; NULL flags applied"},
    }
    body = h.canonical(fixture)
    folder = os.path.join(out_dir, "form2-dbf")
    os.makedirs(folder, exist_ok=True)
    stem = "2-dbf-2020"
    h.spill(os.path.join(folder, stem + ".json"), body)
    capture = {
        "schema": "FMT-ORACLE-1",
        "oracle_id": fixture["oracle_id"],
        "version": 1,
        "bead_ref": "BD-285",
        "source": f"zenodo:{RECORD}/{src['archive']}!" + ",".join(t["member"].rsplit("/", 1)[-1] for t in src["tables"]),
        "retrieved_at": datetime.fromtimestamp(os.stat(path).st_mtime, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "publisher_version": f"{src['archive']} md5 {md5}",
        "licence": f"public record (FERC Form 2 DBF archive); archive public domain (Zenodo {RECORD})",
        "inputs_digest": h.b3(b"".join(blobs[t["page"]] for t in src["tables"])),
        "outputs_digest": h.b3(body),
        "sha256": "sha256:" + hashlib.sha256(body).hexdigest(),
        "command": "python3 -I scripts/oracle_form2_dbf_handcheck.py ARCHIVE_DIR data/fixtures/bd-285",
        "captured_by": selection["captured_by"],
        "reviewer": "",
        "review_status": "pending_independent_review",
        "cohort_ids": ["C000118", "C000581"],
        "cfr_edition": None,
        "regulation_derived": False,
        "payload_bytes": len(body),
        "target_path": f"data/fixtures/bd-285/form2-dbf/{stem}.json",
    }
    h.spill(os.path.join(folder, stem + ".capture.json"), h.canonical(capture))
    print(f"{len(chosen)} respondents written to {folder} ({len(body)} bytes)")
    for entry in log:
        print(" ", entry)
    print("  counts:", fixture["hazard_counts"])
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    try:
        sys.exit(main(sys.argv[1], sys.argv[2]))
    except Refused as why:
        print(f"refused: {why}", file=sys.stderr)
        sys.exit(1)
