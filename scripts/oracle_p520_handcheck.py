#!/usr/bin/env python3
"""BD-285: build the hand-checked Form 2 Page 520 oracle set from FERC's filed documents.

A lab-lane tool, outside every product closure, like oracle_p700_handcheck.py, whose
reading helpers it loads by path: the namespace and unit readers, the two readings
of each fact (xml.etree and a byte scan, which must agree), the xs:decimal reader and
the canonical JSON writer. This file adds what Page 520 needs: a context reader that
keeps every dimension member, typed members with their element and text, and the
Page 520 rule in data/fixtures/bd-285/selection-p520.toml, applied as written.

    python3 -I scripts/oracle_p520_handcheck.py ARCHIVE_DIR data/fixtures/bd-285

ARCHIVE_DIR holds ferc2-xbrl-2021.zip ... ferc2-xbrl-2025.zip. b3sum must be on PATH.
"""
import hashlib
import importlib.util
import json
import os
import re
import sys
import tomllib
import xml.etree.ElementTree as ET
import zipfile
from datetime import datetime, timezone

SHARED = os.path.join(os.path.dirname(os.path.abspath(__file__)), "oracle_p700_handcheck.py")
_spec = importlib.util.spec_from_file_location("oracle_p700_handcheck", SHARED)
h = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(h)

XBRLI, XBRLDI, LINK, XLINK = h.XBRLI, h.XBRLDI, h.LINK, h.XLINK
Refused = h.Refused
LINES = ("16", "30", "32", "34")
RECORD = "23296841"


def read_contexts(root, ns):
    """Every context with each dimension member as filed: explicit QNames resolved, typed members kept whole."""
    contexts = {}
    for ctx in root.iter("{%s}context" % XBRLI):
        ident = ctx.find("{%s}entity/{%s}identifier" % (XBRLI, XBRLI))
        dims = []
        for container, holder in (("segment", ctx.find("{%s}entity/{%s}segment" % (XBRLI, XBRLI))),
                                  ("scenario", ctx.find("{%s}scenario" % XBRLI))):
            if holder is None:
                continue
            for m in holder:
                raw_dim = m.get("dimension") or ""
                if m.tag == "{%s}explicitMember" % XBRLDI:
                    member = {"kind": "explicit", "raw": m.text or "", "qname": h.qname(m.text or "", ns)}
                elif m.tag == "{%s}typedMember" % XBRLDI:
                    children = list(m)
                    if len(children) != 1 or len(children[0]):
                        raise Refused(f"context {ctx.get('id')}: a typed member must hold one element with text only")
                    member = {"kind": "typed", "element": children[0].tag, "text": children[0].text or ""}
                else:
                    raise Refused(f"context {ctx.get('id')}: unexpected {container} child {m.tag}")
                dims.append({"container": container, "dimension": raw_dim,
                             "dimension_qname": h.qname(raw_dim, ns), "member": member})
        per = ctx.find("{%s}period" % XBRLI)
        inst = per.find("{%s}instant" % XBRLI)
        if inst is not None:
            period = {"kind": "instant", "date": inst.text.strip()}
        else:
            period = {"kind": "duration", "start": per.find("{%s}startDate" % XBRLI).text.strip(),
                      "end": per.find("{%s}endDate" % XBRLI).text.strip()}
        contexts[ctx.get("id")] = {
            "id": ctx.get("id"),
            "entity": {"scheme": ident.get("scheme"), "identifier": (ident.text or "").strip()},
            "period": period,
            "dimensions": sorted(dims, key=lambda d: (d["container"], d["dimension"], json.dumps(d["member"], sort_keys=True))),
        }
    return contexts


