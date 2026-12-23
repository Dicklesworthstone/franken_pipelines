"""BD-138. Check the frozen calendar, right projections and the CER series through fpline."""
from firm_pilot import CID, COMMON, SHA, Pilot, digest, main, require

DATES = {"s01": ["2028-03-31", "2029-10-31", "2029-10-31"],
         "s02": ["2028-06-01", "2028-09-30", "2029-09-30"]}
FILES = dict(COMMON, driver="tests/e2e/bd138_cr_pilot.py", script="tests/e2e/bd138_cr_pilot.sh",
             s03="fixtures/wp15/keystone_committed_design.csv",
             events_schema="crates/fpline-cli/catalog/firm-event-list.schema.json")
FAULTS = {
    "key": (342, "keyless"), "archive": (340, "route"), "filer": (242, "filer_scope"),
    "expiry": (151, "expiry"),
    "substitution": (614, "receipt"), "field": (344, "series"), "unknown": (340, "terms"),
    "missing": (201, "coverage"), "future": (208, "anchor"), "narrow": (344, "value_only"),
    "revoked": (344, "disclosure"),
    "revoked_future": (344, "cut_disclosure"), "revoked_right": (344, "right_disclosure"),
}
INGEST = {
    "s01": [("capture", 3), ("key", 342), ("archive", 340), ("filer", 242), ("index", 4), ("expiry", 151),
            ("join", 4), ("substitution", 614), ("load", 3), ("replay", 3), ("restart", 1)],
    "s02": [("capture", 3), ("key", 342), ("archive", 340), ("filer", 242), ("index", 11),
            ("join", 4), ("substitution", 614), ("load", 3), ("replay", 3), ("restart", 1)],
    "s03": [("capture", 2), ("join", 4), ("field", 344), ("replay", 2)],
}
UNKNOWN = {"state": "unknown"}
SUITE = Pilot("138", FILES, ("s01", "s02", "s03", "tariff", "p313"),
              {"firm.event.list": "events_schema", "firm.right.show": "right_schema"},
              FAULTS, INGEST, (31, 56, 24))


def verify_right(slot, event, events, result, trace):
    right = result["right"]
    relevant = [e for e in events if e["right_id"] == event["right_id"]]
    require(sorted(result["events"], key=lambda e: e["event_date"]) == relevant)
    expiry, = [e for e in relevant if e["kind"] == "contract_expiry"]
    require(result["right_id"] == event["right_id"]
            and result["snapshot"] == trace["snapshot"] and result["legal_fact_id"] == expiry["legal_fact_id"]
            and result["right_id"] == "cr_" + digest(right).split(":")[1])
    require(right["jurisdictional_basis"] == "Part284" and right["legal_status"] == "filed"
            and right["parent"] is None and right["deliverability_envelope"] is None)
    terms, findings = right["terms"], right["findings"]
    require(terms["term"]["last_service_date"] == expiry["event_date"])
    require(all(terms[k] == UNKNOWN for k in ("recall", "disposition", "operating_status", "continuation_exercised")))
    rows = right["details"]
    require(len(rows) == 1 and rows[0]["grain"] == "contract_path_detail" and rows[0]["evidence"] == "Reported")
    citations = {e["ff"]: e for e in right["evidence"]}
    require(all(x.startswith("ff_") and x[3:] in trace["ff"] for x in citations))
    require(set([rows[0]["ff"], *rows[0]["related"]]) <= set(citations))
    index = citations[rows[0]["ff"]]
    require(index["sha256"] == SHA[slot] and index["source"] == "ebb.ioc" and index["vintage"] == "original")
    require(len([x for x in citations.values() if x["source"] == "ferc.form2.313" and x["sha256"] == SHA["p313"]]) == 3)
    page = findings["page313"]
    require(page["grain"] == "respondent_period" and page["currency"] == "USD")
    for metric, d in zip(("negotiated", "discounted"), (4, 8) if slot == "s01" else (8, 4)):
        require(page[metric]["share"] == {"numerator": "1", "denominator": str(d)})
    if slot == "s01" and terms["kind"] == "firm_storage":
        require(terms["msq"]["token"] == "00420" and terms["msq"]["unit"] == "Mcf" and terms["mdq"] == UNKNOWN)
    else:
        require(terms["kind"] == "firm_transport" and terms["mdq"] == rows[0]["mdq"])
        require(terms["mdq"]["basis"] == "ContractDay" and terms["mdq"]["amount"]["unit"] == "Dth"
                and terms["mdq"]["amount"]["token"] == ("0001250.50" if slot == "s01" else "000900"))
        require(terms["contract"] == ("CTR-000427" if slot == "s01" else "CTR-000007"))
    schedule = terms["schedule"]
    if schedule in ("FT", "TF"):
        require(findings["schedule"]["schedule"] == schedule
                and citations[findings["schedule"]["ff"]]["source"] == "ferc.etariff")
    else:
        require(findings["schedule"] == UNKNOWN)
    rate = findings["rate_basis"]
    if schedule == "TF":
        require(len(terms["path"]["receipts"]) == 1 and len(terms["path"]["deliveries"]) == 2)
        require(rate == {"kind": "max_recourse", "component": "CLAUSE-rate"})
        require(len(relevant) == 2 and relevant[0]["kind"] == "rofr_window" and relevant[1] == expiry)
        notice = relevant[0]
        require(notice["legal_fact_id"] == findings["agreement"]["lf"] != expiry["legal_fact_id"])
        window = {"opens": "2028-06-01", "closes_exclusive": "2028-09-01"}
        require(findings["rofr"] == {"eligible": True, "clause": "CLAUSE-notice", "notice_window": window})
        require(notice["event_date"] == window["opens"] and notice["closes_exclusive"] == window["closes_exclusive"]
                and notice["clause"] == "CLAUSE-notice")
    else:
        require(relevant == [expiry] and findings["rofr"] == findings["agreement"] == UNKNOWN)
        if schedule in ("FT", "TF-B"):
            require(rate["kind"] == "negotiated" and rate["value_evidence"] == "Assumed" and rate["value"] == UNKNOWN)
        else:
            require(rate == UNKNOWN)
    if schedule == "TF-B":
        require(len(terms["holder"]["agent"]) == 1 and len(terms["path"]["other"]) == 1)
    return terms


