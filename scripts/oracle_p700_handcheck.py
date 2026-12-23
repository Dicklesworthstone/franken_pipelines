#!/usr/bin/env python3
"""BD-285: build the hand-checked Form 6 Page 700 oracle set from FERC's filed documents.

A lab-lane tool, outside every product closure. It uses the Python standard library
only, and nothing from this repository's crates or from PUDL's tables. It reads the
filed XBRL instances inside Catalyst Cooperative's raw archives (Zenodo record
21965243), applies data/fixtures/bd-285/selection.toml as written, and writes one
fixture and one FMT-ORACLE-1 capture record per selected filing.

Every fact is read twice: once by xml.etree and once by a scan of the filed bytes.
The two readings must agree on every element, context, unit, decimals, nil state and
token, or the filing is refused and nothing is written.

    python3 -I scripts/oracle_p700_handcheck.py ARCHIVE_DIR data/fixtures/bd-285

ARCHIVE_DIR holds ferc6-xbrl-2021.zip ... ferc6-xbrl-2025.zip. b3sum must be on PATH
(the capture records carry BLAKE3 digests, which the standard library lacks).
"""
import hashlib
import json
import os
import re
import subprocess
import sys
import tomllib
import xml.etree.ElementTree as ET
from decimal import Decimal
import zipfile
from datetime import datetime, timezone

XBRLI = "http://www.xbrl.org/2003/instance"
XBRLDI = "http://xbrl.org/2006/xbrldi"
XSI = "http://www.w3.org/2001/XMLSchema-instance"
LINK = "http://www.xbrl.org/2003/linkbase"
XLINK = "http://www.w3.org/1999/xlink"
CID_SCHEME = "http://www.ferc.gov/CID"
COS_LINES = ("1", "2", "3", "4", "7c", "8", "9")
NUMBER = re.compile(r"^([+-]?)([0-9]*)(?:\.([0-9]*))?$")
XML_SPACE = " \t\r\n"
USD = "{http://www.xbrl.org/2003/iso4217}USD"


class Refused(Exception):
    pass


def b3(data):
    out = subprocess.run(["b3sum", "--no-names", "-"], input=data, capture_output=True, check=True, timeout=120)
    return "blake3:" + out.stdout.decode().strip()


def slurp(path):
    with open(path, "rb") as handle:
        return handle.read()


def spill(path, data):
    with open(path, "wb") as handle:
        handle.write(data)


def tabulate(facts):
    """Each context once, by id, and the facts in byte order naming their context by id."""
    contexts, out = {}, []
    for fact in sorted(facts, key=lambda f: f["locator"]["byte_offset"]):
        ctx = fact["context"]
        if contexts.setdefault(ctx["id"], ctx) != ctx:
            raise Refused(f"context {ctx['id']} was read two ways")
        out.append(dict(fact, context=ctx["id"]))
    return dict(sorted(contexts.items())), out


def canonical(obj):
    return (json.dumps(obj, indent=1, sort_keys=True, ensure_ascii=True) + "\n").encode()


# ---------- reading one filed document ----------

CONFLICT = object()


def declared_prefixes(raw):
    """Every xmlns declaration in the document, by prefix.

    FERC filings declare them on the root. A prefix bound to two different names
    anywhere in the document is marked as a conflict and never resolved.
    """
    out = {}
    for m in re.finditer(rb'xmlns(?::([A-Za-z_][\w.\-]*))?\s*=\s*(?:"([^"]*)"|\'([^\']*)\')', raw):
        prefix = (m.group(1) or b"").decode()
        uri = (m.group(2) if m.group(2) is not None else m.group(3)).decode()
        if out.get(prefix, uri) != uri:
            out[prefix] = CONFLICT
        else:
            out.setdefault(prefix, uri)
    return out


def qname(text, ns):
    """A prefixed name in Clark notation, or None when its prefix cannot be resolved."""
    text = text.strip()
    prefix, local = text.split(":", 1) if ":" in text else ("", text)
    uri = ns.get(prefix)
    if uri is None and prefix == "":
        return "{}%s" % local  # no default namespace declared: the name has none
    if uri is None or uri is CONFLICT:
        return None
    return "{%s}%s" % (uri, local)


