"""BD-099 controlled filing history. A successful script proves only this fixture."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

import keys_m0_matrix as km
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
GATE = "GATE-DATA-02"


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl099-", dir="/tmp"))
    binaries = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True))
                for k in ("fpline", "fplined")}
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in binaries.items()}
    pins.update(stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                registry=tl.blake3_file(str(ROOT / "registries/gates.toml")))
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    inventory = os.environ.get("FPLINE_TEST_INVENTORY")
    pins["fixtures"] = tl.blake3_file(inventory or __file__)
    inputs = {"manifest": pins["fixtures"]}
    log = tl.TestlogWriter(
        bead="BD-099", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
        start_inputs=pins, git_label=label, replay_argv=["bash", "tests/e2e/gate_data_02.sh"])
    proc = anchor = None

    def emit(step, ok, execution=None, elapsed=0, refusal=None, evidence=None):
        log.emit(step=step, gate=GATE, stage=None, inputs={**inputs, **(evidence or {})},
                 expected={"t": "bool", "v": True, "src": "spec:BD-099" if refusal else "fixture:" + pins["fixtures"]},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refusal else "accepted", reason=None if ok else step + " failed",
                 refusal=refusal, fault=None, exec_rec=execution, elapsed_ms=elapsed)

    def invoke(step, words, verify, *, expected=None, credential=None, evidence=None):
        nonlocal anchor
        verb = ".".join(words[:3] if words[0] == "survey" else words[:2])
        rc, reply, _, execution, ms = client.invoke(credential or op, words, verb, {}, None,
                                                    anchor_before=anchor)
        refusal = reply.get("refusal")
        code = refusal["code"] if refusal else None
        want = (expected[0], "refusal", "FPLINE-REF-" + str(expected[1])) if expected else (0, "result", None)
        ok = (rc, reply.get("event"), code) == want and reply.get("verb") == verb
        data = reply.get("data") or {}
        try:
            ok = ok and verify(data)
        except (KeyError, TypeError, IndexError, ValueError):
            ok = False
        emit(step, ok, execution, ms, {"code": code, "title": refusal["title"]} if refusal else None, evidence)
        if not ok:
            raise RuntimeError(step)
        if not expected:
            anchor = reply["anchor"]
        return data

    def census(data, rows):
        return (data["scope"] == "admitted_filing_history" and data["trace_complete"]
                and data["facts"] == data["traced"] == len(rows)
                and sorted(data["fact_ids"]) == sorted(r["fact"] for r in rows)
                and data["raw_objects"] == data["decoded_objects"] == len({r["root"] for r in rows})
                and data["anchor_id"] == rows[-1]["cut"] and not data["mismatches"]
                and data["outcome"] == "NOT-RUN" and not data["registration_eligible"]
                and "direct_controls" in data["unmeasured"] and "semantic_reparse" in data["unmeasured"])

    def hidden(data):
        return not set(data).intersection({"fact_ids", "facts", "trace_digest", "extraction"})

    try:
        for epoch in range(2):
            paths = scratch / str(epoch)
            paths.mkdir()
            sock, op, owner, ci = (paths / name for name in ("sock", "op", "owner", "ci"))
            config = os.environ.get("FPLINE_TEST_OWNER")
            store = Path(os.environ.get("FPLINE_TEST_CAPTURE_DIR", paths / "node"))
            proc = km._start_daemon(binaries["fplined"], store, sock, op, owner, ci,
                                    filing_config=Path(config) if config else None)
            client = km.Client(sock, binaries["fpline"], pins["bin:fpline"])
            rows = json.loads(Path(inventory).read_text(encoding="utf-8"))
            current = ["gate", "run", GATE, "--cut", rows[-1]["cut"]]
            if epoch:
                invoke("restart.trace", current + ["--expected-digest", full["trace_digest"]],
                       lambda d: d == full)
            else:
                older = invoke("census.facts", ["gate", "run", GATE, "--cut", rows[0]["cut"]],
                               lambda d: census(d, rows[:1]))
                full = invoke("census.raw", current, lambda d: census(d, rows))
                for row in rows:
                    evidence = {"raw": "sha256:" + row["sha"], "cas": "blake3:" + row["root"],
                                "parser_version": tl.blake3_bytes(row["version"].encode()),
                                "fact": "blake3:" + row["digest"]}
                    proof = invoke("trace.fact", ["survey", "provenance", "show", row["fact"],
                                   "--as-of", row["cut"], "--expected-sha256", row["sha"]],
                                   lambda d: d["provenance_verified"] and d["source_trace_verified"]
                                   and d["raw_cas_blake3"] == row["root"]
                                   and d["raw_sha256"] == row["sha"] and d["fact_digest"] == row["digest"]
                                   and d["extraction"]["parser"] == row["parser"]
                                   and d["extraction"]["parser_version"] == row["version"]
                                   and d["extraction"]["coordinate"]["context"] == "c"
                                   and "raw_token" not in d, evidence=evidence)
                    # The Rust driver separately re-extracted the retained CAS
                    # bytes. Compare the archived fact to that exact digest.
                    invoke("reparse.object", ["filing", "get", row["fact"], "--as-of", row["cut"]],
                           lambda d: d["fact_digest"] == row["digest"] and d["extraction"] == proof["extraction"]
                           and d["source_sha256"] == row["sha"], evidence=evidence)
                invoke("compare.sets", current + ["--expected-digest", full["trace_digest"]],
                       lambda d: d == full and census(d, rows))
                invoke("wrong.cut", current + ["--expected-digest", older["trace_digest"]], hidden, expected=(3, 247))
                invoke("wrong.sha", ["survey", "provenance", "show", rows[0]["fact"], "--as-of",
                       rows[0]["cut"], "--expected-sha256", rows[1]["sha"]], hidden, expected=(3, 247))
                invoke("unauthorized", current, hidden, credential=ci, expected=(7, 306))
            km._stop_daemon(proc)
            proc = None
    except (OSError, RuntimeError, KeyError, IndexError, TypeError, ValueError, subprocess.SubprocessError) as err:
        if not log.step_fail:
            emit(("launch." if proc is None else "invoke.") + type(err).__name__.lower(), False)
    finally:
        km._stop_daemon(proc)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
