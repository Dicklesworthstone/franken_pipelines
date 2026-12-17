"""BD-977. An empty daemon and a synthetic six-year Keystone control."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile

import keys_m0_matrix as km
import testlog_v1 as tl


PATHS = {
    "fixtures": "tests/e2e/bd_977.py",
    "client": "tests/e2e/keys_m0_matrix.py",
    "joint": "crates/fpline-service/tests/filing_ceiling/packet_fixture.rs",
    "movement_setup": "crates/fpline-service/tests/filing_ceiling/setup.rs",
    "movement_inputs": "crates/fpline-service/tests/filing_ceiling/fixture.rs",
    "tariff": "crates/fpline-service/tests/filing_ceiling/tariff.rs",
    "notice": "crates/fpline-service/tests/filing_ceiling/notice.rs",
    "filings": "crates/fpline-service/tests/filing_pct/sources.rs",
    "registry": "registries/questions.toml",
    "stack_lock": "franken-stack.lock",
    "setup": "crates/fpline-service/tests/filing_keystone/setup.rs",
    "sources": "crates/fpline-service/tests/filing_keystone/filings.rs",
    "grants": "crates/fpline-service/tests/filing_keystone/packet_fixture.rs",
    "carrier": "crates/fpline-service/tests/e2e_bd_977.rs",
    "mutation_library": "tests/e2e/bd_977.py"
}
BASE = ["--kind", "ratebase", "--cid", "C001060"]
UNKNOWN = "rsc_0000000000000000"


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl977-", dir="/tmp"))
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in bins.items()}
    if "PACKET_FIXTURE_DIR" in os.environ:
        if (pins["bin:fpline"] != os.environ["PACKET_CLI_DIGEST"]
                or pins["bin:fplined"] != os.environ["PACKET_DAEMON_DIGEST"]):
            raise ValueError("candidate binary changed")
    pins.update({name: tl.blake3_file(path) for name, path in PATHS.items()})
    label, pins["commit"] = tl.commit_digest(str(Path.cwd()), list(pins.values()))
    log = tl.TestlogWriter("BD-977", str(Path.cwd()), __file__, "m0", pins, label,
                           replay_argv=["bash", "tests/e2e/bd-977.sh"])
    stage = "daemon"

    def emit(ok, execution=None, elapsed=0, refusal=None, fault=None, outcome="measured"):
        control = None
        if fault:
            control = dict(trial=0, library=pins["mutation_library"], control="packet" if ok else "missed")
            control["class"] = fault
        decision = ("caught" if ok else "missed") if fault else ("refused" if refusal else outcome)
        log.emit(step=stage, inputs={"fixture": pins["fixtures"]}, gate="GATE-QST-01", stage="M0",
                 expected={"t": "bool", "v": True, "src": "spec:BD-977/" + stage},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=decision, refusal=refusal, fault=control, reason=None if ok else stage + " failed",
                 exec_rec=execution, elapsed_ms=elapsed, seed={"kind": "fixture", "value": "977"})
        if not ok:
            raise RuntimeError(stage)

    def call(step, words, verb, key=None, *, code=None, guard=None, check=None, append=False):
        nonlocal stage, head
        stage = step
        rc, frame, _, execution, ms = cli.invoke(cred, words, verb, {}, key, anchor_before=head)
        data, refusal = frame["data"], frame.get("refusal")
        after = cli.current_anchor(cred)
        execution["anchor_after"] = after
        execution["certs"] = sorted({s for s in strings(frame) if s.startswith("cert_") and len(s) > 5})
        argv = execution["argv"]
        for i, word in enumerate(argv[:-1]):
            if word in ("--socket", "--credential-file"):
                argv[i + 1] = "<" + word[2:] + ">"
        flags = frame["flags"]
        ok = (frame["verb"] == verb and len(flags) == 10 and all(v is False for v in flags.values())
              and bool(after) and ((after != head and frame["anchor"] == after) if append else after == head))
        fault, outcome = None, "measured"
        if code:
            fault = "packet_" + step.replace(".", "_")
        if code and not guard:
            ok = (ok and rc == {201: 2 if step in ("missing.prepare", "wrong_year.prepare") else 3, 272: 3, 560: 6}[code]
                  and frame["event"] == "refusal" and refusal and refusal["code"] == f"FPLINE-REF-{code}"
                  and "packet_id" not in data and "cas_blake3" not in data)
        else:
            ok = ok and rc == 0 and frame["event"] == "result" and refusal is None
            if verb == "packet.check":
                actions = frame["next_actions"]
                ok = ok and frame["anchor"] == head and data["ready"] is (guard is None)
                if guard:
                    outcome = "withheld"
                    failed = [g for g in data["preconditions"] if g["status"] == "fail"]
                    ok = (ok and not actions and failed and failed[0]["guard"] == guard
                          and failed[0]["code"] == f"FPLINE-REF-{code}")
                else:
                    outcome = "measured"
                    ok = (ok and len(actions) == 1 and actions[0]["verb_id"] == "packet.prepare"
                          and actions[0]["disposition"] == "caller_submit" and actions[0]["idempotency_key"] == key
                          and actions[0]["mcp_cluster"] == "packet" and actions[0]["mcp_tool"] == "packet_prepare"
                          and actions[0]["args"] == expected_args and actions[0]["anchor"] == head)
            elif verb == "packet.prepare":
                outcome = "accepted" if append else "already_prepared"
        observed = dict(code=refusal["code"], title=refusal["title"]) if refusal else None
        emit(ok and (check is None or check(data)), execution, ms, observed, fault, outcome)
        head = after
        return data

    try:
        sock, cred, owner, ci = (scratch / name for name in ("s", "op", "owner", "ci"))
        proc = km._start_daemon(bins["fplined"], scratch / "node", sock, cred, owner, ci)
        try:
            cli = km.Client(sock, bins["fpline"], pins["bin:fpline"])
            head = cli.current_anchor(cred)
            if not head:
                raise ValueError("no initial anchor")
            missing_key = f"fpline1:{km.WORLD}:pkt:C001060:{UNKNOWN}:FY2025:g0"
            for name, args, guard in [("missing", BASE, "G-UU"), ("unknown", BASE + ["--screen", UNKNOWN], "G-FILE")]:
                call(name + ".check", ["packet", "check", *args], "packet.check", missing_key, code=201, guard=guard)
                call(name + ".prepare", ["packet", "prepare", *args], "packet.prepare", missing_key, code=201)
            call("empty.unchanged", ["anchor", "show"], "anchor.show", check=lambda d: d["anchor_id"] == head)
        finally:
            km._stop_daemon(proc)

        stage = "fixture"
        directory = Path(os.environ["PACKET_FIXTURE_DIR"])
        cred = directory / "movement-reader"
        cli = km.Client(directory / "movements", bins["fpline"], pins["bin:fpline"])
        head = cli.current_anchor(cred)
        matching, other = os.environ["MOVEMENT_SCREEN"], os.environ["OTHER_SCREEN"]
        if not head or matching == other:
            raise ValueError("missing distinct screens")
        question = ["question", "run", "Q-RATES-02", "--company-id", "C001060",
                    "--movement", "synthetic-ceiling-movement", "--index-year", "2025"]

        def blocked(data):
            stop = data["next_action"]
            ceiling, pct = [s["envelope"]["data"] for s in data["steps"]]
            return (data["authority_unchanged"] and data["pinned_anchor"] == head
                    and ceiling["movement"] == pct["movement"] and pct["gap_pp_exact"] == "10/1"
                    and pct["disposition"] == "undecidable" and stop["verb"] == "packet.prepare"
                    and stop["title"] == title and stop["guard"] == guard and stop["code"] == f"FPLINE-REF-{code}"
                    and stop["callable"] is False and "idempotency_key" not in stop and "args" not in stop)

        for step, ref, title, guard, code in [
                ("missing", None, "ScreenRequired", "G-UU", 201),
                ("swapped", other, "ScreenScopeMismatch", "G-FILE", 201),
                ("tie", matching, "RateBasisJoinMissing", "G-BASIS", 272)]:
            words = question + (["--screen-ref", ref] if ref else [])
            call("question." + step, words, "question.run", check=blocked)
        for prefix, ref in [("pct", matching), ("other", other)]:
            key = f"fpline1:shp.fixture:pkt:C001060:{ref}:FY2025:g0"
            args = BASE + ["--screen", ref]
            call(prefix + ".check", ["packet", "check", *args], "packet.check", key, code=272, guard="G-BASIS")
            call(prefix + ".prepare", ["packet", "prepare", *args], "packet.prepare", key, code=272)

        screen, key = os.environ["PACKET_SCREEN"], os.environ["PACKET_KEY"]
        cred = directory / "reader"
        cli = km.Client(directory / "initial", bins["fpline"], pins["bin:fpline"])
        head = cli.current_anchor(cred)
        if not head or key != f"fpline1:shp.fixture:pkt:C001060:{screen}:FY2025:g0":
            raise ValueError("missing control")
        # An eligible Keystone archive cannot repair absent legal evidence for a separate movement.
        call("question.no_basis", ["question", "run", "Q-RATES-02", "--company-id", "C001060",
             "--movement", "missing-movement", "--index-year", "2025", "--screen-ref", screen],
             "question.run", code=272, check=lambda d: d["authority_unchanged"] and d["next_action"] is None
             and d["steps_executed"] == 1 and d["steps"][0]["verb"] == "tariff.ceiling")
        expected_args = dict(kind="ratebase", company_id="C001060", screen_ref=screen, expect_anchor=head)
        args = BASE + ["--screen", screen, "--expect-anchor", head]
        preview = ["packet", "check", *args]
        prepare = ["packet", "prepare", *args]
        call("keyless", preview, "packet.check", code=201, guard="G-PACKET")
        call("wrong_year.check", preview, "packet.check", key.replace("FY2025", "FY2024"), code=201, guard="G-KEY")
        call("wrong_year.prepare", prepare, "packet.prepare", key.replace("FY2025", "FY2024"), code=201)
        call("preview", preview[:-2], "packet.check", key)
        stage = "restart"
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as trigger:
            trigger.settimeout(30)
            trigger.connect(str(directory / "reopen"))
            trigger.shutdown(socket.SHUT_WR)
            if trigger.recv(1):
                raise ValueError("unexpected restart payload")
        cli = km.Client(directory / "reopen", bins["fpline"], pins["bin:fpline"])
        cred = directory / "new-reader"
        call("reopen", ["anchor", "show"], "anchor.show", check=lambda d: d["anchor_id"] == head)
        draft = call("prepare", prepare, "packet.prepare", key, append=True,
                     check=lambda d: d["status"] == "screen-only-internal-draft" and not d["already_prepared"]
                     and d["screen_ref"] == screen and d["cell_scr_seq"] == d["screen_cell_scr_seq"] + 1
                     and d["packet_id"] == "pkt_" + d["cas_blake3"][:16] and d["fact_count"] == 6)
        call("replay.check", preview, "packet.check", key)
        call("replay", prepare, "packet.prepare", key, check=lambda d: d["already_prepared"] and
             all(d[k] == v for k, v in draft.items() if k not in ("already_prepared", "untrusted")))
        edit = ["--title", "Second internal review"]
        call("conflict.check", preview + edit, "packet.check", key, code=560, guard="G-KEY")
        call("conflict.prepare", prepare + edit, "packet.prepare", key, code=560)
        call("unchanged", ["anchor", "show"], "anchor.show", check=lambda d: d["anchor_id"] == head)
    except (OSError, RuntimeError, ValueError, KeyError, IndexError, TypeError, subprocess.SubprocessError) as exc:
        print(f"BD-977 {stage} failed ({type(exc).__name__})", file=sys.stderr)
        if not log.step_fail:
            emit_failure(log, stage, pins)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 1


def strings(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, (list, dict)):
        for nested in value.values() if isinstance(value, dict) else value:
            yield from strings(nested)


def emit_failure(log, stage, pins):
    log.emit(step=stage + ".unavailable", inputs={"fixture": pins["fixtures"]},
             expected={"t": "bool", "v": True, "src": "spec:BD-977/" + stage},
             observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="measured",
             reason="candidate invocation or required input unavailable", refusal=None, fault=None,
             exec_rec=None, elapsed_ms=0, seed={"kind": "fixture", "value": "977"})


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (AssertionError, KeyError, ValueError, OSError) as error:
        print(f"BD-977 invalid or missing evidence ({type(error).__name__})", file=sys.stderr)
        sys.exit(8)
