"""BD-196 / PL-15. Two synthetic GAAP sensitivities over one retained gas book."""
from collections import Counter
import json
import re
import struct

import monthly as m
from fa_process import encode, persist, require, save, unique

# These are scenario inputs in cents. The other two amounts come from the
# regulatory register. Never infer a missing amount from an unexplained gap.
DEFAULTS = {"deferral": 7_500_001, "premium": 4_000_003,
            "removal": 500_007, "lease": 22_000_009}
LOSS = ("ASC980-NotApplied", "AFUDC-EquityVsCapInt")
PRESENTATION = ("CostOfRemovalReclass", "AcqAdjVsPushdown", "LeaseClassification")
NATIVE = "STAT-RECLASS"
TAX = "M1-TEMP-DEPRECIATION"
BRIDGE_FORMAT = b"fa:book-to-book-bridge:v1"
EXTRA = [
    dict(code=code, name=name, type=ty, unit="USD",
         normal_balance="debit" if ty == "Asset" else "credit")
    for code, name, ty in [
        ("SIM-GW", "Simulation acquisition goodwill", "Asset"),
        ("SIM-ROU", "Simulation right of use", "Asset"),
        ("SIM-LEASE", "Simulation lease payable", "Liability"),
    ]
]
# Account locators for the simulation. The registry itself is unchanged.
CITATIONS = {"108": "108 A(1)", "114": "114 A", "131": "131", "182.3": "182.3 A",
             "254": "254 A", "407.3": "407.3", "107": "107", "419.1": "419.1"}


def check_inputs(inputs):
    require(type(inputs) is dict and inputs.keys() == DEFAULTS.keys()
            and all(type(v) is int and 0 < v <= 10**12 for v in inputs.values()),
            "expected positive integer USD cents for deferral, premium, removal and lease")
    return inputs


def account_id(book_id, code):
    return m.vertex(b"fa:vid:account:v1", bytes.fromhex(book_id), code.encode())[::-1].hex()


def bridge_bytes(recon, reason=NATIVE):
    """Re-encode FA's public v1 bridge from the JSON projection, including every explanation."""
    def fixed(value, size):
        require(re.fullmatch(r"[0-9a-f]{" + str(2 * size) + "}", value), "invalid FA identifier")
        return bytes.fromhex(value)

    def number(value, size=4, signed=False):
        limit = 1 << (size * 8 - int(signed))
        require(type(value) is int and (-limit if signed else 0) <= value < limit,
                "bridge integer outside range")
        return value.to_bytes(size, "little", signed=signed)

    def amount(value):
        return number(m.signed(value), 16, True)

    require(reason in (NATIVE, TAX), "unsupported March reconciliation reason")
    tag = {NATIVE: b"\x08", TAX: b"\x04"}[reason]
    rows = recon["rows"]
    parts = [BRIDGE_FORMAT, fixed(recon["parent_book_id"], 16), number(recon["parent_known_at"], 8),
             fixed(recon["layered_book_id"], 16), number(recon["layered_known_at"], 8), number(len(rows))]
    for row in rows:
        code = row["code"].encode()
        require(row["unit"] == "USD" and row["account"] == account_id(recon["layered_book_id"], row["code"]),
                "bridge account or unit mismatch")
        parts.extend([fixed(row["account"], 16)[::-1], number(len(code)), code, number(0),
                      amount(row["parent_net"]), amount(row["adjustments_net"]),
                      amount(row["layered_net"]), number(len(row["explanations"]))])
        for exp in row["explanations"]:
            require(exp["reason_code"] == reason and exp["permanent"] is False, "wrong FA reason")
            parts.extend([fixed(exp["entry"], 16)[::-1], fixed(exp["rule_version_oid"], 32),
                          tag, amount(exp["net_delta"])])
    return b"".join(parts)


