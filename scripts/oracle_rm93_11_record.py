#!/usr/bin/env python3
"""BD-061: the RM93-11 multiplier record, read from captured Federal Register bytes.

A lab-lane tool, outside every product closure. It never computes a multiplier from BLS data and never reads
franken_pipelines output: every value is a token printed in a captured document, located by exact quote. The only
arithmetic is a check of each notice against its own printed figures.

    python3 -I scripts/oracle_rm93_11_record.py import RUN_DIR
    python3 -I scripts/oracle_rm93_11_record.py build OUT_DIR

`import` verifies every non-PDF file of a capture run (scripts/oracle_rm93_11_capture.py) against its manifest and
copies it to data/fixtures/bd-061/sources/. `build` reads only data/fixtures/bd-061 (plan, judgments, sources) and
writes rm93-11-record.json and its FMT-ORACLE-1 capture record under OUT_DIR. b3sum must be on PATH.
"""
import hashlib
import importlib.util
import json
import os
import re
import shutil
import sys
import tomllib
from datetime import datetime
from fractions import Fraction
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
ORACLES = os.path.join(REPO, "data", "fixtures", "bd-061")
SOURCES = os.path.join(ORACLES, "sources")
SHARED = os.path.join(HERE, "oracle_p700_handcheck.py")
_spec = importlib.util.spec_from_file_location("oracle_p700_handcheck", SHARED)
h = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(h)

MULT = re.compile(r"\b[01]\.\d{6}\b")
FORM = re.compile(r"PPI\s*[-‐‑–—−]?\s*FG\s*(?:\+|−|-|–|—|plus|minus)\s*\d*\.\d+\s*(?:%|percent)?", re.I)
DATE = r"(?:January|February|March|April|May|June|July|August|September|October|November|December) \d{1,2}, \d{4}"
CORE = r"July 1, (\d{4}),? through June 30, (\d{4})"
PERIOD = CORE + ",?"
SCOPE = range(2017, 2027)
LOWER = range(2021, 2025)
MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
          "November", "December"]


class Refused(Exception):
    pass


def sha(data):
    return hashlib.sha256(data).hexdigest()


def text_of(raw, what):
    if b"<!DOCTYPE" in raw or b"<!ENTITY" in raw:
        raise Refused(f"{what}: a DTD or entity declaration is not parsed")
    return re.sub(r"\s+", " ", " ".join(ET.fromstring(raw).itertext())).strip()


def norm(s):
    return re.sub(r"\s+", " ", s).strip()


def locate(text, raw, quote, start=None):
    """The quote, its offset in the normalised text, and its UTF-8 byte offset in the XML when it is contiguous there."""
    at = text.find(quote) if start is None else start
    if at < 0 or text[at:at + len(quote)] != quote:
        raise Refused(f"quote not in the document: {quote[:80]!r}")
    k = text.count(quote, 0, at)
    pos, enc = -1, quote.encode()
    for _ in range(k + 1):
        pos = raw.find(enc, pos + 1)
        if pos < 0:
            break
    return {"quote": quote, "text_offset": at, "occurrence": k,
            "xml_byte_offset": None if pos < 0 else pos, "xml_byte_length": len(enc) if pos >= 0 else None}


def iso(date_text):
    return datetime.strptime(date_text, "%B %d, %Y").date().isoformat()


def signed(token, word=None):
    """The signed index adjustment a, in ratio units, from a printed token such as PPI-FG−0.55% or PPI-FG + 1.23."""
    m = re.fullmatch(r"PPI-FG\s*([+\-−–—])\s*(\d*\.\d+)\s*%?", token.strip())
    if not m:
        raise Refused(f"unreadable adjustment token {token!r}")
    sign = 1 if m.group(1) == "+" else -1
    if word is not None and (word == "plus") != (sign > 0):
        raise Refused(f"adjustment token {token!r} disagrees with its words ({word})")
    return sign * Fraction(m.group(2)) / 100


