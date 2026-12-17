"""BD-996. Treasury scenarios only, using the supplied BD-127 example."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import keys_m0_matrix as km
import testlog_v1 as tl

CALENDAR = "fixtures/tariff/reghazard/calendar_bd127.json"
PATHS = dict(fixtures=CALENDAR, client="tests/e2e/keys_m0_matrix.py",
             registry="crates/fpline-cli/catalog/verbs.toml",
             schema="crates/fpline-cli/catalog/legal-exposure.schema.json",
             stack_lock="franken-stack.lock", driver="tests/e2e/bd_996.py",
             carrier="crates/fpline-service/tests/e2e_bd_996.rs")
VERB = "legal.exposure.show"


def amount(cents):
    sign = "-" if cents < 0 else ""
    return {"cents": str(cents), "usd": f"{sign}{abs(cents)//100}.{abs(cents)%100:02d}"}


def interval(low, high):
    return {"low": amount(low), "high": amount(high)}


def main():
    accrual = sys.argv[1:] == ["--accrual"]
    number = "1001" if accrual else "996"
    bead = "BD-" + number
    scratch = Path(tempfile.mkdtemp(prefix=f"fpl{number}-", dir="/tmp"))
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in bins.items()}
    for name in bins:
        expected = os.environ.get(name.upper() + "_DIGEST")
        if expected and expected != pins["bin:" + name]:
            raise ValueError("candidate binary changed")
    pins.update({k: tl.blake3_file(path) for k, path in PATHS.items()})
    if accrual:
        import bd_1001
        pins.update(schedule=tl.blake3_file(bd_1001.SCHEDULE), oracle=tl.blake3_file(bd_1001.__file__))
    label, pins["commit"] = tl.commit_digest(str(Path.cwd()), list(pins.values()))
    log = tl.TestlogWriter(bead, str(Path.cwd()), __file__, "m0", pins, label,
                           replay_argv=["bash", f"tests/e2e/bd-{number}.sh"])
    stage = "daemon"
    failed = False

    def emit(ok, execution=None, elapsed=0, refusal=None, digest=None, withheld=False):
        nonlocal failed
        log.emit(step=stage, inputs={"fixture": digest or pins["fixtures"]},
                 expected={"t": "bool", "v": True, "src": f"spec:{bead}/" + stage},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refusal else ("withheld" if withheld else "measured"),
                 refusal=refusal, fault=None, reason=None if ok else stage + " failed",
                 exec_rec=execution, elapsed_ms=elapsed, seed={"kind": "fixture", "value": number})
        if not ok:
            failed = True
            raise RuntimeError(stage)

    def call(name, check=None, *, file=CALENDAR, selector="portfolio", extra=(), refusal=None):
        nonlocal stage
        stage = name
        argv = ["legal", "exposure", "show", selector, *extra]
        if file:
            argv.extend(["--calendar-file", str(file)])
        digest = tl.blake3_file(str(file or CALENDAR))
        rc, frame, _, ex, ms = cli.invoke(op, argv, VERB, {}, None, anchor_before=head)
        after = cli.current_anchor(op)
        ex["anchor_after"] = after
        for i, token in enumerate(ex["argv"][:-1]):
            if token in ("--credential-file", "--socket", "--calendar-file", "--accrual-file", "--accrual"):
                ex["argv"][i+1] = "<" + token[2:] + ">"
        d, reason = frame["data"], frame.get("refusal")
        ok = (frame["verb"] == VERB and after == head and len(frame["flags"]) == 10
              and all(v is False for v in frame["flags"].values()))
        if refusal:
            code, expected_exit = refusal
            ok = (ok and rc == expected_exit and frame["event"] == "refusal" and reason
                  and reason["code"] == f"FPLINE-REF-{code}"
                  and all(k not in d for k in ("principal", "cases", "accrual", "shortfall", "headroom")))
        else:
            priced = "--accrual-file" in extra or "--accrual" in extra
            ok = (ok and rc == 0 and frame["event"] == "result" and not reason
                  and d["source"] == ("caller_scenario" if file else "bundled_example")
                  and not d["source_attested"] and d["interest_included"] is priced and ("accrual" in d) == priced
                  and d["input_digest"] == digest.split(":")[1] and check(d))
        observed = dict(code=reason["code"], title=reason["title"]) if reason else None
        emit(ok, ex, ms, observed, digest, d.get("complete") is False)
        return d

    def variant(name, change):
        value = copy.deepcopy(example)
        change(value["cases"])
        path = scratch / (name + ".json")
        path.write_text(json.dumps(value, sort_keys=True), encoding="utf-8")
        return path

    proc = None
    try:
        sock, op, owner, ci = (scratch / x for x in ("s", "op", "owner", "ci"))
        proc = km._start_daemon(bins["fplined"], scratch / "node", sock, op, owner, ci)
        cli = km.Client(sock, bins["fpline"], pins["bin:fpline"])
        head = cli.current_anchor(op)
        if not head:
            raise ValueError("missing initial anchor")
        example = json.loads(Path(CALENDAR).read_bytes())
        cas = scratch / "node" / "cas"

        def roots():
            return {f.relative_to(cas): tl.blake3_file(str(f)) for f in cas.rglob("*") if f.is_file()}

        objects = roots()
        cash = ("--reserve-usd", "8000000.01")
        call("missing_calendar", file=None, refusal=(201, 2))
        full = call("principal", lambda d: d["kind"] == "refund_portfolio" and d["complete"]
                    and [d[k] for k in ("calendar_cases", "selected_cases", "quantified", "prospective_only",
                                         "withheld")] == [10, 10, 2, 8, 0]
                    and d["principal"] == d["supported_subtotal"] == interval(500000000, 1100000000)
                    and d["reserve"] == amount(800000001) and d["headroom"] == interval(-299999999, 300000001)
                    and d["shortfall"] == interval(0, 299999999) and len(d["cases"]) == 10, extra=cash)
        for i, (case, low, high) in enumerate([("RC-SYS-GAS-1-RP23-0001", 300000000, 700000000),
                                                ("RC-SYNTH-SEC4-01", 200000000, 400000000)]):
            row = full["cases"][i]
            call(f"reconcile_{i}", lambda d: case == row["rate_case_id"] == d["rate_case_id"]
                 and d["digest"] == row["digest"] and d["source_anchor"] == full["source_anchor"]
                 and (int(d["exposure_low_cents"]), int(d["exposure_high_cents"])) == (low, high)
                 and row["principal"] == interval(low, high)
                 and row["high_reduction_if_final_rate_up_one_cent_per_dth"] == amount([50000000, 20000000][i]),
                 selector=row["legal_fact_id"])
        call("example", lambda d: d["max_retroactive_refund_cents"] == "700000000",
             file=None, selector=full["cases"][0]["rate_case_id"])
        call("carrier", lambda d: d["selected_cases"] == 3 and d["prospective_only"] == 2
             and d["principal"] == interval(200000000, 400000000) and d["shortfall"] is None
             and all(c["company_id"] == "C900001" for c in d["cases"]), extra=("--cid", "C900001"))
        call("prospective", lambda d: d["principal"] == d["shortfall"] == interval(0, 0)
             and d["prospective_only"] == 1, extra=("--cid", "C000411", *cash))
        call("reserve_zero", lambda d: d["shortfall"] == full["principal"], extra=("--reserve-usd", "0"))
        call("reserve_high", lambda d: d["shortfall"] == interval(0, 0)
             and d["headroom"] == interval(0, 600000000), extra=("--reserve-usd", "11000000"))
        call("reverse", lambda d: d["cases"] == full["cases"] and d["calendar_digest"] == full["calendar_digest"]
             and d["input_digest"] != full["input_digest"], file=variant("reverse", lambda r: r.reverse()))
        partial = variant("partial", lambda r: r[7].update(exposure={
            "kind": "withheld", "reason": "missing determinants", "claim_id": "rfd_pending",
            "legal_status": "Pending", "anchor_id": "anc_0000000000000001"}))
        call("partial", lambda d: d["withheld"] == 1 and not d["complete"]
             and d["supported_subtotal"] == interval(300000000, 700000000)
             and all(d[k] is None for k in ("shortfall", "headroom", "principal"))
             and d["cases"][-1]["principal"] is None, file=partial, extra=cash)
        call("precision", extra=("--reserve-usd", "0.001"), refusal=(201, 2))
        call("unknown_cid", extra=("--cid", "C999999"), refusal=(201, 2))
        call("stale", extra=("--as-of", "anc_9999999999999999"), refusal=(561, 6))
        for name, change in [
            ("duplicate", lambda r: r.append(r[0])),
            ("alias", lambda r: r[7].update(consolidated_dockets=[r[0]["docket"]])),
            ("currency", lambda r: r[0]["exposure"].update(currency="CAD")),
            ("snapshot", lambda r: r[0]["exposure"].update(anchor_id="anc_0000000000000002"))]:
            call(name, file=variant(name, change), refusal=(201, 2))
        call("orphan", file=variant("orphan", lambda r: r[1].update(comeback_pev=None)), refusal=(151, 3))
        if accrual:
            bd_1001.exercise(call, variant, partial, full)
        stage = "unchanged"
        emit(cli.current_anchor(op) == head and roots() == objects)
    except (OSError, RuntimeError, ValueError, KeyError, IndexError, TypeError, subprocess.SubprocessError) as exc:
        print(f"{bead} {stage} failed ({type(exc).__name__})", file=sys.stderr)
        if not failed:
            log.emit(step=stage + ".unavailable", inputs={"fixture": pins["fixtures"]},
                     expected={"t": "bool", "v": True, "src": f"spec:{bead}/" + stage},
                     observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="none",
                     reason="missing input or invocation failure", refusal=None, fault=None,
                     exec_rec=None, elapsed_ms=0, seed={"kind": "fixture", "value": number})
    finally:
        km._stop_daemon(proc)
    result = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(result, sort_keys=True))
    return 0 if result["verdict"] == "PASS" else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (AssertionError, KeyError, ValueError, OSError) as error:
        print(f"Refund portfolio invalid or missing evidence ({type(error).__name__})", file=sys.stderr)
        sys.exit(8)