def check_bridge(recon, parent, layer_id, prefix, expected, *, reason=NATIVE):
    """Every account, including zero and offsetting movements, must reconcile independently."""
    require(recon["parent_book_id"] == parent["book"] and parent["book"] != layer_id
            and layer_id == recon["layered_book_id"]
            and recon["parent_known_at"] == parent["known_at"] and recon["layered_known_at"] == prefix
            and recon["period"] == m.PERIOD and recon["effective_through"] == m.DATE
            and recon["parent_ancestry"] == [dict(book_id=parent["book"], known_at=parent["known_at"])],
            "different parent, layer or period")
    net = dict(parent["net"])
    wanted = Counter()
    for item in expected:
        for code, delta in item["changes"].items():
            net[code] = net.get(code, 0) + delta
            wanted[code, item["entry"], item["rule"], delta] += 1
    seen, observed = {}, Counter()
    for row in recon["rows"]:
        code = row["code"]
        start = parent["net"].get(code, 0)
        require(code in net and code not in seen and m.signed(row["parent_net"]) == start
                and m.signed(row["adjustments_net"]) == net[code] - start
                and m.signed(row["layered_net"]) == net[code],
                f"FPLINE-REF-514 unexplained difference on {code}")
        seen[code] = m.signed(row["layered_net"])
        for exp in row["explanations"]:
            observed[code, exp["entry"], exp["rule_version_oid"], m.signed(exp["net_delta"])] += 1
    require(seen == net and not sum(net.values()) and wanted == observed,
            "FPLINE-REF-514 missing, duplicate or substituted adjustment")
    raw = bridge_bytes(recon, reason)
    digest = m.tl.blake3_hex(BRIDGE_FORMAT + struct.pack("<I", len(raw)) + raw)
    require(raw.hex() == recon["bytes"] and digest == recon["bridge_digest"],
            "canonical bridge differs from reconciliation")
    return seen


def post(book, intent, workpaper, *, reason=None):
    """Plan once. Bind the same document to the evidence and the native rule OID."""
    key = intent["idempotency_key"]
    file = save(book.directory / (key + ".json"), intent)
    paper = save(book.directory / (key + ".rule.json"), workpaper)
    doc, review = m.upload(book, paper, "application/json")
    rule = doc["oid"]
    plan_path = book.directory / (key + ".plan")
    command = ("post",)
    if reason is not None:
        require(reason in m.REASONS and reason == workpaper["reason"], "FPLINE-REF-514 unknown rule")
        command = ("recon", "post", "--reason-code", NATIVE, "--rule-oid", rule)
    plan = book.one(*command, "--intent", file, "--evidence", rule,
                    "--dry-run", "--plan-out", plan_path, event="plan")
    evidence = [dict(doc_commit=doc["doc_commit"], document_oid=rule, role=1)]
    require(plan["idempotency_key"] == key.encode().hex() and plan["period"] == m.PERIOD
            and plan["principal"] == m.principal("operator")[::-1].hex()
            and plan["effective_date"] == m.DATE and plan["evidence"] == evidence
            and plan["class"] == "Original", "different adjustment scope or workpaper")
    legs = [dict(account=r["account_vid"], side=r["side"], amount=r["amount"],
                 dimension_set=r["dimensions"]) for r in plan["legs"]]
    require(Counter(map(encode, legs)) == Counter(map(encode, m.native_legs(book, intent["legs"]))),
            "adjustment loses a posting leg or dimension")
    vid = m.entry(book.id, key)
    receipt = book.commit_once(plan_path, dict(book=book.id, pin=book.binary.pin, entry=vid,
        principal="operator", period=m.PERIOD, key=key, source=doc["doc_commit"], review=review,
        evidence=evidence, proposal_digest=plan["proposal_digest"], plan_digest=plan["plan_digest"],
        certificate_digest=plan["certificate_digest"]), external_feed=False)
    stored = book.one("entry", "show", vid, event="entry")
    require(stored["found"] is True and stored["vid"] == vid and stored["effective_date"] == m.DATE
            and stored["proposal_digest"] == plan["proposal_digest"]
            and stored["entry_digest"] == receipt["entry_digest"]
            and stored["recorded_at"] == receipt["recorded_at"], "adjustment receipt mismatch")
    return dict(entry=vid, recorded_at=receipt["recorded_at"], rule=rule,
                commitment=doc["doc_commit"], review=review, paper=workpaper)


def references(legs):
    return {r["account"]: "18 CFR Part 201 Account " + CITATIONS[r["account"]]
            for r in legs if not r["account"].startswith("SIM-")}


