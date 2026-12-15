"""Reopen the tax and separate GAAP scenarios for a pinned, corrected March simulation."""
from collections import Counter
import json

import basis
import closing
import monthly as m
import settlement
from fa_process import BookReader, encode, require, unique
from settlement import read


def retained(slot, pin, revision):
    """The operator retains this digest separately from the directory being examined."""
    path = slot.directory.parent / "month.json"
    require(not path.is_symlink() and path.is_file(), "missing retained month")
    with path.open("rb") as stream:
        raw = stream.read(8 * 1024 * 1024 + 1)
    require(len(raw) <= 8 * 1024 * 1024 and m.tl.blake3_hex(raw) == pin, "wrong retained month pin")
    month = json.loads(raw, object_pairs_hook=unique)
    require(month["book"] == slot.id == revision["book"] and month["sample"] == 0
            and month["transport"]["entry"] == slot.expected["entry"] == revision["entry"]
            and month["transport"]["pending_blake3"] == m.tl.blake3_hex(encode(slot.expected)),
            "month belongs to a different revenue dispatch")
    linked = month["close"]["revision"]
    for k in ("entry", "original_oid", "revised_oid", "edits", "allocation_deltas", "supplement", "delta_cents"):
        require(encode(revision[k]) == encode(linked[k]), "different receipt revision")
    old, live = linked["settlement"], revision["settlement"]
    for k in ("parent", "current", "gross_changes", "depreciation", "revenue", "balances", "checkpoints"):
        require(encode(old[k]) == encode(live[k]), "month does not match the observed close")
    if live["portable"]:
        require(live["portable"] == old["portable"], "changed portable March verification")
    return month


def certificate(reader, name, report, exported, verifier):
    cert = settlement.status(reader, name)
    require(cert["oid"] == report["oid"] and cert["known_at"] == report["known_at"],
            f"incorrect {name} certificate or sequence")
    trial = settlement.trial(reader, cert)
    require(encode(trial) == encode(report["trial"]), "different retained journal amounts")
    checked = None
    if verifier:
        require(exported and exported["verifier"] == verifier.pin, "journal missing its pinned verifier")
        checked = settlement.portable(reader, name, cert, trial, verifier, exported["public_key"])
        require(checked["digest"] == exported["digest"] and checked["checks"] == exported["checks"],
                "portable journal differs from export")
    return cert, trial, checked


def verify_post(reader, item, intent, paper):
    """Bind the native rule, its review and every gross posting leg to this one scenario."""
    key = intent["idempotency_key"]
    vid = m.entry(reader.id, key)
    posted = read(reader, "entry", "entry", "lookup", "operator", key)
    require(posted["found"] is True and posted["vid"] == vid == item["entry"]
            and posted["class"] == "Original" and posted["effective_date"] == m.DATE,
            "rule belongs to another posting")
    expected = [dict(account=r["account"], amount=r["amount"], side=r["side"], memo=None,
                     dimensions=[dict(dimension={1: "legal_entity", 4: "project"}[d["dimension"]],
                                      value=d["value"]) for d in r["dimension_set"]])
                for r in m.native_legs(reader, intent["legs"])]
    require(Counter(map(encode, expected)) == Counter(map(encode, posted["legs"])),
            "wrong account, project, entity or amount on adjustment")
    evidence = read(reader, "evidence_explained", "explain", "evidence", vid)
    require(evidence["entry"] == vid and evidence["satisfied"] is True and evidence["supplements"] == []
            and all(evidence[k] == posted[k] for k in ("recorded_at", "class", "entry_digest", "proposal_digest")),
            "unexpected adjustment evidence history")
    source, = evidence["documents"]
    review, = source["reviews"]
    doc = read(reader, "document_read", "document", "read", item["rule"])
    require(source["role_name"] == "Source" and source["counts_toward_minimum"] is True
            and source["document_oid"] == doc["oid"] == item["rule"]
            and source["doc_commit"] == doc["doc_commit"] == item.get("commitment", doc["doc_commit"])
            and review["reviewer"] == m.principal(m.REVIEWER)[::-1].hex()
            and source["recorded_at"] < review["recorded_at"] < posted["recorded_at"]
            and doc["kind"] == "Workpaper" and doc["grade"] == "AgentUpload"
            and doc["view"] == "full" and bytes.fromhex(doc["bytes_hex"]) == encode(paper),
            "substituted or unreviewed rule workpaper")
    return posted["recorded_at"]


