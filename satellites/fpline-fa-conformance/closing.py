"""BD-196 / FA-ACC-06. Preserve March and reconcile closed-period evidence and adjustments."""
from collections import Counter
import hashlib
import json
import re
import secrets

import basis
import monthly as m
from fa_process import encode, require, save, unique

CONTROLLER = "synthetic-controller"
DESCRIPTION = "March depreciation catch-up"
REVENUE = "March transportation correction"


def check_cents(amount):
    require(type(amount) is int and 1 <= amount <= 10**12,
            "late depreciation must be 1..1000000000000 whole USD cents")


def legs(amount):
    check_cents(amount)
    return [m.leg("debit", "403", amount), m.leg("credit", "108", amount)]


def revenue_legs(delta):
    require(type(delta) is int and 0 < abs(delta) < 4096 * 10**12, "expected a nonzero revenue change")
    debit, credit = ("131", "489.2") if delta > 0 else ("489.2", "131")
    return [m.leg("debit", debit, abs(delta)), m.leg("credit", credit, abs(delta))]


def check_shadow(packet, key, amount, approval, proof, revision=None):
    """Do not let a caller substitute a successful open-period Original fold."""
    require(packet["basis_state"] == "ShadowUncertified" and packet["requests"] == [],
            "adjusting entries cannot dispatch as original feeds")
    doc, = packet["outbox"]
    body = doc["body"]
    refs = ["fa:proposal:" + approval["approved_digest"]]
    if revision:
        refs.extend(["transport:0:" + revision["original"]["root"], "transport:1:" + revision["revised"]["root"]])
    require(body["entry_class"] == dict(kind="Adjusting", approvals=[approval["approval_vid"]])
            and body["principal_scope"] == "operator" and body["idempotency_key"] == key
            and body["effective_date"] == m.DATE and body["entry"]["description"] == (REVENUE if revision else DESCRIPTION)
            and body["evidence_refs"] == refs
            and body["workpaper"]["workpaper_digest"] == "blake3:" + proof,
            "shadow adjustment is bound to another approval, date or workpaper")
    expected = revenue_legs(amount) if revision else legs(amount)
    require([{k: line[k] for k in expected[0]} for line in body["entry"]["lines"]] == expected,
            "signed adjustment differs from reviewed amount")
    register = [dict(key=key, entity=m.ENTITY, account=r["account"], side=r["side"],
                     currency="USD", minor=str(abs(amount)), dimensions={}) for r in expected]
    balances = [dict(entity=m.ENTITY, code=k, currency="USD", debits=str(d), credits=str(c))
                for k, (d, c) in m.accumulate(expected).items()]
    require(Counter(map(encode, packet["register"])) == Counter(map(encode, register))
            and Counter(map(encode, packet["shadow"])) == Counter(map(encode, balances)),
            "closed-period shadow gross registers differ from approved proposal")
    return doc


def shadow(directory, compiler, key, amount, approval, paper, prepared):
    if compiler is None:
        return None
    proof = m.tl.blake3_hex(encode(paper))
    command = ("transport-adjustment", *prepared["paths"]) if prepared else ("adjustment", key, str(amount))
    packet = m.compiler_call(compiler, *command, approval["approval_vid"],
                             approval["approved_digest"], proof, secret=secrets.token_hex(32).encode())
    doc = check_shadow(packet, key, amount, approval, proof, prepared["report"] if prepared else None)
    save(directory / "adjustment.outbox", doc)
    save(directory / "adjustment-packet.json", packet)
    return dict(source=doc["body_digest"], fold_digest=packet["fold_digest"],
                workpaper=proof, basis_state=packet["basis_state"])


def refused(book, code, *command):
    event, = book.call(*command, expected_exit=7)
    data = event["data"]
    require(data["exit"] == 7 and data["refusal_id"] == data["refusal"]["code"] == code
            and event["coordinate"]["branch"] == "trunk", f"expected closed-period refusal {code}")
    return code


def reviewed(book, intent, doc, directory, label):
    file = save(directory / (label + ".json"), dict(intent, **{"class": "Adjusting"}))
    path = directory / (label + ".review")
    review = book.one("post", "--intent", file, "--evidence", doc["oid"], "--grant", "post_closed",
                      "--yes", "--review-out", path, event="post_reviewed")
    require(review["class"] == "Adjusting" and review["effective_date"] == m.DATE
            and review["legs"] == 2 and review["file"] == str(path)
            and path.read_bytes() == bytes.fromhex(review["bytes"])
            and all(re.fullmatch("[0-9a-f]{64}", review[k]) for k in ("review_digest", "proposal_digest")),
            "incomplete closed-period review")
    return ("--review", path, "--digest", review["review_digest"]), review


