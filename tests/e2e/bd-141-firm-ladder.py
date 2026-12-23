"""BD-141 design run through the actual CLI, with an independent path-row oracle."""
from collections import defaultdict
from datetime import date
from fractions import Fraction
from hmac import compare_digest
import re
import time

import bd141_nbpl as nbpl
from firm_pilot import CANARIES, CID, COMMON, ROOT, SHA, Pilot, decode, digest, main, require
import testlog_v1 as tl

FILES = dict(COMMON, driver="tests/e2e/bd-141-firm-ladder.py", script="tests/e2e/bd-141-firm-ladder.sh",
             doc_s01="fixtures/wp15/ladder_s01_design.csv", doc_s02="fixtures/wp15/ladder_s02_design.csv",
             ka="fixtures/wp15/ka_cap_02_2025q2.csv", oracle="tests/e2e/bd141_nbpl.py",
             history="fixtures/wp15/ka_cap_02_2025q2.ndjson",
             ladder_schema="crates/fpline-cli/catalog/firm-ladder-show.schema.json")
FAULTS = {
    "key": (342, "keyless"), "archive": (340, "route"), "filer": (242, "filer_scope"),
    "expiry": (151, "expiry"), "substitution": (614, "receipt"), "wrong_document": (614, "document"),
    "unknown": (340, "terms"), "missing": (201, "coverage"), "quarter": (201, "period"),
    "future": (208, "anchor"), "narrow": (344, "value_only"), "revoked": (344, "disclosure"),
    "revoked_future": (344, "cut_disclosure"), "vintage": (221, "vintage"),
}
INGEST = {
    slot: [("capture", 4), ("key", 342), ("archive", 340), ("filer", 242),
           ("index", 4 if slot == "s01" else 11)]
          + ([("expiry", 151)] if slot == "s01" else [])
          + [("join", 4), ("substitution", 614), ("load", 3), ("wrong_document", 614),
             ("parent", 1), ("replay", 3)]
          + ([("resubmission", 3), ("restart", 2)] if slot == "s01" else [("restart", 1)])
    for slot in CID
}
SUITE = Pilot("141", FILES, ("s01", "s02", "p313", "tariff", "ka", "doc_s01", "doc_s02"),
              {"firm.ladder.show": "ladder_schema", "firm.right.show": "right_schema"},
              FAULTS, INGEST, (34, 66, 26), CANARIES.union(("parent.invalid", "DESIGN-Q4-")))
DAY = date(2026, 10, 1)
SYSTEMS = {"s01": "SYS-GAS-1", "s02": "SYS-GAS-2"}


def retained_history(registries, pin):
    # The worker compares retained cells with a prior operator run. Only
    # the export reader can attest the original rows and duplicate policy.
    case = nbpl.check()
    require(case["historical_only"] and case["source"] == "projection_only")
    history = ROOT / FILES["history"]
    payload = history.read_bytes()
    raw, trace = tl.validate_log_bytes(payload, expected_bead="BD-141", expected_bin_digests={},
                                       log_path=history, registries=registries)
    require(compare_digest(raw, pin), "V-06")
    rows = [decode(line) for line in payload.splitlines()]
    require([r["step"] for r in rows] == ["run.start", "ka.same_export", "ka.by_expiry", "run.end"])
    require(all(r["verdict"] == "PASS" for r in rows))
    require(rows[0]["inputs"]["archive_sha256"] == "sha256:" + nbpl.ORIGINAL)
    require(rows[1]["observed"] == tl.capture_typed_value(case["observed"]))
    require(rows[2]["observed"] == tl.capture_typed_value(nbpl.expiry_ladder(nbpl.FIXTURE.read_bytes())))
    return case, raw, trace


def historical(log):
    start = time.monotonic_ns()
    case, raw, trace = retained_history(log.registries, log.pins["history"])
    log.emit("ka.projection_only", nbpl.EXPECTED, case["observed"], (time.monotonic_ns() - start) / 1e6,
             extra=dict(ka=log.pins["ka"], oracle=log.pins["oracle"], history=raw, history_trace=trace),
             gate="KA-CAP-02", stage=None)


def exact(q):
    require(set(q) == {"numerator", "denominator"})
    n, d = q["numerator"], q["denominator"]
    x = Fraction(int(n), int(d))
    require(x >= 0 and (str(x.numerator), str(x.denominator)) == (n, d))
    return x


