#!/usr/bin/env python3
"""BD-285: build the hand-checked Form 2 pp.110, 114 and 313 oracle set from FERC's filed documents.

A lab-lane tool, outside every product closure. It loads oracle_p508_p518_handcheck.py by path
for its filing reader (two readings of every fact that must agree, contexts with typed members
kept whole and located in the bytes, XML character references resolved before comparing), and
through it the Page 700 helpers (exact decimals, columns, restatement check, canonical JSON).
This file adds the rule in data/fixtures/bd-285/selection-p110-p114-p313.toml: a fact counts for
its page only in a context whose dimensions are that page's own axes, and the page's hazards.

    python3 -I scripts/oracle_p110_p114_p313_handcheck.py ARCHIVE_DIR data/fixtures/bd-285

ARCHIVE_DIR holds ferc2-xbrl-2021.zip ... ferc2-xbrl-2025.zip. b3sum must be on PATH.
"""
import hashlib
import importlib.util
import json
import os
import re
import sys
import tomllib
import zipfile
from datetime import datetime, timezone

SHARED = os.path.join(os.path.dirname(os.path.abspath(__file__)), "oracle_p508_p518_handcheck.py")
_spec = importlib.util.spec_from_file_location("oracle_p508_p518_handcheck", SHARED)
r = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(r)
h = r.h

Refused = h.Refused
RECORD = "23296841"
SPACE = h.XML_SPACE


def axis_local(dim):
    name = dim["dimension_qname"] or dim["dimension"]
    return name.rsplit("}", 1)[-1].rsplit(":", 1)[-1]


def on_page(fact, axes):
    allowed = axes[fact["line"].split(".", 1)[0]]
    return all(axis_local(d) in allowed for d in fact["context"]["dimensions"])


def finer(fact):
    """A nonzero digit in a place finer than the decimals attribute states."""
    if fact["nil"] or fact["kind"] != "decimal":
        return False
    d = h.integer_attr(fact["decimals"])
    parts = h.lexical(fact["raw_token"])
    if d is None or parts is None:
        return False
    _, whole, frac = parts
    if d >= 0:
        return bool(frac[d:].strip("0"))
    return bool(frac.strip("0")) or bool(whole[d:].strip("0"))


def flags(facts, year, required):
    def part(f):
        return f["line"].split(".", 1)[0]

    def plain(f):
        return not f["context"]["dimensions"]

    def value(f):
        return None if f["nil"] else h.number(f["raw_token"])

    current = [f for f in facts if f["column"] == "report_year"]
    seen = {}
    for f in facts:
        seen[(f["concept"], f["context"]["id"])] = seen.get((f["concept"], f["context"]["id"]), 0) + 1

    def one(label):
        hits = [f for f in current if f["line"] == label and plain(f)]
        return hits[0] if len(hits) == 1 else None

    assets, liabilities = one("110A.AssetsAndOtherDebits"), one("110L.LiabilitiesAndOtherCredits")
    balance = (assets is not None and liabilities is not None
               and value(assets) is not None and value(liabilities) is not None)
    depreciation = [f for f in current if plain(f)
                    and f["line"] == "110A.AccumulatedProvisionForDepreciationAmortizationAndDepletionOfPlantUtility"]

    def total_row(f):
        for d in f["context"]["dimensions"]:
            m = d["member"]
            if m["kind"] == "typed" and re.match(r"total\b", m["text"].strip(SPACE), re.I):
                return True
        return False

    p313 = [f for f in facts if part(f) == "313"]
    out = {
        "B1-nil": any(f["nil"] for f in facts),
        "B2-duplicate": any(n > 1 for n in seen.values()),
        "B3-finer-than-stated": any(finer(f) for f in facts),
        "B6-out-of-balance": balance and value(assets) != value(liabilities),
        "B7-negative-accumulated-depreciation": any(value(f) is not None and value(f) < 0 for f in depreciation),
        "B8-utility-type-columns": any(part(f) == "114" and f["context"]["dimensions"] for f in facts),
        "B9-quarter-column": any(part(f) == "114" and f["context"]["period"] == {
            "kind": "duration", "start": f"{year}-10-01", "end": f"{year}-12-31"} for f in facts),
        "B10-p313-total-row": any(total_row(f) for f in p313),
        "B11-p313-absent": (any(part(f) in ("110A", "110L") for f in current)
                            and any(part(f) == "114" for f in current) and not p313),
    }
    out["control"] = (all(one(label) is not None and value(one(label)) is not None for label in required)
                      and any(part(f) == "313" for f in current)
                      and not any(out[k] for k in ("B1-nil", "B2-duplicate", "B3-finer-than-stated",
                                                   "B6-out-of-balance", "B8-utility-type-columns")))
    return out


