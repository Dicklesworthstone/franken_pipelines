"""BD-142. Replay fuel valuation, collections and synthetic refund provisions."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

from bd126_billing_trueup_refund import ROOT, FIX, meters, km, _rpc, tl, plan, base_ok
from bd142_books import FIXTURE, PIN, approve, encode

GATE = "KA-FA-03"
FLAGS = ROOT / "registries/flags.toml"


def flags_ok(envelope, names):
    flags = envelope.get("flags")
    return (isinstance(flags, dict) and len(names) == 10 and flags.keys() == names
            and all(value is False for value in flags.values()))


def balance(data, *settled, fuel=(), refunds=(), vintages=None):
    """Independently reconstruct both sides, including every supersession."""
    expected = {}

    def pair(debit, credit, amounts):
        gross, reversed_amount = sum(amounts), sum(amounts[:-1])
        for account, dr, cr in [(debit, gross, reversed_amount), (credit, reversed_amount, gross)]:
            d, c, _ = expected.get(account, (0, 0, 0))
            expected[account] = (d + dr, c + cr, d + dr - c - cr)

    # The preview has one tax entry. Every later vintage repeats that
    # workpaper and replaces any prior revenue summary.
    pair("282", "254", [5600000000] * (vintages or 1 + len(settled)))
    if settled:
        pair("131", "489.2", settled)
    if refunds:
        pair("496", "229", refunds)
    # Positive credits belong to shippers. A later zero reverses the whole
    # prior deferral. Keep gross sides separate even where tax also uses 254.
    for sign, debit, credit in [(1, "854", "254"), (-1, "182.3", "854")]:
        amounts = [max(sign * n, 0) for n in fuel]
        if any(amounts):
            pair(debit, credit, amounts)
    return data["accounts"] == [
        dict(account=k, debit_cents=str(dr), credit_cents=str(cr), net_debit_cents=str(net))
        for k, (dr, cr, net) in sorted(expected.items())]


def party_lines(data, side):
    """A balanced summary can still put the liability on the wrong shipper."""
    lines = data["lines"]
    return (len(lines) == 2 and len({line["key"] for line in lines}) == 1
            and all(not line["reversed"] and line["side"] == side for line in lines)
            and {line["party"]: line["amount_cents"] for line in lines}
            == {"ship_one": "2000658", "ship_two": "1000329"})


def valuation(cut, true_up, **changes):
    doc = dict(system="SYS-A", period="2027-03", tracker="trk_billing", clause="fuel-reset-1",
               true_up_root=true_up["cas_root"], kind="compressor_fuel", source="idx_march",
               cents_per_dth="1301/4", accounts=["18 CFR Part 201 Account " + code for code in
                   (["182.3", "854"] if int(true_up["closing_dth"]) < 0 else ["854", "254"])])
    doc.update(changes)
    return dict(anchor=cut["anchor"], input_digest=cut["input_digest"],
                prices=[dict(document=doc, digest=tl.blake3_hex(encode(doc)))])


def main():
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    inputs = {"bin:" + k: tl.blake3_file(path) for k, path in bins.items()}
    inputs.update(tax=tl.blake3_file(str(FIXTURE)), fixtures=tl.blake3_file(str(FIX)), windows=tl.blake3_file(str(meters.FIXTURE)),
                  flags=tl.blake3_file(str(FLAGS)),
                  mutation_library=tl.blake3_file(__file__), registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                  stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter(bead="BD-142", repo_root=str(ROOT), script_path=__file__, build_profile="m0,m1",
                           start_inputs=inputs, git_label=label, replay_argv=["bash", "tests/e2e/bd142_transport.sh"])
    proof = {"tax": inputs["tax"], "fixtures": inputs["fixtures"], "windows": inputs["windows"], "flags": inputs["flags"]}
    trial = 0

    def emit(step, ok, gate=GATE, execution=None, elapsed=0, refusal=None):
        nonlocal trial
        fault = None
        negative = bool(refusal) or step.startswith("reject.") or step in {"wrong.digest", "short.cash", "reassigned"}
        if negative:
            trial += 1
            fault = dict(library=inputs["mutation_library"], trial=trial, **{"class": step},
                         control="books." + step if ok else "missed")
        log.emit(step=step, gate=gate, inputs=dict(proof), expected={"t": "bool", "v": True, "src": "spec:BD-142"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=("caught" if ok else "missed") if negative else ("measured" if ok else "indeterminate"),
                 reason=None if ok else step + " failed", refusal=refusal, fault=fault, exec_rec=execution,
                 elapsed_ms=elapsed, seed={"kind": "fixture", "value": "142"})
        if not ok and step != "incomplete":
            raise RuntimeError(step)

    def rpc(verb, args, key=None):
        rc, reply, _ = _rpc(sock, credential, verb, args, key)
        if rc or reply["envelope"]["event"] != "result" or not flags_ok(reply["envelope"], flags):
            raise RuntimeError(verb)
        return reply["envelope"]["data"]

    def stage(day, axis, value, claim, vintage=0):
        args = dict(point_id=f"pt_syn_PT-{100+axis}", gas_day=f"2027-03-{day:02}", claim_id=claim,
                    qty_mantissa=str(value), qty_scale=0, qty_unit="Dth", qty_basis=meters.BASIS, vintage=vintage)
        if vintage:
            args["correction_reason"] = "restated daily receipts"
        return rpc("meas.vintage.commit", args)

    def cli(step, words, *, key=None, expect=None, user=None, predicate=None):
        verb = ".".join(words[:3] if words[0] in ("tariff", "books") else words[:2]).replace("-", "_")
        rc, env, _, execution, ms = client.invoke(user or op, words, verb, {}, key)
        data, refusal = env.get("data") or {}, env.get("refusal") or {}
        proof["response"] = tl.blake3_bytes(meters.encode(env))
        if expect:
            ok = (rc == expect[0] and refusal.get("code") == f"FPLINE-REF-{expect[1]}"
                  and not any(k in data for k in ("transport", "accounts", "fold_digest", "receipts")))
        else:
            ok = (rc == 0 and env["event"] == "result" and env["verb"] == verb and predicate(data)
                  and (words[0] != "books" or (data["basis_state"] == "ShadowUncertified"
                       and data["synthetic"] and data["world"] == world and data["package_digest"] == package_pin)))
        emit(step, ok and flags_ok(env, flags), execution=execution, elapsed=ms,
             refusal={k: refusal[k] for k in ("code", "title")} if refusal else None)
        return data

    def paper(settlement=None, previous=None, **options):
        generation = previous["workpaper"]["generation"] + 1 if previous else 0
        return approve(dict(world=world, period="2027-03", book="bk_gas", generation=generation,
                            locator=f"wkp_transport_{generation}", policy="pol_transport",
                            ledger=tl.blake3_hex(f"transport_{generation}".encode()),
                            replaces=previous["approved_digest"] if previous else None,
                            returns=hand["returns"], tax=hand["gas"],
                            transport=dict(system="SYS-A", meter_plan_digest=pin, settlement=settlement, **options)))

    proc = sock = credential = op = owner = client = package_pin = None

    def install(design):
        nonlocal root, pin
        root = Path(tempfile.mkdtemp(prefix="fpl142-", dir="/tmp"))
        (root / "data").mkdir(mode=0o700)
        (root / "plan").write_bytes(meters.encode(design))
        proof["plan"] = tl.blake3_file(str(root / "plan"))
        pin = proof["plan"].split(":")[1]
        preview = paper()
        launch("preview", [preview])
        return preview

    def close_month():
        for day in range(1, 32):
            for axis, value in enumerate(case["daily_dth"]):
                stage(day, axis, value, meters.V0 if (day, axis) == (1, 0) else f"clm_day{day}_axis{axis}")
        return rpc("meas.close.commit", dict(system="sys_clock", period="2027-03",
                                             title_status="closed", imbalance_mantissa="0"))

    def launch(name, vintages, reject=None):
        nonlocal proc, sock, op, owner, client, credential, package_pin
        km._stop_daemon(proc)
        proc = None
        run = root / name
        run.mkdir(mode=0o700)
        sock, op, owner = run / "s", run / "op", run / "owner"
        path = run / "books.json"
        path.write_bytes(encode(dict(schema="fpline.books-replay/1", world=world, months=[
            dict(book="bk_gas", period="2027-03", vintages=vintages)])))
        proof["package"] = tl.blake3_file(str(path))
        package_pin = proof["package"].split(":")[1]
        try:
            proc = km._start_daemon(bins["fplined"], root / "data", sock, op, owner, run / "ci",
                                    meter_plan=(root / "plan", pin), simulation_world=world,
                                    books_replay=(path, package_pin), max_requests=400)
        except RuntimeError as e:
            if not reject:
                raise
            emit(name, "rc=2: invalid books replay: " + reject in str(e) and not op.exists() and not sock.exists())
            return
        if reject:
            emit(name, False)
        client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
        credential = json.loads(op.read_bytes())

    def state(data, label, *, eligible=False):
        t = data["transport"]
        return (data["status"] == "incomplete" and len(data["tasks"]) == 16 and
                t["meter_plan_digest"] == pin and t["eligible"] is eligible and
                len(t["agreements"]) == 1 and t["agreements"][0]["state"] == label and
                t["agreements"][0]["agreement"] == "sa_A")

    def settlement(data, total, receipt):
        return dict(anchor=client.current_anchor(op), input_digest=data["transport"]["input_digest"],
                    credit_citation="18 CFR Part 201 Account 489.2",
                    collections=[dict(agreement="sa_A", receipt=receipt, amount_cents=str(total))])

    try:
        result, execution, elapsed = tl.run_binary("fplined", bins["fplined"], inputs["bin:fplined"], ["--help"], str(ROOT))
        emit("candidate", inputs["tax"] == PIN and result.returncode == 0 and "--books-replay" in result.stderr and "--simulation-world" in result.stderr,
             execution=execution, elapsed=elapsed)
        case = json.loads(FIX.read_bytes())
        flags = {row["name"] for row in tomllib.loads(FLAGS.read_text())["flag"]}
        world, month = case["world"], case["month"]
        spec = plan(case, json.loads(meters.FIXTURE.read_bytes()))
        # One complete contract population. Exclude the intentionally unpriceable
        # controls from the distinct BD-126 plan before hashing this plan.
        spec["billing"]["agreements"] = [a for a in spec["billing"]["agreements"] if a["agreement"] == "sa_A"]
        spec["billing"]["trackers"] = [t for t in spec["billing"]["trackers"] if t["trk"] == "trk_billing"]
        root = pin = None
        track = ["tariff", "true-up", "prepare", "--trk", "trk_billing", "--period", month]
        bill = ["tariff", "bill", "prepare", "--shipper", "ship_one", "--system", "SYS-A",
                "--month", month, "--agreement"]
        tkey = f"fpline1:{world}:trueup:SYS-A:trk_billing:{month}:g0"
        akey = f"fpline1:{world}:bill:SYS-A:sa_A:{month}:g0"
        hand = json.loads(FIXTURE.read_bytes())
        suffix = ["--book", "bk_gas", "--period", "2027-03"]
        status = ["books", "close", "status"] + suffix
        trial_balance = ["books", "trial-balance", "show"] + suffix
        slots = ["books", "slot", "check"] + suffix
        # The tariff-only control has 178560 Dth of assumed eligible cost
        # versus 465000 metered. Its zero true-up cannot clear the Books task.
        install(spec)
        close_month()
        mismatch = cli("mismatch.tracker", track, key=tkey,
                       predicate=lambda d: d["filed"] is False and d["closing_dth"] == "0")
        gap = cli("mismatch.gap", status, predicate=lambda d: d["transport"]["tracker_state"] == "ineligible"
                  and d["transport"]["metered_fuel_dth"] == {"sys_clock": "465000"}
                  and d["transport"]["fuel_true_ups"]["trk_billing"]["eligible_cost_dth"] == "178560"
                  and "metered fuel" in d["transport"]["tracker_gap"] and d["tasks"][1]["state"] == "missing")
        cut = dict(anchor=client.current_anchor(op), input_digest=gap["transport"]["input_digest"])
        cli("future.bill", bill + ["sa_A"], key=akey, predicate=lambda d:
            d["refund_illustration"] == case["refund_expected"] and "refund_provision" not in d)
        cli("future.exposure", status, predicate=lambda d: state(d, "prepared", eligible=True)
            and d["transport"]["refund_state"] == "ineligible"
            and d["transport"]["refund_gap"] == "missing service-month refund amount"
            and "refund_candidate" not in d["transport"]
            and d["transport"]["agreements"][0]["refund_exposures"] == ["TRF-FT-1"])
        launch("reject.mismatch", [paper(tracker_valuation=valuation(cut, mismatch, accounts=[]))],
               "true-up does not reconcile to metered fuel and retention")

        # Two half-share agreements back a single 595200 - 465000 Dth
        # liability. Complete tracker valuation before collecting any bill.
        spec["billing"]["trackers"][0]["actual_cost"] = "465000"
        shared = json.loads(encode(spec))
        shared["billing"]["trackers"][0].update(forecast_cost="595200", filed="1/25")
        base = shared["billing"]["agreements"][0]
        base["fuel"] = "1/25"
        base["determinant"]["share"] = "1/2"
        shared["billing"]["agreements"].append(dict(base, agreement="sa_split",
            determinant=dict(base["determinant"], agreement="sa_split")))
        preview = install(shared)
        close_month()
        credit = cli("shared.tracker", track, key=tkey, predicate=lambda d: d["closing_dth"] == "130200"
                     and set(d["agreement_closes"]) == {"sa_A", "sa_split"})
        shared_inputs = cli("shared.scope", status, predicate=lambda d: d["transport"]["tracker_state"] == "unpriced"
                            and len(d["transport"]["agreements"]) == 2
                            and list(d["transport"]["fuel_true_ups"]) == ["trk_billing"]
                            and d["transport"]["fuel_true_ups"]["trk_billing"]["recovery_dth"] == "595200")
        cut = dict(anchor=client.current_anchor(op), input_digest=shared_inputs["transport"]["input_digest"])
        over = paper(None, preview, tracker_valuation=valuation(cut, credit))
        launch("over", [preview, over])
        cli("shared.over", status, predicate=lambda d: [t["state"] for t in d["tasks"][:3]] ==
            ["complete", "complete", "missing"] and len(d["transport"]["tracker_valuation"]["prices"]) == 1)
        cli("shared.balance", trial_balance, predicate=lambda d: balance(d, fuel=(42347550,), vintages=2))
        zero = paper(None, over, tracker_valuation=valuation(cut, credit, cents_per_dth="1/1000000", accounts=[]))
        launch("round-zero", [preview, over, zero])
        cli("zero.withdraw", slots, predicate=lambda d: len(d["active_keys"]) == 1 and len(d["receipts"]) == 5
            and d["receipts"][-1]["withdraws"] == d["receipts"][2]["key"])
        cli("zero.balance", trial_balance, predicate=lambda d: balance(d, fuel=(42347550, 0), vintages=3))
        again = paper(None, zero, tracker_valuation=valuation(cut, credit))
        launch("reinstate", [preview, over, zero, again])
        cli("zero.reinstate", slots, predicate=lambda d: len(d["active_keys"]) == 2
            and d["receipts"][-1]["key"].endswith(":g2") and d["receipts"][-1]["amount_cents"] == "42347550")
        chain = [preview, over, zero, again]
        launch("reject.index.early", chain + [paper(None, again, tracker_valuation=dict(cut, withdraw=True))],
               "fuel withdrawal requires a superseded true-up")
        launch("unpaid", chain)
        cli("unpaid.withdraw", ["effect", "withdraw", credit["effect_id"], "--expect-digest", credit["effect_digest"]],
            key=f"fpline1:{world}:withdraw:SYS-A:{credit['effect_id']}:NT:g0",
            predicate=lambda d: d["status"] == "withdrawn" and d["effect_digest"] == credit["effect_digest"])
        stale = cli("unpaid.stale", status, predicate=lambda d: d["transport"]["tracker_state"] == "stale"
                    and "fold_digest" not in d and "tracker_valuation" not in d["transport"])
        retire = dict(anchor=client.current_anchor(op), input_digest=stale["transport"]["input_digest"], withdraw=True)
        launch("retire", chain + [paper(None, again, tracker_valuation=retire)])
        cli("unpaid.reversal", trial_balance, predicate=lambda d: balance(d, fuel=(42347550, 0, 42347550, 0), vintages=5))
        cli("unpaid.status", status, predicate=lambda d: d["transport"]["tracker_state"] == "ineligible"
            and d["transport"]["settlement_state"] == "unapproved" and "collections" not in d["transport"]
            and d["tasks"][1]["state"] == "missing")

        # The original illustration begins in August. Only this second plan
        # collects subject to refund in March and remains unpaid at the cut.
        spec["billing"]["agreements"][0]["refund_illustration"] = dict(
            start="2027-03-30", days=2, excess_cents_per_day="1000000", final_order="2027-03-31",
            payment="2027-04-02", due=None, report_due=None, prime=[
                dict(year=2027, quarter=1, rate="2/25"), dict(year=2027, quarter=2, rate="3/40")])
        # Two half-share agreements on one physical point. Keep their
        # individual refunds distinct even though both use the same filing.
        order = spec["billing"]["agreements"][0]["refund_illustration"]
        first, second = shared["billing"]["agreements"]
        first["refund_illustration"] = order
        second.update(shipper="ship_two", refund_illustration=dict(order, excess_cents_per_day="500000"))
        second["determinant"]["shipper"] = "ship_two"
        start = install(shared)
        close_month()
        cli("parties.tracker", track, key=tkey, predicate=lambda d: d["closing_dth"] == "130200")
        one = cli("parties.first", bill + ["sa_A"], key=akey,
                  predicate=lambda d: d["money_summary"]["minor"] == "627440000"
                  and d["refund_provision"]["total_cents"] == "2000658")
        other = ["ship_two" if word == "ship_one" else word for word in bill]
        two = cli("parties.second", other + ["sa_split"], key=akey.replace(":sa_A:", ":sa_split:"),
                  predicate=lambda d: d["money_summary"]["minor"] == "627440000"
                  and d["refund_provision"]["total_cents"] == "1000329")
        both = cli("parties.preview", status, predicate=lambda d:
                   d["transport"]["refund_state"] == "unapproved" and
                   d["transport"]["refund_candidate"]["items"] == {
                       name: dict(b["refund_provision"], shipper=party, bill_root=b["cas_root"], filing="TRF-FT-1")
                       for name, party, b in [("sa_A", "ship_one", one), ("sa_split", "ship_two", two)]})
        tender = settlement(both, 627440000, "cash_first")
        tender["collections"].append(dict(agreement="sa_split", receipt="cash_second", amount_cents="627440000"))
        cited = both["transport"]["refund_candidate"]
        swapped = dict(cited, items={"sa_A": dict(cited["items"]["sa_A"], shipper="ship_two"),
                                     "sa_split": dict(cited["items"]["sa_split"], shipper="ship_one")})
        launch("reject.parties.swap", [start, paper(dict(tender, refund_provision=swapped), start)],
               "refund approval differs from retained bills")
        launch("both", [start, paper(dict(tender, refund_provision=cited), start)])
        cli("parties.balance", trial_balance, predicate=lambda d: balance(d, 1254880000, refunds=(3000987,)))
        for account, side in [("229", "credit"), ("496", "debit")]:
            cli("parties." + side, ["books", "trial-balance", "explain", "--account", account] + suffix,
                predicate=lambda d: party_lines(d, side))

        preview = install(spec)
        cli("role", status, user=owner, expect=(7, 306))
        cli("before.close", status, predicate=lambda d: state(d, "missing_close") and
            "prover_period_close" in d["missing_inputs"])
        close = close_month()
        emit("close", close["ticket_cut"] == 124 and close["settlement_status"] == "provisional")
        cli("before.tracker", status, predicate=lambda d: state(d, "missing_true_up") and
            d["tasks"][0]["state"] == "complete" and "tracker_valuation" in d["missing_inputs"])
        t = cli("tracker", track, key=tkey, predicate=lambda d: d["filed"] is False and d["closing_dth"] == "-286440")
        cli("before.bill", status, predicate=lambda d: state(d, "missing_bill") and
            d["transport"]["agreements"][0]["true_up"]["cas_root"] == t["cas_root"])
        a = cli("bill", bill + ["sa_A"], key=akey, predicate=lambda d: base_ok(d, case, "sa_A", close)
                and not d["issued"] and not d["posted"])
        refreshed = rpc("meas.close.commit", dict(system="sys_clock", period="2027-03", vintage=1,
                                                 title_status="closed", imbalance_mantissa="0"))
        cli("fresh.close", status, predicate=lambda d: d["tasks"][0]["state"] == "complete"
            and refreshed["cas_root"] != close["cas_root"] and
            d["transport"]["boundaries"]["sys_clock"]["close_root"] == refreshed["cas_root"] and
            d["transport"]["boundaries"]["sys_clock"]["billing_close_root"] == close["cas_root"] and
            d["transport"]["boundaries"]["sys_clock"]["close_vintage"] == 1)
        prepared = cli("prepared", status, predicate=lambda d: state(d, "prepared", eligible=True)
                       and d["transport"]["settlement_state"] == "unapproved"
                       and d["transport"]["agreements"][0]["bills"] == [
                           dict(reference=a["reference"], cas_root=a["cas_root"], delta_cents="634880000")]
                       and "billing" in d["missing_inputs"])
        item = dict(shipper="ship_one", bill_root=a["cas_root"], filing="TRF-FT-1",
                    through="2027-03-31", method="synthetic_act_365_inclusive",
                    principal_cents="2000000", interest_cents="658", total_cents="2000658")
        quote = dict(items={"sa_A": item}, debit_citation="18 CFR Part 201 Account 496",
                     credit_citation="18 CFR Part 201 Account 229")
        cli("refund.preview", status, predicate=lambda d: d["transport"]["refund_state"] == "unapproved"
            and d["transport"]["refund_candidate"] == quote and d["tasks"][9]["state"] == "missing"
            and a["refund_illustration"]["total_cents"] == "2001480")
        cli("no.inferred.cash", trial_balance, predicate=balance)
        payment = settlement(prepared, 634880000, "cash_1")
        launch("wrong.digest", [paper(dict(payment, input_digest="1" * 64))], "transport evidence digest mismatch")
        wrong = dict(payment, collections=[dict(payment["collections"][0], amount_cents="634879999")])
        launch("short.cash", [paper(wrong)], "transport collections do not reconcile")
        approved = paper(payment, preview)
        launch("approved", [preview, approved])
        cli("slots", slots, predicate=lambda d: len(d["receipts"]) == 4 and len(d["active_keys"]) == 3 and
            [(r["slot"], r["amount_cents"]) for r in d["receipts"][2:]] ==
            [("rev-firm", "620000000"), ("rev-usage", "14880000")] and
            all(r["input_digest"] == payment["input_digest"] for r in d["receipts"][2:]))
        cli("cash", trial_balance, predicate=lambda d: balance(d, 634880000))
        cli("waiting", status, predicate=lambda d: state(d, "prepared", eligible=True) and
            d["transport"]["settlement_state"] == "approved" and d["transport"]["tracker_state"] == "unpriced"
            and d["tasks"][2] ==
            dict(task="billing", state="waiting", reason="tracker_valuation"))
        history = [preview, approved]
        price = valuation(payment, t)
        row = price["prices"][0]
        def reject(name, value, reason):
            launch("reject.index." + name, history + [paper(payment, approved, tracker_valuation=value)], reason)

        reject("digest", dict(price, prices=[dict(row, digest="2"*64)]), "fuel index document digest mismatch")
        for field, wrong in [("period", "2027-04"), ("clause", "fuel-reset-2"), ("root", "3"*64)]:
            reject(field, valuation(payment, t, **{"true_up_root" if field == "root" else field: wrong}),
                   "fuel index document scope mismatch")
        reject("accounts", valuation(payment, t, accounts=[]), "invalid fuel account witnesses")
        reject("price", valuation(payment, t, cents_per_dth="0"), "invalid fuel valuation")
        reject("duplicate", dict(price, prices=[row, row]), "unknown or repeated fuel tracker")
        reject("missing", dict(price, prices=[]), "missing fuel index document")
        reject("cut", dict(price, input_digest="4"*64), "fuel and settlement must use the same cut")
        def reject_refund(name, value):
            wrong = dict(payment, refund_provision=value)
            launch("reject.refund." + name, history + [paper(wrong, approved, tracker_valuation=price)],
                   "refund approval differs from retained bills")

        reject_refund("missing", dict(quote, items={}))
        reject_refund("extra", dict(quote, items={"sa_A": item, "sa_other": item}))
        reject_refund("party", dict(quote, items={"sa_A": dict(item, shipper="ship_two")}))
        reject_refund("filing", dict(quote, items={"sa_A": dict(item, filing="TRF-FT-2")}))
        reject_refund("root", dict(quote, items={"sa_A": dict(item, bill_root="5"*64)}))
        reject_refund("amount", dict(quote, items={"sa_A": dict(item, interest_cents="659", total_cents="2000659")}))
        reject_refund("accounts", dict(quote, credit_citation=quote["debit_citation"]))
        reserved = dict(payment, refund_provision=quote)
        priced = paper(reserved, approved, tracker_valuation=price)
        history.append(priced)
        launch("priced", history)
        cli("fuel.close", status, predicate=lambda d: state(d, "prepared", eligible=True) and
            d["transport"]["tracker_state"] == "approved" and
            [x["state"] for x in d["tasks"][:4]] == ["complete", "complete", "complete", "missing"] and
            d["transport"]["refund_state"] == "approved" and
            d["tasks"][9] == dict(task="refund_provision", state="waiting", reason="accruals") and
            d["transport"]["tracker_valuation"]["digest"] == tl.blake3_hex(encode(price)))
        cli("fuel.slots", slots, predicate=lambda d: len(d["active_keys"]) == 5 and len(d["receipts"]) == 9
            and d["receipts"][5]["slot"] == "close-tracker" and d["receipts"][5]["debit"] == "182.3"
            and d["receipts"][5]["credit"] == "854" and d["receipts"][5]["closing_dth"] == "-286440"
            and d["receipts"][5]["document_digest"] == row["digest"] and d["receipts"][5]["document"] == row["document"])
        posted = cli("refund.slots", slots, predicate=lambda d: d["receipts"][6]["slot"] == "close-refund"
            and d["receipts"][6]["refund_provision"] == quote and d["receipts"][6]["amount_cents"] == "2000658"
            and d["receipts"][6]["debit"] == "496" and d["receipts"][6]["credit"] == "229"
            and d["receipts"][6]["key"] in d["active_keys"] and d["receipts"][6]["key"].endswith(":g0"))
        liability = ["books", "trial-balance", "explain", "--account", "229"] + suffix
        cli("refund.party", liability, predicate=lambda d: len(d["lines"]) == 1
            and d["lines"][0]["key"] == posted["receipts"][6]["key"] and d["lines"][0]["party"] == "ship_one"
            and d["lines"][0]["side"] == "credit" and d["lines"][0]["amount_cents"] == "2000658"
            and not d["lines"][0]["reversed"] and d["transport"]["refund_candidate"] == quote)
        early = dict(payment, refund_provision=dict(withdraw=True))
        launch("reject.refund.early", history + [paper(early, priced, tracker_valuation=price)],
               "refund withdrawal requires a superseded basis")
        launch("priced-again", history)
        cli("fuel.balance", trial_balance, predicate=lambda d: balance(d, 634880000, 634880000,
            fuel=(-93164610,), refunds=(2000658,)))
        explain = ["books", "trial-balance", "explain", "--account", "182.3"] + suffix
        cli("fuel.explain", explain, predicate=lambda d: len(d["lines"]) == 1
            and d["lines"][0]["amount_cents"] == "93164610"
            and d["transport"]["tracker_valuation"]["prices"][0]["document"] == row["document"])
        repriced = paper(reserved, priced, tracker_valuation=valuation(payment, t, cents_per_dth="1001/4"))
        history.append(repriced)
        launch("repriced", history)
        def revised_balance(d):
            return balance(d, 634880000, 634880000, 634880000, fuel=(-93164610, -71681610),
                           refunds=(2000658, 2000658))
        fuel_result = cli("fuel.repriced", trial_balance, predicate=revised_balance)
        launch("fuel-restart", history)
        cli("fuel.restart", trial_balance, predicate=lambda d: d == fuel_result)
        prior = a
        for i, change in enumerate(case["signed_adjustments"], 1):
            source = change["source"]
            stage(1, 0, change["reading"], source, i)
            proposal = rpc("prover.ppa.prepare", dict(point_or_meter="PT-100", production_month=month,
                           source_vintage=source, expect_predecessor=f"clm_mar_v{i-1}"),
                           f"fpline1:{world}:ppa:CTR-42:PT-100.{source}:{month}:g0")
            if i == 1:
                cli("proposal", trial_balance, predicate=revised_balance)
            applied = rpc("meas.vintage.commit", {"ppa_ref": proposal["ppa_ref"]})
            cli(f"stale.{i}", trial_balance, expect=(6, 561))
            cli(f"missing.adjustment.{i}", status, predicate=lambda d: state(d, "missing_adjustment")
                and "fold_digest" not in d and d["transport"]["settlement_state"] == "stale"
                and d["transport"]["tracker_state"] == "stale" and "tracker_valuation" not in d["transport"]
                and d["transport"]["refund_state"] == "stale" and "refund_candidate" not in d["transport"]
                and d["tasks"][9]["state"] == "missing"
                and d["transport"]["agreements"][0]["adoptions"][-1]["ppa_ref"] == applied["ppa_ref"])
            prior = cli(f"adjust.{i}", bill + ["sa_A", "--adjustment-of", a["reference"], "--source-vintage", source],
                        key=akey.replace(":sa_A:", f":sa_A.ppa.{source}:"),
                        predicate=lambda d: d["prior_bill"] == prior["reference"] and
                        d["money_summary"]["minor"] == str(change["usage_cents"]))
        corrected = cli("corrected", status, predicate=lambda d: state(d, "prepared", eligible=True) and
                        d["transport"]["settlement_state"] == "stale" and
                        [b["delta_cents"] for b in d["transport"]["agreements"][0]["bills"]] ==
                        ["634880000", "-51898", "1898"] and "prover_period_close" in d["missing_inputs"])
        replacement = settlement(corrected, 634830000, "cash_2")
        reassigned = dict(replacement, collections=[dict(replacement["collections"][0], receipt="cash_1")])
        launch("reassigned", [preview, approved, paper(reassigned, approved)], "reassigned collection receipt")
        launch("reject.index.drop", history + [paper(replacement, repriced)], "cannot discard approved fuel valuation")
        launch("reject.index.stale", history + [paper(replacement, repriced, tracker_valuation=valuation(replacement, t))],
               "corrected measurements need a revised fuel true-up")
        retire = dict(anchor=replacement["anchor"], input_digest=replacement["input_digest"], withdraw=True)
        launch("reject.refund.drop", history + [paper(replacement, repriced, tracker_valuation=retire)],
               "cannot discard approved refund provision")
        old = dict(replacement, refund_provision=quote)
        launch("reject.refund.stale", history + [paper(old, repriced, tracker_valuation=retire)],
               "corrected measurements need a revised refund basis")
        revised = paper(dict(replacement, refund_provision=dict(withdraw=True)), repriced, tracker_valuation=retire)
        vintages = history + [revised]
        launch("revision", vintages)
        result = cli("net", trial_balance, predicate=lambda d: balance(d, 634880000, 634880000, 634880000,
                     634830000, fuel=(-93164610, -71681610, 0), refunds=(2000658, 2000658, 0)))
        cli("replacement", slots, predicate=lambda d: len(d["receipts"]) == 19 and len(d["active_keys"]) == 3
            and d["receipts"][-1]["amount_cents"] == "14830000" and
            all(k.endswith(":g3") for k in d["active_keys"] if ":fa.rev-" in k))
        cli("fuel.withdrawal", explain, predicate=lambda d: len(d["lines"]) == 4
            and sum(r["reversed"] for r in d["lines"]) == 2
            and d["transport"]["tracker_state"] == "ineligible" and "tracker_valuation" not in d["transport"]
            and d["receipts"][15]["withdraws"] == d["receipts"][10]["key"])
        cli("refund.withdrawal", liability, predicate=lambda d: len(d["lines"]) == 4
            and sum(r["reversed"] for r in d["lines"]) == 2
            and all(r["party"] == "ship_one" and r["amount_cents"] == "2000658" for r in d["lines"])
            and d["transport"]["refund_state"] == "ineligible" and "refund_candidate" not in d["transport"]
            and d["receipts"][16]["withdraws"] == d["receipts"][11]["key"]
            and d["receipts"][16]["slot"] == "close-refund" and d["receipts"][16]["amount_cents"] == "0")
        cli("explain", ["books", "trial-balance", "explain", "--account", "489.2"] + suffix,
            predicate=lambda d: len(d["lines"]) == 14 and sum(r["reversed"] for r in d["lines"]) == 6
            and d["transport"]["collections"] == replacement["collections"]
            and d["transport"]["approved_input_digest"] == replacement["input_digest"])
        launch("restart", vintages)
        cli("replay", trial_balance, predicate=lambda d: d == result)
        cli("withdraw", ["effect", "withdraw", prior["effect_id"], "--expect-digest", prior["effect_digest"]],
            key=f"fpline1:{world}:withdraw:SYS-A:{prior['effect_id']}:NT:g0",
            predicate=lambda d: d["status"] == "withdrawn" and d["effect_digest"] == prior["effect_digest"])
        cli("withdrawn.balance", trial_balance, expect=(6, 561))
        cli("withdrawn.status", status, predicate=lambda d: state(d, "missing_adjustment") and
            d["transport"]["settlement_state"] == "stale" and "fold_digest" not in d and "collections" not in d["transport"] and
            [b["delta_cents"] for b in d["transport"]["agreements"][0]["bills"]] == ["634880000", "-51898"])
    except (OSError, ValueError, KeyError, TypeError, IndexError, RuntimeError, AttributeError,
            subprocess.SubprocessError) as error:
        if not log.step_fail:
            print(f"transport fixture failed ({type(error).__name__}) after {len(log.records)} records", file=sys.stderr)
            emit("incomplete", False)
    finally:
        km._stop_daemon(proc)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
