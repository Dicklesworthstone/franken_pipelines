#!/usr/bin/env python3
"""BD-285 (PR2, C2/C3 slice): the 2020 Form 2 DBF row to XBRL concept crosswalk for pp.110, 112 and 114.

A lab-lane tool, outside every product closure. It applies data/fixtures/bd-285/selection-crosswalk-2020.toml to
FERC's own publications only: the 2020 row literals (F2_S0_ROW_LITERALS, read with the two-reading FoxPro reader of
oracle_p700_dbf_handcheck.py) and, per taxonomy vintage, the form-location, account and label linkbases. It then
compares every supported 2022-01-01 mapping on the R1 cohort's committed 2020 DBF records and 2021 XBRL prior-year
facts. It never reads extractor or PUDL output.

    python3 -I scripts/oracle_crosswalk_2020.py ARCHIVE_DIR data/fixtures/bd-285

ARCHIVE_DIR holds ferc2-2020.zip (the archive selection-form2-dbf.toml pins). b3sum must be on PATH.
"""
import glob
import hashlib
import importlib.util
import os
import re
import sys
import tomllib
import zipfile
from datetime import datetime, timezone
from fractions import Fraction
import xml.etree.ElementTree as ET

SHARED = os.path.join(os.path.dirname(os.path.abspath(__file__)), "oracle_p700_dbf_handcheck.py")
_spec = importlib.util.spec_from_file_location("oracle_p700_dbf_handcheck", SHARED)
d = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(d)
h = d.h
Refused = d.Refused
RECORD = "23296841"
XLINK = "{http://www.w3.org/1999/xlink}"
LINK = "{http://www.xbrl.org/2003/linkbase}"
XS = "{http://www.w3.org/2001/XMLSchema}"
STANDARD = "http://www.xbrl.org/2003/role/label"
LITERALS = "UPLOADERS/FORM2/working/F2_S0_ROW_LITERALS.DBF"
ACCOUNT = re.compile(r"^\d{3}(\.\d{1,2})?$")
ACCOUNT_RANGE = re.compile(r"\d{3}(\.\d+)?\s*-\s*\d{3}")
PAGE_REF = re.compile(r"^\d{3}(-\d{3})?$")
COHORT = {"C000118": ("alliance pipeline", 176), "C000581": ("viking gas transmission", 82)}
FIELD = {"110A": "BAL_END_YR", "110L": "BAL_END_YR", "114": "TOT_YR"}
DBF_PAGE = {"110A": "110", "110L": "112", "114": "114"}
# Typed encoding (BD-042 testlog kinds). The downstream attribution guard names an unqualified concept
# ConstructionUnavailable::ConceptNotQualified, refusal 270 (crates/fpline-regscreen/src/ror_interval.rs:52,62).
UNAVAILABLE = {"guard_variant": "ConceptNotQualified", "typed": {"t": "refusal", "code": 270, "title": "FilingIncomplete"}}
CATEGORY = {"supported": "qualified", "no_element": "missing", "no_dbf_row": "missing",
            "several_elements": "ambiguous", "account_conflict": "ambiguous"}


def parse_xml(raw, what):
    """ElementTree never fetches external entities; refusing any DTD or entity declaration also rules out expansion."""
    if b"<!DOCTYPE" in raw or b"<!ENTITY" in raw:
        raise Refused(f"{what}: a DTD or entity declaration is refused")
    return ET.fromstring(raw)


def norm(text):
    """The rule's norm(): drop parenthesised groups, trailing page references, a leading TOTAL; [a-z0-9] only."""
    prev = None
    while prev != text:
        prev, text = text, re.sub(r"\([^()]*\)", " ", text)
    words = text.split()
    while words and PAGE_REF.match(words[-1]):
        words.pop()
    if words and words[0] == "TOTAL":
        words.pop(0)
    return re.sub(r"[^a-z0-9]", "", " ".join(words).lower())


def dbf_accounts(literal):
    """(tokens, clean) for the row literal's parenthesised account numbers."""
    tokens, clean = [], True
    for group in re.findall(r"\(([^()]*)\)", literal):
        if ACCOUNT_RANGE.search(group) or re.search(r"\bthru\b", group):
            clean = False
        for tok in re.split(r"[,\s]+|\band\b", group):
            if ACCOUNT.match(tok):
                tokens.append(tok)
    return sorted(set(tokens)), clean and bool(tokens)


