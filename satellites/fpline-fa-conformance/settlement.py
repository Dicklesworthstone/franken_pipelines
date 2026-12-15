"""Reconcile a March receipt revision to posted FA entries and retained trial balances."""
import json

import monthly as m
import transport
from fa_process import Indeterminate, encode, require, unique

DEP_KEY = transport.KEY.replace(":fa.rev:", ":fa.dep:")
ADJ_KEY = transport.KEY.replace(":fa.rev:", ":fa.adj:")
FIX_KEY = transport.KEY.replace(":fa.rev:", ":fa.revfix:")


def read(slot, event, *args):
    kind, data = slot.read(*args)
    require(kind == event, f"expected {event} while reconciling March")
    return data


def status(slot, name):
    # Use the local certificate only to locate a verified artifact in this book.
    path = slot.directory / (name + ".cert")
    if path.is_symlink() or not path.is_file():
        raise Indeterminate(f"missing retained {name} certificate")
    result = read(slot, "certificate_status", "certificate", "status", path)
    require(result["replay_scope"] == "fa-fold-over-prefix" and transport.DIGEST.fullmatch(result["oid"])
            and not result["cases"] and result["known_at"] <= result["checked_at"],
            "unexpected trial balance certificate scope")
    return result


def trial(slot, cert):
    replay = read(slot, "trial_balance", "replay", cert["oid"])
    at = cert["known_at"]
    live = read(slot, "trial_balance", "tb", "--period", m.PERIOD, "--as-known-at", str(at))
    # 'served' identifies the execution strategy of a fresh read, absent on replay.
    def financial(report):
        return {k: v for k, v in report.items() if k != "served"}

    require(encode(financial(live)) == encode(financial(replay)) and replay["known_at"] == at
            and replay["periods"] == [m.PERIOD] and replay["effective_through"] == m.DATE
            and replay["mode"] == "stock" and replay["balanced"] is True
            and replay["activity"] is False and replay["dimension"] is None,
            "certificate does not replay this March stock at its original sequence")
    return m.trial_cents(replay)


def impacts(book, parent, delta):
    """Only a catch-up followed by the exact revenue correction may affect this stock."""
    later = parent["later_entries"]
    depreciation, revenue = m.entry(book, ADJ_KEY), m.entry(book, FIX_KEY)
    if delta and revenue not in later:
        raise Indeterminate("revision attached but no matching posted cash adjustment at this sequence")
    expected = ([depreciation] if depreciation in later else []) + ([revenue] if delta else [])
    require(later == expected and parent["status"] == ("SupersededBy" if later else "Current"),
            "unexpected entries affecting the pre-close certificate")
    return depreciation in later


def approval_evidence(info, entry, document):
    vid = entry["vid"]
    require(info["entry"] == vid and info["satisfied"] is True and not info["supplements"]
            and info["closure"]["digest"] == info["closure"]["original_digest"]
            and all(info[k] == entry[k] for k in ("entry_digest", "proposal_digest", "recorded_at", "class"))
            and len(info["documents"]) == 1, "wrong correction evidence")
    source, = info["documents"]
    require(source["kind"] == "Workpaper" and source["role_name"] == "Source"
            and source["grade"] == "AgentUpload" and source["counts_toward_minimum"] is True
            and document["role"] == 1 and all(source[k] == document[k] for k in ("document_oid", "doc_commit"))
            and len(source["reviews"]) == 1, "correction has no single reviewed source")
    review, = source["reviews"]
    members = info["closure"]["members"]
    approvals = [r for r in members if r["kind"] == "approval"]
    require(len(approvals) == 1 and review["reviewer"] == m.principal(m.REVIEWER)[::-1].hex()
            and any(r["kind"] == "review" and r["vid"] == review["attestation_vid"]
                    and r["recorded_at"] == review["recorded_at"] for r in members),
            "missing native adjustment review or approval")
    authority = approvals[0]
    require(source["recorded_at"] < review["recorded_at"] < authority["recorded_at"]
            and authority["recorded_at"] + 1 == entry["recorded_at"]
            and transport.DIGEST.fullmatch(authority["digest"]), "incorrect adjustment approval order")
    return dict(approval=authority["vid"], review=review["attestation_vid"],
                workpaper=source["document_oid"], closure=info["closure"]["digest"])


