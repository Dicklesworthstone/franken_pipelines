"""BD-073. Replay frozen Alignment explanations against independent issuer labels.

Internal use only. The numerical tests do not certify the capture, reviewer,
coverage or gate and cannot promote a statistical link to an issuer assertion.
"""
import argparse
from collections import defaultdict
from decimal import Decimal
from fractions import Fraction
from hmac import compare_digest
import json
import math
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "fpline-crosswalk/tools"))
import read_identity_sources as sources
from read_identity_sources import check, digest, encode, pin, token

GRAINS = {"phmsa_opid": "phmsa_opid", "eia176_company": "eia176_company",
          "ferc_dbf_respondent": "ferc_dbf_respondent", "cer_company_name": "cer_company",
          "cer_key_point": "cer_key_point"}
ID_FIELDS = {"phmsa_opid": ("opid", "opid"), "eia176_company": ("eia", "eia_company_id")}
FLOOR = Fraction(98, 100)
TOLERANCE = Fraction(1, 20)
MAX_LINKS = 100_000


def fingerprint(value):
    return pin(encode(value))


def exact(q):
    return f"{q.numerator}/{q.denominator}"


def probability(value):
    # Read the exact JSON decimal, never the rounded six-place display string.
    check(type(value) in (int, Decimal) and 0 <= value <= 1
          and (type(value) is int or (-400 <= value.as_tuple().exponent <= 0
                                      and len(value.as_tuple().digits) <= 400)), 242, "invalid confidence")
    return Fraction(value)


def read_json(path, expected, limit):
    data = sources.bound_file(path, limit, expected)

    def invalid(_):
        raise ValueError("non-finite number")

    try:
        obj = json.loads(data, object_pairs_hook=sources.xlsx.unique_fields,
                         parse_float=Decimal, parse_constant=invalid)
    except (ValueError, RecursionError) as error:
        raise sources.Refused(242, "invalid or ambiguous JSON input") from error
    check(isinstance(obj, dict), 242, "expected an object")
    return obj


def index(rows, key):
    check(isinstance(rows, list), 242, "expected a list")
    by_id = {}
    for row in rows:
        k = row[key]
        check(token(k) and k not in by_id, 246, "missing or duplicate " + key)
        by_id[k] = row
    return by_id


def contains(interval, at):
    return (isinstance(interval, list) and len(interval) == 2
            and all(type(n) is int for n in interval) and interval[0] <= at < interval[1])


def issuer_locator(ev, quotes):
    """Resolve only disclosure-approved, role-bound table coordinates."""
    identity = digest(ev["evidence_id"])
    locator = ev["locator"]
    check(locator["kind"] == "table", 246, "issuer table evidence required")
    coords = {}
    for role in ("table", "row", "column", "url"):
        ref = (ev if role == "url" else locator)[role + "_ref"]
        check(isinstance(ref, str) and ref in quotes, 344, "review requires authorized issuer locators")
        quote = quotes[ref]
        text = quote["text"]
        check(token(text), 246, "invalid quoted evidence")
        check(compare_digest(quote["lane"], "label." + identity), 246, "quote belongs to another issuer")
        sha = pin(text.encode())
        check(ref == f"{identity}:{role}:{sha}" and quote["sha256"] == sha, 246, "locator digest differs")
        coords[role] = text
    return coords