def parent(reader, cert, trial, rule, name, exported):
    return dict(book=reader.id, certificate=cert["oid"], known_at=cert["known_at"], name=name,
                net={k: d-c for k, (d, c) in trial.items()}, source=dict(rule=rule), offline=exported)


def connect_inputs(slot, month, original, extended, inputs):
    """The original tax parent precedes the two extra scenario facts."""
    source = month["basis"]["parent"]["source"]
    paper = basis.input_paper(month["certificate"]["oid"], inputs)
    require(paper == source["paper"], "different inputs for the GAAP scenarios")
    at = verify_post(slot, source, paper["intent"], paper)
    require(at == source["recorded_at"] == extended["known_at"], "unrelated basis input sequence")
    want = {k: list(v) for k, v in original.items()}
    for code, pair in m.accumulate(paper["intent"]["legs"]).items():
        want[code] = [a+b for a, b in zip(want.get(code, [0, 0]), pair, strict=True)]
    require(want == extended["trial"], "unexplained movement between tax and GAAP anchors")


def tax_item(saved, stock):
    extra = closing.quarter(stock["net"]["403"])
    require(extra > 0 and saved["adjustment_cents"] == extra and saved["native_reason"] == basis.TAX
            and saved["reason"] == "TaxBasis" and saved["parent_certificate"] == stock["certificate"],
            "different tax assumption or parent")
    intent = dict(idempotency_key="synthetic-tax-march", legs=closing.legs(extra))
    paper = dict(reason="TaxBasis", native_reason=basis.TAX, parent_certificate=stock["certificate"],
                 assumption="additional quarter of book depreciation", extra_cents=extra)
    item = dict(entry=saved["entry"], rule=saved["rule"], changes={"403": extra, "108": -extra})
    return [(item, intent, paper)]


def scenario_items(saved, stock, label, inputs):
    treatments = basis.changes(stock, inputs)
    rules = basis.LOSS if label == "loss" else basis.PRESENTATION
    require(Counter(r["reason"] for r in saved["rules"].values()) == Counter(rules),
            "missing or duplicated GAAP rule")
    items = []
    for oid, rule in saved["rules"].items():
        reason = rule["reason"]
        changes = treatments[reason]
        require(changes == rule["deltas"] and basis.income(changes) == rule["income_change"],
                "wrong rule movement")
        paper = basis.rule_paper(stock, saved["book"], label, reason, changes)
        item = dict(entry=rule["entry"], rule=oid, commitment=rule["doc_commit"], changes=changes)
        items.append((item, paper["intent"], paper))
    return items


def reconcile_layer(slot, reader, stock, cert, saved, items, reason, verifier):
    args = ("recon", "book-to-book", "--period", m.PERIOD, "--as-known-at", str(cert["known_at"]))
    event = "book_to_book_reconciled"
    native = read(reader, event, *args, "--parent-book", slot.path,
                  "--parent-certificate", slot.directory / (stock["name"] + ".cert"))
    net = basis.check_bridge(native, stock, reader.id, cert["known_at"], items, reason=reason)
    require(native["bridge_digest"] == saved["bridge_digest"], "retained book-to-book bridge changed")
    if verifier:
        prefix = "" if stock["name"] == "march" else stock["name"] + "."
        portable = read(reader, event, *args, "--parent-bundle", slot.directory / (stock["name"] + ".fab"),
                        "--parent-receipt", slot.directory / (prefix + "production.receipt"),
                        "--parent-key", stock["offline"]["public_key"], "--parent-expect", stock["certificate"])
        require(basis.compare_sources(native, portable) == saved["portable_source_digest"],
                "wrong portable parent reconciliation")
    return net