def read_contexts(root):
    contexts = {}
    for ctx in root.iter("{%s}context" % XBRLI):
        ident = ctx.find("{%s}entity/{%s}identifier" % (XBRLI, XBRLI))
        dims = []
        for holder in (ctx.find("{%s}entity" % XBRLI), ctx.find("{%s}scenario" % XBRLI)):
            if holder is None:
                continue
            for m in holder.iter():
                if m.tag in ("{%s}explicitMember" % XBRLDI, "{%s}typedMember" % XBRLDI):
                    dims.append({"dimension": m.get("dimension"), "member": (m.text or "").strip()})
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
            "dimensions": sorted(dims, key=lambda d: (d["dimension"], d["member"])),
        }
    return contexts


def read_units(root, ns):
    units = {}
    for u in root.iter("{%s}unit" % XBRLI):
        div = u.find("{%s}divide" % XBRLI)
        if div is not None:
            units[u.get("id")] = {
                "numerator": [qname(m.text or "", ns) for m in div.find("{%s}unitNumerator" % XBRLI).iter("{%s}measure" % XBRLI)],
                "denominator": [qname(m.text or "", ns) for m in div.find("{%s}unitDenominator" % XBRLI).iter("{%s}measure" % XBRLI)],
            }
        else:
            units[u.get("id")] = {"measures": [qname(m.text or "", ns) for m in u.findall("{%s}measure" % XBRLI)]}
    return units


def tree_facts(root, wanted):
    """First reading: element tree, top-level facts in document order."""
    out = []
    for el in root:
        if not isinstance(el.tag, str) or not el.tag.startswith("{"):
            continue
        ns_uri, local = el.tag[1:].split("}", 1)
        if local not in wanted:
            continue
        out.append({
            "namespace": ns_uri, "local": local,
            "contextRef": el.get("contextRef"), "unitRef": el.get("unitRef"),
            "decimals": el.get("decimals"), "precision": el.get("precision"),
            "id": el.get("id"), "nil": (el.get("{%s}nil" % XSI) or "").strip() in ("true", "1"),
            "token": el.text or "",
        })
    return out


ATTR = re.compile(rb'([A-Za-z_][\w.\-]*(?::[A-Za-z_][\w.\-]*)?)\s*=\s*(?:"([^"]*)"|\'([^\']*)\')')


def byte_facts(raw, ns, wanted):
    """Second reading: a scan of the filed bytes, with each fact's byte offset."""
    names = b"|".join(re.escape(w.encode()) for w in sorted(wanted))
    pattern = re.compile(rb"<([A-Za-z_][\w.\-]*):(" + names + rb")(\s[^>]*?)?(/>|>(.*?)</\1:\2\s*>)", re.S)
    out = []
    for m in pattern.finditer(raw):
        prefix, local = m.group(1).decode(), m.group(2).decode()
        attrs = {k.decode(): (dq if dq or not sq else sq).decode() for k, dq, sq in ATTR.findall(m.group(3) or b"")}
        xsi_prefixes = [p for p, uri in ns.items() if uri == XSI and p]
        nil = any((attrs.get(f"{p}:nil") or "").strip() in ("true", "1") for p in xsi_prefixes)
        out.append({
            "namespace": ns.get(prefix), "local": local,
            "contextRef": attrs.get("contextRef"), "unitRef": attrs.get("unitRef"),
            "decimals": attrs.get("decimals"), "precision": attrs.get("precision"),
            "id": attrs.get("id"), "nil": nil,
            "token": (m.group(5) or b"").decode(),
            "offset": m.start(), "length": m.end() - m.start(),
        })
    return out