def source_snapshot(ev, data, quotes, report, lookup):
    scheme, identifier, at = data["scheme"], data["identifier"], data["valid_at_unix_secs"]
    snapshot = ev["snapshot"]
    check(snapshot["grain"] == GRAINS[scheme] and contains(snapshot["valid"], at),
          246, "wrong issuer scope or validity")
    loc = issuer_locator(ev, quotes)
    issuer = dict(loc, source_sha256=digest(ev["source_sha256"]),
                  schema_sha256=digest(snapshot["schema_sha256"]),
                  content_digest=digest(snapshot["content_digest"]), source_key=snapshot["source_key"],
                  parser=ev["parser"], parser_version=ev["parser_version"])
    check(all(token(v) for v in issuer.values()), 246, "incomplete source identity")
    if scheme in ID_FIELDS:
        role, field = ID_FIELDS[scheme]
        table = report["tables"][role]
        item = table["source"]
        raw = item["raw"]
        record = lookup[role].get(loc["row"])
        check(record and str(record["values"][field]) == identifier, 246, "issuer id differs from source row")
        valid = record.get("valid", item["valid"])
        check(snapshot["valid"] == [valid["start"], valid["end"]]
              and loc == {"table": item["table"], "column": table["columns"][field],
                          "row": str(record["row"]), "url": raw["locator"]}
              and snapshot["source_key"] == raw["source_key"] and ev["retrieved_at"] == raw["retrieved_at_unix"]
              and issuer["source_sha256"] == raw["raw_sha256"] and issuer["content_digest"] == raw["cas_root"]
              and issuer["schema_sha256"] == table["schema_sha256"]
              and ev["parser"] == table["parser"]["parser"]
              and ev["parser_version"] == table["parser"]["parser_version"],
              246, "issuer row differs from reviewed source")
        manifest = snapshot["manifest"]
        digest(manifest["digest"])
        check(all(manifest[k] == report["manifest"][k] for k in (
            "source", "review_source", "vintage", "opid_sha256", "county_mileage_sha256", "eia176_company_sha256")),
            246, "explanation uses another reviewed release")
    return issuer


def candidate(entry, panel, report, lookup):
    """Bind a selected link, not the first or highest-scoring alternative."""
    link_id = digest(entry["link_id"])
    data = entry["explain"]
    cut = panel["cut"]
    if "event" in data:
        check(data["event"] == "result" and data["anchor"] == cut["anchor"], 208,
              "explanation envelope is not a result at the requested anchor")
        data = data["data"]
    at = data["valid_at_unix_secs"]
    check(data["engine"] == "fpline-crosswalk::history::CrosswalkHistory::explain"
          and data["history_id"] == panel["history_id"] and data["cut_anchor_id"] == cut["anchor"]
          and data["cut"] == cut and type(at) is int, 208, "history or decision cut differs")
    scheme, identifier, cid = data["scheme"], data["identifier"], entry["cid"]
    check(scheme in GRAINS and token(identifier) and re.fullmatch(r"C[0-9]{6}", cid), 246, "invalid issuer pair")
    candidates = index(data["candidates"], "link_id")
    check(len(candidates) == data["candidate_count"] and link_id in candidates, 246, "unresolved link")
    row = candidates[link_id]
    available = row["available_to_decider"]
    check(contains(row["valid"], at) and type(row["recorded_sequence"]) is int
          and 0 < row["recorded_sequence"] <= cut["sequence"]
          and isinstance(available, list) and len(available) == 2 and all(type(n) is int for n in available)
          and available[0] <= available[1] <= cut["at"], 208, "link unavailable at cut")
    check(row["entity_kind"] == "company" and scheme != "cer_key_point" and token(row["entity_id"]),
          246, "a company respondent is required for CID comparisons")
    respondents = [r for r in data["respondents"] if r["company_id"] == row["entity_id"] and r["cid"] == cid
                   and contains(r["valid"], at) and set(r["forms"]) & {"FORM-2", "FORM-6"}
                   and 0 < r["recorded_sequence"] <= cut["sequence"]]
    check(respondents, 246, "no corresponding Form 2 or Form 6 respondent")
    evidence = index(data["evidence"], "evidence_id")
    check(len(evidence) == data["evidence_count"], 246, "incomplete evidence")
    facts = []
    for ev_id in sorted({i for r in respondents for i in r["evidence_ids"]}):
        ev = evidence[digest(ev_id)]
        if ev["locator"]["kind"] == "filing":
            fact = ev["locator"]["fact_id"]
            check(token(fact) and ev["retrieved_at"] <= cut["at"], 246, "missing filing evidence")
            facts.append({"fact_id": fact, "source_sha256": digest(ev["source_sha256"])})
    check(facts, 246, "filing locator required")
    refs = row["evidence_ids"]
    check(len(refs) == len(set(refs)) == row["evidence_count"] and set(refs) <= evidence.keys(),
          246, "incomplete link evidence")
    method = row["method"]
    confidence = probability(row["confidence_exact"])
    issuer_exact = method["type"] == "issuer_exact"
    if issuer_exact:
        check(method["evidence_id"] in refs and confidence == 1, 246, "unsupported exact assertion")
        selected = [method["evidence_id"]]
    else:
        check(method["type"] == "statistical" and probability(method["posterior"]) == confidence,
              246, "score and link disagree")
        selected = sorted(i for i in refs if (evidence[i]["snapshot"] or {}).get("grain") == GRAINS[scheme])
    state = row["state"]
    proposed = "conflicted" if state == "conflicted" else ("known" if confidence >= FLOOR else "estimated")
    check(row["proposed_state"] == proposed
          and state in ("conflicted", "known" if issuer_exact else "estimated"),
          246, "inconsistent or retired prediction")
    check(selected, 246, "issuer evidence required")
    quotes = index(data["untrusted"], "source_ref")
    issuers = []
    for ev_id in selected:
        ev = evidence[ev_id]
        check(type(ev["retrieved_at"]) is int and ev["retrieved_at"] <= available[0],
              208, "issuer evidence unavailable at link admission")
        if scheme in ID_FIELDS:
            reviewed = report["manifest"]["review_admission"]["available_to_decider"]["at"]
            check(reviewed <= available[0], 208, "source review postdates the link")
        issuers.append(source_snapshot(ev, data, quotes, report, lookup))
    review = {"cid": cid, "scheme": scheme, "identifier": identifier, "valid_at": at,
              "filings": facts, "issuers": issuers}
    return {"link_id": link_id, "entity_id": row["entity_id"], "review": review,
            "view_fingerprint": digest(data["view_fingerprint"]),
            "admission_witness": digest(row["admission_witness"]),
            "method_evidence": digest(method["evidence_id"] if issuer_exact else method["score_digest"]),
            "case_id": fingerprint(review), "valid": row["valid"], "recorded_sequence": row["recorded_sequence"],
            "available_to_decider": available, "method": method["type"], "evidence_ids": sorted(refs),
            "confidence": exact(confidence), "decile": min(9, int(confidence * 10)),
            "state": proposed, "decision_state": state,
            "scheme_pair": "ferc_cid/" + scheme}