def dec(q, places=6):
    s = "-" if q < 0 else ""
    q = abs(q)
    whole, frac = divmod(q * 10 ** places, 10 ** places)
    if frac.denominator != 1:
        return s + str(q)
    return f"{s}{int(whole)}.{int(frac):0{places}d}"


def round6(q):
    scaled = q * 10 ** 6
    n = (abs(scaled.numerator) * 2 + scaled.denominator) // (2 * scaled.denominator)
    return Fraction(n if q >= 0 else -n, 10 ** 6)


def import_run(run):
    manifest_raw = h.slurp(os.path.join(run, "manifest.json"))
    manifest = json.loads(manifest_raw)
    os.makedirs(SOURCES, exist_ok=True)
    copied = 0
    for r in manifest["requests"]:
        if r["kind"] == "pdf":
            continue
        data = h.slurp(os.path.join(run, r["path"]))
        if sha(data) != r["sha256"] or len(data) != r["bytes"]:
            raise Refused(f"{r['path']} does not match its manifest entry")
        dest = os.path.join(SOURCES, r["path"])
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        if os.path.exists(dest):
            if sha(h.slurp(dest)) != r["sha256"]:
                raise Refused(f"{dest} exists with other bytes")
            continue
        shutil.copyfile(os.path.join(run, r["path"]), dest)
        copied += 1
    h.spill(os.path.join(SOURCES, "manifest.json"), manifest_raw)
    print(f"verified {sum(1 for r in manifest['requests'] if r['kind'] != 'pdf')} files, copied {copied} -> {SOURCES}")
    return 0


def load_sources():
    manifest_raw = h.slurp(os.path.join(SOURCES, "manifest.json"))
    manifest = json.loads(manifest_raw)
    files = {}
    for r in manifest["requests"]:
        if r["kind"] == "pdf" or r["status"] != 200:
            continue
        if not os.path.isfile(os.path.join(SOURCES, r["path"])):
            raise Refused(f"{r['path']} is in the manifest but not in the sources")
        data = h.slurp(os.path.join(SOURCES, r["path"]))
        if sha(data) != r["sha256"]:
            raise Refused(f"{r['path']} changed since capture")
        files[r["path"]] = data
    return manifest, manifest_raw, files


def select(manifest, docs, judgments):
    proposed = {j["document"]: j for j in judgments.get("proposed", [])}
    log, used = [], set()
    for n in sorted(manifest["candidates"]):
        doc, text = docs[n]["json"], docs[n]["text"]
        tokens = sorted(set(MULT.findall(text))), sorted(set(norm(t) for t in FORM.findall(text)))
        entry = {"document_number": n, "type": doc["type"], "title": doc["title"], "citation": doc.get("citation"),
                 "publication_date": doc["publication_date"], "docket_ids": doc.get("docket_ids") or [],
                 "queries": manifest["candidates"][n]["queries"], "multiplier_tokens": tokens[0], "formula_tokens": tokens[1]}
        if any("RM93-11" in d for d in entry["docket_ids"]):
            entry.update(decision="keep", rule="K1", reason="docket RM93-11")
        elif not tokens[0] and not tokens[1]:
            entry.update(decision="set_aside", rule=None, reason="states no multiplier or index formula")
        elif doc["type"] == "Proposed Rule":
            j = proposed.get(n)
            if j is None:
                raise Refused(f"{n}: a proposed rule with tokens needs a judgment")
            used.add(n)
            entry.update(decision=j["decision"], rule="K2" if j["decision"] == "keep" else None, reason=j["reason"],
                         judgment_evidence=locate(text, docs[n]["xml"], norm(j["evidence"])))
        else:
            entry.update(decision="keep", rule="K2", reason=f"a {doc['type']} that states a multiplier or index formula")
        # The API's correction_of is often empty; a correction names what it corrects as "In FR Doc. NNNN-NNNNN".
        named = sorted(set(re.findall(r"\bIn FR Doc\.? (\d{4}-\d{5})", text))) if "orrection" in doc["title"] else []
        corrects = sorted(set(doc.get("correction_of") or []) | set(named))
        if "orrection" in doc["title"] and not corrects:
            raise Refused(f"{n}: a correction that names no corrected document")
        if corrects:
            entry["correction_of"] = corrects
        log.append(entry)
    extra = set(proposed) - used
    if extra:
        raise Refused(f"judgments for documents that need none: {sorted(extra)}")
    kept = {e["document_number"] for e in log if e["decision"] == "keep"}
    for e in log:
        if e.get("correction_of") and e["decision"] != "keep" and any(c in kept for c in e["correction_of"]):
            raise Refused(f"{e['document_number']} corrects a kept document but was set aside (K3)")
    return log