def verify_right(log, slot, i, item, anchor, snapshot, prior):
    prefix = "revised_" if prior is not None else ""
    data, at = log.cli(slot, f"{prefix}right{i}", ["right", "show", item["cr"], "--as-of", anchor])
    body = data["right"]
    require(at == anchor and data["right_id"] == item["cr"] and compare_digest(item["cr"], "cr_" + digest(body)[7:])
            and data["snapshot"] == snapshot and body["scope"]["system"] == SYSTEMS[slot])
    if prior is None:
        require(body["supersedes"] is None)
    else:
        require(body["supersedes"] in prior)
        prior.remove(body["supersedes"])
    detail, = body["details"]
    require(detail["ff"] == item["ff"] and detail["grain"] == "contract_path_detail"
            and detail["evidence"] == "Reported")
    citation, = [row for row in body["evidence"] if row["ff"] == detail["ff"]]
    require(citation["source"] == "ebb.ioc" and citation["sha256"] == SHA[slot]
            and citation["vintage"] == ("original" if prior is None else "resubmitted-1")
            and citation["known"] == body["as_known"])
    terms = body["terms"]
    if terms["kind"] == "firm_storage":
        require(item["role"] == "storage" and detail["mdq"] == {"state": "unknown"})
        return None
    require(terms["kind"] == "firm_transport" and item["role"] == "included")
    amount = detail["mdq"]["amount"]
    mdq = Fraction(amount["token"])
    require(exact(amount["value"]) == mdq and amount["unit"] == "Dth"
            and detail["mdq"]["clause"] == "CLAUSE-design-day")
    return (terms["contract"], date.fromisoformat(terms["term"]["last_service_date"]), mdq,
            body["findings"]["rate_basis"]["kind"], terms["holder"]["affiliate"])


def verify_rows(log, slot, result, anchor, trace, original=None):
    revised = original is not None
    snapshot = (trace["resubmission"] if revised else trace)["snapshot"]
    prior = None
    ladder = result["ladder"]
    evidence = ladder["evidence"]
    if revised:
        prior = {e["cr"] for e in original["evidence"] if e["cr"] is not None}
        require(len(prior) == 3 and prior.isdisjoint(e["cr"] for e in evidence))
        require({e["ff"] for e in original["evidence"]}.isdisjoint(e["ff"] for e in evidence))
    require(ladder["schema"] == "fpline.firm-path-ladder/1" and ladder["grain"] == "posted_transport_path_rows"
            and ladder["snapshot"] == snapshot and ladder["unit"] == "Dth/d"
            and ladder["contract_day"] == "CLAUSE-design-day" and ladder["day_count"] == "Actual/365.25"
            and ladder["system"] == SYSTEMS[slot] and ladder["cid"] == CID[slot]
            and ladder["as_of"] == DAY.isoformat() and ladder["vintage"] == ("resubmitted-1" if revised else "original")
            and ladder["source_sha256"] == SHA[slot] and ladder["complete"] is (slot == "s02"))
    ids = [e["ff"] for e in evidence]
    require(ids == sorted(set(ids)) and all(ff.startswith("ff_") and ff[3:] in trace["ff"] for ff in ids))
    require(len(evidence) == (4 if slot == "s01" else 3))
    paths, unknown = {}, []
    rights = set()
    for i, item in enumerate(evidence):
        if item["role"] == "unknown_end":
            require(item["cr"] is None and item["refusal"] == 151)
            unknown.append(i)
            continue
        require(item["refusal"] is None and item["cr"] not in rights)
        path = verify_right(log, slot, len(rights), item, anchor, snapshot, prior)
        rights.add(item["cr"])
        if path is not None:
            paths[i] = path
    require(not prior and len(rights) == 3 and len(paths) == 2 and len(unknown) == int(slot == "s01"))
    require(ladder["unknown_end"] == {"citations": unknown, "count": len(unknown)})
    start = time.monotonic_ns()
    contracts, by_expiry = set(), defaultdict(list)
    path_mdq = weighted = negotiated = affiliated = Fraction(0)
    for i, (contract, end, mdq, rate, affiliate) in paths.items():
        contracts.add(contract)
        by_expiry[end.year].append(i)
        path_mdq += mdq
        weighted += mdq * max(0, (end - DAY).days)
        negotiated += mdq if rate == "negotiated" else 0
        require(type(affiliate) is bool)
        affiliated += mdq if affiliate else 0
    require([b["year"] for b in ladder["by_expiry"]] == sorted(by_expiry))
    for bucket in ladder["by_expiry"]:
        indices = by_expiry[bucket["year"]]
        require(bucket["citations"] == indices and exact(bucket["path_mdq"]) == sum(paths[i][2] for i in indices))
        require(sorted(b["basis"] for b in bucket["rates"]) == sorted({paths[i][3] for i in indices}))
        for rate in bucket["rates"]:
            ids = [i for i in indices if paths[i][3] == rate["basis"]]
            require(rate["citations"] == ids and exact(rate["path_mdq"]) == sum(paths[i][2] for i in ids))
    totals = ladder["totals"]
    require(totals["citations"] == list(paths))
    for label, amount in (("negotiated", negotiated), ("affiliate", affiliated)):
        require(exact(totals[label]["yes_path_mdq"]) == amount and exact(totals[label]["unknown_path_mdq"]) == 0)
    term = weighted * 4 / (1461 * path_mdq)
    expected = dict(path_rows=len(paths), contracts=len(contracts), path_mdq=str(path_mdq),
                    warcl=str(term), negotiated=str(negotiated / path_mdq), affiliate=str(affiliated / path_mdq),
                    unknown_end=len(unknown), expiry_years=sorted(by_expiry))
    observed = dict(path_rows=totals["path_rows"], contracts=totals["contracts"],
                    path_mdq=str(exact(totals["path_mdq"])), warcl=str(exact(totals["warcl_years"])),
                    negotiated=str(exact(totals["negotiated"]["share"])),
                    affiliate=str(exact(totals["affiliate"]["share"])),
                    unknown_end=ladder["unknown_end"]["count"], expiry_years=[b["year"] for b in ladder["by_expiry"]])
    step = "rows." + slot + ("_revised" if revised else "")
    log.emit(step, expected, observed, (time.monotonic_ns() - start) / 1e6)
    if slot == "s01":
        require(path_mdq == 2501 and negotiated == 2501 and list(by_expiry) == [2029])
        require(term == Fraction((date(2029, 10, 31) - DAY).days * 4, 1461))
    else:
        require(path_mdq == 1800 and negotiated == 900 and sorted(by_expiry) == [2028, 2029])
        require(term == Fraction(sum((date(y, 9, 30) - DAY).days for y in (2028, 2029)) * 2, 1461))
    require(len(contracts) == 1 and affiliated == 0)
    return term


