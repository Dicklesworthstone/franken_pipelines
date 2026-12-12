"""BD-959. Test the aggregate on an isolated ledger, with independently
computed witness pins. The child records are controlled regression inputs.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile

import keys_m0_matrix as km
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[2]
GATE = "KA-RB-01"
KEY = f"fpline1:{km.WORLD}:gate:{GATE}:M0:PAIR:g1"


def write_reviews(path, cut, candidate, lock, registry, nopr, final, observed):
    # Use a separately calculated witness digest as the expectation and
    # gate.show's returned digest as the observation. Reverse wire order.
    pins = {"commit": candidate, "anchor_id": cut, "stage": "M0", "scope": "m0", "subject": "M0"}
    writer = tl.TestlogWriter(
        bead="BD-076", repo_root=str(ROOT), script_path=__file__, build_profile="m0", git_label=candidate,
        start_inputs={**{k: tl.blake3_bytes(v.encode()) for k, v in pins.items()},
                      "stack_lock": lock, "registry": registry,
                      "fixtures": tl.blake3_bytes(bytes.fromhex(nopr + final))},
    )
    for review, witness in [("final", final), ("nopr", nopr)]:
        if observed[review] != witness:
            raise RuntimeError("witness digest mismatch")
        writer.emit(step=review, gate=GATE, inputs={"witness": "blake3:" + witness},
                    expected={"t": "digest", "v": "blake3:" + witness, "src": "spec:BD-076"},
                    observed={"t": "digest", "v": "blake3:" + observed[review]},
                    cmp_op="eq", verdict="PASS", decision="accepted", reason=None,
                    refusal=None, fault=None, exec_rec=None, elapsed_ms=0.0)
    return writer.finish_and_write(str(path))


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl959-", dir="/tmp"))
    data_dir = scratch / "data"
    data_dir.mkdir()
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True))
            for k in ("fpline", "fplined")}
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in bins.items()}
    lock = tl.blake3_file(str(ROOT / "franken-stack.lock"))
    registry = tl.blake3_file(str(ROOT / "registries/gates.toml"))
    label, revision = tl.commit_digest(str(ROOT), [*pins.values(), lock, registry])
    candidate = revision.split(":")[1]
    fixture = tl.blake3_file(__file__)
    log = tl.TestlogWriter(
        bead="BD-959", repo_root=str(ROOT), script_path=__file__, build_profile="m0", git_label=label,
        start_inputs={**pins, "commit": revision, "stack_lock": lock, "registry": registry,
                      "fixtures": fixture, "mutation_library": fixture},
        replay_argv=["bash", "tests/e2e/bd-959.sh"],
    )
    proc = None
    anchor = None

    def record(step, ok, ms, execution=None, refusal=None):
        log.emit(step=step, gate=GATE, inputs={"fixtures": fixture, "commit": revision},
                 expected={"t": "bool", "v": True, "src": "spec:BD-959"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refusal else "accepted", reason=None if ok else step + " failed",
                 refusal=refusal, fault=None, exec_rec=execution, elapsed_ms=ms)

    def invoke(step, words, verify, *, key=None, error=None, reader=False):
        nonlocal anchor
        verb = ".".join(words[:2])
        rc, reply, _, execution, ms = client.invoke(
            ci if key and not reader else op, words, verb, {}, key, anchor_before=anchor)
        refusal = reply.get("refusal")
        code = refusal["code"] if refusal else None
        want = (error[0], "refusal", "FPLINE-REF-" + str(error[1])) if error else (0, "result", None)
        ok = (rc, reply.get("event"), code) == want and reply.get("verb") == verb
        try:
            ok = ok and verify(reply)
        except (KeyError, IndexError, TypeError, ValueError):
            ok = False
        record(step, ok, ms, execution, {"code": code, "title": refusal["title"]} if refusal else None)
        if not ok:
            raise RuntimeError(step)
        if not error:
            anchor = reply["anchor"]
        return reply.get("data", {})

    def child(review, outcome, index):
        result = invoke("review." + str(index), [
            "gate", "register", "--gate-id", GATE, "--stage", review, "--outcome", outcome,
            "--anchor", cut, "--subject", "M0", "--commit", candidate,
        ], lambda r: r["data"]["outcome"] == outcome and r["data"]["cell_gate_seq"] == index,
            key=f"fpline1:{km.WORLD}:gate:{GATE}:M0:CHILD:g{index}")
        raw = f"gtr:{result['record_id']}:{index}:{result['cas_root']}".encode()
        return result["record_id"], tl.blake3_hex(raw)

    def refused(r):
        return bool(r["refusal"]["title"]) and not (r.get("data") or {}).get("record_id")

    try:
        for epoch in range(2):
            sock, op, owner, ci = (scratch / (str(epoch) + s) for s in ("sock", "op", "owner", "ci"))
            proc = km._start_daemon(bins["fplined"], data_dir, sock, op, owner, ci)
            client = km.Client(sock, bins["fpline"], pins["bin:fpline"])
            anchor = None
            if not epoch:
                invoke("empty", ["gate", "show", GATE],
                       lambda r: not r["data"]["records"] and r["anchor"].startswith("anc_"))
                cut = anchor
                short = ["gate", "register", "--gate-id", GATE, "--stage", "M0",
                         "--commit", candidate, "--outcome", "PASS"]
                invoke("unauthorized", short, refused, key=KEY, error=(7, 306), reader=True)
                invoke("short", short, refused, key=KEY, error=(8, 515))
                base = short + ["--anchor", cut, "--subject", "M0"]
                invoke("no.inputs", base, refused, key=KEY, error=(8, 515))
                invoke("no.append", ["gate", "show", GATE],
                       lambda r: not r["data"]["records"] and r["anchor"] == cut)
                final_id, final = child("final", "PASS", 1)
                invoke("missing.nopr", base, refused, key=KEY, error=(8, 515))
                nopr_id, nopr = child("nopr", "PASS", 2)
                observed = {}
                for stage, rid in [("nopr", nopr_id), ("final", final_id)]:
                    row = invoke("show." + stage, ["gate", "show", rid], lambda r:
                                 r["data"]["record_id"] == rid and r["data"]["stage"] == stage)
                    observed[stage] = row["witness_digest"]
                expected = tl.blake3_hex(b"fpline.ka-rb-01.reviews/1\0" + bytes.fromhex(nopr + final))
                evidence = scratch / "reviews.ndjson"
                receipt_log = write_reviews(evidence, cut, candidate, lock, registry, nopr, final, observed)
                raw = evidence.read_text(encoding="utf-8")
                for fault, text, rule in [
                    ("truncated", "".join(raw.splitlines(keepends=True)[:-1]), "V-05"),
                    ("producer", raw.replace("BD-076", "BD-077"), "V-06"),
                    ("counts", raw.replace('"pass":"2"', '"pass":"1"'), "V-22"),
                    ("observation", raw.replace(nopr, final), "V-18"),
                ]:
                    if text == raw:
                        raise RuntimeError("ineffective fault " + fault)
                    bad = scratch / (fault + ".ndjson")
                    bad.write_text(text, encoding="utf-8")
                    invoke(fault, base + ["--testlog-file", str(bad)],
                           lambda r: refused(r) and "log_invalid:" + rule in json.dumps(r["refusal"]),
                           key=KEY, error=(8, 504))
                base += ["--testlog-file", str(evidence)]
                for step, pin, value in [
                    ("mismatch", "--expected-digest", "0" * 64),
                    ("empty.count", "--measured-denominators", "0"),
                    ("copied.trace", "--trace-digest", final),
                    ("wrong.log", "--log-digest", nopr),
                    ("wrong.input", "--input-digest", final),
                ]:
                    invoke(step, base + [pin, value], refused, key=KEY, error=(7, 614))
                body = base + ["--expected-digest", expected, "--measured-denominators", "2",
                               "--input-digest", nopr, "--input-digest", final,
                               "--log-digest", receipt_log["log_digest"].split(":")[1],
                               "--trace-digest", receipt_log["trace_digest"].split(":")[1]]
                receipt = invoke("registered", body, lambda r:
                    r["data"]["cell_gate_seq"] == 3 and r["data"]["verdict_digest"] == expected,
                    key=KEY)
                record_id = receipt["record_id"]
                registered = anchor
                invoke("filtered", ["gate", "check", "--gate-id", GATE, "--commit", candidate],
                       lambda r: r["data"]["overall_pass"] and r["data"]["satisfied_stages"] == 1)
                invoke("milestone", ["gate", "check", "--milestone", "M0", "--commit", candidate],
                       lambda r: not r["data"]["overall_pass"] and r["data"]["total_stages"] > 1)
            else:
                invoke("retry", body, lambda r: r["data"]["already_prepared"]
                       and r["data"]["record_id"] == record_id, key=KEY)
                invoke("conflict", body + ["--reason", "different"], refused, key=KEY, error=(6, 560))
                invoke("original", ["gate", "show", record_id], lambda r:
                       r["data"]["cas_root"] == receipt["cas_root"] and r["data"]["seq"] == 3
                       and r["data"]["input_digests"] == [nopr, final]
                       and r["data"]["measured_denominators"] == 2 and r["data"]["anchor_id"] == cut)
                invoke("unavailable", ["gate", "run", "--from-record", final_id], lambda r:
                       r["data"]["cas_payload_verified"] and r["data"]["witness_decoded"]
                       and not r["data"]["reproduced"] and r["data"]["execution_status"] == "unavailable")
                child("final", "FAIL", 4)
                current = anchor
                invoke("changed", base, lambda r: refused(r) and record_id in json.dumps(r["refusal"])
                       and cut in json.dumps(r["refusal"]), key=KEY[:-1] + "2", error=(8, 515))
                run = ["gate", "run", "--from-record", record_id, "--anchor", cut]
                invoke("substitution", run + ["--stage", "final"], refused, error=(7, 614))
                invoke("historical", run + ["--expected-digest", expected], lambda r:
                       r["data"]["reproduced"] and r["data"]["verdict_digest"] == expected
                       and r["data"]["cell_gate_unchanged"] and r["data"]["anchor_id"] == cut)
                invoke("old.cut", ["gate", "show", GATE, "--as-of", registered],
                       lambda r: len(r["data"]["records"]) == 3 and r["anchor"] == registered)
                invoke("unchanged", ["gate", "show", GATE], lambda r:
                       [row["seq"] for row in r["data"]["records"]] == [1, 2, 3, 4]
                       and r["anchor"] == current)
            km._stop_daemon(proc, abrupt=not epoch)
            proc = None
    except (OSError, RuntimeError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        if not log.step_fail:
            record(("launch." if proc is None else "invoke.") + type(error).__name__.lower(), False, 0)
    finally:
        km._stop_daemon(proc)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