def layer(slot, stock, label, saved, inputs, verifier, *, adjusted):
    path = slot.directory.parent / (("adjusted-" if adjusted else "") + label)
    require(not path.is_symlink() and not (path / "book").is_symlink() and (path / "book").is_dir(),
            "missing or redirected adjustment book")
    reader = BookReader(slot.binary, path, saved["book"])
    tax = label == "tax"
    name = "journal" if tax else "adjustments"
    cert, trial, verified = certificate(reader, name, saved["journal" if tax else "certificate"],
                                        saved.get("offline"), verifier)
    require(cert["status"] == "Current" and not cert["later_entries"], "stale adjustment journal")
    entries = tax_item(saved, stock) if tax else scenario_items(saved, stock, label, inputs)
    seq = [verify_post(reader, *row) for row in entries]
    require(len(set(seq)) == len(entries) and max(seq) == cert["known_at"]
            and trial == m.accumulate([leg for _, intent, _ in entries for leg in intent["legs"]]),
            "posted adjustments differ from certified journal")
    items = [row[0] for row in entries]
    net = reconcile_layer(slot, reader, stock, cert, saved, items, basis.TAX if tax else basis.NATIVE, verifier)
    require(encode(net) == encode(saved["net_cents" if tax else "net"]), "changed combined register")
    income = basis.income(net)
    if not tax:
        require(income == saved["pretax_income"], "different GAAP scenario income")
    result = dict(book=reader.id, journal=cert["oid"], parent=stock["certificate"],
                  bridge=saved["bridge_digest"], accounts=len(net), portable=verified, income=income,
                  rules={"TaxBasis": saved["rule"]} if tax else
                  {row["reason"]: oid for oid, row in saved["rules"].items()})
    journal_net = {k: dr-cr for k, (dr, cr) in trial.items()}
    return result, (reader, cert), (net, journal_net)


def movements(before, after, gross, inputs, extra):
    """Split each change using the certified journals, never a balancing residual."""
    old, prior_journal = before
    new, current_journal = after
    earlier = {}
    if inputs:
        earlier = {"182.3": inputs["deferral"], "114": inputs["premium"],
                   "131": -inputs["deferral"] - inputs["premium"]}
    expected = {"403": extra, "108": -extra} if extra else {}
    rows = {}
    for code in sorted(old.keys() | new.keys() | prior_journal.keys() | current_journal.keys()
                       | gross.keys() | earlier.keys() | expected.keys()):
        facts = earlier.get(code, 0)
        posted = gross.get(code, {})
        correction = posted.get("debit", 0) - posted.get("credit", 0)
        journal = current_journal.get(code, 0) - prior_journal.get(code, 0)
        start, end = old.get(code, 0), new.get(code, 0)
        require(journal == expected.get(code, 0) and start + facts + correction + journal == end,
                f"unexplained cross-book movement on {code}")
        if facts or correction or journal:
            rows[code] = dict(before=start, basis_inputs=facts, regulatory_adjustment=correction,
                              journal_adjustment=journal, after=end)
    return rows


def check_live(observations):
    """Refuse a mixture of different book versions observed during recovery."""
    for reader, prior in observations:
        current = read(reader, "certificate_status", "certificate", "status", prior["oid"])
        require(current == prior, "book moved during cross-book review")


