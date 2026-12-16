"""BD-142. Carry real daemon billing evidence into approved synthetic collections."""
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


def balance(data, *settled):
    """Independently reconstruct both sides, including every supersession."""
    expected = {}

    def pair(debit, credit, amounts):
        gross, reversed_amount = sum(amounts), sum(amounts[:-1])
        expected[debit] = (gross, reversed_amount, amounts[-1])
        expected[credit] = (reversed_amount, gross, -amounts[-1])

    # The preview has one tax entry. Every later vintage repeats that
    # workpaper and replaces any prior revenue summary.
    pair("282", "254", [5600000000] * (1 + len(settled)))
    if settled:
        pair("131", "489.2", settled)
    return data["accounts"] == [
        dict(account=k, debit_cents=str(dr), credit_cents=str(cr), net_debit_cents=str(net))
        for k, (dr, cr, net) in sorted(expected.items())]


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
        negative = bool(refusal) or step in {"wrong.digest", "short.cash", "reassigned"}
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

    def paper(settlement=None, previous=None):
        generation = previous["workpaper"]["generation"] + 1 if previous else 0
        return approve(dict(world=world, period="2027-03", book="bk_gas", generation=generation,
                            locator=f"wkp_transport_{generation}", policy="pol_transport",
                            ledger=tl.blake3_hex(f"transport_{generation}".encode()),
                            replaces=previous["approved_digest"] if previous else None,
                            returns=hand["returns"], tax=hand["gas"],
                            transport=dict(system="SYS-A", meter_plan_digest=pin, settlement=settlement)))

    proc = sock = credential = op = owner = client = package_pin = None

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
        root = Path(tempfile.mkdtemp(prefix="fpl142-", dir="/tmp"))
        (root / "data").mkdir(mode=0o700)
        (root / "plan").write_bytes(meters.encode(spec))
        proof["plan"] = tl.blake3_file(str(root / "plan"))
        pin = proof["plan"].split(":")[1]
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
        preview = paper()
        launch("preview", [preview])
        cli("role", status, user=owner, expect=(7, 306))
        cli("before.close", status, predicate=lambda d: state(d, "missing_close") and
            "prover_period_close" in d["missing_inputs"])
        for day in range(1, 32):
            for axis, value in enumerate(case["daily_dth"]):
                stage(day, axis, value, meters.V0 if (day, axis) == (1, 0) else f"clm_day{day}_axis{axis}")
        close = rpc("meas.close.commit", dict(system="sys_clock", period="2027-03",
                                             title_status="closed", imbalance_mantissa="0"))
        emit("close", close["ticket_cut"] == 124 and close["settlement_status"] == "provisional")
        cli("before.tracker", status, predicate=lambda d: state(d, "missing_true_up") and
            d["tasks"][0]["state"] == "complete" and "tracker_valuation" in d["missing_inputs"])
        t = cli("tracker", track, key=tkey, predicate=lambda d: d["filed"] is False and d["closing_dth"] == "0")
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
            d["transport"]["settlement_state"] == "approved" and d["tasks"][2] ==
            dict(task="billing", state="waiting", reason="tracker_valuation"))
        prior = a
        for i, change in enumerate(case["signed_adjustments"], 1):
            source = change["source"]
            stage(1, 0, change["reading"], source, i)
            proposal = rpc("prover.ppa.prepare", dict(point_or_meter="PT-100", production_month=month,
                           source_vintage=source, expect_predecessor=f"clm_mar_v{i-1}"),
                           f"fpline1:{world}:ppa:CTR-42:PT-100.{source}:{month}:g0")
            if i == 1:
                cli("proposal", trial_balance, predicate=lambda d: balance(d, 634880000))
            applied = rpc("meas.vintage.commit", {"ppa_ref": proposal["ppa_ref"]})
            cli(f"stale.{i}", trial_balance, expect=(6, 561))
            cli(f"missing.adjustment.{i}", status, predicate=lambda d: state(d, "missing_adjustment")
                and "fold_digest" not in d and d["transport"]["settlement_state"] == "stale"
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
        revised = paper(replacement, approved)
        vintages = [preview, approved, revised]
        launch("revision", vintages)
        result = cli("net", trial_balance, predicate=lambda d: balance(d, 634880000, 634830000))
        cli("replacement", slots, predicate=lambda d: len(d["receipts"]) == 7 and len(d["active_keys"]) == 3
            and d["receipts"][-1]["amount_cents"] == "14830000" and
            all(k.endswith(":g1") for k in d["active_keys"] if ":fa.rev-" in k))
        cli("explain", ["books", "trial-balance", "explain", "--account", "489.2"] + suffix,
            predicate=lambda d: len(d["lines"]) == 6 and sum(r["reversed"] for r in d["lines"]) == 2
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