def strata(row):
    return (row["state"], row["scheme_pair"], row["decile"])


def draw(rows, seed, size):
    """Round-robin over nonempty joint strata, with seeded order within each."""
    groups = defaultdict(list)
    for row in rows:
        groups[strata(row)].append(row)
    for group in groups.values():
        group.sort(key=lambda r: fingerprint([seed, r["link_id"]]), reverse=True)
    keys = sorted(groups, key=lambda k: fingerprint([seed, k]))
    # Cover each available marginal category before spending remaining slots.
    uncovered = {item for k in keys for item in enumerate(k)}
    sample = []
    while uncovered and len(sample) < size:
        key = max(keys, key=lambda k: len(uncovered.intersection(enumerate(k))))
        sample.append(groups[key].pop())
        uncovered.difference_update(enumerate(key))
        keys.remove(key)
    # Any stratum already used for coverage has had its first turn.
    order = keys + sorted((k for k in groups if k not in keys), key=lambda k: fingerprint([seed, k]))
    while order and len(sample) < size:
        for key in order:
            if groups[key] and len(sample) < size:
                sample.append(groups[key].pop())
        order = [k for k in order if groups[k]]
    return sorted(sample, key=lambda r: r["case_id"])


def freeze(panel, report, cut_at, captures=None):
    check(panel["schema"] == "fpline.crosswalk-panel/1" and panel["manifest"] == report["manifest"],
          246, "reviewed manifest, terms or vintage differ")
    cut = panel["cut"]
    check(set(cut) == {"at", "anchor", "sequence"} and token(cut["anchor"]) and token(panel["history_id"])
          and type(cut["sequence"]) is int and cut["sequence"] > 0
          and type(cut["at"]) is int and cut["at"] == cut_at, 208, "expected one pinned decision cut")
    builder, reviewer = panel["builder"], panel["reviewer"]
    check(sources.SCOPE.fullmatch(builder) and sources.SCOPE.fullmatch(reviewer)
          and reviewer.casefold() != builder.casefold(), 246, "reviewer cannot be the link author")
    seed = digest(panel["seed"])
    size = panel["sample_size"]
    check(type(size) is int and 100 <= size <= MAX_LINKS and isinstance(panel["links"], list)
          and 0 < len(panel["links"]) <= MAX_LINKS, 242, "invalid draw size or panel")
    lookup = {role: {str(r["row"]): r for r in report["tables"][role]["rows"]} for role in ("opid", "eia")}
    rows = []
    for entry in panel["links"]:
        if captures is not None:
            # Read original CLI stdout by content hash. Never treat a path
            # supplied by an untrusted explanation as a local filename.
            check(set(entry) == {"link_id", "cid", "explain_sha256"}, 242, "expected pinned explanation")
            sha = digest(entry["explain_sha256"])
            reply = read_json(captures / (sha + ".json"), sha, 1 << 20)
            check(reply.get("event") == "result", 246, "expected a saved CLI result")
            row = candidate(dict(entry, explain=reply), panel, report, lookup)
            row["explain_sha256"] = sha
        else:
            check(set(entry) == {"link_id", "cid", "explain"}, 242, "expected embedded explanation")
            row = candidate(entry, panel, report, lookup)
        rows.append(row)
    index(rows, "link_id")
    index(rows, "case_id")
    rows.sort(key=lambda r: r["link_id"])
    sampled = draw(rows, seed, size)
    counts = defaultdict(int)
    for row in sampled:
        counts[strata(row)] += 1
    return {"schema": "fpline.crosswalk-draw/1", "seed": seed, "history_id": panel["history_id"],
            "cut": cut, "manifest": report["manifest"], "builder": builder, "reviewer": reviewer,
            "population": len(rows), "population_sha256": fingerprint(rows), "requested": size,
            "sampled": len(sampled), "strata": [{"state": k[0], "scheme_pair": k[1], "decile": k[2],
                                                "support": n} for k, n in sorted(counts.items())],
            "bins": "[i/10,(i+1)/10), including 1 in bin 9", "sample": sampled}