def verify_parent(log, slot, result, term):
    start = time.monotonic_ns()
    comp = result["comparison"]
    ref = comp["disclosure"]
    review = ref["review"]
    doc = (ROOT / FILES["doc_" + slot]).read_bytes()
    statement = doc[slice(*review["statement"])]
    years_text = doc[slice(*review["years"])].decode("ascii")
    require(review["document"] == SHA["doc_" + slot] and statement == doc.splitlines()[1]
            and tl.blake3_bytes(statement)[7:] == ref["scope_evidence"]
            and review["filing"].encode() == statement.split(b",")[0]
            and review["period_end"] == comp["period_end"] == "2026-12-31"
            and review["measured_at"] == DAY.isoformat() and review["mdq_weighted"] is True
            and review["explanation"] is ref["explanation_evidence"] is None)
    require(comp["gate"] == "GATE-CAP-01" and comp["gating_from"] == "M4"
            and comp["thresholds"] == dict(minimum_pipelines=10, minimum_within_pct=70,
                                           kill_above_unexplained_pct=50)
            and comp["ladder_digest"] == result["ladder_digest"] and comp["snapshot"] == result["snapshot"])
    for k in ("receipt", "terms", "admission"):
        require(re.fullmatch(r"[0-9a-f]{64}", ref[k]) and int(ref[k], 16))
    require(years_text == ("2.50" if slot == "s02" else "3.75") and exact(ref["years"]) == Fraction(years_text))
    eligible = slot == "s02"
    if eligible:
        require(review["system"] == SYSTEMS[slot] and review["entities"] == [CID[slot]])
        delta = abs(term - Fraction(years_text))
        require(delta > 0)
        expected = dict(status="compared", reason="aligned", denominator=1, delta=str(delta),
                        within=delta <= Fraction(3, 2), unexplained=delta > 3)
    else:
        require(review["system"] is None and review["entities"] == sorted(CID.values()))
        require(all(comp[key] is None for key in ("delta_years", "within_1_5", "over_3_unexplained")))
        expected = dict(status="undecidable", reason="entity_scope", denominator=0)
    observed = {key: comp[key] for key in ("status", "reason", "denominator", "class")}
    expected["class"] = "record"
    if eligible:
        observed.update(delta=str(exact(comp["delta_years"])), within=comp["within_1_5"],
                        unexplained=comp["over_3_unexplained"])
    log.emit("comparison." + slot, expected, observed, (time.monotonic_ns() - start) / 1e6,
             extra={"receipt": "blake3:" + ref["receipt"], "statement": "blake3:" + ref["scope_evidence"]})