def read_filing(raw, wanted_locals):
    ns = h.declared_prefixes(raw)
    root = ET.fromstring(raw)
    contexts = read_contexts(root, ns)
    units = h.read_units(root, ns)
    first = h.tree_facts(root, wanted_locals)
    second = h.byte_facts(raw, ns, wanted_locals)
    keys = ("namespace", "local", "contextRef", "unitRef", "decimals", "precision", "id", "nil", "token")
    if [tuple(f[k] for k in keys) for f in first] != [tuple(f[k] for k in keys) for f in second]:
        raise Refused("the element-tree and byte readings disagree")
    for fact in first:
        if fact["contextRef"] not in contexts:
            raise Refused(f"fact refers to unknown context {fact['contextRef']}")
        if fact["unitRef"] is not None and fact["unitRef"] not in units:
            raise Refused(f"fact refers to unknown unit {fact['unitRef']}")
    cids = {c["entity"]["identifier"] for c in contexts.values() if c["entity"]["scheme"] == h.CID_SCHEME}
    if len(cids) != 1:
        raise Refused(f"expected one CID entity, found {sorted(cids)}")
    refs = sorted(s.get("{%s}href" % XLINK) for s in root.iter("{%s}schemaRef" % LINK))
    return {"cid": cids.pop(), "schema_refs": refs, "contexts": contexts, "units": units,
            "facts": [dict(f, offset=s["offset"], length=s["length"]) for f, s in zip(first, second)]}


def system_members(fact, axis):
    return [json.dumps(d["member"], sort_keys=True) for d in fact["context"]["dimensions"]
            if (d["dimension_qname"] or "").endswith("}" + axis)]


def flags(facts, axis):
    current = [f for f in facts if f["column"] == "report_year"]
    present = {f["line"] for f in current}

    def negative(f):
        value = h.number(f["raw_token"])
        return not f["nil"] and value is not None and value < 0

    def finer(f):
        parts = h.lexical(f["raw_token"])
        return not f["nil"] and bool(parts and parts[2].strip("0")) and h.integer_attr(f["decimals"]) == 0

    per_context = {}
    for f in facts:
        key = (f["concept"], f["context"]["id"])
        per_context[key] = per_context.get(key, 0) + 1
    total_and_member = any(
        any(not f["context"]["dimensions"] for f in current if f["line"] == line)
        and any(system_members(f, axis) for f in current if f["line"] == line)
        for line in LINES)
    systems = {m for f in current if f["line"] == "16" for m in system_members(f, axis)}
    return {
        "G1-negative-lauf": any(f["line"] == "32" and negative(f) for f in current),
        "G2-total-and-member": total_and_member,
        "G3-several-systems": len(systems) >= 2,
        "G4-no-lauf": "16" in present and "32" not in present,
        "G5-nil": any(f["nil"] for f in current),
        "G6-duplicate": any(n > 1 for n in per_context.values()),
        "G8-finer-than-stated": any(finer(f) for f in current),
        "control": (all(sum(1 for f in current if f["line"] == line) == 1 for line in LINES)
                    and not any(f["nil"] or f["value"] is None or negative(f) or finer(f) for f in current)),
    }


def load_archive(path, year, lines_by_local, axis):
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
            reading = read_filing(raw, set(lines_by_local))
            facts = h.shape(reading, year, lines_by_local)
            filings.append({"year": year, "member": member, "raw": raw, "meta": meta,
                            "reading": reading, "facts": facts, "flags": flags(facts, axis)})
    return filings


def select(selection, archives):
    rules = {r["id"]: r for r in selection["rule"]}
    chosen, log, taken = [], [], set()

    def take(filing, reason):
        for f, reasons in chosen:
            if f is filing:
                reasons.append(reason)
                return
        chosen.append((filing, [reason]))
        taken.add(filing["reading"]["cid"])

    r1 = rules["R1-cohort"]
    for year in r1["years"]:
        hits = [f for f in archives[year] if f["reading"]["cid"] in r1["cids"]]
        log.append({"rule": "R1-cohort", "year": year, "members": [f["member"] for f in hits]})
        for f in hits:
            take(f, "R1-cohort")

    r2 = rules["R2-controls"]
    controls = [f for f in archives[r2["year"]]
                if f["flags"]["control"] and f["reading"]["cid"] not in r1["cids"]][: r2["count"]]
    log.append({"rule": "R2-controls", "year": r2["year"], "members": [f["member"] for f in controls]})
    for f in controls:
        take(f, "R2-controls")

    r3 = rules["R3-hazards"]
    for hazard in r3["hazards"]:
        hid = hazard["id"]
        found = None
        for year in r3["years"]:
            for f in archives[year]:
                if f["reading"]["cid"] in taken:
                    continue
                hit = f["meta"]["vintage"]["of"] > 1 if hid == "G7-resubmitted" else f["flags"][hid]
                if hit:
                    found = f
                    break
            if found:
                break
        if found is None:
            log.append({"rule": hid, "members": [], "note": "no filing in the five archives has this property"})
            continue
        group = [found]
        if hid == "G7-resubmitted":
            group = [f for f in archives[found["year"]] if f["meta"]["feed_key"] == found["meta"]["feed_key"]]
        log.append({"rule": hid, "year": found["year"], "members": [f["member"] for f in group]})
        for f in group:
            take(f, hid)
    return chosen, log