def check_depreciation_source(slot, source, digest, cents):
    signed = "signed_input" in slot.expected
    legs = [m.leg("debit", "403", cents), m.leg("credit", "108", cents)]
    if signed:
        require(digest.startswith("blake3:") and transport.DIGEST.fullmatch(digest[7:]),
                "invalid signed depreciation digest")
    else:
        require(digest == m.tl.blake3_hex(encode([DEP_KEY, legs])), "different depreciation source")
    rows = m.feed_rows(legs, digest, signed_input=signed)
    raw, commit, oid = transport.native_pair(slot.expected["book"], DEP_KEY, ("403", "108"), cents,
                                             [r["source_digest"] for r in rows])
    feed = read(slot, "external_subledger_reconciled", "subledger", "verify-feed", source["vid"])
    work = read(slot, "document_read", "document", "read", oid)
    require(feed["entry"] == source["vid"] and feed["reconciled"] is True and feed["batch_key"] == DEP_KEY
            and feed["effective_date"] == m.DATE and feed["recorded_at"] == source["recorded_at"]
            and work["oid"] == feed["document_oid"] == oid and work["doc_commit"] == feed["doc_commit"] == commit
            and work["view"] == "full" and bytes.fromhex(work["bytes_hex"]) == raw,
            "depreciation does not reproduce the original FA feed")


def adjustment(slot, parent, before, report, *, revenue):
    import closing
    book = report["book"]
    key = FIX_KEY if revenue else ADJ_KEY
    original = report["entry"] if revenue else m.entry(book, DEP_KEY)
    vid = m.entry(book, key)
    entry = read(slot, "entry", "entry", "lookup", "operator", key)
    detail = read(slot, "entry_explained", "explain", "entry", vid)
    require(entry["found"] is True and entry["vid"] == vid and entry["class"] == "Adjusting"
            and entry["approvals"] == 1 and entry["effective_date"] == m.DATE
            and detail["period"] == m.PERIOD and detail["principal"] == m.principal("operator")[::-1].hex()
            and not detail["supersedes"] and not detail["superseded_by"]
            and all(detail[k] == entry[k] for k in ("vid", "class", "effective_date", "approvals",
                                                    "entry_digest", "proposal_digest", "recorded_at"))
            and len(detail["evidence"]) == 1, "different adjustment identity, scope or authority")
    document, = detail["evidence"]
    info = read(slot, "evidence_explained", "explain", "evidence", vid)
    authority = approval_evidence(info, entry, document)
    work = read(slot, "document_read", "document", "read", authority["workpaper"])
    require(work["view"] == "full" and work["kind"] == "Workpaper" and work["grade"] == "AgentUpload"
            and work["oid"] == document["document_oid"] and work["doc_commit"] == document["doc_commit"]
            and work["mime"] == "application/json", "wrong correction workpaper")
    raw = bytes.fromhex(work["bytes_hex"])
    paper = json.loads(raw, object_pairs_hook=unique)
    source = read(slot, "entry", "entry", "show", original)
    require(source["vid"] == original and source["class"] == "Original"
            and source["recorded_at"] <= parent["known_at"] and source["effective_date"] == m.DATE,
            "correction detached from its original March entry")
    expected = dict(book=book, synthetic=True, independent_review=False, period=m.PERIOD,
                    original_entry=original, entry_digest=source["entry_digest"], key=key,
                    parent_certificate=parent["oid"])
    if revenue:
        amount = report["delta_cents"]
        legs = closing.revenue_legs(amount)
        expected.update(source_digest=slot.expected["source"], **{k: report[k] for k in
                        ("original", "revised", "original_oid", "revised_oid", "supplement", "delta_cents")})
    else:
        amount = paper["increase_cents"]
        legs = closing.legs(amount)
        # The original depreciation workpaper commits to the feed digest and ordinal.
        digest = paper["source_digest"]
        check_depreciation_source(slot, source, digest, before["403"][0])
        expected.update(source_digest=digest, original_depreciation_cents=before["403"][0], increase_cents=amount)
    require(raw == encode(dict(expected, legs=legs)), "adjustment workpaper differs from revision or parent")
    native = m.native_legs_for_id(book, legs)
    expected_lines = [dict(account=row["account"], side=row["side"], amount=row["amount"], memo=None,
                           dimensions=[dict(dimension="legal_entity", value=row["dimension_set"][0]["value"])])
                      for row in native]
    require(entry["legs"] == expected_lines, "posted adjustment has different accounts, entity or amounts")
    return dict(entry=vid, entry_digest=entry["entry_digest"], recorded_at=entry["recorded_at"],
                proposal_digest=entry["proposal_digest"], cents=amount, **authority)