def load_archive(path, year, selection):
    page = selection["page"]
    lines_by_local = {c["local"]: c["label"] for c in page["concepts"]}
    kinds = {c["label"]: c["kind"] for c in page["concepts"]}
    required = selection_rule(selection, "R2-controls")["required"]
    with zipfile.ZipFile(path) as z:
        feed = json.loads(z.read("rssfeed"))
        by_member = {}
        for company, entries in feed.items():
            ordered = sorted(entries, key=lambda e: e["rss_metadata"]["published_parsed"])
            for i, e in enumerate(ordered, 1):
                url = e["rss_metadata"]["download_url"]
                doc = re.search(r"/DownloadDocument/(\d+)/", url)
                by_member[e["filename"]] = {
                    "company": e["rss_metadata"]["title"], "feed_key": company,
                    "ecollection_document_id": doc.group(1) if doc else None,
                    "ecollection_url": url, "publication_time": e["rss_metadata"]["published_parsed"],
                    "ferc_form": e["rss_metadata"]["ferc_formname"],
                    "ferc_year": e["rss_metadata"]["ferc_year"], "ferc_period": e["rss_metadata"]["ferc_period"],
                    "vintage": {"index": i, "of": len(ordered)},
                }
        filings = []
        for member in sorted(n for n in z.namelist() if n.endswith(".xbrl")):
            raw = z.read(member)
            meta = by_member.get(member)
            if meta is None:
                raise Refused(f"{member} is not in the rssfeed")
            if meta["ferc_year"] != year or meta["ferc_period"] != "Q4" or meta["ferc_form"] != "FercForm.FORM_2":
                continue
            try:
                reading = r.read_filing(raw, set(lines_by_local))
            except Refused as why:
                raise Refused(f"{member}: {why}") from None
            facts = []
            for fact, source in zip(h.shape(reading, year, lines_by_local), reading["facts"]):
                if "filed_spelling" in source:
                    fact["filed_spelling"] = source["filed_spelling"]
                fact["kind"] = kinds[fact["line"]]
                if fact["kind"] == "string" and not fact["nil"]:
                    fact["value"] = {"t": "str", "v": fact["raw_token"]}
                if on_page(fact, page["axes"]):
                    facts.append(fact)
            filings.append({"year": year, "member": member, "raw": raw, "meta": meta,
                            "reading": reading, "facts": facts, "flags": flags(facts, year, required)})
    return filings


def selection_rule(selection, rule_id):
    return next(x for x in selection["rule"] if x["id"] == rule_id)


