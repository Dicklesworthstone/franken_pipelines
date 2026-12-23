#!/usr/bin/env python3
"""BD-285: build the hand-checked Form 2 pp.508 and 518 oracle set from FERC's filed documents.

A lab-lane tool, outside every product closure, like oracle_p700_handcheck.py, whose
reading helpers it loads by path (two readings of every fact that must agree, exact
decimals, canonical JSON). This file adds what pp.508 and 518 need:

- a context reader that keeps every dimension member, serializes typed members with
  any child elements, and finds each context's own bytes in the filing;
- readings by kind: xs:duration as exact hours (when it has no year or month part),
  xs:date as the day it names, and the free-text peak date by the shapes the rule lists;
- the rule in data/fixtures/bd-285/selection-p508-p518.toml, applied as written.

    python3 -I scripts/oracle_p508_p518_handcheck.py ARCHIVE_DIR data/fixtures/bd-285

ARCHIVE_DIR holds ferc2-xbrl-2021.zip ... ferc2-xbrl-2025.zip. b3sum must be on PATH.
"""
import calendar
import hashlib
import importlib.util
import json
import os
import re
import sys
import tomllib
import xml.etree.ElementTree as ET
import zipfile
from datetime import date, datetime, timezone
from fractions import Fraction

SHARED = os.path.join(os.path.dirname(os.path.abspath(__file__)), "oracle_p700_handcheck.py")
_spec = importlib.util.spec_from_file_location("oracle_p700_handcheck", SHARED)
h = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(h)

XBRLI, XBRLDI, LINK, XLINK = h.XBRLI, h.XBRLDI, h.LINK, h.XLINK
Refused = h.Refused
RECORD = "23296841"
SPACE = h.XML_SPACE


# ---------- contexts ----------

def element_tree(el):
    return {"element": el.tag, "text": el.text or "",
            "children": [dict(element_tree(c), tail=c.tail or "") for c in el]}


def context_bytes(raw):
    """Each context's byte span in the filed document, by id: a second, independent locator."""
    spans = {}
    opening = re.compile(rb"<(?:([A-Za-z_][\w.\-]*):)?context\b([^>]*)>")
    for m in opening.finditer(raw):
        attrs = {k.decode(): (dq if dq or not sq else sq).decode() for k, dq, sq in h.ATTR.findall(m.group(2))}
        prefix = m.group(1)
        close = re.compile(rb"</" + (re.escape(prefix) + rb":" if prefix else b"") + rb"context\s*>")
        end = close.search(raw, m.end())
        if end is None or "id" not in attrs or attrs["id"] in spans:
            raise Refused("a context's bytes cannot be delimited")
        spans[attrs["id"]] = (m.start(), end.end() - m.start())
    return spans


def read_contexts(root, ns, raw):
    spans = context_bytes(raw)
    contexts = {}
    for ctx in root.iter("{%s}context" % XBRLI):
        cid = ctx.get("id")
        if cid not in spans:
            raise Refused(f"context {cid} was parsed but not found in the bytes")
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
                    if len(children) != 1:
                        raise Refused(f"context {cid}: a typed member must hold one element")
                    member = dict(element_tree(children[0]), kind="typed")
                else:
                    raise Refused(f"context {cid}: unexpected {container} child {m.tag}")
                dims.append({"container": container, "dimension": raw_dim,
                             "dimension_qname": h.qname(raw_dim, ns), "member": member})
        per = ctx.find("{%s}period" % XBRLI)
        inst = per.find("{%s}instant" % XBRLI)
        if inst is not None:
            period = {"kind": "instant", "date": inst.text.strip()}
        else:
            period = {"kind": "duration", "start": per.find("{%s}startDate" % XBRLI).text.strip(),
                      "end": per.find("{%s}endDate" % XBRLI).text.strip()}
        offset, length = spans[cid]
        contexts[cid] = {
            "id": cid,
            "entity": {"scheme": ident.get("scheme"), "identifier": (ident.text or "").strip()},
            "period": period,
            "dimensions": sorted(dims, key=lambda d: (d["container"], d["dimension"], json.dumps(d["member"], sort_keys=True))),
            "locator": {"byte_offset": offset, "byte_length": length,
                        "sha256": hashlib.sha256(raw[offset:offset + length]).hexdigest()},
        }
    if set(spans) != set(contexts):
        raise Refused("the bytes hold a context the parser did not see")
    return contexts