def close_period(book):
    soft = book.one("period", "soft-close", m.PERIOD, event="period_transitioned")
    closed = book.one("period", "close", m.PERIOD, "--reason", "Scheduled", "--yes",
                      event="period_transitioned")
    require(soft["period"] == closed["period"] == m.PERIOD and soft["from"] == "Open"
            and soft["to"] == closed["from"] == "SoftClosed" and closed["to"] == "Closed"
            and soft["recorded_at"] + 1 == closed["recorded_at"], "March did not close")
    return closed


def authorize(book, key, amount, doc, directory, closed, revenue):
    build = revenue_legs if revenue else legs
    intent = dict(effective_date=m.DATE, idempotency_key=key, description=REVENUE if revenue else DESCRIPTION,
                  legs=build(amount))
    original = save(directory / "original.json", intent)
    controls = dict(original=refused(book, "FA-REF-010", "post", "--intent", original,
                                     "--evidence", doc["oid"]))
    grant = ("--grant", "post_closed", "--yes", "--dry-run")
    args, review = reviewed(book, intent, doc, directory, "catch-up")
    controls["unapproved"] = refused(book, "FA-REF-012", "post", *args, *grant)
    approval = book.one("approve", *args, "--as", CONTROLLER, principal=CONTROLLER, event="approved")
    prior_seq = doc["recorded_at"] + 1 if revenue else closed["recorded_at"]
    require(approval["approved_digest"] == review["proposal_digest"]
            and approval["already_recorded"] is False
            and approval["recorded_at"] == prior_seq + 1 > closed["recorded_at"]
            and re.fullmatch("[0-9a-f]{32}", approval["approval_vid"]), "invalid approval binding")
    # Same book, key, date and reviewer. A one-cent edit voids this approval.
    other = amount - 1 if amount > 1 or amount == -1 else amount + 1
    changed, altered = reviewed(book, dict(intent, legs=build(other)), doc, directory, "changed-amount")
    require(altered["proposal_digest"] != approval["approved_digest"], "unchanged approval digest")
    signoff = ("--approval", approval["approval_vid"])
    controls["changed_amount"] = refused(book, "FA-REF-016", "post", *changed, *signoff, *grant)
    path = directory / "approved.plan"
    plan = book.one("post", *args, *signoff, *grant, "--plan-out", path, event="plan")
    native = [dict(account=r["account_vid"], side=r["side"], amount=r["amount"],
                   dimension_set=r["dimensions"]) for r in plan["legs"]]
    require(plan["class"] == "Adjusting" and plan["approvals"] == 1
            and plan["effective_date"] == m.DATE and plan["period"] == m.PERIOD
            and plan["principal"] == m.principal("operator")[::-1].hex()
            and plan["idempotency_key"] == key.encode().hex()
            and plan["evidence"] == [dict(document_oid=doc["oid"], doc_commit=doc["doc_commit"], role=1)]
            and plan["proposal_digest"] == approval["approved_digest"]
            and plan["snapshot_seq"] == approval["recorded_at"]
            and bytes.fromhex(plan["bytes"]) == path.read_bytes()
            and native == m.native_legs(book, intent["legs"]), "approved plan changed")
    return controls, review, approval, plan, path