def input_paper(certificate, inputs):
    legs = [m.leg("debit", "182.3", inputs["deferral"]), m.leg("debit", "114", inputs["premium"]),
            m.leg("credit", "131", inputs["deferral"] + inputs["premium"])]
    intent = dict(effective_date=m.DATE, idempotency_key="sim-basis-input",
                  description="Synthetic recoverable cost and acquisition premium", legs=legs)
    return dict(synthetic=True, original=certificate, inputs=inputs, intent=intent,
                accounts=references(legs), units="USD cents")


def extend_parent(book, report, inputs, verifier):
    """Add two explicit scenario facts after the original month's certificate."""
    paper = input_paper(report["oid"], inputs)
    legs = paper["intent"]["legs"]
    source = post(book, paper["intent"], paper)
    totals = {code: list(pair) for code, pair in report["trial"].items()}
    for code, pair in m.accumulate(legs).items():
        before = totals.get(code, [0, 0])
        totals[code] = [a + b for a, b in zip(before, pair)]
    new = m.certified(book, totals, name="extended")
    require(report["known_at"] < source["recorded_at"] <= new["known_at"], "wrong parent timeline")
    prior = book.one("replay", book.directory / "march.cert", event="trial_balance")
    require(prior["known_at"] == report["known_at"] and prior["balanced"] is True
            and {r["code"]: [m.cents(r["debits"]), m.cents(r["credits"])]
                 for r in prior["rows"]} == report["trial"], "original trial balance changed")
    offline = m.portable(book, new, verifier, name="extended") if verifier else None
    return dict(book=book.id, certificate=new["oid"], known_at=new["known_at"], source=source,
                offline=offline, report=new,
                net={k: dr - cr for k, (dr, cr) in totals.items()})


def changes(parent, inputs):
    net = parent["net"]
    equity = -net["419.1"]
    require(equity > 0 and net["107"] == equity - net["432"]
            and 0 < inputs["removal"] <= -net["108"]
            and net["182.3"] == inputs["deferral"] and net["114"] == inputs["premium"],
            "incompatible regulatory amounts")
    # Separate what-if views. Holding the debt credit fixed avoids assuming
    # an unobserved alternative interest rate. Only the premium is reclassified.
    return {
        "ASC980-NotApplied": {"407.3": net["182.3"], "182.3": -net["182.3"]},
        "AFUDC-EquityVsCapInt": {"419.1": equity, "107": -equity},
        "CostOfRemovalReclass": {"108": inputs["removal"], "254": -inputs["removal"]},
        "AcqAdjVsPushdown": {"SIM-GW": net["114"], "114": -net["114"]},
        "LeaseClassification": {"SIM-ROU": inputs["lease"], "SIM-LEASE": -inputs["lease"]},
    }


def read_rule(read, item):
    raw = bytes.fromhex(read["bytes_hex"])
    require(read["oid"] == item["rule"] and read["doc_commit"] == item["commitment"]
            and read["kind"] == "Workpaper" and read["grade"] == "AgentUpload"
            and read["view"] == "full" and raw == encode(item["paper"]),
            "FPLINE-REF-514 substituted rule workpaper")
    reason = json.loads(raw, object_pairs_hook=unique)["reason"]
    require(reason in m.REASONS, "FPLINE-REF-514 unknown reason")
    return reason


def income(net):
    return -sum(net.get(code, 0) for code in ("489.2", "853", "403", "432", "419.1", "407.3"))


def compare_sources(native, portable):
    # FA commits a different evidence chain for native replay and portable stock.
    # Only the latter includes the authenticated bundle and checkpoint digests.
    a, b = native["parent_source_digest"], portable["parent_source_digest"]
    require(a != b and all(re.fullmatch("[0-9a-f]{64}", d) and int(d, 16) for d in (a, b)),
            "missing or indistinguishable parent evidence")
    require(portable == dict(native, parent_source_digest=b),
            "portable parent disagrees with native reconciliation")
    return b