REFERENCE = re.compile(r"<!\[CDATA\[(.*?)\]\]>|&(#x[0-9A-Fa-f]+|#[0-9]+|amp|lt|gt|quot|apos);|[&<]", re.S)
NAMED = {"amp": "&", "lt": "<", "gt": ">", "quot": '"', "apos": "'"}


def xml_text(spelled):
    """Filed character data as XML defines it: line ends normalized, then references and CDATA
    resolved. None for a bare & or < (not well-formed)."""
    s = spelled.replace("\r\n", "\n").replace("\r", "\n")
    out, pos = [], 0
    for m in REFERENCE.finditer(s):
        out.append(s[pos:m.start()])
        if m.group(1) is not None:
            out.append(m.group(1))
        elif m.group(2) is None:
            return None
        elif m.group(2).startswith("#x"):
            out.append(chr(int(m.group(2)[2:], 16)))
        elif m.group(2).startswith("#"):
            out.append(chr(int(m.group(2)[1:])))
        else:
            out.append(NAMED[m.group(2)])
        pos = m.end()
    out.append(s[pos:])
    return "".join(out)


def read_filing(raw, wanted_locals):
    ns = h.declared_prefixes(raw)
    root = ET.fromstring(raw)
    contexts = read_contexts(root, ns, raw)
    units = h.read_units(root, ns)
    first = h.tree_facts(root, wanted_locals)
    second = h.byte_facts(raw, ns, wanted_locals)
    keys = ("namespace", "local", "contextRef", "unitRef", "decimals", "precision", "id", "nil")
    if len(first) != len(second) or any(
            tuple(a[k] for k in keys) != tuple(b[k] for k in keys) or a["token"] != xml_text(b["token"])
            for a, b in zip(first, second)):
        raise Refused("the element-tree and byte readings disagree")
    for a, b in zip(first, second):
        if a["token"] != b["token"]:
            a["filed_spelling"] = b["token"]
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


# ---------- readings by kind ----------

DURATION = re.compile(r"(-)?P(?:([0-9]+)Y)?(?:([0-9]+)M)?(?:([0-9]+)D)?"
                      r"(?:T(?:([0-9]+)H)?(?:([0-9]+)M)?(?:([0-9]+)(?:\.([0-9]+))?S)?)?")


def duration(token):
    text = token.strip(SPACE)
    m = DURATION.fullmatch(text)
    if not m or text in ("P", "-P") or text.endswith("T") or not any(m.group(i) for i in range(2, 8)):
        return {"form": "unparsed", "hours": None}
    if m.group(2) or m.group(3):
        return {"form": "calendar", "hours": None}
    days, hours, minutes = (int(m.group(i) or 0) for i in (4, 5, 6))
    seconds = Fraction(int(m.group(7) or 0)) + (Fraction(int(m.group(8)), 10 ** len(m.group(8))) if m.group(8) else 0)
    total = days * 24 + hours + Fraction(minutes, 60) + seconds / 3600
    if m.group(1):
        total = -total
    form = "hours" if re.fullmatch(r"PT[0-9]+H", text) else "dhms"
    return {"form": form, "hours": {"num": str(total.numerator), "den": str(total.denominator)}}


XS_DATE = re.compile(r"(-?[0-9]{4,})-([0-9]{2})-([0-9]{2})(Z|[+-][0-9]{2}:[0-9]{2})?")


def xs_date(token):
    m = XS_DATE.fullmatch(token.strip(SPACE))
    if not m:
        return None
    try:
        day = date(int(m.group(1)), int(m.group(2)), int(m.group(3)))
    except ValueError:
        return None
    return {"day": day.isoformat(), "timezone": m.group(4)}


MONTHS = {name.lower(): i for i, name in enumerate(calendar.month_name) if name}
MONTHS.update({name.lower()[:3]: i for i, name in enumerate(calendar.month_name) if name})
MONTHS["sept"] = 9
MONTH = r"(january|february|march|april|may|june|july|august|september|october|november|december|sept|jan|feb|mar|apr|jun|jul|aug|sep|oct|nov|dec)\.?"
DAY = r"([0-9]{1,2})(?:st|nd|rd|th)?"
DASH = r"\s*[-\u2013]\s*"
YEARSEP = r"(?:,\s*|\s+)"
SHAPES = [
    ("month_day_year", re.compile(rf"{MONTH}\s+{DAY}{YEARSEP}([0-9]{{4}})", re.I)),
    ("same_month_range", re.compile(rf"{MONTH}\s+{DAY}{DASH}{DAY}{YEARSEP}([0-9]{{4}})", re.I)),
    ("cross_month_range", re.compile(rf"{MONTH}\s+{DAY}{DASH}{MONTH}\s+{DAY}{YEARSEP}([0-9]{{4}})", re.I)),
    ("numeric_date", re.compile(r"([0-9]{1,2})/([0-9]{1,2})/([0-9]{4})")),
    ("numeric_range", re.compile(rf"([0-9]{{1,2}})/([0-9]{{1,2}})(?:/([0-9]{{4}}))?{DASH}([0-9]{{1,2}})/([0-9]{{1,2}})/([0-9]{{4}})")),
    ("iso_date", re.compile(r"([0-9]{4})-([0-9]{2})-([0-9]{2})")),
]