def read_filing(raw, wanted_locals):
    ns = declared_prefixes(raw)
    root = ET.fromstring(raw)
    contexts = read_contexts(root)
    units = read_units(root, ns)
    first = tree_facts(root, wanted_locals)
    second = byte_facts(raw, ns, wanted_locals)
    keys = ("namespace", "local", "contextRef", "unitRef", "decimals", "precision", "id", "nil", "token")
    if [tuple(f[k] for k in keys) for f in first] != [tuple(f[k] for k in keys) for f in second]:
        raise Refused("the element-tree and byte readings disagree")
    for fact in first:
        if fact["contextRef"] not in contexts:
            raise Refused(f"fact refers to unknown context {fact['contextRef']}")
        if fact["unitRef"] is not None and fact["unitRef"] not in units:
            raise Refused(f"fact refers to unknown unit {fact['unitRef']}")
    cids = {c["entity"]["identifier"] for c in contexts.values() if c["entity"]["scheme"] == CID_SCHEME}
    if len(cids) != 1:
        raise Refused(f"expected one CID entity, found {sorted(cids)}")
    refs = sorted(s.get("{%s}href" % XLINK) for s in root.iter("{%s}schemaRef" % LINK))
    return {"cid": cids.pop(), "schema_refs": refs, "contexts": contexts, "units": units,
            "facts": [dict(f, offset=s["offset"], length=s["length"]) for f, s in zip(first, second)]}


# ---------- classifying facts ----------

def column(period, year):
    if period["kind"] == "instant":
        date = period["date"]
        return {f"{year}-12-31": "report_year", f"{year - 1}-12-31": "prior_year"}.get(date, "other")
    span = (period["start"], period["end"])
    if span == (f"{year}-01-01", f"{year}-12-31"):
        return "report_year"
    if span == (f"{year - 1}-01-01", f"{year - 1}-12-31"):
        return "prior_year"
    return "other"


def lexical(token):
    """An xs:decimal token after whitespace collapse: (negative, whole digits, fraction digits), or None."""
    m = NUMBER.match(token.strip(XML_SPACE))
    if not m or not (m.group(2) or m.group(3)):
        return None
    return m.group(1) == "-", m.group(2), m.group(3) or ""


def number(token):
    parts = lexical(token)
    if parts is None:
        return None
    negative, whole, frac = parts
    return Decimal(("-" if negative else "") + (whole or "0") + "." + (frac or "0"))


def integer_attr(text):
    text = (text or "").strip(XML_SPACE)
    return int(text) if re.fullmatch(r"[+-]?[0-9]+", text) else None


def typed(token, unit):
    """The filed token as a BD-042 exact value: every digit, scale = digits after the point."""
    parts = lexical(token)
    if parts is None:
        return None
    negative, whole, frac = parts
    mantissa = int(whole + frac or "0")
    measures = unit.get("measures") or []
    if not measures or None in measures:
        basis = "unresolved" if measures else json.dumps(unit, sort_keys=True)
    else:
        basis = " ".join(measures)
    return {"t": "exact", "v": str(-mantissa if negative else mantissa), "scale": len(frac),
            "kind": "money" if measures == [USD] else "quantity", "basis": basis}


def shape(reading, year, lines_by_local):
    """The facts this oracle records, with their columns, and simple hazard flags."""
    facts = []
    for f in reading["facts"]:
        ctx = reading["contexts"][f["contextRef"]]
        unit = reading["units"].get(f["unitRef"]) if f["unitRef"] else None
        token = f["token"]
        facts.append({
            "line": lines_by_local[f["local"]],
            "concept": "{%s}%s" % (f["namespace"], f["local"]),
            "column": column(ctx["period"], year),
            "context": ctx,
            "unit": {"id": f["unitRef"], **(unit or {})} if f["unitRef"] else None,
            "decimals": f["decimals"],
            "precision": f["precision"],
            "nil": f["nil"],
            "raw_token": token,
            "value": None if f["nil"] else typed(token, unit or {}),
            "locator": {"element_id": f["id"], "byte_offset": f["offset"], "byte_length": f["length"]},
        })
    return facts


def flags(facts):
    current = [f for f in facts if f["column"] == "report_year" and not f["context"]["dimensions"]]
    cos = [f for f in current if f["line"] in COS_LINES]
    seen = {}
    for f in cos:
        seen.setdefault((f["concept"], f["context"]["id"]), []).append(f)
    present = {f["line"] for f in current}
    def finer(f):
        parts = lexical(f["raw_token"])
        return bool(parts and parts[2].strip("0")) and integer_attr(f["decimals"]) == 0

    def negative(f):
        value = number(f["raw_token"])
        return value is not None and value < 0
    return {
        "H1-blank-line": "8" not in present,
        "H2-nil": any(f["nil"] for f in cos),
        "H3-finer-than-stated": any(not f["nil"] and finer(f) for f in cos),
        "H4-negative": any(f["line"] == "7c" and not f["nil"] and negative(f) for f in current),
        "H5-duplicate": any(len(v) > 1 for v in seen.values()),
        "control": (all(sum(1 for f in cos if f["line"] == l) == 1 for l in COS_LINES)
                    and not any(f["nil"] or f["value"] is None or negative(f) or finer(f) for f in cos)),
    }