def recover(slot, revision, pin, verifier=None):
    month = retained(slot, pin, revision)
    latest = month["close"]
    settlement_result = revision["settlement"]
    require("journal" in month["tax"], "month predates certification of both tax journals")
    require(("basis" in month) == ("basis" in latest), "inconsistent GAAP coverage")
    has_basis = "basis" in month
    initial, original, initial_proof = certificate(slot, "march", month["certificate"], month["offline"], verifier)
    start, end = settlement_result["parent"], settlement_result["current"]
    require(initial["checked_at"] == start["checked_at"] == end["checked_at"]
            and end["oid"] == latest["certificate"]["oid"] and start["oid"] == latest["prior_certificate"],
            "wrong regulatory history")
    current = settlement.trial(slot, end)
    require(current == latest["certificate"]["trial"], "changed revised regulatory stock")
    beginning = parent(slot, initial, original, None, "march", month["offline"])
    rule = (settlement_result["revenue"] or {}).get("workpaper", revision["revised_oid"])
    final = parent(slot, end, current, rule, "adjusted", latest["offline"])
    inputs = None
    prior = beginning
    if has_basis:
        base = month["basis"]["parent"]
        inputs = basis.check_inputs(base["source"]["paper"]["inputs"])
        extended = settlement.trial(slot, start)
        require(extended == base["report"]["trial"] and base["certificate"] == start["oid"]
                and initial["later_entries"] == [base["source"]["entry"], *start["later_entries"]]
                and initial["status"] == "SupersededBy", "different original basis sequence")
        connect_inputs(slot, month, original, base["report"], inputs)
        prior = parent(slot, start, extended, base["source"]["rule"], "extended", base["offline"])
        require(prior["net"] == base["net"] and final["net"] == latest["basis"]["parent"]["net"],
                "substituted GAAP parent")
    else:
        require(initial == start, "unexpected extended regulatory book")

    observations = [(slot, end)]
    views, registers = {}, {}
    for stage, source, data in (("before", prior, month), ("after", final, latest)):
        views[stage], registers[stage] = {}, {}
        for label in (("tax", "loss", "presentation") if has_basis else ("tax",)):
            tax = label == "tax"
            # The first tax book precedes the optional GAAP input posting.
            stock = beginning if tax and stage == "before" else source
            saved = data["tax"] if tax else data["basis"][label]
            view, observation, values = layer(slot, stock, label, saved, inputs, verifier, adjusted=stage == "after")
            observations.append(observation)
            views[stage][label] = view
            registers[stage][label] = values
    require(len({reader.id for reader, _ in observations}) == len(observations),
            "one book served two different purposes")

    first = m.analysis(dict(trial=original), month["tax"])
    other_cash = inputs["deferral"] + inputs["premium"] if inputs else 0
    last = m.analysis(dict(trial=current), latest["tax"], other_cash_uses=other_cash)
    require(encode(first) == encode(month["analysis"]) and encode(last) == encode(latest["analysis"])
            and views["before"]["tax"]["income"] == first["tax"]["illustrative_income"]
            and views["after"]["tax"]["income"] == last["tax"]["illustrative_income"],
            "income does not reconcile to the tax and regulatory books")
    increase = (settlement_result["depreciation"] or {}).get("cents", 0)
    change = closing.measure(first, last, original["403"][0], increase, revenue_delta=revision["delta_cents"])
    if has_basis:
        for label in ("loss", "presentation"):
            delta = views["after"][label]["income"] - views["before"][label]["income"]
            require(delta == change["gaap_pretax"], "unexpected movement in a GAAP scenario")
            change[label + "_pretax"] = delta
    require(encode(change) == encode(latest["change"]), "different cross-book income changes")
    accounts = {}
    for label in views["before"]:
        tax = label == "tax"
        accounts[label] = movements(registers["before"][label], registers["after"][label],
                                    settlement_result["gross_changes"], inputs if tax else None,
                                    change["additional_tax_depreciation"] if tax else 0)
        impact = basis.income({k: v["after"] - v["before"] for k, v in accounts[label].items()})
        require(impact == change["tax_income" if tax else label + "_pretax"],
                "account movements differ from the recovered income change")
    check_live(observations)
    return dict(month_blake3=pin, units="USD cents", books=len(observations), change=change,
                original_trial=initial_proof, movements=accounts, balance_convention="debits minus credits", **views)