def days_of(first, last):
    """(first, last) as ISO days when both are real days and first <= last, else None."""
    try:
        a, b = date(*first), date(*last)
    except ValueError:
        return None
    return (a.isoformat(), b.isoformat()) if a <= b else None


def date_text(token):
    """The shape of a free-text date and the days it names, or shape unrecognized."""
    text = token.strip(SPACE)
    for shape, pattern in SHAPES:
        m = pattern.fullmatch(text)
        if not m:
            continue
        g = m.groups()
        if shape == "month_day_year":
            span = days_of((int(g[2]), MONTHS[g[0].lower()], int(g[1])), (int(g[2]), MONTHS[g[0].lower()], int(g[1])))
        elif shape == "same_month_range":
            span = days_of((int(g[3]), MONTHS[g[0].lower()], int(g[1])), (int(g[3]), MONTHS[g[0].lower()], int(g[2])))
        elif shape == "cross_month_range":
            m1, d1, m2, d2, year = MONTHS[g[0].lower()], int(g[1]), MONTHS[g[2].lower()], int(g[3]), int(g[4])
            # A range written with one year that runs from December into January starts the year before.
            span = days_of((year - 1 if (m1, d1) > (m2, d2) else year, m1, d1), (year, m2, d2))
        elif shape == "numeric_date":
            span = days_of((int(g[2]), int(g[0]), int(g[1])), (int(g[2]), int(g[0]), int(g[1])))
        elif shape == "numeric_range":
            m1, d1, m2, d2, year = int(g[0]), int(g[1]), int(g[3]), int(g[4]), int(g[5])
            y1 = int(g[2]) if g[2] else (year - 1 if (m1, d1) > (m2, d2) else year)
            span = days_of((y1, m1, d1), (year, m2, d2))
        else:
            span = days_of((int(g[0]), int(g[1]), int(g[2])), (int(g[0]), int(g[1]), int(g[2])))
        if span is None:
            return {"shape": "unrecognized", "first": None, "last": None}
        return {"shape": shape, "first": span[0], "last": span[1]}
    return {"shape": "unrecognized", "first": None, "last": None}


def enrich(facts, kinds):
    for f in facts:
        kind = kinds[f["line"]]
        f["kind"] = kind
        if f["nil"]:
            continue
        if kind == "duration":
            f["duration"] = duration(f["raw_token"])
        elif kind == "date":
            f["date"] = xs_date(f["raw_token"])
        elif kind == "date_text":
            f["date_text"] = date_text(f["raw_token"])
        if kind in ("string", "date_text", "date", "duration"):
            f["value"] = {"t": "str", "v": f["raw_token"]}
    return facts


# ---------- hazards ----------

def in_year(period, year):
    lo, hi = f"{year}-01-01", f"{year}-12-31"
    if period["kind"] == "instant":
        return lo <= period["date"][:10] <= hi
    return lo <= period["start"][:10] <= hi and lo <= period["end"][:10] <= hi


def member_local(fact, axis):
    for d in fact["context"]["dimensions"]:
        if (d["dimension_qname"] or "").endswith("}" + axis):
            m = d["member"]
            if m["kind"] == "explicit":
                return ("explicit", (m["qname"] or m["raw"]).rsplit("}", 1)[-1].rsplit(":", 1)[-1])
            return ("typed", m)
    return None