def amounts(facts, col):
    out = {}
    for f in facts:
        if f["column"] == col and not f["nil"] and not f["context"]["dimensions"]:
            out.setdefault(f["line"], set()).add(number(f["raw_token"]))
    return out


# ---------- the archives ----------

def load_archive(path, year, lines_by_local):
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
                    "ferc_year": e["rss_metadata"]["ferc_year"], "ferc_period": e["rss_metadata"]["ferc_period"],
                    "vintage": {"index": i, "of": len(ordered)}, "taxonomy_url": e.get("taxonomy_url"),
                }
        filings = []
        for member in sorted(n for n in z.namelist() if n.endswith(".xbrl")):
            raw = z.read(member)
            meta = by_member.get(member)
            if meta is None:
                raise Refused(f"{member} is not in the rssfeed")
            if meta["ferc_year"] != year or meta["ferc_period"] != "Q4":
                continue
            reading = read_filing(raw, set(lines_by_local))
            facts = shape(reading, year, lines_by_local)
            filings.append({"year": year, "member": member, "raw": raw, "meta": meta,
                            "reading": reading, "facts": facts, "flags": flags(facts)})
    return filings


def select(selection, archives):
    rules = {r["id"]: r for r in selection["rule"]}
    chosen = []          # (filing, [reasons])
    log = []
    taken = set()

    def take(filing, reason):
        for f, reasons in chosen:
            if f is filing:
                reasons.append(reason)
                return
        chosen.append((filing, [reason]))
        taken.add(filing["reading"]["cid"])

    r1 = rules["R1-keystone"]
    for year in r1["years"]:
        hits = [f for f in archives[year] if f["reading"]["cid"] == r1["cid"]]
        log.append({"rule": "R1-keystone", "year": year, "members": [f["member"] for f in hits]})
        for f in hits:
            take(f, "R1-keystone")

    r2 = rules["R2-controls"]
    controls = [f for f in archives[r2["year"]] if f["flags"]["control"] and f["reading"]["cid"] != r1["cid"]][: r2["count"]]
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
                if hid == "H6-resubmitted":
                    hit = f["meta"]["vintage"]["of"] > 1
                elif hid == "H7-restated-prior-year":
                    hit = restated(f, archives) is not None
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
        if hid == "H6-resubmitted":
            group = [f for f in archives[found["year"]] if f["meta"]["feed_key"] == found["meta"]["feed_key"]]
        if hid == "H7-restated-prior-year":
            group = [found, restated(found, archives)]
        entry = {"rule": hid, "year": found["year"], "members": [f["member"] for f in group]}
        if hid == "H7-restated-prior-year":
            entry["note"] = ("compared by value with the latest vintage of the company's own filing "
                             "for the prior year published before this one")
        log.append(entry)
        for f in group:
            take(f, hid)
    return chosen, log


def restated(filing, archives):
    """The company's own filing for the prior year whose column differs, or None."""
    year = filing["year"]
    if year - 1 not in archives:
        return None
    prior = amounts(filing["facts"], "prior_year")
    if not prior:
        return None
    published = filing["meta"]["publication_time"]
    own = [f for f in archives[year - 1]
           if f["reading"]["cid"] == filing["reading"]["cid"] and f["meta"]["publication_time"] < published]
    if not own:
        return None
    latest = max(own, key=lambda f: f["meta"]["publication_time"])
    then = amounts(latest["facts"], "report_year")
    differs = any(line in then and then[line] != vals for line, vals in prior.items())
    return latest if differs else None


# ---------- writing ----------

