"""BD-959. Test the aggregate on an isolated ledger, with independently
computed witness pins. The child records are controlled regression inputs.
"""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import tempfile

import keys_m0_matrix as km
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[2]
GATE = "KA-RB-01"
SUBJECT = f"subject:{GATE}/M0"
KEY = f"fpline1:{km.WORLD}:gate:{GATE}:M0:PAIR:g1"


def write_reviews(path, cut, candidate, lock, registry, nopr, final, observed, *, final_first=True):
    # Use a separately calculated witness digest as the expectation and
    # gate.show's returned digest as the observation. Exercise both wire orders.
    pins = {"commit": candidate, "anchor_id": cut, "stage": "M0", "scope": "m0", "subject": SUBJECT}
    writer = tl.TestlogWriter(
        bead="BD-076", repo_root=str(ROOT), script_path=__file__, build_profile="m0", git_label=candidate,
        start_inputs={**{k: tl.blake3_bytes(v.encode()) for k, v in pins.items()},
                      "stack_lock": lock, "registry": registry,
                      "fixtures": tl.blake3_bytes(bytes.fromhex(nopr + final))},
    )
    reviews = [("nopr", nopr), ("final", final)]
    for review, witness in reversed(reviews) if final_first else reviews:
        if observed[review] != witness:
            raise RuntimeError("witness digest mismatch")
        writer.emit(step=review, gate=GATE, inputs={"witness": "blake3:" + witness},
                    expected={"t": "digest", "v": "blake3:" + witness, "src": "spec:BD-076"},
                    observed={"t": "digest", "v": "blake3:" + observed[review]},
                    cmp_op="eq", verdict="PASS", decision="accepted", reason=None,
                    refusal=None, fault=None, exec_rec=None, elapsed_ms=0.0)
    receipt = writer.finish_and_write(str(path))
    check_review_pair(path.read_bytes(), nopr, final)
    return receipt


def check_review_pair(raw, nopr, final):
    """Check the stored measurements against independently calculated child digests."""
    tl.validate_log_bytes(raw, expected_bead="BD-076", expected_bin_digests={})
    expected = {"nopr": "blake3:" + nopr, "final": "blake3:" + final}
    for line in raw.splitlines()[1:-1]:
        row = json.loads(line)
        witness = expected.pop(row["step"], None)
        if (not witness or row["gate"] != GATE or row["cmp"] != "eq"
                or row["verdict"] != "PASS" or row["inputs"].get("witness") != witness
                or row["observed"] != {"t": "digest", "v": witness}
                or row["expected"] != {"t": "digest", "v": witness, "src": "spec:BD-076"}):
            raise ValueError("stored review does not match its child witness")
    if expected or nopr == final:
        raise ValueError("two distinct reviews required")