def blind(frozen):
    # Only the issuer packet goes to the reviewer. Omit the seed, scores,
    # matcher evidence, predicted state, method and order of selection.
    return {"schema": "fpline.crosswalk-review/1", "reviewer": frozen["reviewer"],
            "draw_sha256": fingerprint(frozen),
            "cases": [dict(r["review"], case_id=r["case_id"]) for r in frozen["sample"]]}


def wilson(matches, n):
    if not n:
        return None
    z = 1.959963984540054
    center = matches + z * z / 2
    half = z * math.sqrt(matches * (n - matches) / n + z * z / 4)
    return [max(0.0, (center - half) / (n + z * z)), min(1.0, (center + half) / (n + z * z))]


def measurements(rows):
    """All threshold comparisons use rational arithmetic. Wilson is descriptive."""
    known = [r for r in rows if r["state"] == "known"]
    n = len(known)
    correct = sum(r["match"] for r in known)
    precision = Fraction(correct, n) if n else None
    bins = []
    for i in range(10):
        part = [r for r in rows if r["decile"] == i]
        support = len(part)
        matches = sum(r["match"] for r in part)
        item = {"decile": i, "support": support, "matches": matches, "state": "unsupported",
                "mean": None, "empirical": None, "gap": None, "wilson95": wilson(matches, support)}
        if support:
            mean = sum(Fraction(r["confidence"]) for r in part) / support
            empirical = Fraction(matches, support)
            gap = empirical - mean
            item.update(mean=exact(mean), empirical=exact(empirical), gap=exact(gap),
                        state="within" if abs(gap) <= TOLERANCE else "outside")
        bins.append(item)
    rates = {}
    for pair in sorted({r["scheme_pair"] for r in rows}):
        group = [r for r in rows if r["scheme_pair"] == pair]
        count = sum(r["state"] == "conflicted" for r in group)
        rates[pair] = {"conflicted": count, "support": len(group), "fraction": exact(Fraction(count, len(group)))}
    return {"known": {"correct": correct, "support": n, "precision": exact(precision) if n else None,
                      "wilson95": wilson(correct, n), "meets_floor": precision >= FLOOR if n else None},
            "deciles": bins, "calibrated": bool(rows) and all(b["state"] != "outside" for b in bins),
            "conflicts_by_pair": rates}


