#!/usr/bin/env python3
"""BD-285 (round 6, non-total versus aggregate scope): 2020 p.114 values by utility-type column.

A lab-lane tool, outside every product closure. It applies data/fixtures/bd-285/selection-scope-2020.toml to
committed BD-285 oracles only: the 2020 Form 2 DBF fixture, the 2020 crosswalk, the R1 cohort's 2021 XBRL fixtures,
and FERC's 2022-01-01 Form 2 taxonomy. For each supported p.114 line it compares the DBF TOT_YR, GAS_YR, ELEC_YR
and OTHER_YR columns with the 2021 prior-year facts in the matching UtilityTypeAxis scope. It never reads extractor
or PUDL output.

    python3 -I scripts/oracle_scope_2020.py data/fixtures/bd-285

The only argument is the output directory. Inputs always come from the repository. b3sum must be on PATH.
"""
import glob
import hashlib
import importlib.util
import os
import sys
import tomllib
import zipfile

XWALK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "oracle_crosswalk_2020.py")
_spec = importlib.util.spec_from_file_location("oracle_crosswalk_2020", XWALK)
x = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(x)
h, d, Refused = x.h, x.d, x.Refused
DIM = "http://xbrl.org/int/dim/arcrole/"
TAXONOMY = "data/fixtures/bd-055/form2/form-2-2022-01-01.zip"
DEF = "taxonomy/form2/2022-01-01/schedules/ScheduleStatementOfIncome/sched-114_2022-01-01_def.xml"
NS = "{http://ferc.gov/form/2022-01-01/ferc}"
AXIS, DOMAIN = "UtilityTypeAxis", "UtilityTypeDomain"
# Typed encoding (BD-042 testlog kinds) of the guard's missing cell: ConstructionUnavailable::MissingCell falls to
# refusal 270 (crates/fpline-regscreen/src/ror_interval.rs:51,62). The author's reading; the reviewer checks it.
MISSING = {"guard_variant": "MissingCell", "typed": {"t": "refusal", "code": 270, "title": "FilingIncomplete"}}


def utility_types(zpath):
    """The UtilityTypeAxis default and every member its domain reaches, from the p.114 definition linkbase."""
    with zipfile.ZipFile(zpath) as z:
        names = {}
        for n in z.namelist():
            if n.endswith(".xsd"):
                for el in x.parse_xml(z.read(n), f"{zpath}!{n}").iter(x.XS + "element"):
                    if el.get("id") and el.get("name"):
                        if names.setdefault(el.get("id"), el.get("name")) != el.get("name"):
                            raise Refused(f"{zpath}: id {el.get('id')} declares two names")
        root = x.parse_xml(z.read(DEF), f"{zpath}!{DEF}")
    default, domain, reach = set(), set(), {}
    for link in root.iter(x.LINK + "definitionLink"):
        loc = {}
        for el in link.iter(x.LINK + "loc"):
            ref = el.get(x.XLINK + "href").split("#", 1)[1]
            if ref not in names:
                raise Refused(f"{DEF}: locator {ref} names no declared element")
            loc[el.get(x.XLINK + "label")] = names[ref]
        for arc in link.iter(x.LINK + "definitionArc"):
            role = arc.get(x.XLINK + "arcrole")
            src, dst = loc[arc.get(x.XLINK + "from")], loc[arc.get(x.XLINK + "to")]
            if role == DIM + "dimension-default" and src == AXIS:
                default.add(dst)
            elif role == DIM + "dimension-domain" and src == AXIS:
                domain.add(dst)
            elif role == DIM + "domain-member":
                reach.setdefault(src, set()).add(dst)
    members, todo = set(), [DOMAIN]
    while todo:
        for m in sorted(reach.get(todo.pop(), ())):
            if m not in members:
                members.add(m)
                todo.append(m)
    return sorted(default), sorted(domain), sorted(members)