def main(archive_dir, out_dir):
    selection_bytes = h.slurp(os.path.join(out_dir, "selection-p520.toml"))
    selection = tomllib.loads(selection_bytes.decode())
    lines_by_local = {c["local"]: c["line"] for c in selection["page"]["concepts"]}
    axis = selection["page"]["system_axis"]
    tool_sha = hashlib.sha256(h.slurp(os.path.abspath(__file__))).hexdigest()
    shared_sha = hashlib.sha256(h.slurp(SHARED)).hexdigest()
    archives, sources = {}, {}
    for name in selection["source"]["archives"]:
        year = int(re.search(r"(\d{4})", name).group(1))
        path = os.path.join(archive_dir, name)
        blob = h.slurp(path)
        sources[year] = {"archive": name, "md5": hashlib.md5(blob).hexdigest(), "sha256": hashlib.sha256(blob).hexdigest(),
                         "retrieved_at": datetime.fromtimestamp(os.stat(path).st_mtime, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}
        archives[year] = load_archive(path, year, lines_by_local, axis)
    chosen, log = select(selection, archives)
    fixtures_dir = os.path.join(out_dir, "form2-p520")
    os.makedirs(fixtures_dir, exist_ok=True)
    manifest = []
    for filing, reasons in chosen:
        cid, year, meta = filing["reading"]["cid"], filing["year"], filing["meta"]
        doc = meta["ecollection_document_id"]
        stem = f"2-520-{cid}-{year}-{doc}"
        oracle_id = f"filing-handcheck/{stem}"
        report_lines = {f["line"] for f in filing["facts"] if f["column"] == "report_year"}
        contexts, facts = h.tabulate(filing["facts"])
        fixture = {
            "schema": "fpline.filing-handcheck/2",
            "oracle_id": oracle_id,
            "bead": "BD-285",
            "selected_by": reasons,
            "cid": cid,
            "company": meta["company"],
            "form": "2",
            "page": "520",
            "report_year": year,
            "filing_id": doc,
            "vintage": meta["vintage"],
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
            "report_year_lines_absent": [c["line"] for c in selection["page"]["concepts"] if c["line"] not in report_lines],
            "reading": {
                "tool": "scripts/oracle_p520_handcheck.py",
                "tool_sha256": tool_sha,
                "shared_tool": "scripts/oracle_p700_handcheck.py",
                "shared_tool_sha256": shared_sha,
                "selection_sha256": hashlib.sha256(selection_bytes).hexdigest(),
                "method": "two readings of the filed bytes, xml.etree and a byte scan, agreed on every fact",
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
            "command": "python3 -I scripts/oracle_p520_handcheck.py ARCHIVE_DIR data/fixtures/bd-285",
            "captured_by": selection["captured_by"],
            "reviewer": "",
            "review_status": "pending_independent_review",
            "cohort_ids": [cid],
            "cfr_edition": None,
            "regulation_derived": False,
            "payload_bytes": len(body),
            "target_path": f"data/fixtures/bd-285/form2-p520/{stem}.json",
        }
        h.spill(os.path.join(fixtures_dir, stem + ".capture.json"), h.canonical(capture))
        manifest.append({"oracle_id": oracle_id, "fixture": f"form2-p520/{stem}.json",
                         "outputs_digest": capture["outputs_digest"], "selected_by": reasons})
    index = {"schema": "fpline.filing-handcheck-manifest/1", "bead": "BD-285",
             "selection_sha256": hashlib.sha256(selection_bytes).hexdigest(),
             "tool_sha256": tool_sha, "shared_tool_sha256": shared_sha,
             "archives": [sources[y] for y in sorted(sources)],
             "rule_log": log, "oracles": sorted(manifest, key=lambda m: m["oracle_id"])}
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