def flags(facts, year, page):
    station_axis, type_axis = page["station_axis"], page["compressor_type_axis"]
    peak_axis, single, to_axis = page["peak_day_axis"], page["single_day_member"], page["delivered_to_axis"]
    live = [f for f in facts if not f["nil"]]
    year_facts = [f for f in live if in_year(f["context"]["period"], year)]

    def station(f):
        m = member_local(f, station_axis)
        return m[1] if m and m[0] == "typed" else None

    def single_day(f):
        m = member_local(f, peak_axis)
        return m == ("explicit", single)

    def has_typed(f):
        return any(d["member"]["kind"] == "typed" for d in f["context"]["dimensions"])

    stations = [s for s in (station(f) for f in facts) if s is not None]
    types_by_station = {}
    for f in facts:
        s, t = station(f), member_local(f, type_axis)
        if s is not None and t is not None:
            types_by_station.setdefault(s["text"].strip(SPACE), set()).add(t)
    hours = [f for f in year_facts if f["line"] == "508.hours"]
    peak_dates = [f["date"]["day"] for f in live if f["line"] == "508.peak_date" and f.get("date")]
    texts = [f for f in live if f["line"] == "518.start_text"]
    shapes = {f["date_text"]["shape"] for f in texts}
    starts = [f for f in live if f["line"] == "518.start_date"]
    start_by_context = {f["context"]["id"]: f.get("date") and f["date"]["day"] for f in starts}
    disagree = any(f["date_text"]["first"] and f["context"]["id"] in start_by_context
                   and start_by_context[f["context"]["id"]] not in (None, f["date_text"]["first"]) for f in texts)

    # E9: deliveries / 365 above the single-day peak.
    deliveries = [h.number(f["raw_token"]) for f in live if f["line"] == "520.l30" and h.column(f["context"]["period"], year) == "report_year"]
    over_peak = False
    if deliveries and None not in deliveries:
        peak, testable = Fraction(0), True
        for label in ("518.transported", "518.storage", "518.operational"):
            group = [f for f in year_facts if f["line"] == label and single_day(f) and not has_typed(f)]
            with_to = [f for f in group if member_local(f, to_axis)]
            group = with_to or group
            if len({json.dumps(f["context"]["period"], sort_keys=True) for f in group}) > 1:
                testable = False
            for f in group:
                value = h.number(f["raw_token"])
                if value is None:
                    testable = False
                else:
                    peak += Fraction(value)
        over_peak = testable and peak > 0 and Fraction(sum(deliveries)) / 365 > peak

    per_context = {}
    for f in facts:
        key = (f["concept"], f["context"]["id"])
        per_context[key] = per_context.get(key, 0) + 1
    total_row = any(re.match(r"total\b", s["text"].strip(SPACE), re.I) for s in stations)
    out = {
        "T1-total-row": total_row,
        "T2-structured-station": any(s["children"] for s in stations),
        "T3-hours-form": any(f["duration"]["form"] != "hours" for f in hours),
        "T4-hours-over-year": any(f["duration"]["hours"] and Fraction(int(f["duration"]["hours"]["num"]), int(f["duration"]["hours"]["den"])) > 8784 for f in hours),
        "T5-peak-outside-year": any(not (f"{year}-01-01" <= d <= f"{year}-12-31") for d in peak_dates),
        "T6-station-several-types": any(len(t) >= 2 for t in types_by_station.values()),
        "E1-structured-date-only": any(single_day(f) for f in starts) and not any(f["line"] == "518.start_text" for f in facts),
        "E2-month_day_year": "month_day_year" in shapes,
        "E3-same_month_range": "same_month_range" in shapes,
        "E4-cross_month_range": "cross_month_range" in shapes,
        "E5-numeric": bool(shapes & {"numeric_date", "numeric_range"}),
        "E6-iso_date": "iso_date" in shapes,
        "E7-unrecognized": "unrecognized" in shapes,
        "E8-text-disagrees": disagree,
        "E9-deliveries-over-peak": over_peak,
        "N1-nil": any(f["nil"] for f in facts),
        "N2-duplicate": any(n > 1 for n in per_context.values()),
    }
    out["control"] = (any(f["line"] == "508.fuel_dth" for f in year_facts)
                      and any(single_day(f) and f["line"].startswith("518.") and f["kind"] == "decimal" for f in year_facts)
                      and all(f["duration"]["form"] == "hours" for f in hours)
                      and not total_row and not out["N1-nil"])
    return out


# ---------- archives, selection, writing ----------

