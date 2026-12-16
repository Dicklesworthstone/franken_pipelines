"""BD-149. Exercise the preparer's docket across a real daemon restart."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

from bd126_billing_trueup_refund import ROOT, FIX, meters, km, _rpc, tl, plan, base_ok

GATE = "GATE-VERBS-01"
FLAGS = ROOT / "registries/flags.toml"


def flags_ok(envelope, names):
    flags = envelope.get("flags")
    return (isinstance(flags, dict) and len(names) == 10 and flags.keys() == names
            and all(value is False for value in flags.values()))

def main():
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    inputs = {"bin:" + k: tl.blake3_file(path) for k, path in bins.items()}
    inputs.update(fixtures=tl.blake3_file(str(FIX)), windows=tl.blake3_file(str(meters.FIXTURE)),
                  flags=tl.blake3_file(str(FLAGS)),
                  mutation_library=tl.blake3_file(__file__), registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                  stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter(bead="BD-149", repo_root=str(ROOT), script_path=__file__, build_profile="m0,m1",
                           start_inputs=inputs, git_label=label, replay_argv=["bash", "tests/e2e/bd149_worlds_automaton.sh"])
    proof = {"fixtures": inputs["fixtures"], "windows": inputs["windows"], "flags": inputs["flags"]}
    trial = 0

    def emit(step, ok, gate=GATE, execution=None, elapsed=0, refusal=None):
        nonlocal trial
        fault = None
        if refusal:
            trial += 1
            fault = dict(library=inputs["mutation_library"], trial=trial, **{"class": step},
                         control="effect." + step if ok else "missed")
        log.emit(step=step, gate=gate, inputs=dict(proof), expected={"t": "bool", "v": True, "src": "spec:BD-149"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=("caught" if ok else "missed") if refusal else ("measured" if ok else "indeterminate"),
                 reason=None if ok else step + " failed", refusal=refusal, fault=fault, exec_rec=execution,
                 elapsed_ms=elapsed, seed={"kind": "fixture", "value": "149"})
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
        verb = ".".join(words[:3] if words[0] == "tariff" else words[:2]).replace("-", "_")
        rc, env, _, execution, ms = client.invoke(user or op, words, verb, {}, key)
        data, refusal = env.get("data") or {}, env.get("refusal") or {}
        proof["response"] = tl.blake3_bytes(meters.encode(env))
        if expect:
            ok = (rc == expect[0] and refusal.get("code") == f"FPLINE-REF-{expect[1]}"
                  and not any(k in data for k in ("families", "effect_id", "effect_digest", "preconditions")))
        else:
            ok = rc == 0 and env["event"] == "result" and predicate(data)
        emit(step, ok and flags_ok(env, flags), execution=execution, elapsed=ms,
             refusal={k: refusal[k] for k in ("code", "title")} if refusal else None)
        return data

    def history():
        page = rpc("log.show", {"context": "CELL-POST", "limit": 100})
        rows = page["batches"]
        if page["next_cursor"] or page["pinned_max_seq"] != len(rows):
            raise RuntimeError("incomplete POST history")
        proof["history"] = tl.blake3_bytes(meters.encode(rows))
        return rows

    def row(receipt, family, *, stale=False, generation=0):
        return dict(family=family, generation=generation, stage="prepared", reference=receipt["reference"],
                    effect_id=receipt["effect_id"], effect_digest=receipt["effect_digest"],
                    role_required="billing-issuer" if family == "bill" else "tracker-filer",
                    witness_stale=stale, last_released=None, diff=None,
                    continuation="fpline effect status " + receipt["effect_id"])

    def prepared(d):
        return (d["effect_id"] == "eff_" + d["effect_digest"] and len(d["effect_digest"]) == 64
                and d["status"] == "prepared" and not d["issued"] and not d["posted"])

    def withdrawal(receipt, *, digest=None):
        return ["effect", "withdraw", receipt["effect_id"], "--expect-digest", digest or receipt["effect_digest"]]

    def wkey(receipt):
        return f"fpline1:{world}:withdraw:SYS-A:{receipt['effect_id']}:NT:g0"

    def check(receipt, digest):
        return ["effect", "check", "withdraw", "--body",
                json.dumps(dict(target=receipt["effect_id"], expect_digest=digest), separators=(",", ":"))]

    try:
        result, execution, elapsed = tl.run_binary("fplined", bins["fplined"], inputs["bin:fplined"], ["--help"], str(ROOT))
        emit("candidate", result.returncode == 0 and "--simulation-world" in result.stderr,
             execution=execution, elapsed=elapsed)
        case = json.loads(FIX.read_bytes())
        flags = {row["name"] for row in tomllib.loads(FLAGS.read_text())["flag"]}
        world, month = case["world"], case["month"]
        spec = plan(case, json.loads(meters.FIXTURE.read_bytes()))
        root = Path(tempfile.mkdtemp(prefix="fpl149-", dir="/tmp"))
        (root / "data").mkdir(mode=0o700)
        (root / "plan").write_bytes(meters.encode(spec))
        proof["plan"] = tl.blake3_file(str(root / "plan"))
        pin = proof["plan"].split(":")[1]
        pending = ["effect", "list", "--awaiting-release"]
        status = ["effect", "status"]
        track = ["tariff", "true-up", "prepare", "--trk", "trk_billing", "--period", month]
        bill = ["tariff", "bill", "prepare", "--shipper", "ship_one", "--system", "SYS-A",
                "--month", month, "--agreement"]
        tkey = f"fpline1:{world}:trueup:SYS-A:trk_billing:{month}:g0"
        akey = f"fpline1:{world}:bill:SYS-A:sa_A:{month}:g0"
        bkey = akey.replace("sa_A", "sa_B")
        bad = "0" * 64
        with meters.daemon(root, "start", bins, world, pin) as (sock, op, owner):
            client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
            credential = json.loads(op.read_bytes())
            cli("empty", pending, predicate=lambda d: d == dict(count=0, families={}))
            for day in range(1, 32):
                for axis, value in enumerate(case["daily_dth"]):
                    stage(day, axis, value, meters.V0 if (day, axis) == (1, 0) else f"clm_day{day}_axis{axis}")
            close = rpc("meas.close.commit", dict(system="sys_clock", period="2027-03",
                                                 title_status="closed", imbalance_mantissa="0"))
            emit("close", close["ticket_cut"] == 124 and close["settlement_status"] == "provisional")
            t = cli("tracker", track, key=tkey, predicate=lambda d: prepared(d) and
                    d["agreement_closes"] == {"sa_A": close["cas_root"]})
            a = cli("bill.a", bill + ["sa_A"], key=akey, predicate=lambda d: prepared(d)
                    and base_ok(d, case, "sa_A", close) and d["true_up_ref"] == t["reference"])
            b = cli("bill.b", bill + ["sa_B"], key=bkey, predicate=lambda d:
                    prepared(d) and base_ok(d, case, "sa_B", close))
            before = history()
            cut = client.current_anchor(op)
            emit("cut", len(before) == 3 and cut and cut.startswith("anc_"))
            cli("role", pending, user=owner, expect=(7, 306))
            cli("world", status + [akey.replace(world, "sim.w7kq2ma.3e81c0d8")], expect=(7, 305))
            cli("by.key", status + [akey], predicate=lambda d:
                d == dict(row(a, "bill"), preparation_root=a["cas_root"]))
            cli("visible", pending, predicate=lambda d: d == dict(count=3, families=dict(
                bill=[row(a, "bill"), row(b, "bill")], trueup=[row(t, "trueup")])))
            cli("same.cut", pending + ["--since", cut], predicate=lambda d: d == dict(count=0, families={}))
            cli("bad.cut", pending + ["--since", "anc_ffffffffffffffff"], expect=(6, 561))
            cli("dependent", withdrawal(t), key=wkey(t), expect=(6, 561))
            cli("stale", withdrawal(b, digest=bad), key=wkey(b), expect=(6, 561))
            cli("scope", withdrawal(b), key=wkey(b).replace("SYS-A", "SYS-B"), expect=(3, 103))
            cli("check.stale", check(b, bad), predicate=lambda d: not d["ready"]
                and d["preconditions"][0]["code"] == "FPLINE-REF-561")
            cli("check", check(b, b["effect_digest"]), predicate=lambda d: d["ready"] and
                d["owning_prepare"] == "effect.withdraw" and d["effect_id"] == b["effect_id"])
            emit("no.writes", before == history())
            change = case["signed_adjustments"][0]
            source = change["source"]
            stage(1, 0, change["reading"], source, 1)
            correction = rpc("prover.ppa.prepare", dict(point_or_meter="PT-100", production_month=month,
                             source_vintage=source, expect_predecessor=meters.V0),
                             f"fpline1:{world}:ppa:CTR-42:PT-100.{source}:{month}:g0")
            cli("proposal", pending + ["--since", cut], predicate=lambda d: d["count"] == 0)
            applied = rpc("meas.vintage.commit", {"ppa_ref": correction["ppa_ref"]})
            emit("adopt", applied["status"] == "adopted" and applied["delta_dth"] == str(change["dth"]))
            cli("changed", pending + ["--since", cut], predicate=lambda d: d == dict(count=2, families=dict(
                bill=[row(a, "bill", stale=True)], trueup=[row(t, "trueup", stale=True)])))
            cli("unrelated", status + [b["effect_id"]], predicate=lambda d:
                d == dict(row(b, "bill"), preparation_root=b["cas_root"]))
            w = cli("withdraw", withdrawal(b), key=wkey(b), predicate=lambda d:
                    d["status"] == "withdrawn" and d["effect_digest"] == b["effect_digest"])
            cli("conflict", withdrawal(b, digest=bad), key=wkey(b), expect=(6, 560))
            cli("check.conflict", check(b, bad), key=wkey(b), predicate=lambda d: not d["ready"]
                and d["preconditions"][0]["code"] == "FPLINE-REF-560")
            cli("filtered", pending + ["--family=bill"], predicate=lambda d:
                d == dict(count=1, families=dict(bill=[row(a, "bill", stale=True)])))
            retired = history()
            emit("withdraw.once", len(retired) == 4 and retired[:-1] == before)
        with meters.daemon(root, "restart", bins, world, pin) as (sock, op, owner):
            client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
            credential = json.loads(op.read_bytes())
            cli("withdraw.replay", withdrawal(b), key=wkey(b), predicate=lambda d: d == dict(w, status="already_withdrawn"))
            cli("original", bill + ["sa_B"], key=bkey, predicate=lambda d: d == dict(b, status="already_prepared"))
            cli("retired", status + [bkey], predicate=lambda d: d == dict(row(b, "bill"), stage="withdrawn",
                preparation_root=b["cas_root"], withdrawal_root=w["cas_root"]))
            new_key = bkey.replace(":g0", ":g1")
            successor = bill + ["sa_B", "--supersede", bkey]
            cli("missing.parent", bill + ["sa_B"], key=new_key, expect=(6, 561))
            cli("wrong.parent", bill + ["sa_B", "--supersede", akey], key=new_key, expect=(6, 561))
            cli("skipped", successor, key=bkey.replace(":g0", ":g2"), expect=(6, 561))
            emit("restart.no.writes", history() == retired)
            c = cli("successor", successor, key=new_key, predicate=lambda d: prepared(d)
                    and d["supersedes_effect"] == b["effect_id"] and d["effect_id"] != b["effect_id"]
                    and d["reference"] != b["reference"] and d["lines"] == b["lines"])
            cli("successor.replay", successor, key=new_key, predicate=lambda d: d == dict(c, status="already_prepared"))
            cli("historic", bill + ["sa_B"], key=bkey, predicate=lambda d: d == dict(b, status="already_prepared"))
            cli("pending", pending, predicate=lambda d: d == dict(count=3, families=dict(
                bill=[row(a, "bill", stale=True), row(c, "bill", generation=1)], trueup=[row(t, "trueup", stale=True)])))
            after = history()
            emit("journal", len(after) == 5 and after[:-1] == retired)
            adjustment_key = akey.replace(":sa_A:", f":sa_A.ppa.{source}:")
            command = bill + ["sa_A", "--adjustment-of", a["reference"], "--source-vintage", source]
            adjust = cli("adjust", command, key=adjustment_key, predicate=lambda d:
                         prepared(d) and d["prior_bill"] == a["reference"] and d["meter_cut"] == applied["seq"])
            cli("adjust.fresh", status + [adjustment_key], predicate=lambda d:
                d == dict(row(adjust, "bill"), preparation_root=adjust["cas_root"]))
            cli("protect.base", withdrawal(a), key=wkey(a), expect=(6, 561))
            cli("withdraw.adjust", withdrawal(adjust), key=wkey(adjust), predicate=lambda d:
                d["status"] == "withdrawn" and d["effect_id"] == adjust["effect_id"])
            cli("withdraw.base", withdrawal(a), key=wkey(a), predicate=lambda d:
                d["status"] == "withdrawn" and d["effect_id"] == a["effect_id"])
            cli("withdraw.tracker", withdrawal(t), key=wkey(t), predicate=lambda d:
                d["status"] == "withdrawn" and d["effect_id"] == t["effect_id"])
            cli("survivor", pending, predicate=lambda d:
                d == dict(count=1, families=dict(bill=[row(c, "bill", generation=1)])))
            final = history()
            emit("unwind", len(final) == 9 and final[:5] == after)
            public = rpc("obligation.list", {})
            emit("obligations", public["conservation_verified"] and all(
                word.encode() not in meters.encode(public) for word in ("_idem_", b["effect_id"], b["reference"])))
    except (OSError, ValueError, KeyError, TypeError, IndexError, RuntimeError, AttributeError,
            subprocess.SubprocessError) as error:
        if not log.step_fail:
            print(f"effect fixture failed ({type(error).__name__}) after {len(log.records)} records", file=sys.stderr)
            emit("incomplete", False)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