def rule_paper(parent, layer, label, reason, deltas):
    require(sum(deltas.values()) == 0 and all(type(d) is int and d for d in deltas.values()),
            "unbalanced or empty adjustment")
    legs = [m.leg("debit" if delta > 0 else "credit", code, abs(delta), code in ("107", "419.1"))
            for code, delta in deltas.items()]
    intent = dict(effective_date=m.DATE, idempotency_key="sim-" + reason,
                  description="Synthetic " + reason, legs=legs)
    return dict(schema="fpline.sim.basis/1", synthetic=True, reason=reason, native=NATIVE,
                parent=parent["book"], parent_certificate=parent["certificate"], layer=layer,
                scenario=label, period=m.PERIOD, accounts=references(legs), intent=intent,
                source=parent["source"]["rule"])


def run_layer(book, gas, parent, label, rules, treatments, verifier, *, adjusted=False):
    directory = "adjusted-" + label if adjusted else label
    layer = m.prepare(book.binary, book.directory.parent / directory, gas + EXTRA)
    certificate = "adjusted.cert" if adjusted else "extended.cert"
    anchor = ("--parent-book", book.path, "--parent-certificate", book.directory / certificate)
    anchored = layer.one("recon", "anchor", *anchor, "--grant", "schema_change",
                         event="adjustment_layer_anchored")
    require(anchored["parent_book_id"] == book.id and anchored["layered_book_id"] == layer.id
            and anchored["parent_known_at"] == parent["known_at"]
            and anchored["already_recorded"] is False, "different parent anchor")
    history = []
    def reconcile(*args):
        return layer.one("recon", "book-to-book", "--period", m.PERIOD, *anchor, *args,
                         event="book_to_book_reconciled")

    for reason in rules:
        deltas = treatments[reason]
        paper = rule_paper(parent, layer.id, label, reason, deltas)
        item = post(layer, paper["intent"], paper, reason=reason)
        item["changes"] = deltas
        history.append(item)
        if len(history) == 1:
            first = reconcile()
            check_bridge(first, parent, layer.id, item["recorded_at"], history)

    current = reconcile()
    net = check_bridge(current, parent, layer.id, history[-1]["recorded_at"], history)
    earlier = reconcile("--as-known-at", str(history[0]["recorded_at"]))
    require(first == earlier, "later adjustments changed an earlier reconciliation")
    # A layer's own trial balance contains its journal only. It is never
    # interchangeable with the combined parent + adjustments view.
    legs = [leg for item in history for leg in item["paper"]["intent"]["legs"]]
    trial = m.certified(layer, m.accumulate(legs), name="adjustments")
    require(trial["known_at"] == current["layered_known_at"], "layer changed before certification")
    offline = portable_source = None
    if verifier:
        offline = m.portable(layer, trial, verifier, name="adjustments")
        proof = parent["offline"]
        portable = layer.one("recon", "book-to-book", "--period", m.PERIOD,
                             "--as-known-at", str(trial["known_at"]),
                             "--parent-bundle", book.directory / proof["bundle"],
                             "--parent-receipt", book.directory / proof["receipt"],
                             "--parent-key", proof["public_key"], "--parent-expect", parent["certificate"],
                             event="book_to_book_reconciled")
        portable_source = compare_sources(current, portable)
        save(layer.directory / "portable.json", portable)
    # Recover the domain codes using FA's returned OIDs, not the posting order.
    by_id = {item["rule"]: item for item in history}
    require(len(by_id) == len(rules), "aliased basis rules")
    recovered = {}
    for row in current["rows"]:
        for exp in row["explanations"]:
            oid = exp["rule_version_oid"]
            if oid in recovered:
                continue
            doc = layer.one("document", "read", oid, event="document_read")
            item = by_id[oid]
            reason = read_rule(doc, item)
            recovered[oid] = dict(reason=reason, entry=exp["entry"], deltas=item["changes"],
                                  income_change=income(item["changes"]), doc_commit=item["commitment"])
    require(Counter(r["reason"] for r in recovered.values()) == Counter(rules),
            "FPLINE-REF-514 reason coverage differs")
    save(layer.directory / "reconciliation.json", current)
    return dict(book=layer.id, bridge_digest=current["bridge_digest"], known_at=current["layered_known_at"],
                certificate=trial, offline=offline, portable_source_digest=portable_source,
                parent_source_digest=current["parent_source_digest"], rules=recovered, net=net,
                pretax_income=income(net), prior_bridge_digest=earlier["bridge_digest"])