def load_archive(path, year, selection):
    page = selection["page"]
    lines_by_local = {c["local"]: c["label"] for c in page["concepts"]}
    kinds = {c["label"]: c["kind"] for c in page["concepts"]}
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
                reading = read_filing(raw, set(lines_by_local))
            except Refused as why:
                raise Refused(f"{member}: {why}") from None
            facts = enrich(h.shape(reading, year, lines_by_local), kinds)
            for fact, source in zip(facts, reading["facts"]):
                if "filed_spelling" in source:
                    fact["filed_spelling"] = source["filed_spelling"]
            filings.append({"year": year, "member": member, "raw": raw, "meta": meta,
                            "reading": reading, "facts": facts, "flags": flags(facts, year, page)})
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
                hit = f["meta"]["vintage"]["of"] > 1 if hid == "N3-resubmitted" else f["flags"][hid]
                if hit:
                    found = f
                    break
            if found:
                break
        if found is None:
            log.append({"rule": hid, "members": [], "note": "no filing in the five archives has this property"})
            continue
        group = [found]
        if hid == "N3-resubmitted":
            group = [f for f in archives[found["year"]] if f["meta"]["feed_key"] == found["meta"]["feed_key"]]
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
        out[str(year)] = dict(sorted(tally.items()), filings=len(filings))
    return out


def main(archive_dir, out_dir):
    selection_bytes = h.slurp(os.path.join(out_dir, "selection-p508-p518.toml"))
    selection = tomllib.loads(selection_bytes.decode())
    tool_sha = hashlib.sha256(h.slurp(os.path.abspath(__file__))).hexdigest()
    shared_sha = hashlib.sha256(h.slurp(SHARED)).hexdigest()
    archives, sources = {}, {}
    for name in selection["source"]["archives"]:
        year = int(re.search(r"(\d{4})", name).group(1))
        path = os.path.join(archive_dir, name)
        blob = h.slurp(path)
        sources[year] = {"archive": name, "md5": hashlib.md5(blob).hexdigest(), "sha256": hashlib.sha256(blob).hexdigest(),
                         "retrieved_at": datetime.fromtimestamp(os.stat(path).st_mtime, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}
        archives[year] = load_archive(path, year, selection)
    chosen, log = select(selection, archives)
    fixtures_dir = os.path.join(out_dir, "form2-p508-p518")
    os.makedirs(fixtures_dir, exist_ok=True)
    labels = [c["label"] for c in selection["page"]["concepts"]]
    manifest = []
    for filing, reasons in chosen:
        cid, year, meta = filing["reading"]["cid"], filing["year"], filing["meta"]
        doc = meta["ecollection_document_id"]
        stem = f"2-508-518-{cid}-{year}-{doc}"
        oracle_id = f"filing-handcheck/{stem}"
        present = {f["line"] for f in filing["facts"]}
        contexts, facts = h.tabulate(filing["facts"])
        fixture = {
            "schema": "fpline.filing-handcheck/2",
            "oracle_id": oracle_id,
            "bead": "BD-285",
            "selected_by": reasons,
            "cid": cid,
            "company": meta["company"],
            "form": "2",
            "page": "508+518",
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
            "elements_absent": [label for label in labels if label not in present],
            "reading": {
                "tool": "scripts/oracle_p508_p518_handcheck.py",
                "tool_sha256": tool_sha,
                "shared_tool": "scripts/oracle_p700_handcheck.py",
                "shared_tool_sha256": shared_sha,
                "selection_sha256": hashlib.sha256(selection_bytes).hexdigest(),
                "method": "two readings of the filed bytes, xml.etree and a byte scan, agreed on every fact; each context also located in the bytes",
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
            "command": "python3 -I scripts/oracle_p508_p518_handcheck.py ARCHIVE_DIR data/fixtures/bd-285",
            "captured_by": selection["captured_by"],
            "reviewer": "",
            "review_status": "pending_independent_review",
            "cohort_ids": [cid],
            "cfr_edition": None,
            "regulation_derived": False,
            "payload_bytes": len(body),
            "target_path": f"data/fixtures/bd-285/form2-p508-p518/{stem}.json",
        }
        h.spill(os.path.join(fixtures_dir, stem + ".capture.json"), h.canonical(capture))
        manifest.append({"oracle_id": oracle_id, "fixture": f"form2-p508-p518/{stem}.json",
                         "outputs_digest": capture["outputs_digest"], "selected_by": reasons})
    index = {"schema": "fpline.filing-handcheck-manifest/1", "bead": "BD-285",
             "selection_sha256": hashlib.sha256(selection_bytes).hexdigest(),
             "tool_sha256": tool_sha, "shared_tool_sha256": shared_sha,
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