def select(selection, archives):
    chosen, log, taken = [], [], set()

    def take(filing, reason):
        for f, reasons in chosen:
            if f is filing:
                reasons.append(reason)
                return
        chosen.append((filing, [reason]))
        taken.add(filing["reading"]["cid"])

    r1 = selection_rule(selection, "R1-cohort")
    for year in r1["years"]:
        hits = [f for f in archives[year] if f["reading"]["cid"] in r1["cids"]]
        log.append({"rule": "R1-cohort", "year": year, "members": [f["member"] for f in hits]})
        for f in hits:
            take(f, "R1-cohort")
    r2 = selection_rule(selection, "R2-controls")
    controls = [f for f in archives[r2["year"]]
                if f["flags"]["control"] and f["reading"]["cid"] not in r1["cids"]][: r2["count"]]
    log.append({"rule": "R2-controls", "year": r2["year"], "members": [f["member"] for f in controls]})
    for f in controls:
        take(f, "R2-controls")
    r3 = selection_rule(selection, "R3-hazards")
    for hazard in r3["hazards"]:
        hid = hazard["id"]
        found = None
        for year in r3["years"]:
            for f in archives[year]:
                if f["reading"]["cid"] in taken:
                    continue
                if hid == "B4-resubmitted":
                    hit = f["meta"]["vintage"]["of"] > 1
                elif hid == "B5-restated-prior-year":
                    hit = h.restated(f, archives) is not None
                else:
                    hit = f["flags"][hid]
                if hit:
                    found = f
                    break
            if found:
                break
        if found is None:
            log.append({"rule": hid, "members": [], "note": "no filing in the five archives has this property"})
            continue
        group = [found]
        if hid == "B4-resubmitted":
            group = [f for f in archives[found["year"]] if f["meta"]["feed_key"] == found["meta"]["feed_key"]]
        if hid == "B5-restated-prior-year":
            group = [found, h.restated(found, archives)]
        log.append({"rule": hid, "year": found["year"], "members": [f["member"] for f in group]})
        for f in group:
            take(f, hid)
    return chosen, log


def counts(archives):
    """How many filings each hazard flag holds per year: context for the reviewer, not a selection input."""
    out = {}
    for year, filings in sorted(archives.items()):
        tally = {}
        for f in filings:
            for key, value in f["flags"].items():
                tally[key] = tally.get(key, 0) + bool(value)
            tally["B4-resubmitted"] = tally.get("B4-resubmitted", 0) + (f["meta"]["vintage"]["of"] > 1)
        out[str(year)] = dict(sorted(tally.items()), filings=len(filings))
    return out