def check_tax_history(book, layer, output, parent, *, adjusted=False):
    # A new parent stock cannot be used with the original tax anchor. Pinning
    # the original certificate must still recover the complete old bridge.
    args = ("recon", "book-to-book", "--period", m.PERIOD, "--parent-book", book.path)
    # FA refuses this read before it emits a book coordinate. Bind that
    # refusal to the exact parent and prior anchor in its diagnostic.
    raw = layer.binary.run([*args, "--book", layer.path, "--json"], layer.directory)
    name = "adjusted-stale-parent.ndjson" if adjusted else "stale-parent.ndjson"
    persist(layer.directory / name, raw.stdout)
    event = json.loads(raw.stdout, object_pairs_hook=unique)
    refused = event["data"]
    anchor = output["certificate"]["known_at"]
    message = re.fullmatch(rf"parent book {book.id} is at known-at ([0-9]+), which supersedes "
                           rf"layer anchor {anchor}; propagate parent restatement first", refused["message"])
    require(event["v"] == 1 and event["event"] == "error" and event["book"] in (None, layer.id)
            and event["authority"]["principal"] == "operator" and raw.returncode == refused["exit"] == 3
            and refused["refusal_id"] == refused["refusal"]["code"] == "FA-REF-194"
            and message and int(message[1]) >= parent["known_at"] > anchor,
            "expected refusal of unpropagated parent change")
    journal = output["tax"].get("journal")
    at = ("--as-known-at", str(journal["known_at"])) if journal else ()
    original = layer.one(*args, "--parent-certificate", book.directory / "march.cert", *at,
                         event="book_to_book_reconciled")
    require(encode(original) == (layer.directory / "reconciliation.json").read_bytes()
            and original["parent_known_at"] == output["certificate"]["known_at"]
            and original["bridge_digest"] == output["tax"]["bridge_digest"],
            "earlier tax reconciliation changed after parent update")
    return dict(parent_change_refused=refused["refusal_id"], original_digest=original["bridge_digest"])


def compare(book, gas, output, inputs, verifier, tax_layer):
    check_inputs(inputs)
    report = output["certificate"]
    require(inputs["removal"] <= report["trial"]["108"][1],
            "removal component exceeds original depreciation provision")
    parent = extend_parent(book, report, inputs, verifier)
    tax_history = check_tax_history(book, tax_layer, output, parent)
    result = sensitivities(book, gas, parent, inputs, verifier, output["analysis"])
    result.update(original_certificate=report["oid"], tax_history=tax_history)
    save(book.directory.parent / "basis.json", result)
    return result


def sensitivities(book, gas, parent, inputs, verifier, original, *, adjusted=False):
    """Run the same five treatments against an explicit version of the regulatory stock."""
    treatments = changes(parent, inputs)
    require(tuple(treatments) == m.REASONS == LOSS + PRESENTATION, "unexpected reason set")
    loss = run_layer(book, gas, parent, "loss", LOSS, treatments, verifier, adjusted=adjusted)
    presentation = run_layer(book, gas, parent, "presentation", PRESENTATION, treatments, verifier,
                             adjusted=adjusted)
    require(loss["parent_source_digest"] == presentation["parent_source_digest"]
            and loss["portable_source_digest"] == presentation["portable_source_digest"]
            and loss["book"] != presentation["book"] and loss["net"]["182.3"] == 0
            and loss["net"]["419.1"] == 0 and loss["net"]["107"] == original["sensitivity"]["cwip_added"]
            and loss["pretax_income"] == original["sensitivity"]["pretax_income"] - inputs["deferral"]
            and presentation["pretax_income"] == income(parent["net"]) == original["gaap"]["pretax_income"]
            and presentation["net"]["114"] == 0 and presentation["net"]["SIM-GW"] == inputs["premium"]
            and presentation["net"]["SIM-ROU"] == -presentation["net"]["SIM-LEASE"] == inputs["lease"]
            and presentation["net"]["254"] == -inputs["removal"],
            "FPLINE-REF-514 scenario does not reconcile to March")
    return dict(synthetic=True, units="USD cents", parent=parent, native_reason=NATIVE,
                pipeline_reasons=len(treatments), loss=loss, presentation=presentation,
                regulatory_pretax=income(parent["net"]),
                loss_income_change=loss["pretax_income"] - income(parent["net"]))