def gross_changes(before, after, report, depreciation):
    """Preserve both sides of every account. A zero net residual alone is insufficient."""
    require(before.keys() == after.keys() and before["489.2"] == [0, report["original"]["cents"]],
            "different original revenue or account coverage")
    delta = report["delta_cents"]
    expected = {}
    if delta:
        expected.update({"131": [max(0, delta), max(0, -delta)],
                         "489.2": [max(0, -delta), max(0, delta)]})
    if depreciation:
        expected.update({"403": [depreciation, 0], "108": [0, depreciation]})
    changes = {code: [d - before[code][0], c - before[code][1]]
               for code, (d, c) in after.items() if [d, c] != before[code]}
    require(changes == expected and after["489.2"][1] - after["489.2"][0] == report["revised"]["cents"],
            "unexplained gross movement in revised March")
    return {k: dict(debit=d, credit=c) for k, (d, c) in changes.items()}


def trace(slot, code, final, totals, original, report, correction):
    """Follow both revenue legs back to the entries that actually contributed to the balance."""
    data = read(slot, "balance_explained", "explain", "balance", code, "--period", m.PERIOD,
                "--as-known-at", str(final["known_at"]))
    cell, = data["cells"]
    rows = data["contributions"]
    require(data["account"] == code and data["period"] == m.PERIOD and data["known_at"] == final["known_at"]
            and cell["unit"] == "USD" and cell["entry_count"] == len(rows) and cell["pending_count"] == 0
            and [m.cents(cell[k]) for k in ("debits", "credits")] == totals[code],
            "balance explanation differs from certified stock")
    amounts = [0, 0]
    for row in rows:
        require(row["column"] == "posted" and row["side"] in ("debit", "credit")
                and row["recorded_at"] <= final["known_at"], "unposted amount in balance")
        amounts[int(row["side"] == "credit")] += m.cents(row["amount"])
    require(amounts == totals[code], "balance contributions do not sum to the gross register")
    relevant = [r for r in rows if r["entry"] == original["vid"] or r["class"] == "Adjusting"]
    expected = [(original["vid"], original["entry_digest"], "Original", original["recorded_at"],
                 report["original"]["cents"], report["original_oid"])]
    if correction:
        expected.append((correction["entry"], correction["entry_digest"], "Adjusting",
                         correction["recorded_at"], correction["cents"], correction["workpaper"]))
    require(len(relevant) == len(expected), "missing or duplicated revenue contribution")
    for vid, digest, kind, seq, amount, oid in expected:
        matches = [r for r in relevant if r["entry"] == vid]
        require(len(matches) == 1, "wrong contribution identity")
        row, = matches
        side = "debit" if (code == "131") == (amount > 0) else "credit"
        require(row["entry_digest"] == digest and row["recorded_at"] == seq and row["class"] == kind
                and row["amount"] == m.usd(abs(amount)) and row["side"] == side and row["effective_date"] == m.DATE
                and len(row["evidence"]) == 1 and row["evidence"][0]["document_oid"] == oid,
                "cash or revenue contribution has different provenance")
    return dict(contributions=len(rows), debit=amounts[0], credit=amounts[1], fold_digest=data["fold_digest"])


def checkpoints(slot, parent, final):
    listing = read(slot, "checkpoints", "checkpoint", "list")["checkpoints"]
    if not listing:
        return None
    result = read(slot, "accumulator_verified", "verify", "accumulator")
    states = result["states"]
    require(result["status"] == "verified" and result["scope"] == "entry_prefix"
            and result["signatures"] == "ed25519" and result["broken"] is None and not result["unchained"]
            and len(listing) == len(states) == result["states_checked"]
            and result["verified_through"] == states[0]["through_seq"] >= final["known_at"]
            and any(parent["known_at"] <= state["through_seq"] < final["known_at"]
                    and state["leaf_kinds"]["supplemental_evidence"] == 0 for state in states)
            and states[0]["leaf_kinds"]["supplemental_evidence"] == 1,
            "checkpoint history does not cover the revision")
    for record, state in zip(listing, states, strict=True):
        require(state["finding"] is None and all(record[k] == state[k] for k in
                ("oid", "through_seq", "leaf_count", "recorded_at")), "checkpoint and verified prefix disagree")
    return dict(states=len(states), through=result["verified_through"], oid=states[0]["oid"],
                leaf_counts=states[0]["leaf_kinds"])


