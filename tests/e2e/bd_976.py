"""BD-976. Synthetic source replay only. A named public carrier needs independent evidence."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time

import keys_m0_matrix as km
import testlog_v1 as tl

Q = "Q-REGR-01"
DISCOVER = ["question", "run", Q, "--index-year", "2026"]
SCREEN = ["ratebase", "screen", "run", "--recipe", "pct_discovery", "--year", "2026"]
PATHS = {
    "fixtures": "tests/e2e/bd_976.py",
    "client": "tests/e2e/keys_m0_matrix.py",
    "registry": "registries/questions.toml",
    "stack_lock": "franken-stack.lock",
    "setup": "crates/fpline-service/tests/filing_pct/setup.rs",
    "sources": "crates/fpline-service/tests/filing_pct/sources.rs",
    "carrier": "crates/fpline-service/tests/e2e_bd_976.rs",
    "mutation_library": "tests/e2e/bd_976.py",
}


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl976-", dir="/tmp"))
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in bins.items()}
    if "PCT_FIXTURE_DIR" in os.environ:
        if (pins["bin:fpline"] != os.environ["PCT_CLI_DIGEST"]
                or pins["bin:fplined"] != os.environ["PCT_DAEMON_DIGEST"]):
            raise ValueError("candidate binary changed")
    pins.update({name: tl.blake3_file(path) for name, path in PATHS.items()})
    label, pins["commit"] = tl.commit_digest(str(Path.cwd()), list(pins.values()))
    log = tl.TestlogWriter("BD-976", str(Path.cwd()), __file__, "m0", pins, label,
                           replay_argv=["bash", "tests/e2e/bd-976.sh"])
    stage = "catalog"

    def emit(ok, execution=None, elapsed=0, refusal=None, fault=None):
        control = None
        if fault:
            control = dict(trial=0, library=pins["mutation_library"], control="pct" if ok else "missed")
            control["class"] = fault
        decision = ("caught" if ok else "missed") if fault else ("refused" if refusal else "measured")
        log.emit(step=stage, inputs={"fixture": pins["fixtures"]}, gate="GATE-QST-01", stage="M0",
                 expected={"t": "bool", "v": True, "src": "spec:BD-976/" + stage},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=decision, refusal=refusal, fault=control, reason=None if ok else stage + " failed",
                 exec_rec=execution, elapsed_ms=elapsed, seed={"kind": "fixture", "value": "976"})
        if not ok:
            raise RuntimeError(stage)

    def call(step, words, verb, check, code=None):
        nonlocal stage
        stage = step
        rc, frame, _, execution, ms = cli.invoke(cred, words, verb, {}, None, anchor_before=head)
        data, refusal = frame["data"], frame.get("refusal")
        execution["certs"] = sorted({word for word in strings(frame) if word.startswith("cert_") and len(word) > 5})
        if code:
            ok = (rc == {201: 2, 221: 3, 270: 3, 305: 7}[code] and frame["event"] == "refusal"
                  and refusal and refusal["code"] == f"FPLINE-REF-{code}"
                  and not set(data).intersection({"rows", "counts", "eligible_count", "steps", "discovery"}))
        else:
            ok = rc == 0 and frame["event"] == "result" and not refusal and frame["anchor"] == head
        observed = dict(code=refusal["code"], title=refusal["title"]) if refusal else None
        # Bind the full output, but keep the socket path, issued cursor and session private.
        argv = execution["argv"]
        for i, word in enumerate(argv[:-1]):
            if word in ("--socket", "--credential-file", "--cursor"):
                argv[i + 1] = "<" + word[2:] + ">"
        emit(ok and frame["verb"] == verb and check(data), execution, ms, observed,
             "pct_" + step if code else None)
        return data

    def counts(page):
        return (page["eligible_count"] == 3 and page["input_anchor"] == head and page["status"] == "screen-only"
                and not page["assured"] and page["index_year"] == 2026 and page["vintage"] == "latest-at-cut"
                and page["counts"] == dict(above_threshold=2, below_threshold=0, missing_input=1,
                                            refused=0, exact_threshold_tie=0, zero_denominator=0))

    def screen(data):
        step, = data["steps"]
        page = step["envelope"]["data"]
        if (step["verb"] != "ratebase.screen" or step["envelope"]["anchor"] != head
                or data["pinned_anchor"] != head or not data["authority_unchanged"]
                or not counts(page) or not counts(data["discovery"])
                or data["discovery"]["next_cursor"] != page["next_cursor"]):
            raise ValueError("question cut or partition")
        return page

    try:
        start = time.monotonic_ns()
        argv = ["robot-docs", "--verb", "question.run"]
        docs = subprocess.run([bins["fpline"], *argv],
                              capture_output=True, timeout=15, check=False,
                              env={"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "TZ": "UTC", "LANG": "C.UTF-8"})
        if docs.returncode:
            raise RuntimeError("robot-docs")
        entry, = json.loads(docs.stdout)["data"]["catalog"]["verbs"]
        execution = dict(bin="fpline", bin_digest=pins["bin:fpline"], argv=["fpline", *argv],
                         env={"LANG": "C.UTF-8", "TZ": "UTC"}, exit=docs.returncode, signal=None,
                         outcome="envelope", envelope_digest=tl.blake3_bytes(docs.stdout),
                         envelope_event=json.loads(docs.stdout)["event"], anchor_before=None, anchor_after=None, certs=[])
        emit(entry["id"] == "question.run" and all(k in json.dumps(entry) for k in
             ("index_year", "page_size", "cursor", Q)), execution, (time.monotonic_ns() - start) / 1_000_000)
        stage = "daemon"
        sock, cred, owner, ci = (scratch / name for name in ("s", "op", "owner", "ci"))
        proc = km._start_daemon(bins["fplined"], scratch / "node", sock, cred, owner, ci)
        try:
            cli = km.Client(sock, bins["fpline"], pins["bin:fpline"])
            head = cli.current_anchor(cred)
            if not head:
                raise ValueError("no daemon anchor")
            call("list", ["question", "list", "--reader", "REGR"], "question.list",
                 lambda d: [q["fixture"] for q in d["questions"] if q["id"] == Q] == ["FIX-PUB-1"])
            call("show", ["question", "show", Q], "question.show",
                 lambda d: d["card"]["id"] == Q and d["card"]["expected_refusals"] == [221, 706]
                 and [s["name"] for s in d["card"]["slots"] if s["required"]] == ["index_year"]
                 and [s["verb"] for s in d["card"]["recipe"]] ==
                 ["ratebase.screen", "filing.get", "survey.provenance.show"])
            call("no_roster", DISCOVER, "question.run", lambda _: True, 270)
            call("vintage", SCREEN, "ratebase.screen", lambda _: True, 221)
            call("partial", DISCOVER + ["--company-id", "C001060"], "question.run", lambda _: True, 201)
        finally:
            km._stop_daemon(proc)
        stage = "fixture"
        directory = Path(os.environ["PCT_FIXTURE_DIR"])
        cred = directory / "reader"
        cli = km.Client(directory / "initial", bins["fpline"], pins["bin:fpline"])
        head = cli.current_anchor(cred)
        if not head:
            raise ValueError("no filing cut")
        first = screen(call("first", DISCOVER + ["--page-size", "1"], "question.run",
                           lambda d: [r["movement"] for r in screen(d)["rows"]] == ["test-a"]
                           and bool(screen(d)["next_cursor"])))
        cursor = first["next_cursor"]
        full = call("full", SCREEN + ["--vintage", "latest-at-cut", "--limit", "16", "--as-of", head],
                    "ratebase.screen", lambda d: counts(d) and d["next_cursor"] is None
                    and d["rows"][:1] == first["rows"] and [(r["movement"], r["disposition"], r["gap_pp_exact"])
                    for r in d["rows"]] == [("test-a", "above_threshold", "12/1"),
                                             ("test-b", "above_threshold", "12/1"),
                                             ("test-c", "missing_input", None)])
        call("forged", DISCOVER + ["--cursor", cursor + "0"], "question.run", lambda _: True, 305)
        call("other_year", DISCOVER[:-1] + ["2025", "--cursor", cursor], "question.run", lambda _: True, 305)
        stage = "restart"
        # A connection closed without a request makes the Rust carrier reopen the
        # same on-disk ledger and issue a fresh session before accepting CLI reads.
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as trigger:
            trigger.settimeout(20)
            trigger.connect(str(directory / "reopen"))
            trigger.shutdown(socket.SHUT_WR)
            if trigger.recv(1):
                raise ValueError("unexpected restart payload")
        cli = km.Client(directory / "reopen", bins["fpline"], pins["bin:fpline"])
        cred = directory / "new-reader"
        call("reopen", DISCOVER + ["--cursor", cursor, "--page-size", "2"], "question.run",
             lambda d: screen(d)["rows"] == full["rows"][1:] and screen(d)["next_cursor"] is None)

        def trace(data):
            comparison, filing, provenance = [s["envelope"]["data"] for s in data["steps"]]
            return ([s["verb"] for s in data["steps"]] == ["ratebase.screen", "filing.get", "survey.provenance.show"]
                    and all(s["envelope"]["anchor"] == head for s in data["steps"])
                    and comparison["gap_pp_exact"] == "12/1" and comparison["rate_change_pct_exact"] == "12/1"
                    and comparison["cos_change_pct_exact"] == "0/1" and len(comparison["rate_tokens"]) == 2
                    and comparison["calculation_digest"] == row["calculation_digest"]
                    and all(filing[k] == fact[k] for k in ("fact_id", "fact_digest", "filing_id",
                                                         "source_sha256", "issuer_vintage"))
                    and filing["locator"] and filing["value"]["currency"] == "USD" and filing["raw_token"] == "100"
                    and provenance["provenance_verified"] and provenance["raw_sha256"] == fact["source_sha256"])

        row = first["rows"][0]
        facts = sorted(row["filing_inputs"], key=lambda f: f["filing_id"])
        if len(facts) != 2 or len({f["source_sha256"] for f in facts}) != 2:
            raise ValueError("missing distinct supporting facts")
        for label, fact in zip(("earlier", "later"), facts):
            args = fact["inspect_argv"]
            if args != ["fpline", *DISCOVER, "--company-id", "C001060", "--movement", "test-a",
                        "--fact-id", fact["fact_id"], "--as-of", head]:
                raise ValueError("bad continuation")
            call("inspect." + label, args[1:], "question.run", trace)
        bad = args[1:].copy()
        bad[bad.index("--fact-id") + 1] = "ff_" + "0" * 64
        call("unrelated", bad, "question.run", lambda _: True, 201)
        call("unchanged", ["anchor", "show"], "anchor.show", lambda d: d["anchor_id"] == head)
    except (OSError, RuntimeError, ValueError, KeyError, IndexError, TypeError, subprocess.SubprocessError) as exc:
        print(f"BD-976 {stage} failed ({type(exc).__name__})", file=sys.stderr)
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
             expected={"t": "bool", "v": True, "src": "spec:BD-976/" + stage},
             observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="measured",
             reason="candidate invocation or required input unavailable", refusal=None, fault=None,
             exec_rec=None, elapsed_ms=0, seed={"kind": "fixture", "value": "976"})


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (AssertionError, KeyError, ValueError, OSError) as error:
        print(f"BD-976 invalid or missing evidence ({type(error).__name__})", file=sys.stderr)
        sys.exit(8)