def scoped(fixture, member_scope):
    """Prior-year p.114 facts by (line label, scope); other dimension sets are listed, never compared."""
    out, unscoped = {}, []
    for f in fixture["facts"]:
        if f["column"] != "prior_year" or not f["line"].startswith("114."):
            continue
        dims = fixture["contexts"][f["context"]]["dimensions"]
        scope = None
        if not dims:
            scope = "aggregate"
        elif (len(dims) == 1 and dims[0].get("dimension_qname") == NS + AXIS
              and dims[0]["member"].get("kind") == "explicit"):
            scope = member_scope.get(dims[0]["member"].get("qname"))
        if scope is None:
            unscoped.append({"line": f["line"], "context": f["context"], "dimensions": dims, "locator": f["locator"]})
            continue
        out.setdefault((f["line"], scope), []).append(f)
    return out, unscoped


def fact_values(facts):
    return sorted({x.amount(f["value"]) for f in facts
                   if not f["nil"] and isinstance(f.get("value"), dict) and x.amount(f["value"]) is not None})


def outcome(dv, vals):
    if len(vals) > 1:
        return "differ_within_xbrl"
    if dv is not None and vals:
        return "agree" if dv == vals[0] else "differ"
    return "dbf_only" if dv is not None else ("xbrl_only" if vals else "neither")


def text(q):
    return None if q is None else (str(q.numerator) if q.denominator == 1 else f"{q.numerator}/{q.denominator}")


def compare(rule, crosswalk, dbf_fixture, xbrl_by_cid):
    scopes = rule["scope"]
    member_scope = {NS + s["member"]: s["id"] for s in scopes if "member" in s}
    by_resp = {r["respondent"]: r for r in dbf_fixture["respondents"]}
    lines = [r for r in crosswalk["lines"]
             if r["page"] == "114" and r["vintage"] == "2022-01-01" and r["class"] == "supported"]
    out, unscoped_all = [], []
    for cid, member in sorted(rule["cohort"].items()):
        r = by_resp.get(member["dbf_respondent"])
        if r is None or not r["name"].casefold().startswith(member["name_prefix"]):
            raise Refused(f"DBF fixture respondent {member['dbf_respondent']} is not {member['name_prefix']!r}")
        dbf = {}
        for rec in r["records"].get("114", []):
            if rec["deleted"] or d.number(rec, "SPPLMNT_NU") != 0 or d.number(rec, "REPORT_PRD") != 12:
                continue
            if d.number(rec, "ROW_NUM") in dbf:
                raise Refused(f"{cid}: two live period-12 records for p.114 row {d.number(rec, 'ROW_NUM')}")
            dbf[d.number(rec, "ROW_NUM")] = rec
        facts, unscoped = scoped(xbrl_by_cid[cid], member_scope)
        unscoped_all += [dict(u, cid=cid) for u in unscoped]
        for row in lines:
            label = f"114.{row['expected']}"
            rec = dbf.get(row["dbf_row_num"])
            entry = {"cid": cid, "respondent": member["dbf_respondent"], "line": row["line"],
                     "element": row["expected"], "dbf_row_num": row["dbf_row_num"],
                     "dbf_record_number": None if rec is None else rec["record_number"], "scopes": {}}
            got = {}
            for s in scopes:
                field = None if rec is None else rec["fields"][s["dbf_field"]]
                dv = None if field is None or field.get("null") else x.amount(field["value"])
                fs = facts.get((label, s["id"]), [])
                vals = fact_values(fs)
                got[s["id"]] = (dv, vals)
                entry["scopes"][s["id"]] = {
                    "dbf": None if field is None else {"field": s["dbf_field"], "raw_hex": field["raw_hex"],
                                                      "value": field["value"]},
                    "xbrl": [{"raw_token": f["raw_token"], "nil": f["nil"], "context": f["context"],
                              "locator": f["locator"]} for f in fs],
                    "outcome": outcome(dv, vals)}
            parts = [got[s["id"]][0] for s in scopes if s["id"] != "aggregate"]
            total = got["aggregate"][0]
            dbf_sum = ("incomplete" if total is None or None in parts else
                       "holds" if total == sum(parts) else "fails")
            agg = got["aggregate"][1]
            present = [got[s["id"]][1] for s in scopes if s["id"] != "aggregate" and got[s["id"]][1]]
            multi = len(agg) > 1 or any(len(v) > 1 for v in present)
            xbrl_sum = ("incomplete" if multi or not agg or not present else
                        "holds" if agg[0] == sum(v[0] for v in present) else "fails")
            gas_d, gas_x = got["gas"][0], got["gas"][1]
            entry["checks"] = {
                "dbf_columns_sum": dbf_sum,
                "xbrl_members_sum": xbrl_sum,
                "substitution_visible": {
                    "dbf": None if total is None or gas_d is None else total != gas_d,
                    "xbrl": None if len(agg) != 1 or len(gas_x) != 1 else agg[0] != gas_x[0]}}
            agg_facts = facts.get((label, "aggregate"), [])
            if len(agg) == 1:
                f = next(f for f in agg_facts if not f["nil"] and x.amount(f["value"]) == agg[0])
                entry["expected"] = {"scope": "aggregate", "value": text(agg[0]), "context": f["context"],
                                     "locator": f["locator"]}
            elif not agg_facts and present:
                entry["expected"] = {"scope": "aggregate", "unavailable": MISSING,
                                     "reason": "no no-dimension fact; a member fact is never the aggregate"}
            else:
                entry["expected"] = None
                entry["expected_reason"] = (
                    "two no-dimension values" if len(agg) > 1 else
                    "the no-dimension fact is nil; the rule names no expectation" if agg_facts else
                    "no numeric prior_year fact in any scope; the rule names no expectation")
            out.append(entry)
    return out, unscoped_all