def compare_rows(checks, book, totals):
    """Compare the outsider's recomputed account IDs, units and both sides, even on offsetting changes."""
    rows = [c["detail"] for c in checks if c["check"] == "trial_balance_row" and c["scope"] == "recomputation"]
    expected = [dict(account=m.vertex(b"fa:vid:account:v1", bytes.fromhex(book), code.encode())[::-1].hex(),
                     code=code, unit=0, debits=str(d), credits=str(c), debits_pending="0", credits_pending="0")
                for code, (d, c) in totals.items()]
    require(rows and sorted(map(encode, rows)) == sorted(map(encode, expected)),
            "portable and native account identities or gross amounts differ")
    return len(rows)


def portable(slot, name, cert, totals, verifier, key):
    prefix = "" if name == "march" else name + "."
    checks = m.verified_checks(verifier, slot.directory / (name + ".fab"),
                               slot.directory / (prefix + "production.receipt"), key, cert["oid"])
    bundle, = [c["detail"] for c in checks if c["check"] == "report_bundle"]
    canonical, = [c["detail"] for c in checks if c["check"] == "canonical_report"]
    require(bundle["certificate_digest"] == cert["oid"] and bundle["known_at"] == cert["known_at"]
            and bundle["report_mode"] == "stock" and bundle["output_digest"] == canonical["output_digest"]
            and bundle["rows"] == compare_rows(checks, slot.expected["book"], totals),
            "portable report differs from this certified March")
    return dict(digest=bundle["bundle_digest"], rows=bundle["rows"], checks=len(checks))


def reconcile(slot, receipt, report, *, verifier=None, checkpoint_key=None):
    """Observe an isolated simulation at a single head. Never dispatch or retry."""
    name = "extended" if (slot.directory / "extended.cert").exists() else "march"
    parent = status(slot, name)
    has_depreciation = impacts(report["book"], parent, report["delta_cents"])
    final = status(slot, "adjusted")
    require(final["status"] == "Current" and final["later_entries"] == []
            and parent["checked_at"] == final["checked_at"] and parent["oid"] != final["oid"],
            "stale corrected certificate or inconsistent observation")
    period = read(slot, "period_explained", "explain", "period", m.PERIOD)
    require(period["code"] == m.PERIOD and period["state"] == "Closed" and
            [(t["from"], t["to"]) for t in period["transitions"]] ==
            [("Future", "Open"), ("Open", "SoftClosed"), ("SoftClosed", "Closed")],
            "March reopened or has a different close history")
    closed = period["transitions"][-1]["recorded_at"]
    supplement = report["supplement"]["recorded_at"]
    require(receipt["recorded_at"] <= parent["known_at"] < closed < supplement <= final["known_at"],
            "incorrect revision sequence")
    before, after = trial(slot, parent), trial(slot, final)
    dep = adjustment(slot, parent, before, report, revenue=False) if has_depreciation else None
    fix = adjustment(slot, parent, before, report, revenue=True) if report["delta_cents"] else None
    if dep:
        require(closed < dep["recorded_at"] < supplement, "unexpected depreciation sequence")
    if fix:
        require(supplement < fix["recorded_at"] == final["known_at"], "unexpected revenue sequence")
    else:
        require(final["known_at"] == supplement, "allocation changed more than its evidence")
    gross = gross_changes(before, after, report, dep["cents"] if dep else 0)
    balances = {code: trace(slot, code, final, after, receipt, report, fix) for code in ("131", "489.2")}
    chain = checkpoints(slot, parent, final)
    independent = None
    require((verifier is None) == (checkpoint_key is None), "supply a verifier and a checkpoint public key together")
    if verifier:
        require(chain is not None, "no verified checkpoint covers the revised March")
        independent = dict(verifier=verifier.pin, public_key=checkpoint_key,
                           parent=portable(slot, name, parent, before, verifier, checkpoint_key),
                           current=portable(slot, "adjusted", final, after, verifier, checkpoint_key))
    require(read(slot, "certificate_status", "certificate", "status", final["oid"]) == final,
            "FA book moved during correction recovery")
    return dict(parent=parent, current=final, closed_at=closed, depreciation=dep, revenue=fix,
                gross_changes=gross, balances=balances, checkpoints=chain, portable=independent)