def adjust(book, prior, amount, feed, compiler, *, closed=None, prepared=None, revision=None):
    revenue = prepared is not None
    require(revenue == (revision is not None) == (closed is not None), "incomplete revision binding")
    source_key = feed["detail"]["batch_key"]
    key = source_key.replace(":fa.rev:", ":fa.revfix:") if revenue else source_key.replace(":fa.dep:", ":fa.adj:")
    source = book.one("entry", "lookup", "operator", source_key, event="entry")
    require(source["vid"] == feed["entry"] == m.entry(book.id, source_key)
            and source["class"] == "Original" and source["recorded_at"] <= prior["known_at"]
            and key != source_key, "missing original feed")
    paper = dict(synthetic=True, independent_review=False, book=book.id, period=m.PERIOD,
                 key=key, original_entry=source["vid"], entry_digest=source["entry_digest"],
                 source_digest=feed["source"], parent_certificate=prior["oid"])
    directory = book.directory
    if revenue:
        require(source["vid"] == revision["entry"] and amount == revision["delta_cents"]
                and amount == revision["revised"]["cents"] - revision["original"]["cents"]
                and revision["original"]["cents"] == prior["trial"]["489.2"][1],
                "different source amount or revision")
        directory = directory / "transport-adjustment"
        directory.mkdir(mode=0o700)
        paper.update(original=revision["original"], revised=revision["revised"],
                     original_oid=revision["original_oid"], revised_oid=revision["revised_oid"],
                     supplement=revision["supplement"], delta_cents=amount, legs=revenue_legs(amount))
    else:
        paper.update(original_depreciation_cents=prior["trial"]["403"][0], increase_cents=amount,
                     legs=legs(amount))
    doc, attestation = m.upload(book, save(directory / "catch-up-source.json", paper), "application/json")
    if not revenue:
        closed = close_period(book)
    controls, review, approval, plan, path = authorize(book, key, amount, doc, directory, closed, revenue)
    comparison = shadow(directory, compiler, key, amount, approval, paper, prepared)
    vid = m.entry(book.id, key)
    scope = dict(book=book.id, pin=book.binary.pin, entry=vid, principal="operator", key=key,
                 period=m.PERIOD, source=doc["doc_commit"], approval=approval["approval_vid"],
                 approved_digest=approval["approved_digest"], review_digest=review["review_digest"],
                 plan_sha256=hashlib.sha256(bytes.fromhex(plan["bytes"])).hexdigest(),
                 shadow=comparison, **{k: plan[k] for k in ("class", "proposal_digest", "plan_digest",
                                                           "certificate_digest", "intent_digest")})
    receipt = book.commit_once(path, scope, external_feed=False, closed_adjustment=True)
    entry = book.one("entry", "lookup", "operator", key, event="entry")
    require(entry == book.one("entry", "show", vid, event="entry") and entry["found"] is True
            and entry["vid"] == vid and entry["class"] == "Adjusting" and entry["approvals"] == 1
            and entry["effective_date"] == m.DATE and entry["entry_digest"] == receipt["entry_digest"]
            and entry["recorded_at"] == receipt["recorded_at"] == approval["recorded_at"] + 1
            and entry["proposal_digest"] == approval["approved_digest"], "published adjustment changed")
    periods = book.one("period", "list", event="periods")
    march, = [p for p in periods["periods"] if p["code"] == m.PERIOD]
    require(march["state"] == "Closed", "adjustment must not reopen the period")
    return dict(original=source["vid"], workpaper=doc["oid"], review=attestation, controller=CONTROLLER,
                review_digest=review["review_digest"], approval=approval, key=key, receipt=receipt,
                closed=closed, state=march["state"], refusals=controls, shadow=comparison)


def replay(book, name, report):
    prior = book.one("replay", book.directory / (name + ".cert"), event="trial_balance")
    raw = (book.directory / f"{book.ordinal:04}.ndjson").read_bytes()
    require(prior["known_at"] == report["known_at"] and prior["balanced"] is True
            and hashlib.sha256(raw).hexdigest() == report["replay_sha256"],
            f"{name} no longer replays byte for byte")
    return report["oid"]


def quarter(cents):
    # Independent integer check of the example's ties-to-even tax assumption.
    q, rem = divmod(cents, 4)
    return q + int(rem > 2 or (rem == 2 and q % 2))


