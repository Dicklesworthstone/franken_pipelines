"""BD-126. Run the installed CLI and a real pinned daemon. Preparation only."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import bd112_correction_windows as meters
import keys_m0_matrix as km
from contexts_meas_ep import _rpc
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
FIX = ROOT / "fixtures/tariff/fix_billing_126.json"
BILL = "KA-TRF-01"
TRACK = "KA-TRF-02"
REFUND = "GATE-CORE-07"


def plan(case, windows):
    design = meters.plan(windows)
    if case["world"] != design["world"] or case["month"] != meters.MONTH:
        raise ValueError("inconsistent fixture scope")
    terms = dict(system="SYS-A", shipper="ship_one", agreement="sa_A", month=case["month"], point="PT-100")
    base = dict(terms, meter_system="sys_clock", first="2027-03-01", last="2027-03-31",
                mdq="500000", reservation_basis="monthly", reservation_cents="1240", fuel_basis="in_kind",
                fuel="3/250", lauf="0", surcharge_cents="0", tracker="trk_billing",
                determinant=dict(terms, share="1", vintage="at_receipt"), tariff=case["schedule"],
                refund_illustration=case["refund_order"])
    second = dict(base, agreement="sa_B", point="PT-101", mdq="250000", reservation_basis="daily",
                  reservation_cents="40", fuel_basis="cash", fuel="1/2", tracker=None,
                  determinant=dict(base["determinant"], agreement="sa_B", point="PT-101"),
                  tariff=dict(case["schedule"], status="final"), refund_illustration=None)
    tracker = case["tracker"]
    design["billing"] = {
        "agreements": [base, second, dict(base, agreement="sa_missing", determinant=None, tracker=None),
                       dict(base, agreement="sa_swapped", tracker=None)],
        "trackers": [tracker, dict(tracker, trk="trk_cap", cap="1/125", filed="1/125"),
                     dict(tracker, trk="trk_billing", opening="0", forecast_cost="178560",
                          forecast_basis="14880000", actual_basis="14880000", actual_cost="178560", filed="3/250"),
                     dict(tracker, trk="trk_late", evaluated="2027-04-21"),
                     dict(tracker, trk="trk_excess", filed="1/10")],
    }
    return design


def money_only(data, expected):
    m = data["money_summary"]
    return (set(m) == {"currency", "minor", "rule", "component", "determinant", "vintage"}
            and m["currency"] == "USD" and m["minor"] == str(expected)
            and m["component"] == ("adjustment" if "adjustment_of" in data else "transport")
            and len(m["rule"]) == 64 and m["determinant"] == data["tickets_digest"]
            and m["vintage"] == data["meter_cut"] and data["issued"] is False and data["posted"] is False)


def base_ok(b, case, agreement, close):
    expected = case["bills"][agreement]
    return (b["reference"].startswith("bil_") and b["agreement"] == agreement
            and b["tickets_digest"] == close["tickets_digest"] and b["close_root"] == close["cas_root"]
            and b["close_seq"] == close["seq"] and b["cumulative"] == b["lines"]
            and all(b["lines"][k] == v for k, v in expected.items()) and len(b["rates"]) == 31
            and money_only(b, expected["revenue_cents"]))


def adjustment_ok(b, original, prior, adopted, change):
    line = b["lines"]
    return (b["source_vintage"] == change["source"] and b["ppa_ref"] == adopted["ppa_ref"]
            and b["ppa_receipt"] == adopted["prepare_digest"] and b["adoption_receipt"] == adopted["adopt_digest"]
            and b["true_up_ref"] == original["true_up_ref"] and b["true_up_root"] == original["true_up_root"]
            and b["meter_cut"] == adopted["seq"] and b["adjustment_of"] == original["reference"]
            and b["prior_root"] == prior["cas_root"] and b["prior_bill"] == prior["reference"]
            and b["close_root"] == original["close_root"] and b["reference"] != prior["reference"]
            and line["usage_cents"] == str(change["usage_cents"]) and line["reservation_cents"] == "0"
            and line["fuel_dth"] == str(change["fuel"]) and line["measured_dth"] == str(change["dth"])
            and b["refund_exposures"] == original["refund_exposures"] and b["rates"] == original["rates"]
            and all(int(prior["cumulative"][k]) + int(v) == int(b["cumulative"][k]) for k, v in line.items())
            and "refund_provision" not in b and money_only(b, change["usage_cents"]))


def main():
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    inputs = {"bin:" + k: tl.blake3_file(path) for k, path in bins.items()}
    inputs.update(fixtures=tl.blake3_file(str(FIX)), windows=tl.blake3_file(str(meters.FIXTURE)),
                  mutation_library=tl.blake3_file(__file__), registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                  stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter(bead="BD-126", repo_root=str(ROOT), script_path=__file__, build_profile="m0,m1",
                           start_inputs=inputs, git_label=label, replay_argv=["bash", "tests/e2e/bd126_billing_trueup_refund.sh"])
    proof = {"fixtures": inputs["fixtures"], "windows": inputs["windows"]}
    trial = 0

    def emit(step, ok, gate=BILL, execution=None, elapsed=0, refusal=None):
        nonlocal trial
        fault = None
        if refusal:
            trial += 1
            fault = dict(library=inputs["mutation_library"], trial=trial, **{"class": step},
                         control="tariff." + step if ok else "missed")
        log.emit(step=step, gate=gate, inputs=dict(proof), expected={"t": "bool", "v": True, "src": "spec:BD-126"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=("caught" if ok else "missed") if refusal else ("measured" if ok else "indeterminate"),
                 reason=None if ok else step + " failed", refusal=refusal, fault=fault, exec_rec=execution,
                 elapsed_ms=elapsed, seed={"kind": "fixture", "value": "126"})
        if not ok and step != "incomplete":
            raise RuntimeError(step)

    def rpc(verb, args, key=None):
        rc, reply, _ = _rpc(sock, credential, verb, args, key)
        if rc or reply["envelope"]["event"] != "result":
            raise RuntimeError(verb)
        return reply["envelope"]["data"]

    def history(context):
        page = rpc("log.show", {"context": context, "limit": 100})
        end = page["pinned_max_seq"]
        batches = list(page["batches"])
        while page["next_cursor"]:
            page = rpc("log.show", {"cursor": page["next_cursor"], "limit": 100})
            if not page["batches"] or page["pinned_max_seq"] != end:
                raise RuntimeError("inconsistent history")
            batches.extend(page["batches"])
        if [b["seq"] for b in batches] != list(range(1, end + 1)):
            raise RuntimeError("incomplete history")
        proof["history"] = tl.blake3_bytes(meters.encode(batches))
        return batches

    def cli(step, name, *, check=False, expect=None, predicate=None, source=None, base=None, key=None,
            user=None, generation=0, world=None, shipper="ship_one"):
        tracker = name.startswith("trk_")
        gate, family = (TRACK, "trueup") if tracker else (BILL, "bill")
        noun, action = "true-up" if tracker else "bill", "check" if check else "prepare"
        words = ["tariff", noun, action]
        if tracker:
            words.extend(["--trk", name, "--period", month])
        else:
            words.extend(["--system", "SYS-A", "--shipper", shipper, "--agreement", name, "--month", month])
        if source:
            words.extend(["--adjustment-of", base, "--source-vintage", source])
        subject = name + (".ppa." + source if source else "")
        if not check and key is None:
            key = f"fpline1:{world or case['world']}:{family}:SYS-A:{subject}:{month}:g{generation}"
        rc, env, _, execution, elapsed = client.invoke(user or op, words, f"tariff.{noun.replace('-', '_')}.{action}", {}, key)
        data, refusal = env.get("data") or {}, env.get("refusal") or {}
        if expect:
            ok = rc == expect[0] and refusal.get("code") == f"FPLINE-REF-{expect[1]}"
        else:
            ok = rc == 0 and env["event"] == "result" and predicate(data)
        emit(step, ok, gate, execution, elapsed, {k: refusal[k] for k in ("code", "title")} if refusal else None)
        return data

    def stage(day, axis, value, claim, vintage=0):
        args = dict(point_id=f"pt_syn_PT-{100+axis}", gas_day=f"2027-03-{day:02}", claim_id=claim,
                    qty_mantissa=str(value), qty_scale=0, qty_unit="Dth", qty_basis=meters.BASIS, vintage=vintage)
        if vintage:
            args["correction_reason"] = "restated daily receipts"
        return rpc("meas.vintage.commit", args)

    try:
        result, execution, elapsed = tl.run_binary("fplined", bins["fplined"], inputs["bin:fplined"], ["--help"], str(ROOT))
        emit("candidate", result.returncode == 0 and "--simulation-world" in result.stderr,
             execution=execution, elapsed=elapsed)
        case = json.loads(FIX.read_bytes())
        month = case["month"]
        spec = plan(case, json.loads(meters.FIXTURE.read_bytes()))
        root = Path(tempfile.mkdtemp(prefix="fpl126-", dir="/tmp"))
        (root / "data").mkdir(mode=0o700)
        good = meters.encode(spec)
        (root / "plan").write_bytes(good)
        mismatch = root / "mismatch"
        mismatch.mkdir(mode=0o700)
        linked = next(t for t in spec["billing"]["trackers"] if t["trk"] == "trk_billing")
        linked["actual_basis"] = str(int(linked["actual_basis"]) - 1)
        # Independent, untracked agreement on this check-only plan. Its two
        # March collections earn three principal-days through March 31. The
        # April payment additionally earns two days at the next quarter's rate.
        check_bill = next(a for a in spec["billing"]["agreements"] if a["agreement"] == "sa_B")
        check_bill.update(tariff=case["schedule"], refund_illustration=dict(
            start="2027-03-30", days=2, excess_cents_per_day="1000000", final_order="2027-03-31",
            payment="2027-04-02", due=None, report_due=None, prime=[
                dict(year=2027, quarter=1, rate="2/25"), dict(year=2027, quarter=2, rate="3/40")]))
        (mismatch / "plan").write_bytes(meters.encode(spec))
        proof["plan"] = tl.blake3_file(str(mismatch / "plan"))
        with meters.daemon(mismatch, "basis", bins, case["world"], proof["plan"].split(":")[1],
                           data=root / "data") as (sock, op, owner):
            credential = json.loads(op.read_bytes())
            client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
            for day in range(1, 32):
                for i, value in enumerate(case["daily_dth"]):
                    stage(day, i, value, meters.V0 if (day, i) == (1, 0) else f"clm_day{day}_axis{i}")
            close = rpc("meas.close.commit", dict(system="sys_clock", period="2027-03",
                                                 title_status="closed", imbalance_mantissa="0"))
            frozen = history("CELL-MEAS")
            emit("close", close["settlement_status"] == "provisional" and close["ticket_cut"] == 124
                 and len(frozen) == 125 and frozen[-1]["batch_digest"] == close["batch_digest"])
            before = history("CELL-POST")
            cli("tracker.wrong.basis", "trk_billing", expect=(3, 103))
            cli("refund.month.end", "sa_B", check=True, predicate=lambda d: d["ready"]
                and d["refund_exposures"] == ["TRF-FT-1"]
                and d["refund_provision"] == dict(through="2027-03-31", principal_cents="2000000",
                    interest_cents="658", total_cents="2000658", method="synthetic_act_365_inclusive")
                and d["refund_illustration"]["total_cents"] == "2001480")
            emit("tracker.basis.no.writes", history("CELL-POST") == before, TRACK)
        proof["plan"] = tl.blake3_file(str(root / "plan"))
        pin = proof["plan"].split(":")[1]
        with meters.daemon(root, "original", bins, case["world"], pin) as (sock, op, owner):
            credential = json.loads(op.read_bytes())
            client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
            cli("unprepared", "sa_A", expect=(3, 710))
            cli("role", "trk_fuel", user=owner, expect=(7, 306))
            cli("world", "trk_fuel", world="sim.w7kq2ma.3e81c0d8", expect=(7, 305))
            cli("overcharge", "trk_excess", expect=(3, 709))
            cli("late", "trk_late", expect=(3, 710))
            cli("tracker.check", "trk_fuel", check=True, predicate=lambda d: d["ready"] and d["recovery_dth"] == "90")
            emit("tracker.no.writes", history("CELL-POST") == before, TRACK)
            up = cli("tracker", "trk_fuel", predicate=lambda d: d["status"] == "prepared" and d["reference"].startswith("tup_")
                     and d["opening_dth"] == "10" and d["recovery_dth"] == "90" and d["closing_dth"] == "0" and not d["filed"])
            cli("tracker.replay", "trk_fuel", predicate=lambda d: d == dict(up, status="already_prepared"))
            cli("tracker.cap", "trk_cap", predicate=lambda d: d["recovery_dth"] == "80" and d["closing_dth"] == "-10")
            applied = cli("tracker.bill", "trk_billing", predicate=lambda d: d["filed_fraction"] == "3/250"
                          and d["actual_basis_dth"] == "14880000" and d["recovery_dth"] == "178560"
                          and d["closing_dth"] == "0" and d["agreement_closes"] == {"sa_A": close["cas_root"]})
            before = history("CELL-POST")
            cli("missing", "sa_missing", expect=(3, 201))
            cli("swapped", "sa_swapped", expect=(3, 103))
            cli("shipper", "sa_A", shipper="ship_two", expect=(3, 103))
            cli("billing.role", "sa_A", user=owner, expect=(7, 306))
            cli("bill.check", "sa_A", check=True, predicate=lambda d: d["ready"] and d["rates"] and d["witnesses"])
            emit("bill.no.writes", history("CELL-POST") == before)
            a = cli("bill.a", "sa_A", predicate=lambda d: base_ok(d, case, "sa_A", close)
                    and d["true_up_ref"] == applied["reference"] and d["true_up_root"] == applied["cas_root"]
                    and d["lines"]["fuel_dth"] == applied["recovery_dth"])
            b = cli("bill.b", "sa_B", predicate=lambda d: base_ok(d, case, "sa_B", close)
                    and not d["refund_exposures"] and "refund_illustration" not in d)
            emit("refund", a["refund_exposures"] == ["TRF-FT-1"]
                 and "refund_provision" not in a and "refund_provision" not in b and
                 a["refund_illustration"] == case["refund_expected"], REFUND)
            cli("conflict", "sa_A", shipper="ship_two", expect=(6, 560))
            adopted = []
            for idx, change in enumerate(case["signed_adjustments"], 1):
                source = change["source"]
                stage(1, 0, change["reading"], source, idx)
                correction = rpc("prover.ppa.prepare", dict(point_or_meter="PT-100", production_month=month,
                                 source_vintage=source, expect_predecessor=f"clm_mar_v{idx-1}"),
                                 f"fpline1:{case['world']}:ppa:CTR-42:PT-100.{source}:{month}:g0")
                if idx == 1:
                    cli("pending", "sa_A", source=source, base=a["reference"], expect=(6, 561))
                adopted.append(rpc("meas.vintage.commit", {"ppa_ref": correction["ppa_ref"]}))
                batches = history("CELL-MEAS")
                adopted[-1].update(prepare_digest=batches[correction["seq"] - 1]["batch_digest"],
                                   adopt_digest=batches[adopted[-1]["seq"] - 1]["batch_digest"])
                emit(f"adopt.{idx}", adopted[-1]["delta_dth"] == str(change["dth"])
                     and adopted[-1]["status"] == "adopted" and adopted[-1]["ppa_ref"] == correction["ppa_ref"])
            one, two = case["signed_adjustments"]
            cli("out.of.order", "sa_A", source=two["source"], base=a["reference"], expect=(6, 561))
            cli("other.bill", "sa_A", source=one["source"], base=b["reference"], expect=(6, 561))
            first = cli("adjust.1", "sa_A", source=one["source"], base=a["reference"],
                        predicate=lambda d: adjustment_ok(d, a, a, adopted[0], one))
            post = history("CELL-POST")
            emit("first.receipts", len(post) == len(before)+3 and post[:len(before)] == before)
        with meters.daemon(root, "restart", bins, case["world"], pin) as (sock, op, owner):
            credential = json.loads(op.read_bytes())
            client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
            second = cli("adjust.2", "sa_A", source=two["source"], base=a["reference"],
                         predicate=lambda d: adjustment_ok(d, a, first, adopted[1], two))
            emit("net", second["cumulative"]["revenue_cents"] == "634830000"
                 and second["cumulative"]["fuel_dth"] == "177960")
            after = history("CELL-POST")
            for i, label in enumerate(["replay", "fresh.key"]):
                cli(label, "sa_A", source=one["source"], base=a["reference"], generation=i,
                    predicate=lambda d: d == dict(first, status="already_prepared"))
            cli("original.a", "sa_A", predicate=lambda d: d == dict(a, status="already_prepared"))
            cli("original.b", "sa_B", predicate=lambda d: d == dict(b, status="already_prepared"))
            emit("receipts", history("CELL-POST") == after and after[:-1] == post
                 and history("CELL-MEAS")[:len(frozen)] == frozen)
            public = rpc("obligation.list", {})
            emit("obligations", public["conservation_verified"] and b"_idem_" not in meters.encode(public)
                 and a["reference"].encode() not in meters.encode(public))
    except (OSError, ValueError, KeyError, TypeError, IndexError, RuntimeError, AttributeError,
            subprocess.SubprocessError) as error:
        if not log.step_fail:
            print(f"billing fixture failed ({type(error).__name__}) after {len(log.records)} records", file=sys.stderr)
            emit("incomplete", False)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