def score(frozen, labels):
    packet = blind(frozen)
    check(labels["schema"] == "fpline.crosswalk-labels/1" and labels["reviewer"] == frozen["reviewer"]
          and labels["packet_sha256"] == fingerprint(packet), 246, "reviewer or blind packet differs")
    by_case = index(labels["labels"], "case_id")
    check(by_case.keys() == {r["case_id"] for r in frozen["sample"]}, 246, "incomplete or extraneous labels")
    rows = []
    for row in frozen["sample"]:
        label = by_case[row["case_id"]]
        check(set(label) == {"case_id", "match"} and isinstance(label["match"], bool),
              242, "expected a Boolean issuer judgement")
        contradiction = row["method"] == "issuer_exact" and not label["match"]
        rows.append(dict(row, match=label["match"], contradicted_exact=contradiction))
    metrics = measurements(rows)
    reasons = []
    if len(rows) < 100:
        reasons.append("fewer_than_100_links")
    if not metrics["known"]["support"]:
        reasons.append("no_known_predictions")
    elif not metrics["known"]["meets_floor"]:
        reasons.append("known_precision_below_0.98")
    if not metrics["calibrated"]:
        reasons.append("supported_decile_outside_0.05")
    if any(r["contradicted_exact"] for r in rows):
        reasons.append("contradicted_issuer_exact")
    insufficient = len(rows) < 100 or not metrics["known"]["support"]
    outcome = "insufficient" if insufficient else ("failed" if reasons else "thresholds_met")
    return {"schema": "fpline.crosswalk-audit/1", "outcome": outcome, "reasons": reasons,
            "gate_qualified": False, "draw_sha256": packet["draw_sha256"], "reviewer": frozen["reviewer"],
            "assessed": len(rows), "links": rows, **metrics}


def run(args):
    report = sources.extract(args)
    panel = read_json(args.panel, args.panel_sha256, 128 << 20)
    frozen = freeze(panel, report, args.cut, args.captures)
    if args.mode == "draw":
        return frozen
    check(compare_digest(fingerprint(frozen), digest(args.draw_sha256)), 247, "changed draw")
    if args.mode == "blind":
        return blind(frozen)
    labels = read_json(args.labels, args.labels_sha256, 16 << 20)
    result = score(frozen, labels)
    return dict(result, panel_sha256=args.panel_sha256, labels_sha256=args.labels_sha256)


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("mode", choices=("draw", "blind", "score"))
    for name in ("panel", "panel-sha256", "manifest", "review", "review-sha256", *sources.KEYS):
        parser.add_argument("--" + name, required=True)
    parser.add_argument("--registry", default=sources.ROOT / "registries/sources.toml")
    parser.add_argument("--captures", type=Path, help="read pinned <sha256>.json CLI results from this directory")
    parser.add_argument("--cut", type=int, required=True)
    parser.add_argument("--sequence", type=int, required=True)
    parser.add_argument("--draw-sha256")
    parser.add_argument("--labels")
    parser.add_argument("--labels-sha256")
    args = parser.parse_args()
    if args.mode == "score":
        if not args.labels or not args.labels_sha256:
            parser.error("score requires --labels and --labels-sha256")
    elif args.labels is not None or args.labels_sha256 is not None:
        parser.error("only score reads labels")
    if (args.mode != "draw") != bool(args.draw_sha256):
        parser.error("provide the frozen --draw-sha256 for blind and score")
    try:
        result = run(args)
        data = encode(result)
    except sources.Refused as error:
        print(f"FPLINE-REF-{error.code}: {error}", file=sys.stderr)
        return 1
    except (ValueError, OSError, TypeError, KeyError, AttributeError, RecursionError, OverflowError):
        print("FPLINE-REF-246: missing or invalid panel, source, receipt or labels", file=sys.stderr)
        return 1
    sys.stdout.buffer.write(data)
    return 3 if result.get("outcome") in ("insufficient", "failed") else 0


if __name__ == "__main__":
    sys.exit(main())