def measure(previous, current, depreciation, increase, *, revenue_delta=None):
    if revenue_delta is None or increase != 0:
        check_cents(increase)
    revenue = 0 if revenue_delta is None else revenue_delta
    before = previous["tax"]["extra_depreciation"]
    after = current["tax"]["extra_depreciation"]
    require(before == quarter(depreciation) and after == quarter(depreciation + increase),
            "tax layer must round the whole revised provision")
    delta = dict(
        regulatory_operating_income=current["regulatory"]["operating_income"]
                                    - previous["regulatory"]["operating_income"],
        gaap_pretax=current["gaap"]["pretax_income"] - previous["gaap"]["pretax_income"],
        tax_income=current["tax"]["illustrative_income"] - previous["tax"]["illustrative_income"],
        additional_tax_depreciation=after - before,
        cash_operating_surplus=current["investor"]["cash_operating_surplus"]
                               - previous["investor"]["cash_operating_surplus"])
    require(delta["regulatory_operating_income"] == delta["gaap_pretax"] == revenue - increase
            and delta["tax_income"] == revenue - increase - (after - before)
            and delta["cash_operating_surplus"] == revenue, "unexplained income or cash change")
    if revenue_delta is None:
        require(current["investor"] == previous["investor"], "depreciation changed cash")
    else:
        from fractions import Fraction
        old = previous["investor"]
        gross = old["transport_revenue"] + revenue
        surplus = old["cash_operating_surplus"] + revenue
        require(gross > 0 and current["investor"] == dict(old, transport_revenue=gross,
                cash_operating_surplus=surplus, cash_operating_margin_bps=round(Fraction(surplus*10000, gross))),
                "unexplained transportation or cash margin change")
    return delta


def tax_proof(book, layer, tax, parent, verifier):
    """Certify the adjustment journal and compare the combined native and portable views."""
    journal = m.certified(layer, m.accumulate(legs(tax["adjustment_cents"])), name="journal")
    native = json.loads((layer.directory / "reconciliation.json").read_bytes(), object_pairs_hook=unique)
    require(native["layered_known_at"] == journal["known_at"]
            and native["parent_known_at"] == parent["known_at"]
            and native["parent_book_id"] == book.id, "tax report at another revision")
    expected = [dict(entry=tax["entry"], rule=tax["rule"],
                     changes={"403": tax["adjustment_cents"], "108": -tax["adjustment_cents"]})]
    require(basis.check_bridge(native, parent, layer.id, journal["known_at"], expected,
                               reason=basis.TAX) == tax["net_cents"], "different tax register")
    tax.update(book=layer.id, journal=journal)
    if verifier:
        tax["offline"] = m.portable(layer, journal, verifier, name="journal")
        proof = parent["offline"]
        portable = layer.one("recon", "book-to-book", "--period", m.PERIOD,
                             "--as-known-at", str(journal["known_at"]),
                             "--parent-bundle", book.directory / proof["bundle"],
                             "--parent-receipt", book.directory / proof["receipt"],
                             "--parent-key", proof["public_key"], "--parent-expect", parent["certificate"],
                             event="book_to_book_reconciled")
        tax["portable_source_digest"] = basis.compare_sources(native, portable)
        save(layer.directory / "portable.json", portable)


