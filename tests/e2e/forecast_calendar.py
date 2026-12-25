"""Read-only BD-964 audit. A reviewed roster and a separate attempt export
are inputs to replay. Neither is a source of receipt or publication times.

The private roster names gas and oil CIDs plus frozen target cards. Attempts
reference a card by its digest and a commitment by all 256 bits. An explicit
miss has a null commitment and a digest of its retained reason. A missing
card or commitment never drops an obligation. Only CLI reads at one anchor
can supply the evidence. The output contains no opening or respondent name.
"""
from collections import Counter
from hmac import compare_digest
import re
import struct

import testlog_v1 as tl


START = 1798761600
Q1_END = 1806537600
YEAR_END = 1830297600
# Derive the universe independently from the producer's list of attempts.
ROUTES = {
    "gas": (("3-Q", "page520_fuel", "Dth"), ("3-Q", "page520_filed_lauf", "Dth"),
            ("2", "page520_fuel", "Dth"), ("2", "page520_filed_lauf", "Dth")),
    "oil": (("6-Q", "operating_revenue", "USD"), ("6", "page700_cos", "USD"),
            ("6", "page700_revenue", "USD"), ("6", "page700_barrel_miles", "bbl-mi")),
}
UNSUPPORTED = ("6-Q/page700_cos", "6-Q/page700_barrel_miles")
LAWS = {"gaussian": 1, "interval": 2, "discrete": 4, "mixture": 6}
SEARCH = "ferc.ecollection.original-publication/1"


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def digest(obj):
    return tl.blake3_bytes(tl.canonical_json(obj).encode())


def raw(hex_value):
    require(isinstance(hex_value, str) and re.fullmatch("[0-9a-f]{64}", hex_value)
            and hex_value != "0" * 64, "invalid digest")
    return bytes.fromhex(hex_value)


def instant(value):
    require(isinstance(value, int) and not isinstance(value, bool) and 0 < value < 2**63, "invalid UTC bound")
    return value


def earliest(target, observations):
    """Support intervals are already UTC, including local day and DST bounds.
    The lower bound of the union, never acquisition order, limits eligibility.
    """
    lower = None
    for identity, lo, hi in observations:
        if identity != target:
            continue
        require(instant(lo) <= instant(hi), "reversed disclosure interval")
        lower = lo if lower is None else min(lower, lo)
    return lower


def compare(cutoff, receipt, boundary):
    """Report the two tests independently even if the other one fails."""
    if boundary is None:
        return None, None
    info = None if cutoff is None else instant(cutoff) < instant(boundary)
    if receipt is None:
        return info, None
    lo, hi = receipt
    require(instant(lo) <= instant(hi), "reversed receipt interval")
    return info, instant(hi) < instant(boundary)


def clocks(as_of, cutoff=None, receipt=None, disclosure=None, nowcast=False):
    expired = instant(as_of) >= START
    info, before = compare(cutoff, receipt, START)
    public_info, public_before = compare(cutoff, receipt, disclosure)
    if nowcast:
        state, reason = "nowcast", "nowcast_at_issue"
    elif info is False:
        state, reason = "missed", "cutoff_in_period"
    elif before is False:
        state, reason = "missed", "receipt_overlaps_start" if receipt[0] < START else "receipt_in_period"
    elif public_info is False or public_before is False:
        state, reason = "missed", "not_before_publication"
    elif receipt is None or cutoff is None:
        state, reason = ("missed" if expired else "pending"), "missing_timing_evidence"
    elif cutoff >= receipt[0] or receipt[1] >= as_of:
        state, reason = "excluded", "unproved_order"
    elif disclosure is None:
        state, reason = "pending", "awaiting_first_publication"
    else:
        state, reason = "candidate", "timing_only"
    return dict(state=state, reason=reason, cutoff=cutoff, receipt=receipt, disclosure=disclosure,
                info_before_start=info, receipt_before_start=before,
                info_before_publication=public_info, receipt_before_publication=public_before)


def roster(enrollment, expected):
    require(compare_digest(digest(enrollment), expected), "roster changed")
    routes, unsupported = {}, []
    for sector, minimum in (("gas", 40), ("oil", 50)):
        members = enrollment[sector]
        require(isinstance(members, list) and len(members) == len(set(members)) >= minimum,
                "duplicate or incomplete cohort")
        for index, cid in enumerate(sorted(members)):
            require(re.fullmatch(r"C[0-9]{6}", cid), "invalid respondent")
            alias = f"{sector}.{index + 1}"
            for form, quantity, unit in ROUTES[sector]:
                route = form + "/" + quantity
                routes[cid, route] = (alias, form, quantity, unit)
            if sector == "oil":
                unsupported.extend(dict(member=alias, route=route, reason="no_quarterly_analogue")
                                   for route in UNSUPPORTED)
    cards = {}
    for card in enrollment["targets"]:
        key = card["respondent_id"], card["route"]
        require(key in routes and key not in cards, "duplicate or unexpected target")
        _, form, quantity, unit = routes[key]
        quarterly = form.endswith("-Q")
        require((card["form"], card["quantity"], card["unit"]) == (form, quantity, unit)
                and instant(card["start"]) == START and instant(card["end"]) == (Q1_END if quarterly else YEAR_END)
                and card["vintage"] == "first_published", "wrong filing coordinate")
        require(card["support"] in (("direct_quarter", "q1_ytd") if quarterly else ("annual",)),
                "unsupported duration")
        if card["support"] == "q1_ytd":
            require(card.get("q1_equivalence_proof"), "year-to-date target without proof that it equals the quarter")
            raw(card["q1_equivalence_proof"])
        for name in ("concept", "context", "question_id", "source_locator", "input_anchor"):
            require(isinstance(card[name], str) and card[name].strip(), "missing selector")
        raw(card["source_policy"])
        raw(card["time_policy"])
        instant(card["cutoff"])
        require(card["law"] in LAWS, "unsupported scoring law")
        cards[key] = card
    return routes, cards, unsupported