def exercise(log, slot, row):
    cid = CID[slot]
    trace = row["trace"]
    listing = ["event", "list", "--cid", cid, "--horizon", "36m"]
    result, anchor = log.cli(slot, "list", listing)
    n = len(DATES[slot])
    require(result["snapshot"] == trace["snapshot"] and result["source_anchor"] == row["anchor"]
            and result["quarter"] == "2026-10-01" and result["at_admission"] == "historical"
            and result["total"] == n and result["cid"] == cid and result["offset"] == 0
            and result["from"] == "2026-11-30" and result["until_exclusive"] == "2029-11-30"
            and result["next_offset"] is None and result["refusals"] == ({"151": 1} if slot == "s01" else {}))
    events = result["events"]
    count = 3 if slot == "s01" else 2
    require([e["event_date"] for e in events] == DATES[slot] and len({e["right_id"] for e in events}) == count)
    require(sum(e["kind"] == "contract_expiry" for e in events) == count)
    require(len({e["event_id"] for e in events}) == n and all(e["event_id"] == "pev_" + e["digest"][:16]
            and (e["kind"], e["legal_status"]) in (("contract_expiry", "filed"), ("rofr_window", "final"))
            for e in events))
    terms = []
    for i, event in enumerate(events):
        page, page_anchor = log.cli(slot, f"page{i}", [*listing, "--as-of", anchor, "--limit", "1",
                                                      "--row-offset", str(i), "--vintage-policy", "2026-10-01"])
        require(page_anchor == anchor and page["events"] == [event] and page["offset"] == i
                and page["next_offset"] == (i + 1 if i + 1 < n else None))
        right, at = log.cli(slot, f"right{i}", ["right", "show", event["right_id"], "--as-of", anchor])
        require(at == anchor)
        terms.append(verify_right(slot, event, events, right, trace))
    if slot == "s01":
        require(terms[1]["path"]["receipts"] == terms[2]["path"]["receipts"]
                and terms[1]["path"]["deliveries"] != terms[2]["path"]["deliveries"])
    repeat, at = log.cli(slot, "repeat", [*listing, "--as-of", anchor, "--vintage-policy", "latest-at-cut"])
    require(repeat == result and at == anchor)
    for fault, other in (("unknown", "C900998"), ("missing", "C900999")):
        log.cli(slot, None, ["event", "list", "--cid", other, "--horizon", "36m"], fault)
    log.cli(slot, None, [*listing, "--as-of", row["before"]], "future")
    log.cli(slot, None, [*listing, "--as-of", anchor], "narrow")
    log.cli(slot, None, [*listing, "--as-of", anchor], "revoked")
    # The same query which previously revealed a later cut now requires
    # permission. The exact content address also conveys no authority.
    log.cli(slot, None, [*listing, "--as-of", row["before"]], "revoked_future")
    log.cli(slot, None, ["right", "show", events[0]["right_id"], "--as-of", anchor], "revoked_right")


if __name__ == "__main__":
    main(SUITE, exercise)