def main(archive_dir, out_dir):
    selection_path = os.path.join(out_dir, "selection.toml")
    selection_bytes = slurp(selection_path)
    selection = tomllib.loads(selection_bytes.decode())
    lines_by_local = {c["local"]: c["line"] for c in selection["page"]["concepts"]}
    tool_bytes = slurp(os.path.abspath(__file__))
    archives, sources = {}, {}
    for name in selection["source"]["archives"]:
        year = int(re.search(r"(\d{4})", name).group(1))
        path = os.path.join(archive_dir, name)
        blob = slurp(path)
        sources[year] = {"archive": name, "md5": hashlib.md5(blob).hexdigest(), "sha256": hashlib.sha256(blob).hexdigest(),
                         "retrieved_at": datetime.fromtimestamp(os.stat(path).st_mtime, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}
        archives[year] = load_archive(path, year, lines_by_local)
    chosen, log = select(selection, archives)
    fixtures_dir = os.path.join(out_dir, "form6-p700")
    os.makedirs(fixtures_dir, exist_ok=True)
    manifest = []
    for filing, reasons in chosen:
        cid, year, meta = filing["reading"]["cid"], filing["year"], filing["meta"]
        doc = meta["ecollection_document_id"]
        oracle_id = f"filing-handcheck/6-700-{cid}-{year}-{doc}"
        stem = f"6-700-{cid}-{year}-{doc}"
        report_lines = {f["line"] for f in filing["facts"] if f["column"] == "report_year"}
        contexts, facts = tabulate(filing["facts"])
        fixture = {
            "schema": "fpline.filing-handcheck/2",
            "oracle_id": oracle_id,
            "bead": "BD-285",
            "selected_by": reasons,
            "cid": cid,
            "company": meta["company"],
            "form": "6",
            "page": "700",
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
            "report_year_lines_absent": [c["line"] for c in selection["page"]["concepts"]
                                         if c["line"] not in report_lines],
            "reading": {
                "tool": "scripts/oracle_p700_handcheck.py",
                "tool_sha256": hashlib.sha256(tool_bytes).hexdigest(),
                "selection_sha256": hashlib.sha256(selection_bytes).hexdigest(),
                "method": "two readings of the filed bytes, xml.etree and a byte scan, agreed on every fact",
            },
        }
        body = canonical(fixture)
        path = os.path.join(fixtures_dir, stem + ".json")
        spill(path, body)
        capture = {
            "schema": "FMT-ORACLE-1",
            "oracle_id": oracle_id,
            "version": 1,
            "bead_ref": "BD-285",
            "source": f"ecollection:{doc} via zenodo:21965243/{sources[year]['archive']}!{filing['member']}",
            "retrieved_at": sources[year]["retrieved_at"],
            "publisher_version": f"{sources[year]['archive']} md5 {sources[year]['md5']}",
            "licence": "public record (FERC eCollection filing); archive public domain (Zenodo 21965243)",
            "inputs_digest": b3(filing["raw"]),
            "outputs_digest": b3(body),
            "sha256": "sha256:" + hashlib.sha256(body).hexdigest(),
            "command": "python3 -I scripts/oracle_p700_handcheck.py ARCHIVE_DIR data/fixtures/bd-285",
            "captured_by": selection["captured_by"],
            "reviewer": "",
            "review_status": "pending_independent_review",
            "cohort_ids": [cid],
            "cfr_edition": None,
            "regulation_derived": False,
            "payload_bytes": len(body),
            "target_path": f"data/fixtures/bd-285/form6-p700/{stem}.json",
        }
        spill(os.path.join(fixtures_dir, stem + ".capture.json"), canonical(capture))
        manifest.append({"oracle_id": oracle_id, "fixture": f"form6-p700/{stem}.json",
                         "outputs_digest": capture["outputs_digest"], "selected_by": reasons})
    index = {"schema": "fpline.filing-handcheck-manifest/1", "bead": "BD-285",
             "selection_sha256": hashlib.sha256(selection_bytes).hexdigest(),
             "tool_sha256": hashlib.sha256(tool_bytes).hexdigest(),
             "archives": [sources[y] for y in sorted(sources)],
             "rule_log": log, "oracles": sorted(manifest, key=lambda m: m["oracle_id"])}
    spill(os.path.join(fixtures_dir, "manifest.json"), canonical(index))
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