def lp(value):
    data = value.encode()
    return struct.pack("<Q", len(data)) + data


def check_opening(body, card, commitment, world):
    """Check the disclosed bytes, independently encode the frozen rule and
    compare the committed prefix through the quantity and unit. The service
    replays and validates the full law from its own retained CAS record.
    """
    reg = body["registration"]
    opening = body["opening"]
    nonce = raw(opening["nonce_hex"])
    record = bytes.fromhex(opening["canonical_record_hex"])
    require(len(set(nonce)) > 1 and compare_digest(tl.blake3_hex(b"fpline.fc.v1" + nonce + record), commitment)
            and compare_digest(body["commitment_digest"], commitment) and body["registration_id"] == "fc_" + commitment[:16],
            "blinded commitment mismatch")
    policy = dict(source_locator=card["source_locator"], target_end_unix_secs=card["end"],
                  vintage="first_published", first_disclosure_search=SEARCH,
                  information_cutoff_unix_secs=card["cutoff"], source_policy=card["source_policy"],
                  time_policy=card["time_policy"])
    identity = lp(world) + lp(card["question_id"]) + lp(card["respondent_id"])
    rule = (b"fpline.forecast.resolution-rule.v1\0" + identity + lp(card["source_locator"])
            + struct.pack("<qqB", START, card["end"], 1) + lp(SEARCH) + struct.pack("<q", card["cutoff"])
            + raw(card["source_policy"]) + raw(card["time_policy"]))
    binding = "fpline.forecast.resolution-rule.v1:" + rule.hex()
    prefix = (b"fpline.forecast.registration.v2\0" + identity + lp(card["input_anchor"])
              + lp(reg["author_principal"]) + lp("observable") + struct.pack("<q", START) + lp(binding)
              + bytes([LAWS[card["law"]]]) + lp(card["quantity"]) + lp(card["unit"]))
    require(record.startswith(prefix) and reg["resolution_policy"] == policy
            and reg["disclosure_search_rule"] == binding and reg["world"] == world
            and reg["anchor_id"] == card["input_anchor"] and reg["target_start_unix_secs"] == START
            and reg["question_id"] == card["question_id"] and reg["respondent_id"] == card["respondent_id"]
            and all(reg["law"][k] == v for k, v in (("quantity", card["quantity"]), ("unit", card["unit"]),
                                                    ("kind", card["law"])))
            and isinstance(reg["is_nowcast_at_issue"], bool)
            and record[-1] == int(reg["is_nowcast_at_issue"]) and reg["is_nowcast_at_issue"] is body["is_nowcast_at_issue"],
            "registration differs from frozen target")
    return tl.blake3_hex(rule)