def notice(n, docs):
    text, raw, doc = docs[n]["text"], docs[n]["xml"], docs[n]["json"]

    def find(pattern, what, required=True):
        m = re.search(pattern, text)
        if m is None and required:
            raise Refused(f"{n}: no {what}")
        return m

    mult = find(r"multiply their " + PERIOD + r" index ceiling levels(?: \d{1,2})? by (positive|negative) ([01]\.\d{6})", "multiplier")
    after = text[mult.end():mult.end() + 260]
    tgt = re.match(r"\s*\d*\s*(?P<phrase>to (re)?compute their (?:index ceiling levels for " + CORE + r"|" + PERIOD
                   + r" index ceiling levels))", after)
    if tgt is None:
        raise Refused(f"{n}: no target period after the multiplier")
    recompute = bool(tgt.group(2))
    ty = [int(x) for x in (tgt.group(3), tgt.group(4)) if x] or [int(tgt.group(5)), int(tgt.group(6))]
    by = [int(mult.group(1)), int(mult.group(2))]
    figs = find(r"The annual average PPI-FG index figures were (\d+\.\d+) for (\d{4}) and (\d+\.\d+) for (\d{4})", "annual figures")
    words = find(r"(plus|minus) ([a-z][a-z\- ]*?) percent \((PPI-FG[^)]*)\)", "adjustment words and token")
    result = find(r"is (positive|negative) (\d\.\d{6})", "result")
    foot = find(r"\[(\d+\.\d+)\s*[-−–]\s*(\d+\.\d+)\]\s*/\s*(\d+\.\d+)\s*=\s*\(?\s*([−+—–-]?)\s*(\d?\.\d{6})", "footnote ratio")
    series = find(r"(Finished goods|PPI Finished Goods[^—−“”]{0,40}?)\s*[—−-]\s*(WPU[A-Z0-9]+)", "series", required=False)
    if len(set(re.findall(r"\bWPU[A-Z0-9]+\b", text))) > 1:
        raise Refused(f"{n}: more than one series id")
    dated = find(r"Dated: (" + DATE + r")", "signature date")
    # Only an effective date inside the multiplier sentence binds this notice; footnotes describing orders do not.
    eff = re.compile(r",? to be effective (" + DATE + r")").match(text, mult.end() + tgt.end())
    a = signed(words.group(3), words.group(1))
    value = Fraction(mult.group(4))
    res = Fraction(result.group(2)) * (1 if result.group(1) == "positive" else -1)
    ratio = Fraction(foot.group(5)) * (-1 if foot.group(4) in ("-", "−", "—", "–") else 1)
    y1, y2 = (Fraction(figs.group(1)), int(figs.group(2))), (Fraction(figs.group(3)), int(figs.group(4)))
    exact = (y2[0] - y1[0]) / y1[0]
    checks = {
        "multiplier_is_one_plus_result": value == 1 + res,
        "result_is_ratio_plus_adjustment": res == ratio + a,
        "ratio_is_rounded_figure_change": round6(exact) == ratio,
        "footnote_figures_match_text": (Fraction(foot.group(1)), Fraction(foot.group(2)), Fraction(foot.group(3)))
                                      == (y2[0], y1[0], y1[0]),
        "input_years_precede_index_year": (y1[1], y2[1]) == (ty[0] - 2, ty[0] - 1),
        "base_period_precedes_target": by == [ty[0] - 1, ty[1] - 1],
    }
    cites = re.findall(r"\d{2,3} FERC ¶?\s*61,\d{3}", text)
    return {
        "document_number": n, "citation": doc.get("citation"), "publication_date": doc["publication_date"],
        "dated": iso(dated.group(1)), "start_page": doc.get("start_page"), "end_page": doc.get("end_page"),
        "index_year": ty[0], "target_period": ty, "base_period": by, "recompute": recompute,
        "value": mult.group(4), "value_locator": locate(text, raw, mult.group(0), mult.start()),
        "value_token_locator": locate(text, raw, mult.group(3) + " " + mult.group(4), mult.start(3)),
        "target_locator": locate(text, raw, tgt.group("phrase"), mult.end() + tgt.start("phrase")),
        "adjustment_words": words.group(1) + " " + words.group(2) + " percent",
        "adjustment": words.group(3), "adjustment_locator": locate(text, raw, words.group(0), words.start()),
        "signed_adjustment": dec(a, 4), "offset": dec(-a, 4),
        "result": dec(res), "result_locator": locate(text, raw, result.group(0), result.start()),
        "published_annual_figures": {str(y1[1]): figs.group(1), str(y2[1]): figs.group(3)},
        "figures_locator": locate(text, raw, figs.group(0), figs.start()),
        "published_annual_figures_decimals": sorted({len(figs.group(1).split(".")[1]), len(figs.group(3).split(".")[1])}),
        "footnote_ratio": dec(ratio), "footnote_locator": locate(text, raw, foot.group(0), foot.start()),
        "series_id": series.group(2) if series else "unstated",
        "series_label": series.group(1) if series else "unstated",
        "series_locator": locate(text, raw, series.group(0), series.start()) if series else None,
        "effective_stated": iso(eff.group(1)) if eff else None,
        "effective_locator": locate(text, raw, eff.group(0), eff.start()) if eff else None,
        "authorities_cited": cites,
        "monthly_calendar": "unstated",
        "annual_precision": "unstated",
        "checks": checks,
    }