def close_month(book, gas, output, inputs, verifier, tax_layer, amount, feed, compiler,
                *, prepared=None, revenue_feed=None):
    original = output["certificate"]
    prior = output["basis"]["parent"]["report"] if inputs else original
    posting = adjust(book, prior, amount, feed, compiler) if amount is not None else None
    closed = posting["closed"] if posting else close_period(book)
    amount = amount or 0
    revenue_delta = 0
    revision = None
    totals = {code: list(pair) for code, pair in prior["trial"].items()}
    totals["403"][0] += amount
    totals["108"][1] += amount
    if prepared:
        from revision import attach
        revision = attach(book, prepared, output["transport"])
        revenue_delta = revision["delta_cents"]
        revision["posting"] = None
        last = revision["supplement"]["recorded_at"]
        rule = revision["revised_oid"]
        require(last > (posting["receipt"]["recorded_at"] if posting else closed["recorded_at"]),
                "transport correction must follow close")
        if revenue_delta:
            correction = adjust(book, prior, revenue_delta, revenue_feed, compiler,
                                closed=closed, prepared=prepared, revision=revision)
            revision["posting"] = correction
            last = correction["receipt"]["recorded_at"]
            rule = correction["workpaper"]
            # A decrease increases gross debits to revenue. Never rewrite original credits.
            totals["131"][int(revenue_delta < 0)] += abs(revenue_delta)
            totals["489.2"][int(revenue_delta > 0)] += abs(revenue_delta)
        periods = book.one("period", "list", event="periods")
        march, = [p for p in periods["periods"] if p["code"] == m.PERIOD]
        require(march["state"] == "Closed", "revision reopened March")
        evidence = book.one("explain", "evidence", revision["entry"], event="evidence_explained")
        require(evidence["supplements"] == [revision["supplement"]]
                and evidence["closure"]["digest"] == revision["revised_closure"]
                and evidence["entry_digest"] == revision["original_receipt"]["entry_digest"],
                "original revenue evidence changed after revision")
    else:
        last = posting["receipt"]["recorded_at"]
        rule = posting["workpaper"]
    report = m.certified(book, totals, name="adjusted")
    require(prior["known_at"] < closed["recorded_at"] < last
            and report["known_at"] == last
            and report["oid"] != prior["oid"], "adjusted balance at an unexpected revision")
    parent = dict(book=book.id, certificate=report["oid"], known_at=report["known_at"],
                  source=dict(rule=rule), net={k: d-c for k, (d, c) in totals.items()},
                  offline=m.portable(book, report, verifier, name="adjusted") if verifier else None)
    history = basis.check_tax_history(book, tax_layer, output, parent, adjusted=True)
    layer, tax = m.tax_adjustment(book, gas, report, adjusted=True)
    require(layer.id != tax_layer.id and tax["parent_certificate"] == report["oid"],
            "adjusted tax book reused the historical anchor")
    tax_proof(book, layer, tax, parent, verifier)
    other_cash = inputs["deferral"] + inputs["premium"] if inputs else 0
    current = m.analysis(report, tax, other_cash_uses=other_cash)
    delta = measure(output["analysis"], current, original["trial"]["403"][0], amount,
                    revenue_delta=revenue_delta if prepared else None)
    result = dict(synthetic=True, independent_review=False, units="USD cents", increase=amount,
                  prior_certificate=prior["oid"], posting=posting, certificate=report, offline=parent["offline"],
                  tax_history=history, tax=tax, analysis=current, change=delta)
    if revision:
        result.update(revision=revision, closed=closed)
    if inputs:
        revised = basis.sensitivities(book, gas, parent, inputs, verifier, current, adjusted=True)
        for label in ("loss", "presentation"):
            old, new = output["basis"][label], revised[label]
            expected = dict(old["net"])
            expected["403"] += amount
            expected["108"] -= amount
            expected["131"] += revenue_delta
            expected["489.2"] -= revenue_delta
            require(old["book"] != new["book"] and new["net"] == expected
                    and new["pretax_income"] == old["pretax_income"] + revenue_delta - amount,
                    "adjustment changed unrelated GAAP balances")
            delta[label + "_pretax"] = new["pretax_income"] - old["pretax_income"]
        result["basis"] = revised
    result["replayed"] = [replay(book, "march", original)]
    if inputs:
        result["replayed"].append(replay(book, "extended", prior))
    result["replayed"].append(replay(book, "adjusted", report))
    if revision:
        from revision import original_slot, reconcile, LIMIT
        from transport import load
        slot = original_slot(book, output["transport"])
        receipt, created = slot.recover("operator")
        require(not created and receipt == revision["original_receipt"], "original posting changed at close")
        anchor = output["basis"]["parent"]["offline"] if inputs else output["offline"]
        checked = reconcile(slot, receipt, load(book.directory.parent / "revision-proof.json", LIMIT),
                            verifier=verifier, checkpoint_key=anchor["public_key"] if verifier else None)
        observed = checked.pop("settlement")
        require(all(revision[k] == v for k, v in checked.items())
                and observed["parent"]["oid"] == prior["oid"] and observed["current"]["oid"] == report["oid"]
                and observed["closed_at"] == closed["recorded_at"], "wrong revision or trial balance")
        for kind, expected in (("revenue", revision["posting"]), ("depreciation", posting)):
            seen = observed[kind]
            require((seen is None) == (expected is None), "unexpected adjustment at recovery")
            if expected:
                require(seen["entry"] == expected["receipt"]["vid"]
                        and seen["entry_digest"] == expected["receipt"]["entry_digest"]
                        and seen["approval"] == expected["approval"]["approval_vid"]
                        and seen["proposal_digest"] == expected["approval"]["approved_digest"]
                        and seen["workpaper"] == expected["workpaper"] and seen["review"] == expected["review"],
                        "different authority at recovery")
        if verifier:
            require(observed["checkpoints"]["oid"] == result["offline"]["checkpoint"]
                    and observed["portable"]["parent"]["digest"] == anchor["digest"]
                    and observed["portable"]["current"]["digest"] == result["offline"]["digest"],
                    "recovered report bundles or checkpoint differ from export")
        revision["settlement"] = observed
    save(book.directory.parent / "close.json", result)
    return result