def main(out_dir):
    repo = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    oracles = os.path.join(repo, "data", "fixtures", "bd-285")
    rule_bytes = h.slurp(os.path.join(oracles, "selection-scope-2020.toml"))
    rule = tomllib.loads(rule_bytes.decode())
    pin = tomllib.loads(h.slurp(os.path.join(oracles, "selection-form2-dbf.toml")).decode())
    tpath = os.path.join(repo, TAXONOMY)
    default, domain, members = utility_types(tpath)
    wanted = sorted(s["member"] for s in rule["scope"] if "member" in s)
    if default != [DOMAIN] or domain != [DOMAIN] or members != wanted:
        raise Refused(f"{DEF}: default {default}, domain {domain}, members {members}; the rule requires {wanted}")
    paths = {"crosswalk": os.path.join(oracles, "form2-crosswalk", "2-crosswalk-2020.json"),
             "dbf": os.path.join(oracles, "form2-dbf", "2-dbf-2020.json")}
    xbrl = {}
    for cid in sorted(rule["cohort"]):
        files = [f for f in glob.glob(os.path.join(oracles, "form2-p110-p114-p313", f"2-110-114-313-{cid}-2021-*.json"))
                 if not f.endswith(".capture.json")]
        if len(files) != 1:
            raise Refused(f"{len(files)} 2021 fixtures for {cid}")
        paths[cid] = files[0]
        xbrl[cid] = h.json.loads(h.slurp(files[0]))
    raw = {k: h.slurp(p) for k, p in paths.items()}
    entries, unscoped = compare(rule, h.json.loads(raw["crosswalk"]), h.json.loads(raw["dbf"]), xbrl)
    counts = {}
    for e in entries:
        c = counts.setdefault(e["cid"], {"scopes": {}, "checks": {}, "expected": {}})
        for s, v in e["scopes"].items():
            c["scopes"].setdefault(s, {}).setdefault(v["outcome"], 0)
            c["scopes"][s][v["outcome"]] += 1
        for k in ("dbf_columns_sum", "xbrl_members_sum"):
            c["checks"].setdefault(k, {}).setdefault(e["checks"][k], 0)
            c["checks"][k][e["checks"][k]] += 1
        for src, v in e["checks"]["substitution_visible"].items():
            key = f"substitution_visible_{src}"
            c["checks"].setdefault(key, {}).setdefault(str(v).lower() if v is not None else "unknown", 0)
            c["checks"][key][str(v).lower() if v is not None else "unknown"] += 1
        kind = "none" if e["expected"] is None else ("unavailable" if "unavailable" in e["expected"] else "value")
        c["expected"][kind] = c["expected"].get(kind, 0) + 1
    fixture = {
        "schema": "fpline.filing-handcheck-scope/1",
        "oracle_id": rule["oracle_id"],
        "bead": "BD-285",
        "form": "2",
        "page": "114",
        "taxonomy": {"path": TAXONOMY, "sha256": hashlib.sha256(h.slurp(tpath)).hexdigest(), "linkbase": DEF,
                     "axis": AXIS, "default": default, "domain": domain, "members": members},
        "source": {"committed_oracles": [{"path": os.path.relpath(p, repo), "sha256": hashlib.sha256(raw[k]).hexdigest()}
                                         for k, p in sorted(paths.items())]},
        "lines": entries,
        "unscoped": unscoped,
        "expected_rule": rule["expected"],
        "counts": counts,
        "reading": {"tool": "scripts/oracle_scope_2020.py",
                    "tool_sha256": hashlib.sha256(h.slurp(os.path.abspath(__file__))).hexdigest(),
                    "shared_tools": {"scripts/oracle_crosswalk_2020.py": hashlib.sha256(h.slurp(XWALK)).hexdigest(),
                                     "scripts/oracle_p700_dbf_handcheck.py": hashlib.sha256(h.slurp(x.SHARED)).hexdigest(),
                                     "scripts/oracle_p700_handcheck.py": hashlib.sha256(h.slurp(d.SHARED)).hexdigest()},
                    "selection_sha256": hashlib.sha256(rule_bytes).hexdigest(),
                    "method": "committed fixture values compared as exact rationals; the definition linkbase read once with ElementTree"},
    }
    body = h.canonical(fixture)
    folder = os.path.join(out_dir, "form2-scope")
    os.makedirs(folder, exist_ok=True)
    stem = "2-scope-2020"
    h.spill(os.path.join(folder, stem + ".json"), body)
    dbf_capture = h.json.loads(h.slurp(os.path.join(oracles, "form2-dbf", "2-dbf-2020.capture.json")))
    capture = {
        "schema": "FMT-ORACLE-1",
        "oracle_id": fixture["oracle_id"],
        "version": 1,
        "bead_ref": "BD-285",
        "source": "committed BD-285 oracles: " + ", ".join(o["path"] for o in fixture["source"]["committed_oracles"])
                  + f"; FERC Form 2 taxonomy 2022-01-01 ({DEF})",
        "retrieved_at": dbf_capture["retrieved_at"],
        "publisher_version": dbf_capture["publisher_version"] + f"; taxonomy zip sha256 {fixture['taxonomy']['sha256'][:16]}",
        "licence": dbf_capture["licence"],
        "inputs_digest": h.b3(b"".join(raw[k] for k in sorted(raw)) + h.slurp(tpath)),
        "outputs_digest": h.b3(body),
        "sha256": "sha256:" + hashlib.sha256(body).hexdigest(),
        "command": "python3 -I scripts/oracle_scope_2020.py data/fixtures/bd-285",
        "captured_by": pin["captured_by"],
        "reviewer": "",
        "review_status": "pending_independent_review",
        "cohort_ids": sorted(rule["cohort"]),
        "cfr_edition": None,
        "regulation_derived": False,
        "payload_bytes": len(body),
        "target_path": f"data/fixtures/bd-285/form2-scope/{stem}.json",
    }
    h.spill(os.path.join(folder, stem + ".capture.json"), h.canonical(capture))
    print(f"{len(entries)} line entries, {len(unscoped)} unscoped facts -> {folder} ({len(body)} bytes)")
    for cid, c in counts.items():
        print(" ", cid, c)
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    try:
        sys.exit(main(sys.argv[1]))
    except Refused as why:
        print(f"refused: {why}", file=sys.stderr)
        sys.exit(1)