def build(out_dir):
    plan_bytes = h.slurp(os.path.join(ORACLES, "search_plan.toml"))
    judg_bytes = h.slurp(os.path.join(ORACLES, "judgments.toml"))
    judgments = tomllib.loads(judg_bytes.decode())
    manifest, manifest_raw, files = load_sources()
    if manifest["plan_sha256"] != sha(plan_bytes):
        raise Refused("the capture ran under another plan")
    docs = {}
    for n in manifest["candidates"]:
        j, x = files.get(f"documents/{n}.json"), files.get(f"documents/{n}.xml")
        if j is None or x is None:
            raise Refused(f"{n}: document JSON or XML missing")
        docs[n] = {"json": json.loads(j), "xml": x, "text": text_of(x, n)}
    log = select(manifest, docs, judgments)
    kept = [e["document_number"] for e in log if e["decision"] == "keep"]
    notices = [notice(n, docs) for n in kept if any("RM93-11" in d for d in docs[n]["json"].get("docket_ids") or [])]
    notice_by_id = {nt["document_number"]: nt for nt in notices}
    statements = {}
    for s in judgments["statement"]:
        if s["document"] not in kept:
            raise Refused(f"statement {s['id']} cites a document that was not kept")
        d = docs[s["document"]]
        loc = locate(d["text"], d["xml"], norm(s["quote"]))
        if "value" in s and s["value"] not in s["quote"]:
            raise Refused(f"statement {s['id']}: value not in its quote")
        if "adjustment" in s:
            signed(s["adjustment"])
            if s["adjustment"] not in s["quote"]:
                raise Refused(f"statement {s['id']}: adjustment token not in its quote")
        statements[s["id"]] = dict(s, locator=loc, citation=d["json"].get("citation"),
                                   publication_date=d["json"]["publication_date"])
    chain = statements["reinstated-chain"]
    chain_values = re.findall(r"\* ([01]\.\d{6})", chain["quote"])
    versions = []
    for nt in notices:
        versions.append({
            "version_id": f"{nt['index_year']}/{nt['document_number']}", "index_year": nt["index_year"],
            "value": nt["value"], "source": "annual_notice" if not nt["recompute"] else "recomputation_notice",
            "document_number": nt["document_number"], "citation": nt["citation"], "locator": nt["value_locator"],
            "token_locator": nt["value_token_locator"],
            "adjustment": nt["adjustment"], "signed_adjustment": nt["signed_adjustment"],
            "publication_date": nt["publication_date"], "dated": nt["dated"],
            "effective_from": nt["effective_stated"] or f"{nt['target_period'][0]}-07-01",
            "effective_to": f"{nt['target_period'][1]}-06-30",
            "lower_regime": signed(nt["adjustment"]) == Fraction(-21, 10000),
            "in_scope": nt["index_year"] in SCOPE})
    reinstatement = {"issuing_order": "188 FERC ¶ 61,173 (eLibrary; unattempted)", "issued": "2024-09-17",
                     "issued_locator": statements["reinstatement-issued"]["locator"],
                     "statement_document": chain["document"], "statement_locator": chain["locator"]}
    if "PPI-FG+0.78%" not in chain["quote"]:
        raise Refused("the reinstated chain does not name its index level")
    years = [r["index_year"] for r in judgments["reinstated"]]
    if len(years) != len(set(years)):
        raise Refused("a reinstated index year is listed twice")
    for r in judgments["reinstated"]:
        if chain_values[r["chain_position"] - 1] != r["value"]:
            raise Refused(f"reinstated {r['index_year']}: chain position {r['chain_position']} is not {r['value']}")
        for c in r["corroboration"]:
            if (statements[c]["index_year"], statements[c]["value"]) != (r["index_year"], r["value"]):
                raise Refused(f"reinstated {r['index_year']}: {c} does not corroborate it")
        evidence = dict(reinstatement, chain_position=r["chain_position"],
                        corroboration=[{"statement": c, "document_number": statements[c]["document"],
                                        "locator": statements[c]["locator"]} for c in r["corroboration"]])
        same = [v for v in versions if v["index_year"] == r["index_year"] and not v["lower_regime"]]
        if same:
            if len(same) != 1 or same[0]["value"] != r["value"]:
                raise Refused(f"reinstated {r['index_year']} conflicts with its published notice")
            same[0]["reinstated"] = evidence
            continue
        versions.append({
            "version_id": f"{r['index_year']}/reinstated", "index_year": r["index_year"], "value": r["value"],
            "source": "secondary_statement", "document_number": chain["document"], "citation": chain["citation"],
            "locator": chain["locator"],
            "token_locator": locate(docs[chain["document"]]["text"], docs[chain["document"]]["xml"], r["value"],
                                    chain["locator"]["text_offset"] + chain["quote"].index(r["value"])),
            "adjustment": "PPI-FG+0.78%", "signed_adjustment": dec(signed("PPI-FG+0.78%"), 4),
            "publication_date": chain["publication_date"], "reinstated": evidence,
            "effective_from": f"{r['index_year']}-07-01", "effective_to": f"{r['index_year'] + 1}-06-30",
            "lower_regime": False, "in_scope": True})
    # D-11 cohort: per index year 2017-2026 the version applicable at this record's cut, and the lower-regime ones.
    applicable = {}
    for y in SCOPE:
        live = [v for v in versions if v["index_year"] == y and not v["lower_regime"]]
        if len(live) != 1:
            raise Refused(f"index year {y}: {len(live)} applicable versions")
        applicable[y] = live[0]
    cohort = {"applicable_or_reinstated": [applicable[y]["version_id"] for y in SCOPE],
              "lower_regime": sorted(v["version_id"] for v in versions if v["lower_regime"] and v["index_year"] in LOWER)}
    vid = {v["version_id"]: v for v in versions}
    if len(vid) != len(versions):
        raise Refused("a version id occurs twice")
    for v in versions:
        v["supersession"] = []
    for k, e in enumerate(judgments["supersession"]):
        names = e["versions"] + e["replaced_by"]
        if any(x not in vid for x in names) or any(x not in statements for x in e["statements"]):
            raise Refused(f"supersession {k}: unknown version or statement")
        if len(e["versions"]) != len(e["replaced_by"]):
            raise Refused(f"supersession {k}: versions and replaced_by differ in length")
        when = {}
        if "effective" in e:
            if vid[e["replaced_by"][0]]["document_number"] != e["effective_from_notice"] or \
                    notice_by_id[e["effective_from_notice"]]["effective_stated"] != e["effective"]:
                raise Refused(f"supersession {k}: effective {e['effective']} is not printed in {e['effective_from_notice']}")
            when["effective"] = e["effective"]
        if "issued" in e:
            y, mo, d = (int(t) for t in e["issued"].split("-"))
            if f"{MONTHS[mo - 1]} {d}, {y}" not in statements[e["issued_statement"]]["quote"]:
                raise Refused(f"supersession {k}: {e['issued']} is not printed in {e['issued_statement']}")
            when["issued"] = e["issued"]
        for old, new in zip(e["versions"], e["replaced_by"]):
            if vid[old]["index_year"] != vid[new]["index_year"] or vid[old]["value"] == vid[new]["value"]:
                raise Refused(f"supersession {k}: {old} -> {new} is not a change within one index year")
            ref = dict(when, event=e["event"], statements=e["statements"],
                       documents=sorted({statements[t]["document"] for t in e["statements"]}))
            vid[old]["supersession"].append(dict(ref, role="superseded", by=new))
            vid[new]["supersession"].append(dict(ref, role="replaces", replaces=old))
    for v in versions:
        if v["lower_regime"] and not any(r["role"] == "superseded" for r in v["supersession"]):
            raise Refused(f"{v['version_id']}: a lower-regime version with no supersession evidence")
    by_id = {nt["document_number"]: nt for nt in notices}
    basis = []
    for v in sorted(versions, key=lambda v: (v["index_year"], v["version_id"])):
        nt = by_id.get(v["document_number"]) if v["source"] != "secondary_statement" else None
        a = signed(v["adjustment"])
        basis.append({
            "version_id": v["version_id"], "index_year": v["index_year"], "notice_locator": {
                "document_number": v["document_number"], "citation": v["citation"], "quote": v["locator"]["quote"]},
            "series_id": nt["series_id"] if nt else "unstated",
            "adjustment": v["adjustment"],
            "input_years": sorted((int(k) for k in nt["published_annual_figures"]), reverse=True) if nt else "unstated",
            "monthly_calendar": "unstated", "annual_precision": "unstated",
            "published_annual_figures": nt["published_annual_figures"] if nt else "unstated",
            "published_annual_figures_decimals": nt["published_annual_figures_decimals"] if nt else "unstated",
            "signed_adjustment": dec(a, 4), "offset": dec(-a, 4),
            "publication_time": v["publication_date"], "effective_interval": [v["effective_from"], v["effective_to"]],
            "value": v["value"], "lower_regime": v["lower_regime"], "reinstated": "reinstated" in v,
            "supersession_ref": [{k: r[k] for k in ("role", "event", "by", "replaces", "issued", "effective", "documents")
                                  if k in r} for r in v["supersession"]] or "none_found"})
    expected_2026 = {"series_id": "WPUFD49207", "published_annual_figures": {"2024": "257.7", "2025": "262.8"},
                     "published_annual_figures_decimals": [1], "signed_adjustment": "-0.0055", "offset": "0.0055",
                     "value": "1.014290"}
    row = next(b for b in basis if b["index_year"] == 2026)
    bead_checks = {k: row[k] == v for k, v in expected_2026.items()}
    bead_checks["authority_195_FERC_61062"] = any("195 FERC ¶ 61,062" in c for c in by_id[row["notice_locator"]["document_number"]]["authorities_cited"])
    defects = [{"document_number": nt["document_number"], "check": k} for nt in notices for k, ok in nt["checks"].items() if not ok]
    record = {
        "schema": "fpline.multiplier-record/1", "oracle_id": "multiplier/rm93-11", "bead": "BD-061",
        "candidates": log, "notices": notices, "statements": statements, "versions": versions, "cohort": cohort,
        "notice_basis": basis, "notice_defects": defects, "bead_expectations_2026": bead_checks,
        "unattempted": judgments["unattempted"],
        "source": {"manifest_sha256": sha(manifest_raw), "requests": len(manifest["requests"]),
                   "pdfs": [{"document_number": os.path.basename(r["path"])[:-4], "url": r["url"], "sha256": r["sha256"],
                             "bytes": r["bytes"], "retrieved_at": r["time"]} for r in manifest["requests"] if r["kind"] == "pdf"]},
        "reading": {"tool": "scripts/oracle_rm93_11_record.py", "tool_sha256": sha(h.slurp(os.path.abspath(__file__))),
                    "capture_tool_sha256": sha(h.slurp(os.path.join(HERE, "oracle_rm93_11_capture.py"))),
                    "shared_tools": {"scripts/oracle_p700_handcheck.py": sha(h.slurp(SHARED))},
                    "plan_sha256": sha(plan_bytes), "judgments_sha256": sha(judg_bytes),
                    "method": "Federal Register full-text XML read once with ElementTree; every value is a printed token located by quote"},
    }
    body = h.canonical(record)
    os.makedirs(out_dir, exist_ok=True)
    h.spill(os.path.join(out_dir, "rm93-11-record.json"), body)
    times = sorted(r["time"] for r in manifest["requests"])
    capture = {
        "schema": "FMT-ORACLE-1", "oracle_id": "multiplier/rm93-11", "version": 1, "bead_ref": "BD-061",
        "source": "Federal Register (www.federalregister.gov API v1 full-text XML; www.govinfo.gov PDF): "
                  + ", ".join(kept),
        "retrieved_at": times[0], "publisher_version": "Federal Register documents " + ", ".join(
            f"{docs[n]['json'].get('citation')} (FR Doc {n})" for n in kept),
        "licence": "public domain: U.S. Government work published in the Federal Register",
        "inputs_digest": h.b3(b"".join(files[p] for p in sorted(files)) + plan_bytes + judg_bytes),
        "outputs_digest": h.b3(body), "sha256": "sha256:" + sha(body),
        "command": "python3 -I scripts/oracle_rm93_11_record.py build data/fixtures/bd-061",
        "captured_by": tomllib.loads(plan_bytes.decode())["captured_by"], "reviewer": "",
        "review_status": "pending_independent_review", "cohort_ids": [], "cfr_edition": None,
        "regulation_derived": False, "payload_bytes": len(body),
        "target_path": "data/fixtures/bd-061/rm93-11-record.json",
    }
    h.spill(os.path.join(out_dir, "rm93-11-record.capture.json"), h.canonical(capture))
    print(f"{len(log)} candidates, {len(kept)} kept, {len(notices)} notices, {len(versions)} versions -> {out_dir} ({len(body)} bytes)")
    print("  cohort:", {k: len(v) for k, v in cohort.items()})
    print("  notice defects:", defects)
    print("  bead expectations 2026:", bead_checks)
    return 0


if __name__ == "__main__":
    try:
        if len(sys.argv) == 3 and sys.argv[1] == "import":
            sys.exit(import_run(sys.argv[2]))
        if len(sys.argv) == 3 and sys.argv[1] == "build":
            sys.exit(build(sys.argv[2]))
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    except Refused as why:
        print(f"refused: {why}", file=sys.stderr)
        sys.exit(1)