def ferc_accounts(parts):
    """(tokens, clean) for every Account part of every account reference on one element."""
    tokens = [t.strip() for p in parts for t in p.split(",")]
    return sorted(set(tokens)), bool(tokens) and all(ACCOUNT.match(t) for t in tokens)


def literals(blob):
    head = d.header(blob)
    out, other = {}, []
    tables = {"F2_110_COMP_BAL_DEBIT": "110A", "F2_112_COMP_BAL_CREDIT": "110L", "F2_114_STMT_INCOME": "114"}
    for r in d.records(blob, head):
        f = {k: v["value"].get("v") for k, v in r["fields"].items()}
        page = tables.get((f["TABLE_NAME"] or "").strip())
        if page is None or d.number(r, "REPORT_YR") != 2020:
            continue
        if r["deleted"]:
            raise Refused(f"row literal record {r['record_number']} is deleted")
        row = d.number(r, "ROW_NUM")
        text = " ".join(x.strip() for x in (f["ROW_LIT"], f["MORE_TEXT1"], f["MORE_TEXT2"], f["MORE_TEXT3"]) if x and x.strip())
        entry = {"row_num": row, "literal": text, "record_number": r["record_number"], "byte_offset": r["byte_offset"]}
        if row % 100:
            other.append(dict(entry, page=page))
            continue
        if (page, row // 100) in out:
            raise Refused(f"two 2020 row literals for {page} ROW_NUM {row}")
        out[(page, row // 100)] = entry
    return head, out, other


def taxonomy(path, schedules):
    """Per element: lines by page, account parts, the standard label. One ElementTree reading."""
    z = zipfile.ZipFile(path)
    names = z.namelist()
    decl, space = {}, {}
    for n in names:
        if n.endswith(".xsd"):
            schema = parse_xml(z.read(n), f"{path}!{n}")
            for el in schema.iter(XS + "element"):
                if el.get("id") and el.get("name"):
                    if space.setdefault(el.get("name"), schema.get("targetNamespace")) != schema.get("targetNamespace"):
                        raise Refused(f"{path}: {el.get('name')} is declared in two namespaces")
                    if decl.get(el.get("id"), el.get("name")) != el.get("name"):
                        raise Refused(f"{path}: id {el.get('id')} declares two names")
                    decl[el.get("id")] = el.get("name")

    def arcs(pattern, link_tag, res_tag, arc_tag):
        files = [n for n in names if re.search(pattern, n)]
        if len(files) != 1:
            raise Refused(f"{path}: {len(files)} files match {pattern}")
        root = parse_xml(z.read(files[0]), f"{path}!{files[0]}")
        for link in root.iter(LINK + link_tag):
            locs = {l.get(XLINK + "label"): l.get(XLINK + "href").split("#")[1] for l in link.iter(LINK + "loc")}
            res = {}
            for r in link.iter(LINK + res_tag):
                res.setdefault(r.get(XLINK + "label"), []).append(r)
            for a in link.iter(LINK + arc_tag):
                for r in res.get(a.get(XLINK + "to"), []):
                    yield decl.get(locs[a.get(XLINK + "from")]), r

    lines, accounts, label = {}, {}, {}
    page_of = {v["schedule"]: v["page"] for v in schedules.values()}
    for el, r in arcs(r"ref-form-location_[0-9-]+_ref\.xml$", "referenceLink", "reference", "referenceArc"):
        p = {c.tag.rsplit("}", 1)[1]: (c.text or "").strip() for c in r}
        if el is None:
            raise Refused(f"{path}: a form-location arc names an undeclared element")
        if p.get("ValueType") == "Value" and p.get("Schedule") in page_of and re.fullmatch(r"\d+", p.get("Row", "")):
            lines.setdefault(el, {}).setdefault(page_of[p["Schedule"]], set()).add(int(p["Row"]))
    for el, r in arcs(r"ref-account_[0-9-]+_ref\.xml$", "referenceLink", "reference", "referenceArc"):
        accounts.setdefault(el, []).extend((c.text or "").strip() for c in r if c.tag.endswith("}Account"))
    for el, r in arcs(r"_lab\.xml$", "labelLink", "label", "labelArc"):
        if r.get(XLINK + "role") == STANDARD:
            text = (r.text or "").strip()
            if label.get(el, text) != text:
                raise Refused(f"{path}: {el} has two standard labels")
            label[el] = text
    return lines, accounts, label, space


def classify(lits, vintages):
    out = []
    pages = ("110A", "110L", "114")
    for v, (lines, accounts, label, space) in vintages.items():
        at = {}
        for el, by_page in lines.items():
            for page, rows in by_page.items():
                for n in rows:
                    at.setdefault((page, n), set()).add(el)
        for page in pages:
            keys = sorted({n for p, n in lits if p == page} | {n for p, n in at if p == page})
            norms = {}
            for e in sorted({e for (p, _), els in at.items() if p == page for e in els if e in label}):
                norms.setdefault(norm(label[e]), []).append(e)
            for n in keys:
                lit = lits.get((page, n))
                els = sorted(at.get((page, n), ()))
                if lit is None and not els:
                    continue
                row = {"vintage": v, "page": page, "line": n, "dbf_row_num": 100 * n,
                       "dbf_literal": lit and lit["literal"], "dbf_locator": lit and {k: lit[k] for k in ("record_number", "byte_offset")},
                       "elements": els, "labels": {e: label.get(e) for e in els},
                       "ferc_accounts": {e: accounts.get(e, []) for e in els}, "flags": {}}
                if lit is None:
                    row["class"] = "no_dbf_row"
                elif not els:
                    row["class"] = "no_element"
                elif len(els) > 1:
                    row["class"] = "several_elements"
                else:
                    da, dclean = dbf_accounts(lit["literal"])
                    fa, fclean = ferc_accounts(accounts.get(els[0], []))
                    row["account_check"] = {"dbf": da, "dbf_clean": dclean, "ferc": fa, "ferc_clean": fclean,
                                            "result": ("agree" if da == fa else "conflict") if dclean and fclean else "not_compared"}
                    row["class"] = "account_conflict" if row["account_check"]["result"] == "conflict" else "supported"
                row["expected"] = els[0] if row["class"] == "supported" else "unavailable"
                row["category"] = CATEGORY[row["class"]]
                if row["class"] == "supported":
                    row["expected_qname"] = "{" + space[els[0]] + "}" + els[0]
                else:
                    row["expected_unavailable"] = UNAVAILABLE
                if row["class"] == "supported":
                    e = els[0]
                    if e not in label:
                        raise Refused(f"{v}: {e} has no standard label")
                    if norm(lit["literal"]) != norm(label[e]):
                        row["flags"]["renamed"] = {"dbf": norm(lit["literal"]), "label": norm(label[e])}
                    others = sorted(lines[e][page] - {n})
                    if others:
                        row["flags"]["shared_element"] = others
                    seen = {w: sorted(vintages[w][0].get(e, {}).get(page, ())) for w in vintages}
                    if len({tuple(x) for x in seen.values()}) > 1:
                        row["flags"]["moved_across_vintages"] = seen
                elif lit is not None and norm(lit["literal"]) in norms:
                    row["flags"]["label_match_without_authority"] = norms[norm(lit["literal"])]
                out.append(row)
    return out


def amount(value):
    if value.get("t") == "exact":
        return Fraction(int(value["v"]), 10 ** int(value["scale"]))
    return None


def agreement(rows, dbf_fixture, fixtures_dir):
    """Every supported 2022-01-01 mapping on the R1 cohort's 2020 DBF records and 2021 XBRL prior-year facts."""
    by_resp = {r["respondent"]: r for r in dbf_fixture["respondents"]}
    out = []
    for cid, (prefix, resp) in sorted(COHORT.items()):
        r = by_resp.get(resp)
        if r is None or not r["name"].casefold().startswith(prefix):
            raise Refused(f"DBF fixture respondent {resp} is not {prefix!r}")
        files = glob.glob(os.path.join(fixtures_dir, "form2-p110-p114-p313", f"2-110-114-313-{cid}-2021-*.json"))
        files = [f for f in files if not f.endswith(".capture.json")]
        if len(files) != 1:
            raise Refused(f"{len(files)} 2021 fixtures for {cid}")
        x = h.json.loads(h.slurp(files[0]))
        dims = {k: bool(c["dimensions"]) for k, c in x["contexts"].items()}
        xbrl = {}
        for f in x["facts"]:
            if f["column"] == "prior_year" and not dims[f["context"]]:
                xbrl.setdefault(f["line"], []).append(f)
        dbf = {}
        for page, recs in r["records"].items():
            for rec in recs:
                if rec["deleted"] or d.number(rec, "SPPLMNT_NU") != 0 or d.number(rec, "REPORT_PRD") != 12:
                    continue
                key = (page, d.number(rec, "ROW_NUM"))
                if key in dbf:
                    raise Refused(f"{resp}: two live period-12 records for {key}")
                dbf[key] = rec
        for row in rows:
            if row["vintage"] != "2022-01-01" or row["class"] != "supported":
                continue
            rec = dbf.get((DBF_PAGE[row["page"]], row["dbf_row_num"]))
            field = rec and rec["fields"][FIELD[row["page"]]]
            dv = None if field is None or field.get("null") else amount(field["value"])
            facts = xbrl.get(f"{row['page']}.{row['expected']}", [])
            vals = sorted({amount(f["value"]) for f in facts
                           if not f["nil"] and isinstance(f.get("value"), dict) and amount(f["value"]) is not None})
            if len(vals) > 1:
                outcome = "differ_within_xbrl"
            elif dv is not None and vals:
                outcome = "agree" if dv == vals[0] else "differ"
            else:
                outcome = "dbf_only" if dv is not None else ("xbrl_only" if vals else "neither")
            out.append({"cid": cid, "respondent": resp, "page": row["page"], "line": row["line"], "element": row["expected"],
                        "dbf": None if rec is None else {"field": FIELD[row["page"]], "raw_hex": field["raw_hex"],
                                                         "value": field["value"], "record_number": rec["record_number"]},
                        "xbrl": [{"raw_token": f["raw_token"], "nil": f["nil"], "context": f["context"], "locator": f["locator"]}
                                 for f in facts],
                        "outcome": outcome})
    return out


def main(archive_dir, out_dir):
    # Inputs always come from the repository (rule, pin, committed oracles, taxonomies); only output goes to out_dir.
    repo = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    oracles = os.path.join(repo, "data", "fixtures", "bd-285")
    rule_bytes = h.slurp(os.path.join(oracles, "selection-crosswalk-2020.toml"))
    rule = tomllib.loads(rule_bytes.decode())
    pin = tomllib.loads(h.slurp(os.path.join(oracles, "selection-form2-dbf.toml")).decode())
    path = os.path.join(archive_dir, pin["source"]["archive"])
    archive = h.slurp(path)
    md5 = hashlib.md5(archive).hexdigest()
    if md5 != pin["source"]["archive_md5"]:
        raise Refused(f"archive md5 {md5} is not the pinned {pin['source']['archive_md5']}")
    with zipfile.ZipFile(path) as z:
        blob = z.read(LITERALS)
    head, lits, other = literals(blob)
    vintages, tax = {}, []
    for rel in rule["sources"]["taxonomies"]:
        tpath = os.path.join(repo, rel)
        v = re.search(r"(\d{4}-\d{2}-\d{2})", rel).group(1)
        vintages[v] = taxonomy(tpath, rule["pages"])
        tax.append({"vintage": v, "path": rel, "sha256": hashlib.sha256(h.slurp(tpath)).hexdigest()})
    rows = classify(lits, vintages)
    dbf_path = os.path.join(oracles, "form2-dbf", "2-dbf-2020.json")
    dbf_bytes = h.slurp(dbf_path)
    checks = agreement(rows, h.json.loads(dbf_bytes), oracles)
    counts, denominators = {}, {}
    for row in rows:
        counts.setdefault(row["vintage"], {}).setdefault(row["class"], 0)
        counts[row["vintage"]][row["class"]] += 1
        denominators.setdefault(row["vintage"], {"qualified": 0, "missing": 0, "ambiguous": 0})[row["category"]] += 1
    tally = {}
    for c in checks:
        tally.setdefault(c["cid"], {}).setdefault(c["outcome"], 0)
        tally[c["cid"]][c["outcome"]] += 1
    used = sorted(glob.glob(os.path.join(oracles, "form2-p110-p114-p313", "2-110-114-313-C000*-2021-*.json")))
    used = [u for u in used if not u.endswith(".capture.json") and any(c in u for c in COHORT)]
    tool_sha = hashlib.sha256(h.slurp(os.path.abspath(__file__))).hexdigest()
    fixture = {
        "schema": "fpline.filing-handcheck-crosswalk/1",
        "oracle_id": rule["oracle_id"],
        "bead": "BD-285",
        "form": "2",
        "pages": ["110A", "110L", "114"],
        "source": {"archive": pin["source"]["archive"], "archive_md5": md5, "member": LITERALS,
                   "member_sha256": hashlib.sha256(blob).hexdigest(), "member_header": head,
                   "taxonomies": tax,
                   "committed_oracles": [{"path": os.path.relpath(p, repo), "sha256": hashlib.sha256(h.slurp(p)).hexdigest()}
                                         for p in [dbf_path] + used]},
        "row_literals_not_on_a_line": other,
        "lines": rows,
        "terms": rule["terms"],
        "agreement": checks,
        "counts": {"classes": counts, "denominators": denominators, "agreement": tally},
        "reading": {"tool": "scripts/oracle_crosswalk_2020.py", "tool_sha256": tool_sha,
                    "shared_tools": {"scripts/oracle_p700_dbf_handcheck.py": hashlib.sha256(h.slurp(SHARED)).hexdigest(),
                                     "scripts/oracle_p700_handcheck.py": hashlib.sha256(h.slurp(d.SHARED)).hexdigest()},
                    "selection_sha256": hashlib.sha256(rule_bytes).hexdigest(),
                    "method": "row literals read by descriptor displacement and by declared widths, agreeing, every value re-encoded; taxonomy linkbases read once with ElementTree"},
    }
    body = h.canonical(fixture)
    folder = os.path.join(out_dir, "form2-crosswalk")
    os.makedirs(folder, exist_ok=True)
    stem = "2-crosswalk-2020"
    h.spill(os.path.join(folder, stem + ".json"), body)
    capture = {
        "schema": "FMT-ORACLE-1",
        "oracle_id": fixture["oracle_id"],
        "version": 2,
        "supersedes": "version 1 at 48300165, before any pin or review; adds the typed unavailable outcome, QNames and denominators; no class changes",
        "bead_ref": "BD-285",
        "source": f"zenodo:{RECORD}/{pin['source']['archive']}!F2_S0_ROW_LITERALS.DBF; FERC Form 2 taxonomies "
                  + ", ".join(t["vintage"] for t in tax),
        "retrieved_at": datetime.fromtimestamp(os.stat(path).st_mtime, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "publisher_version": f"{pin['source']['archive']} md5 {md5}; taxonomy zips sha256 " + ", ".join(t["sha256"][:16] for t in tax),
        "licence": f"public record (FERC Form 2 DBF archive and XBRL taxonomies); archive public domain (Zenodo {RECORD})",
        "inputs_digest": h.b3(blob + b"".join(h.slurp(os.path.join(repo, t["path"])) for t in tax) + dbf_bytes
                              + b"".join(h.slurp(u) for u in used)),
        "outputs_digest": h.b3(body),
        "sha256": "sha256:" + hashlib.sha256(body).hexdigest(),
        "command": "python3 -I scripts/oracle_crosswalk_2020.py ARCHIVE_DIR data/fixtures/bd-285",
        "captured_by": pin["captured_by"],
        "reviewer": "",
        "review_status": "pending_independent_review",
        "cohort_ids": sorted(COHORT),
        "cfr_edition": None,
        "regulation_derived": False,
        "payload_bytes": len(body),
        "target_path": f"data/fixtures/bd-285/form2-crosswalk/{stem}.json",
    }
    h.spill(os.path.join(folder, stem + ".capture.json"), h.canonical(capture))
    print(f"{len(rows)} line entries, {len(checks)} agreement checks, {len(other)} literals off a line -> {folder} ({len(body)} bytes)")
    for v, c in counts.items():
        print(" ", v, c)
    print("  agreement:", tally)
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