def invalid_reviews(raw):
    """Keep the whole-log controls and isolate each scalar substitution to one row."""
    lines = raw.splitlines(keepends=True)
    yield "truncated", "".join(lines[:-1]), "V-05"
    yield "wrong.producer", raw.replace("BD-076", "BD-077"), "V-06"
    copied = json.loads(lines[1])["observed"]["v"]
    replaced = json.loads(lines[2])["observed"]["v"]
    yield "copied.witness", raw.replace(replaced, copied), "V-18"
    for case, index, field, value, rule in [
        ("producer", 1, "bead", "BD-077", "V-06"),
        ("counts", 3, "observed.pass", "1", "V-22"),
        ("observation", 2, "observed.v", copied, "V-18"),
        ("timestamp", 1, "ts", "not-a-date", "V-02"),
        ("calendar", 0, "ts", "2026-02-30T01:23:15.000Z", "V-02"),
        ("overflow", 2, "vt_ns", "18446744073709551616", "V-02"),
        ("negative", 3, "vt_ns", "-1", "V-02"),
        ("padded", 1, "vt_ns", "01", "V-02"),
        ("numeric", 1, "vt_ns", 1, "V-17"),
        ("decision", 1, "decision", "bad decision", "V-02"),
        ("missed", 2, "decision", "missed", "V-10"),
        ("caught", 1, "decision", "caught", "V-10"),
    ]:
        changed = lines.copy()
        row = json.loads(lines[index])
        if tl.canonical_json(row) + "\n" != lines[index]:
            raise RuntimeError("noncanonical source for " + case)
        parent, _, key = field.rpartition(".")
        target = row[parent] if parent else row
        if target[key] == value:
            raise RuntimeError("ineffective fault " + case)
        target[key] = value
        changed[index] = tl.canonical_json(row) + "\n"
        yield case, "".join(changed), rule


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

    def record(step, ok, ms, execution=None, refusal=None, fault=None):
        log.emit(step=step, gate=GATE, inputs={"fixtures": fixture, "commit": revision},
                 expected={"t": "bool", "v": True, "src": "spec:BD-959"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=("caught" if ok else "missed") if fault else ("refused" if refusal else "accepted"),
                 reason=None if ok else step + " failed", refusal=refusal,
                 fault={"class": step, "library": fixture, "trial": 0,
                        "control": fault if ok else "missed"} if fault else None,
                 exec_rec=execution, elapsed_ms=ms)

    def receive(step, verb, result, verify, *, error=None, fault=None):
        nonlocal anchor
        rc, reply, _, execution, ms = result
        refusal = reply.get("refusal")
        code = refusal["code"] if refusal else None
        want = (error[0], "refusal", "FPLINE-REF-" + str(error[1])) if error else (0, "result", None)
        ok = (rc, reply.get("event"), code) == want and reply.get("verb") == verb
        try:
            ok = ok and verify(reply)
        except (KeyError, IndexError, TypeError, ValueError):
            ok = False
        record(step, ok, ms, execution, {"code": code, "title": refusal["title"]} if refusal else None, fault)
        if not ok:
            raise RuntimeError(step)
        if not error:
            anchor = reply["anchor"]
        return reply.get("data", {})

    def invoke(step, words, verify, *, key=None, error=None, reader=False, fault=None):
        verb = ".".join(words[:2])
        result = client.invoke(ci if key and not reader else op, words, verb, {}, key, anchor_before=anchor)
        return receive(step, verb, result, verify, error=error, fault=fault)

    def child(review, outcome, index):
        result = invoke("review." + str(index), [
            "gate", "register", "--gate-id", GATE, "--stage", review, "--outcome", outcome,
            "--anchor", cut, "--subject", SUBJECT, "--commit", candidate,
        ], lambda r: r["data"]["outcome"] == outcome and r["data"]["cell_gate_seq"] == index,
            key=f"fpline1:{km.WORLD}:gate:{GATE}:M0:CHILD:g{index}")
        raw = f"gtr:{result['record_id']}:{index}:{result['cas_root']}".encode()
        return result["record_id"], tl.blake3_hex(raw)

    def refused(r):
        return bool(r["refusal"]["title"]) and not (r.get("data") or {}).get("record_id")

    try:
        for epoch in range(3):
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
                invoke("foreign.world", short, refused,
                       key=KEY.replace(km.WORLD, "shp.otherdep"), error=(7, 305))
                invoke("short", short, refused, key=KEY, error=(8, 515))
                base = short + ["--anchor", cut, "--subject", SUBJECT]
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
                before_faults = anchor
                for fault, text, rule in invalid_reviews(raw):
                    try:
                        check_review_pair(text.encode(), nopr, final)
                    except (AssertionError, ValueError):
                        pass
                    else:
                        raise RuntimeError("independent check missed " + fault)
                    bad = scratch / (fault + ".ndjson")
                    bad.write_text(text, encoding="utf-8")
                    invoke(fault, base + ["--testlog-file", str(bad)],
                           lambda r: refused(r) and "log_invalid:" + rule in r["refusal"]["why"],
                           key=KEY, error=(8, 504), fault=rule)
                request = base
                base = request + ["--testlog-file", str(evidence)]
                for step, pin, value in [
                    ("mismatch", "--expected-digest", "0" * 64),
                    ("empty.count", "--measured-denominators", "0"),
                    ("copied.trace", "--trace-digest", final),
                    ("wrong.log", "--log-digest", nopr),
                    ("wrong.input", "--input-digest", final),
                ]:
                    invoke(step, base + [pin, value], refused, key=KEY, error=(7, 614), fault="ReplayMismatch")
                invoke("rejected.unchanged", ["gate", "show", GATE], lambda r:
                       r["anchor"] == before_faults and
                       [item["record_id"] for item in r["data"]["records"]] == [final_id, nopr_id])
                body = base + ["--expected-digest", expected, "--measured-denominators", "2",
                               "--input-digest", nopr, "--input-digest", final,
                               "--log-digest", receipt_log["log_digest"].split(":")[1],
                               "--trace-digest", receipt_log["trace_digest"].split(":")[1]]
                receipt = invoke("registered", body, lambda r:
                    r["data"]["cell_gate_seq"] == 3 and r["data"]["verdict_digest"] == expected,
                    key=KEY)
                record_id = receipt["record_id"]
                registered = anchor
                check = ["gate", "check", "--gate-id", GATE, "--commit", candidate]
                invoke("filtered", check,
                       lambda r: r["data"]["overall_pass"] and r["data"]["satisfied_stages"] == 1)
                invoke("milestone", ["gate", "check", "--milestone", "M0", "--commit", candidate],
                       lambda r: not r["data"]["overall_pass"] and r["data"]["total_stages"] > 1)
            elif epoch == 1:
                invoke("retry", body, lambda r: r["data"]["already_prepared"]
                       and r["data"]["record_id"] == record_id, key=KEY)
                invoke("conflict", body + ["--reason", "different"], refused, key=KEY, error=(6, 560))
                original = invoke("original", ["gate", "show", record_id], lambda r:
                       r["data"]["cas_root"] == receipt["cas_root"] and r["data"]["seq"] == 3
                       and r["data"]["input_digests"] == [nopr, final]
                       and r["data"]["log_digest"] == receipt_log["log_digest"].split(":")[1]
                       and r["data"]["trace_digest"] == receipt_log["trace_digest"].split(":")[1]
                       and r["data"]["verdict_digest"] == expected
                       and r["data"]["measured_denominators"] == 2 and r["data"]["anchor_id"] == cut)
                invoke("unavailable", ["gate", "run", "--from-record", final_id], lambda r:
                       r["data"]["cas_payload_verified"] and r["data"]["witness_decoded"]
                       and not r["data"]["reproduced"] and r["data"]["execution_status"] == "unavailable")
                child("final", "FAIL", 4)
                current = anchor
                invoke("failed.child", check, lambda r:
                       r["data"]["satisfied_stages"] == 0 and not r["data"]["overall_pass"]
                       and r["data"]["delivery_stopped"])
                next_key = KEY[:-1] + "2"
                invoke("changed", base, lambda r: refused(r) and record_id in json.dumps(r["refusal"])
                       and cut in json.dumps(r["refusal"]), key=next_key, error=(8, 515))
                run = ["gate", "run", "--from-record", record_id, "--anchor", cut]
                invoke("substitution", run + ["--stage", "final"], refused, error=(7, 614))
                for field in ["cas_root", "witness_digest"]:
                    invoke("substitution." + field, run + ["--expected-digest", original[field]],
                           refused, error=(7, 614), fault="ReplayMismatch")
                invoke("historical", run + ["--expected-digest", expected], lambda r:
                       r["data"]["reproduced"] and r["data"]["verdict_digest"] == expected
                       and r["data"]["cell_gate_unchanged"] and r["data"]["anchor_id"] == cut)
                invoke("old.cut", ["gate", "show", GATE, "--as-of", registered],
                       lambda r: len(r["data"]["records"]) == 3 and r["anchor"] == registered)
                invoke("unchanged", ["gate", "show", GATE], lambda r:
                       [row["seq"] for row in r["data"]["records"]] == [1, 2, 3, 4]
                       and r["anchor"] == current)
                # The failed admission above must leave next_key available. Two
                # independently valid logs agree on the verdict but have different
                # bytes. Either can win, and only its request may replay.
                fresh_id, fresh = child("final", "PASS", 5)
                invoke("historical.check", check + ["--as-of", registered], lambda r:
                       r["anchor"] == registered and r["data"]["overall_pass"]
                       and r["data"]["stages"][0]["selected_record_id"] == record_id)
                invoke("replacement.pending", check, lambda r:
                       r["data"]["satisfied_stages"] == 0 and any(
                           ex["record_id"] == record_id and ex["reason"] == "upstream_excluded"
                           and "Rerun" in ex["detail"] for ex in r["data"]["stages"][0]["exclusions"]))
                row = invoke("show.replacement", ["gate", "show", fresh_id],
                             lambda r: r["data"]["witness_digest"] == fresh)
                observed["final"] = row["witness_digest"]
                digest = tl.blake3_hex(b"fpline.ka-rb-01.reviews/1\0" + bytes.fromhex(nopr + fresh))
                contenders = []
                for index in range(2):
                    path = scratch / f"order-{index}.ndjson"
                    report = write_reviews(path, cut, candidate, lock, registry, nopr, fresh,
                                           observed, final_first=bool(index))
                    pin = report["log_digest"].split(":")[1]
                    contenders.append((pin, request + ["--testlog-file", str(path),
                                                       "--log-digest", pin, "--expected-digest", digest]))
                if contenders[0][0] == contenders[1][0]:
                    raise RuntimeError("review permutations have the same log digest")

                # Force EISDIR at the post-append table publish. Preserve the stale
                # table for restart so only the ledger can recover this key.
                table = data_dir / "idempotency" / "idempotency.json"
                stale = scratch / "before-append.json"
                table.rename(stale)
                table.mkdir()
                with ThreadPoolExecutor(max_workers=2) as pool:
                    attempts = [pool.submit(client.invoke, ci, words, "gate.register", {}, next_key,
                                            anchor_before=anchor) for _, words in contenders]
                    replies = [attempt.result() for attempt in attempts]
                winner = 0 if replies[0][0] == 9 else 1
                loser = 1 - winner
                receive("publish.interrupted", "gate.register", replies[winner],
                        lambda r: refused(r) and "idempotency persist failed" in r["refusal"]["why"],
                        error=(9, 505), fault="Indeterminate")
                receive("first.writer", "gate.register", replies[loser], refused,
                        error=(6, 560), fault="KeyConflict")
                committed = invoke("one.append", ["gate", "show", GATE], lambda r:
                                   [x["seq"] for x in r["data"]["records"]] == list(range(1, 7))
                                   and r["data"]["records"][-1]["log_digest"] == contenders[winner][0]
                                   and r["data"]["records"][-1]["verdict_digest"] == digest)
            else:
                invoke("recovered.conflict", contenders[loser][1], refused, key=next_key, error=(6, 560))
                recovered = committed["records"][-1]
                invoke("recovered.retry", contenders[winner][1], lambda r:
                       r["data"]["already_prepared"] and r["data"]["record_id"] == recovered["record_id"],
                       key=next_key)
                invoke("recovered.history", ["gate", "show", GATE], lambda r: r["data"]["records"] == committed["records"])
                # Re-measurement satisfies the stage. An earlier hard stop still
                # needs a separate lead decision before delivery can resume.
                invoke("recovered.check", check, lambda r:
                       r["data"]["satisfied_stages"] == 1 and r["data"]["delivery_stopped"]
                       and not r["data"]["overall_pass"]
                       and r["data"]["stages"][0]["selected_record_id"] == recovered["record_id"])
                invoke("recovered.rerun", ["gate", "run", "--from-record", recovered["record_id"],
                                            "--expected-digest", digest], lambda r:
                       r["data"]["reproduced"] and r["data"]["verdict_digest"] == digest
                       and r["data"]["cell_gate_unchanged"])
            km._stop_daemon(proc, abrupt=epoch < 2)
            proc = None
            if epoch == 1:
                table.rename(scratch / "blocked-publish")
                stale.rename(table)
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
