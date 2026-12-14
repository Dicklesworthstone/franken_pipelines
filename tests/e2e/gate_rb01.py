"""Exercise the real CLI and CELL-GATE on a controlled shadow capture.
The CI child statuses below test aggregation, not official filings or lab results.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

import keys_m0_matrix as km
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
GATE = "GATE-RB-01"
SLOTS = [
    ("GATE-RB-01/spine.provenance", "GATE-DATA-02", "M0", "BD-099"),
    ("GATE-RB-01/spine.replay", "GATE-STORE-01", "k", "BD-100"),
    ("KA-RB-01/nopr", "KA-RB-01", "nopr", "BD-076"),
    ("KA-RB-01/final", "KA-RB-01", "final", "BD-076"),
    ("KA-RB-02/M0/multiplier", "KA-RB-02", "M0/multiplier", "BD-078"),
    ("KA-RB-02/M0/movement", "KA-RB-02", "M0/movement", "BD-079"),
    ("KA-RB-03", "KA-RB-03", "M0", "BD-080"),
    ("KA-RB-04", "KA-RB-04", "M0", "BD-083"),
    ("GATE-RB-04", "GATE-RB-04", "M0", "BD-082"),
    ("KA-RB-01R", "KA-RB-01R", "M0", "BD-077"),
    ("KA-RB-GAS/replay", "KA-RB-GAS", "replay", "BD-086"),
]


def gate_key(gate, generation):
    return f"fpline1:{km.WORLD}:gate:{gate}:M0:NT:g{generation}"


def witness(data):
    raw = f"gtr:{data['record_id']}:{data['cell_gate_seq']}:{data['cas_root']}".encode()
    return tl.blake3_hex(raw)


def refused(reply):
    return bool(reply["refusal"]["title"]) and not (reply.get("data") or {}).get("record_id")


def verified_log(data, receipt):
    # Independently decode the embedded bytes and check both Rust hashes
    # against the Python implementation, including its volatile field rules.
    raw = data["testlog"].encode()
    log_digest, trace_digest = tl.validate_log_bytes(
        raw, expected_bead="BD-236", expected_bin_digests={}, cas_crash_pack=True)
    rows = [json.loads(line) for line in raw.splitlines()]
    if (data["log_error"] is not None or data["log_evidence"] != "ratebase_testlog"
            or log_digest != "blake3:" + data["log_digest"]
            or trace_digest != "blake3:" + data["trace_digest"]
            or len(rows) != 11 or rows[-1]["verdict"] != receipt["outcome"]):
        return False
    for row, selected in zip(rows[1:-1], receipt["ratebase"]["blocking_stages"]):
        ident = selected["selected_record_digest"]
        if (row["gate"] != selected["child_gate"]
                or row["inputs"]["threshold"] != "blake3:" + selected["threshold_row_digest"]
                or row["inputs"].get("witness") != ("blake3:" + ident if ident else None)
                or row["verdict"] != (selected["outcome"] or "NOT-RUN")):
            return False
    if receipt["outcome"] == "FAIL":
        pack = data["ratebase_crash_pack"]
        return (rows[-1]["crash_pack"] == tl.blake3_bytes(pack.encode())
                and json.loads(pack)["run_id"] == rows[-1]["run_id"]
                and json.loads(pack)["record_id"] == receipt["record_id"])
    return rows[-1]["crash_pack"] is None and "ratebase_crash_pack" not in data


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl236-", dir="/tmp"))
    store = scratch / "node"
    if seed := os.environ.get("FPLINE_TEST_CAPTURE_DIR"):
        shutil.copytree(seed, store)
    else:
        store.mkdir()
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True))
            for k in ("fpline", "fplined")}
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in bins.items()}
    lock = tl.blake3_file(str(ROOT / "franken-stack.lock"))
    registry = tl.blake3_file(str(ROOT / "registries/gates.toml"))
    label, revision = tl.commit_digest(str(ROOT), [*pins.values(), lock, registry])
    candidate = revision.split(":")[1]
    fixture = tl.blake3_file(__file__)
    inputs = {"fixtures": fixture, "commit": revision}
    if seed:
        inputs.update(source="blake3:" + os.environ["FPLINE_TEST_CAPTURE_DIGEST"],
                      source_root="blake3:" + os.environ["FPLINE_TEST_CAPTURE_ROOT"])
    log = tl.TestlogWriter(
        bead="BD-236", repo_root=str(ROOT), script_path=__file__, build_profile="m0", git_label=label,
        start_inputs={**pins, **inputs, "stack_lock": lock, "registry": registry, "mutation_library": fixture},
        replay_argv=["bash", "tests/e2e/gate_rb01.sh"],
    )
    proc = anchor = None
    selected = {}
    history = {}

    def emit(step, ok, ms=0, execution=None, refusal=None, gate=GATE, stage=None,
             fault=None, decision="accepted"):
        log.emit(step=step, gate=gate, stage=stage, inputs=inputs,
                 expected={"t": "bool", "v": True, "src": "gate_row:" + gate},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refusal else decision, reason=None if ok else step + " failed",
                 refusal=refusal, fault={"class": step, "library": fixture, "trial": 0,
                                         "control": fault if ok else "missed"} if fault else None,
                 exec_rec=execution, elapsed_ms=ms)

    def invoke(step, words, verify, *, key=None, error=None, credential=None, **details):
        nonlocal anchor
        verb = ".".join(words[:2])
        rc, reply, _, execution, ms = client.invoke(
            credential or (ci if key else op), words, verb, {}, key, anchor_before=anchor)
        refusal = reply.get("refusal")
        code = refusal["code"] if refusal else None
        want = (error[0], "refusal", "FPLINE-REF-" + str(error[1])) if error else (0, "result", None)
        ok = (rc, reply.get("event"), code) == want and reply.get("verb") == verb
        try:
            ok = ok and verify(reply)
        except (AssertionError, KeyError, TypeError, IndexError, ValueError):
            ok = False
        emit(step, ok, ms, execution, {"code": code, "title": refusal["title"]} if refusal else None,
             **details)
        if not ok:
            raise RuntimeError(step)
        if not error:
            anchor = reply["anchor"]
        return reply.get("data", {})

    def child(index, step, generation, outcome="PASS", *, content=None, at=None, stage=None, fault=None):
        slot, gate, registered, _ = SLOTS[index]
        stage = stage or registered
        words = ["gate", "register", "--gate-id", gate, "--stage", stage, "--commit", candidate,
                 "--subject", "M0", "--anchor", at or cut, "--outcome", outcome,
                 "--input-digest", content or source]
        data = invoke(step, words, lambda r: r["data"]["outcome"] == outcome
                      and r["data"]["stage"] == stage and r["data"]["record_id"].startswith("gtr_"),
                      key=gate_key(gate, generation), gate=gate,
                      stage=stage.split("/")[-1] if gate == "KA-RB-02" else None, fault=fault)
        if at is None and content is None and stage == registered:
            selected[slot] = (data["record_id"], witness(data), outcome)
            inputs["child:" + slot] = "blake3:" + witness(data)
        return data

    def preview(step, disposition, *, at=None, extra=lambda d: True):
        def verify(reply):
            data = reply["data"]
            rows = data["blocking_stages"] + data["report_stages"]
            if not (data["disposition"] == disposition and data["cell_gate_unchanged"]
                    and data["acceptance_permitted"] == (disposition == "PASS")
                    and bool(data["stop_request"]) == (disposition == "FAIL")
                    and data["anchor_id"] == (at or cut) and data["commit"] == candidate
                    and len(data["blocking_stages"]) == 9 and len(data["report_stages"]) == 2
                    and len({r["threshold_row_digest"] for r in rows}) == 11):
                return False
            for i, (row, (slot, gate, stage, producer)) in enumerate(zip(rows, SLOTS)):
                if ((row["stage_key"], row["child_gate"], row["child_stage"], row["producer"])
                        != (slot, gate, stage, producer) or row["class"] != ("pass" if i < 9 else "record")
                        or row["subject"] != "M0" or row["threshold_row"] != "gate_row:" + gate):
                    return False
                expected = None if at else selected.get(slot)
                actual = (row["selected_record_id"], row["selected_record_digest"], row["outcome"])
                if actual != (expected or (None, None, None)) or bool(row["missing_reason"]) == bool(expected):
                    return False
            return extra(data)

        return invoke(step, ["gate", "run", "GATE-RB-KA", "--cut", at or cut,
                             "--commit", candidate], verify)

    def registration(result):
        words = ["gate", "register", "--gate-id", GATE, "--anchor", result["anchor_id"],
                 "--commit", candidate, "--outcome", result["disposition"],
                 "--expected-digest", result["verdict_digest"]]
        if result["disposition"] == "NOT-RUN":
            words += ["--reason", "incomplete"]
        return words

    def register(step, result, generation, name, *, retry=None):
        words = registration(result)
        key = gate_key(GATE, generation)

        def verify(reply):
            data = reply["data"]
            if not (data["verdict_digest"] == result["verdict_digest"]
                    and data["outcome"] == result["disposition"] and not data["already_prepared"]
                    and all(result[k] == v for k, v in data["ratebase"].items())
                    and data["composite"] and data["children"] == [
                        r["selected_record_id"] for r in result["blocking_stages"] if r["eligible"]]
                    and data["ratebase"]["blocking_stages"] == result["blocking_stages"]
                    and data["ratebase"]["report_stages"] == result["report_stages"]):
                return False
            if result["disposition"] == "FAIL":
                return (data["ob_m0_stop_open"] and data["delivery_stopped"]
                        and data["stop_request"]["record_id"] == data["record_id"]
                        and data["stop_request"]["failing_children"] == [selected["GATE-RB-04"][0]]
                        and data["ka_rb_01_fix_cycle"] == 0
                        and any(a["reason_code"] == "OB-M0-STOP" and a["disposition"] == "await_outcome"
                                for a in reply["next_actions"]))
            return not data.get("stop_request") and (generation != 1 or not data["delivery_stopped"])

        stored = invoke(step, words, verify, key=key)
        history[name] = (stored, result["anchor_id"], dict(inputs))
        if retry:
            invoke(retry, words, lambda r: r["data"]["already_prepared"]
                   and r["data"]["record_id"] == stored["record_id"]
                   and json.loads(r["data"]["outcome_json"]).get("stop_request") == stored.get("stop_request"),
                   key=key, decision="already_prepared")
        return stored

    try:
        for epoch in range(2):
            sock, op, owner, ci = (scratch / (str(epoch) + s) for s in ("sock", "op", "owner", "ci"))
            proc = km._start_daemon(bins["fplined"], store, sock, op, owner, ci)
            client = km.Client(sock, bins["fpline"], pins["bin:fpline"])
            anchor = None
            if not epoch:
                show = ["gate", "show", GATE]
                invoke("empty", show, lambda r: r["anchor"].startswith("anc_")
                       and not r["data"]["records"] and len(r["data"]["child_stages"]) == 11)
                source = os.environ["FPLINE_TEST_CAPTURE_DIGEST"]
                cut = anchor
                inputs["cut"] = tl.blake3_bytes(cut.encode())
                empty = preview("incomplete", "NOT-RUN")
                invoke("unauthorized", registration(empty), refused,
                       key=gate_key(GATE, 1), error=(7, 306), credential=op)
                first = register("missing.register", empty, 1, "incomplete", retry="missing.retry")
                invoke("missing.conflict", registration(empty)[:-1] + ["unfinished"], refused,
                       key=gate_key(GATE, 1), error=(6, 560))
                invoke("missing.show", ["gate", "show", first["record_id"]], lambda r:
                       r["data"]["measured_denominators"] == 0 and not r["data"]["input_digests"]
                       and r["data"]["reason"] == "incomplete" and r["data"]["log_error"] is None)
                other_cut = anchor
                child(8, "missed.control", 1, "FAIL", fault="missed")
                failed = preview("partial.failure", "FAIL", extra=lambda d:
                                 d["stop_request"]["failing_stages"] == ["GATE-RB-04"]
                                 and sum(not s["eligible"] for s in d["blocking_stages"]) == 8)
                register("stop.register", failed, 2, "failure", retry="stop.retry")
                child(8, "correction", 2)
                child(0, "foreign.input", 1, content=tl.blake3_hex(b"outside the capture ledger"))
                preview("unadmitted", "NOT-RUN", extra=lambda d:
                        d["blocking_stages"][0]["missing_reason"] == "input_not_m0_ingested")
                for i, gen in [(0, 2), (1, 1), (2, 1), (3, 2), (4, 1), (6, 1), (7, 1)]:
                    child(i, f"blocking.{i}", gen)
                child(5, "wrong.cut", 2, at=other_cut)
                child(5, "sibling", 3, stage="M2/ceiling-audit")
                preview("movement.missing", "NOT-RUN", extra=lambda d:
                        d["blocking_stages"][5]["missing_reason"] == "cut_mismatch")
                child(5, "movement", 4)
                complete = preview("complete", "PASS", extra=lambda d:
                                   not d["bd_107_report_attendance_met"]
                                   and all(s["missing_reason"] for s in d["report_stages"]))
                invoke("forged", registration(complete)[:-1] + [tl.blake3_hex(b"forged verdict")],
                       refused, key=gate_key(GATE, 3), error=(7, 614))
                passed = register("complete.register", complete, 3, "complete")
                invoke("check", ["gate", "check", "--gate-id", GATE, "--commit", candidate], lambda r:
                       r["data"]["satisfied_stages"] == 1 and r["data"]["delivery_stopped"]
                       and not r["data"]["overall_pass"]
                       and r["data"]["stages"][0]["selected_record_id"] == passed["record_id"])
                child(9, "lineage", 1, "FAIL")
                child(10, "gas", 1)
                reports = preview("reports", "PASS", extra=lambda d:
                                  d["bd_107_report_attendance_met"] and not d["independent_lineage_claim_allowed"]
                                  and d["staff_comparable_gas_claim_allowed"])
                invoke("reports.preserved", ["gate", "check", "--gate-id", GATE, "--commit", candidate],
                       lambda r: r["data"]["satisfied_stages"] == 1
                       and r["data"]["stages"][0]["selected_record_id"] == passed["record_id"])
                attended = register("reports.register", reports, 4, "attended")
                invoke("denominators", ["gate", "show", attended["record_id"]], lambda r:
                       r["data"]["measured_denominators"] == 9
                       and r["data"]["input_digests"] == [selected[s][1] for s, *_ in SLOTS])
                invoke("invalidate", ["open", "resolve", "--open-id", "OPEN-001",
                       "--decision", "Repeat both workpaper reviews", "--evidence", source,
                       "--gates-rerun", "KA-RB-01"], lambda r: r["data"]["odr_id"].startswith("odr_"),
                       key=f"fpline1:{km.WORLD}:odr:m0:OPEN-001:NT:g0", credential=owner)
                invoke("stale", registration(reports), refused, key=gate_key(GATE, 5), error=(6, 561))
                for slot in ("KA-RB-01/nopr", "KA-RB-01/final"):
                    selected.pop(slot)
                    inputs.pop("child:" + slot)
                rerun = preview("rerun.required", "NOT-RUN", extra=lambda d: all(
                    s["missing_reason"] == "invalidated_or_withdrawn" for s in d["blocking_stages"][2:4]))
                register("rerun.register", rerun, 5, "invalidated")
                inputs = {k: v for k, v in inputs.items() if not k.startswith("child:")}
                inputs["cut"] = tl.blake3_bytes(anchor.encode())
                changed = preview("changed.cut", "NOT-RUN", at=anchor)
                register("changed.register", changed, 6, "changed")
                latest = anchor
                archive = invoke("history", show, lambda r:
                                 [s["record_id"] for s in r["data"]["records"]] ==
                                 [s["record_id"] for s, _, _ in history.values()])
            else:
                invoke("restart.history", show, lambda r: r["data"]["records"] == archive["records"])
                for name, (receipt, original, original_inputs) in history.items():
                    inputs = original_inputs
                    invoke("retained." + name, ["gate", "show", receipt["record_id"]],
                           lambda r: verified_log(r["data"], receipt))
                    invoke("restart." + name, ["gate", "run", "--from-record", receipt["record_id"],
                           "--anchor", original, "--expected-digest", receipt["verdict_digest"]], lambda r:
                           r["data"]["reproduced"] and r["data"]["cell_gate_unchanged"]
                           and r["data"]["anchor_id"] == original
                           and r["data"]["cas_root"] == receipt["cas_root"]
                           and r["data"]["ratebase"] == receipt["ratebase"]
                           and r["data"]["verdict_digest"] == receipt["verdict_digest"])
                invoke("restart.substitution", ["gate", "run", "--from-record", first["record_id"],
                       "--anchor", latest], refused, error=(7, 614))
                invoke("restart.verify", ["replay", "verify", "--anchor", latest], lambda r:
                       r["data"]["verified"] and r["data"]["anchor_id"] == latest
                       and r["data"]["cas_objects_verified"] >= len(history))
            km._stop_daemon(proc, abrupt=not epoch)
            proc = None
    except (OSError, RuntimeError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        if not log.step_fail:
            emit(("launch." if proc is None else "invoke.") + type(error).__name__.lower(), False)
    finally:
        km._stop_daemon(proc)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