def main(archive_dir, out_dir):
    selection_bytes = h.slurp(os.path.join(out_dir, "selection-p110-p114-p313.toml"))
    selection = tomllib.loads(selection_bytes.decode())
    tool_sha = hashlib.sha256(h.slurp(os.path.abspath(__file__))).hexdigest()
    shared_sha = hashlib.sha256(h.slurp(SHARED)).hexdigest()
    base_sha = hashlib.sha256(h.slurp(r.SHARED)).hexdigest()
    archives, sources = {}, {}
    for name in selection["source"]["archives"]:
        year = int(re.search(r"(\d{4})", name).group(1))
        path = os.path.join(archive_dir, name)
        blob = h.slurp(path)
        sources[year] = {"archive": name, "md5": hashlib.md5(blob).hexdigest(), "sha256": hashlib.sha256(blob).hexdigest(),
                         "retrieved_at": datetime.fromtimestamp(os.stat(path).st_mtime, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}
        archives[year] = load_archive(path, year, selection)
    chosen, log = select(selection, archives)
    fixtures_dir = os.path.join(out_dir, "form2-p110-p114-p313")
    os.makedirs(fixtures_dir, exist_ok=True)
    labels = [c["label"] for c in selection["page"]["concepts"]]
    manifest = []
    for filing, reasons in chosen:
        cid, year, meta = filing["reading"]["cid"], filing["year"], filing["meta"]
        doc = meta["ecollection_document_id"]
        stem = f"2-110-114-313-{cid}-{year}-{doc}"
        oracle_id = f"filing-handcheck/{stem}"
        report = {f["line"] for f in filing["facts"] if f["column"] == "report_year"}
        contexts, facts = h.tabulate(filing["facts"])
        fixture = {
            "schema": "fpline.filing-handcheck/2",
            "oracle_id": oracle_id,
            "bead": "BD-285",
            "selected_by": reasons,
            "cid": cid,
            "company": meta["company"],
            "form": "2",
            "page": "110+114+313",
            "report_year": year,
            "filing_id": doc,
            "vintage": meta["vintage"],
            "flags": {k: v for k, v in filing["flags"].items() if v},
            "source": {
                "archive": sources[year]["archive"],
                "archive_md5": sources[year]["md5"],
                "member": filing["member"],
                "filed_sha256": hashlib.sha256(filing["raw"]).hexdigest(),
                "filed_bytes": len(filing["raw"]),
                "ecollection_document_id": doc,
                "ecollection_url": meta["ecollection_url"],
                "publication_time": meta["publication_time"],
                "vintage": meta["vintage"],
                "schema_refs": filing["reading"]["schema_refs"],
            },
            "contexts": contexts,
            "facts": facts,
            "report_year_elements_absent": [label for label in labels if label not in report],
            "reading": {
                "tool": "scripts/oracle_p110_p114_p313_handcheck.py",
                "tool_sha256": tool_sha,
                "shared_tools": {"scripts/oracle_p508_p518_handcheck.py": shared_sha,
                                 "scripts/oracle_p700_handcheck.py": base_sha},
                "selection_sha256": hashlib.sha256(selection_bytes).hexdigest(),
                "method": "two readings of the filed bytes, xml.etree and a byte scan, agreed on every fact; each context also located in the bytes; a fact kept only in a context whose dimensions are its page's own axes",
            },
        }
        body = h.canonical(fixture)
        h.spill(os.path.join(fixtures_dir, stem + ".json"), body)
        capture = {
            "schema": "FMT-ORACLE-1",
            "oracle_id": oracle_id,
            "version": 1,
            "bead_ref": "BD-285",
            "source": f"ecollection:{doc} via zenodo:{RECORD}/{sources[year]['archive']}!{filing['member']}",
            "retrieved_at": sources[year]["retrieved_at"],
            "publisher_version": f"{sources[year]['archive']} md5 {sources[year]['md5']}",
            "licence": f"public record (FERC eCollection filing); archive public domain (Zenodo {RECORD})",
            "inputs_digest": h.b3(filing["raw"]),
            "outputs_digest": h.b3(body),
            "sha256": "sha256:" + hashlib.sha256(body).hexdigest(),
            "command": "python3 -I scripts/oracle_p110_p114_p313_handcheck.py ARCHIVE_DIR data/fixtures/bd-285",
            "captured_by": selection["captured_by"],
            "reviewer": "",
            "review_status": "pending_independent_review",
            "cohort_ids": [cid],
            "cfr_edition": None,
            "regulation_derived": False,
            "payload_bytes": len(body),
            "target_path": f"data/fixtures/bd-285/form2-p110-p114-p313/{stem}.json",
        }
        h.spill(os.path.join(fixtures_dir, stem + ".capture.json"), h.canonical(capture))
        manifest.append({"oracle_id": oracle_id, "fixture": f"form2-p110-p114-p313/{stem}.json",
                         "outputs_digest": capture["outputs_digest"], "selected_by": reasons})
    index = {"schema": "fpline.filing-handcheck-manifest/1", "bead": "BD-285",
             "selection_sha256": hashlib.sha256(selection_bytes).hexdigest(),
             "tool_sha256": tool_sha,
             "shared_tools": {"scripts/oracle_p508_p518_handcheck.py": shared_sha,
                              "scripts/oracle_p700_handcheck.py": base_sha},
             "archives": [sources[y] for y in sorted(sources)],
             "rule_log": log, "hazard_counts": counts(archives),
             "oracles": sorted(manifest, key=lambda m: m["oracle_id"])}
    h.spill(os.path.join(fixtures_dir, "manifest.json"), h.canonical(index))
    print(f"{len(manifest)} oracles written to {fixtures_dir}")
    for entry in log:
        print(" ", entry)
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