def audit(enrollment, roster_pin, attempts, attempt_pin, cut, read):
    """Read each opening privately. Use a retained proof only, never a submitted
    log proof. A denied registration aborts the whole read as in the service.
    read(step, argv, verb, allow_unavailable) returns None only for REF-608.
    """
    routes, cards, unsupported = roster(enrollment, roster_pin)
    require(compare_digest(digest(attempts), attempt_pin), "attempt export changed")
    world = enrollment["world"]
    indexed, ids = {}, set()
    for attempt in attempts:
        key = attempt["respondent_id"], attempt["route"]
        require(key in cards and key not in indexed and compare_digest(attempt["card_digest"], digest(cards[key])),
                "unknown, duplicate or retargeted attempt")
        indexed[key] = attempt
        commitment = attempt["commitment"]
        if commitment is None:
            raw(attempt["miss_reason_digest"])
            continue
        raw(commitment)
        rid = "fc_" + commitment[:16]
        require(rid not in ids, "reused registration")
        ids.add(rid)
    anchor = read("cut", ["anchor", "show", "--anchor", cut], "anchor.show", False)
    require(anchor["anchor_id"] == cut and anchor["lane"] == "operator", "wrong audit cut")
    date = instant(anchor["cut_earliest_unix_secs"])
    rows = []
    checked, eligible = {}, set()
    anchor_digest = None
    for key, (alias, *_) in routes.items():
        card = cards.get(key)
        attempt = indexed.get(key)
        commitment = attempt["commitment"] if attempt else None
        row = dict(member=alias, route=key[1], as_of=date, commitment=commitment,
                   counted=False, receipt_proof=None, disclosure_proof=None,
                   search=None if not card else dict(card=digest(card), source_policy=card["source_policy"],
                                                     rule=SEARCH, anchor=cut))
        rows.append(row)
        if not commitment:
            row.update(clocks(date))
            row["reason"] = "missing_attempt" if card else "missing_target"
            if attempt:
                row.update(reason="recorded_miss", miss_reason_digest=attempt["miss_reason_digest"])
            continue
        rid = "fc_" + commitment[:16]
        show = ["forecast", "show", rid, "--as-of", cut]
        timing = read("timing", show + ["--verify-receipt"], "forecast.show", True)
        body = timing if timing is not None else read("opening", show, "forecast.show", False)
        rule = check_opening(body, card, commitment, world)
        row.update(target_rule=rule, time_policy=card["time_policy"])
        anchor_digest = anchor_digest or body["cut_anchor_digest"]
        require(body["cut_anchor_digest"] == anchor_digest and body["counted_eligible"] is False,
                "unverified handoff or inconsistent cut")
        window = disclosure = None
        if timing is not None:
            require(timing["receipt_authentication"] == "timing_verified"
                    and timing["receipt_source"] in ("retained_commitment", "retained_resolution")
                    and timing["receipt_policy_digest"] == card["time_policy"], "untrusted time authority")
            window = (instant(timing["receipt_earliest_unix_secs"]), instant(timing["receipt_latest_unix_secs"]))
            require(timing["receipt_before_target_start"] is (window[1] < START), "receipt bound mismatch")
            raw(timing["receipt_proof_digest"])
            row["receipt_proof"] = timing["receipt_proof_digest"]
        verified = None
        if body["resolved"]:
            verified = read("disclosure", show + ["--verify"], "forecast.show", True)
            if verified is not None:
                require(check_opening(verified, card, commitment, world) == rule
                        and verified["target_rule_digest"] == rule
                        and verified["cut_anchor_digest"] == anchor_digest
                        and verified["receipt_authentication"] == "independently_verified"
                        and verified["resolved_vintage"] == "originally_filed"
                        and window is not None and verified["receipt_latest_unix_secs"] == window[1],
                        "different disclosure or timing basis")
                raw(verified["disclosure_proof_digest"])
                row["disclosure_proof"] = verified["disclosure_proof_digest"]
                disclosure = instant(verified["earliest_public_disclosure_unix_secs"])
                require(disclosure <= date, "publication outside cut")
        row.update(clocks(date, card["cutoff"], window, disclosure, body["is_nowcast_at_issue"]))
        if verified is not None:
            counted = row["state"] == "candidate" and verified["effective_disposition"] == "counted"
            require(verified["counted_eligible"] is counted, "scorer clock disagreement")
            if counted:
                eligible.add(rid)
                row.update(state="verified", reason=None, counted=True)
            elif row["state"] == "candidate":
                row.update(state="excluded", reason="scorer_exclusion")
        elif body["resolved"] and row["state"] == "pending":
            row.update(state="excluded", reason="verification_unavailable")
        checked[rid] = row

    # The private population endpoint limits each selection to 128. Never
    # truncate the cohort or silently use the latest head between batches.
    ordered = sorted(ids)
    scope = "live" if world.startswith("live.") else "shadow"
    for i in range(0, len(ordered), 128):
        batch = ordered[i:i + 128]
        population = read("population", ["forecast", "real-lane", "evaluate", "--registration-ids-json",
                          tl.canonical_json(batch), "--as-of", cut], "forecast.real_lane.evaluate", False)
        members = population["registrations"]
        require(population["world_scope"] == scope and population["cut_anchor_digest"] == anchor_digest
                and population["submitted"] == population["unique_registrations"] == len(batch)
                and [entry["registration_id"] for entry in members] == batch
                and population["eligible_registration_ids"] == sorted(eligible.intersection(batch))
                and population["counted"] == len(eligible.intersection(batch)), "population differs")
        for entry in members:
            row = checked[entry["registration_id"]]
            require(entry["counted_eligible"] is row["counted"]
                    and (entry["receipt_authentication"] != "not_verified") == (row["receipt"] is not None),
                    "scorer membership disagreement")
            row["scorer_state"] = entry["state"]
    counts = dict(Counter(row["state"] for row in rows))
    require(sum(counts.values()) == len(routes) and len(checked) == len(ids)
            and len(checked) + sum(row["reason"] == "recorded_miss" for row in rows) == len(attempts),
            "incomplete reconciliation")
    return dict(scope=scope, cut=cut, as_of=date, enrollment=roster_pin, attempts=attempt_pin,
                denominator=len(rows), registered=len(checked), counts=counts, rows=rows, unsupported=unsupported)