def pin_result(log, result):
    for field in ("ladder", "comparison"):
        key = field + "_digest"
        actual = digest(result[field])
        require(compare_digest(actual, "blake3:" + result[key]), "V-06")
        log.inputs[key] = actual


def exercise(log, slot, row):
    trace = row["trace"]
    args = ["ladder", "show", "--cid", CID[slot], "--as-of", "2026Q4"]
    pinned = [*args, "--anchor", row["anchor"]] if slot == "s01" else args
    result, anchor = log.cli(slot, "ladder", pinned)
    require(result["cid"] == CID[slot] and result["snapshot"] == trace["snapshot"]
            and result["quarter"] == DAY.isoformat() and result["at_admission"] == "historical"
            and result["source_anchor"] == row["anchor"] and result["rejected_details"] == int(slot == "s01")
            and result["refusals"] == ({"151": 1} if slot == "s01" else {}))
    pin_result(log, result)
    term = verify_rows(log, slot, result, anchor, trace)
    verify_parent(log, slot, result, term)
    repeated, at = log.cli(slot, "repeat", [*args, "--anchor", anchor, "--vintage-policy", "latest-at-cut"])
    require(at == anchor and repeated == result)
    newest = anchor
    if slot == "s01":
        revision = trace["resubmission"]
        newest = revision["anchor"]
        require(anchor == row["anchor"] and newest != anchor)
        log.cli(slot, None, args, "vintage")
        latest, at = log.cli(slot, "latest", [*args, "--anchor", newest, "--vintage-policy", "latest-at-cut"])
        require(at == newest == latest["source_anchor"] and latest["snapshot"] == revision["snapshot"]
                and latest["source_sequence"] > result["source_sequence"]
                and latest["refusals"] == result["refusals"] and latest["rejected_details"] == 1)
        pin_result(log, latest)
        require(verify_rows(log, slot, latest, newest, trace, result["ladder"]) == term)
        absent = latest["comparison"]
        require(absent["reason"] == "disclosure_unavailable" and absent["denominator"] == 0
                and absent["disclosure"] is None and absent["status"] == "undecidable")
        pin_result(log, result)
    original, at = log.cli(slot, "original", [*args, "--anchor", newest, "--vintage-policy", "originally-filed"])
    require(at == newest and original == result)
    for fault, issuer in (("unknown", "C900998"), ("missing", "C900999")):
        log.cli(slot, None, [*args[:3], issuer, *args[4:]], fault)
    log.cli(slot, None, [*args[:-1], "2026Q3"], "quarter")
    log.cli(slot, None, [*args, "--anchor", row["before"]], "future")
    withheld, at = log.cli(slot, "withheld", [*args, "--anchor", anchor])
    require(at == anchor and withheld["ladder"] == result["ladder"]
            and withheld["ladder_digest"] == result["ladder_digest"]
            and withheld["comparison_digest"] != result["comparison_digest"]
            and compare_digest(withheld["comparison_digest"], digest(withheld["comparison"])[7:]))
    comp = withheld["comparison"]
    require(comp["reason"] == "disclosure_unavailable" and comp["denominator"] == 0
            and comp["status"] == "undecidable" and comp["disclosure"] is None
            and all(comp[k] is None for k in ("delta_years", "within_1_5", "over_3_unexplained")))
    log.cli(slot, None, [*args, "--anchor", anchor], "narrow")
    log.cli(slot, None, [*args, "--anchor", anchor], "revoked")
    log.cli(slot, None, [*args, "--anchor", row["before"]], "revoked_future")


if __name__ == "__main__":
    main(SUITE, exercise, historical)
