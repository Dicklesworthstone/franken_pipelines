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


def _verified_question(data, row, proof, version):
    """Compare both steps with independent CLI reads and the retained-byte inventory."""
    steps = data["steps"]
    return (
        data["question_id"] == "Q-DATA-02" and data["pinned_anchor"] == row["cut"]
        and data["authority_unchanged"] is True and data["answered_by_expected_refusal"] is False
        and data["next_action"] is None and data["steps_executed"] == len(steps) == 2
        and [s["verb"] for s in steps] == ["survey.provenance.show", "survey.vintage.get"]
        and all(s["class"] == "read" and s["ok"] is True and s["envelope"]["anchor"] == row["cut"] for s in steps)
        and steps[0]["envelope"]["data"] == proof and steps[1]["envelope"]["data"] == version
        and data["source_trace_verified"] is True and data["provenance_verified"] is True
        and data["fact_id"] == row["fact"] and data["fact_digest"] == row["digest"]
        and data["raw_sha256"] == row["sha"] and data["raw_cas_blake3"] == row["root"]
        and data["cell_fil_seq"] == row["admission"] and data["extraction"] == proof["extraction"]
        and data["read_label"] == version["read_label"] == "operational_as_known_at"
        and data["cut_unix_secs"] == version["cut_unix_secs"] == row["decision"]
        and data["publication_time"] == version["publication_time"] == {
            "earliest_unix_seconds": row["published"], "latest_unix_seconds": row["published"]}
        and all(data[k] == proof[k] == version[k] for k in (
            "fact_id", "fact_digest", "filing_id", "issuer_vintage", "raw_sha256", "raw_cas_blake3",
            "cell_fil_seq", "cell_src_seq", "admission_cas_blake3", "fact_cas_blake3", "availability_witness_cas_blake3"))
        and all("raw_token" not in entry and "value" not in entry for entry in (data, proof, version))
    )


def _no_partial_trace(data, anchor, code):
    steps = data["steps"]
    return (
        data["pinned_anchor"] == anchor and data["authority_unchanged"] is True
        and data["answered_by_expected_refusal"] is (code in (246, 208))
        and data["steps_executed"] == len(steps) == 1 and steps[0]["ok"] is False
        and steps[0]["verb"] == ("survey.provenance.show" if code == 246 else "survey.vintage.get")
        and steps[0]["envelope"]["anchor"] == anchor
        and steps[0]["envelope"]["refusal"]["code"] == f"FPLINE-REF-{code}"
        and not set(data).intersection({
            "raw_token", "raw_sha256", "issuer_vintage", "fact_id", "extraction", "fact_digest",
            "raw_cas_blake3", "value", "filing_id", "publication_time", "cell_fil_seq", "cell_src_seq",
            "fact_cas_blake3", "admission_cas_blake3", "availability_witness_cas_blake3"})
        and steps[0]["envelope"]["data"] == {"untrusted": []}
    )


def _filing_diff(data, start, end, expected_rows, *, seen=None, complete=True):
    """Check ordered logical admissions against the independent re-extraction inventory."""
    seen = len(expected_rows) if seen is None else seen
    entries = data["entries"]
    if not (
        data["from_anchor"] == data["from_cut"]["anchor_id"] == start
        and data["to_anchor"] == data["to_cut"]["anchor_id"] == end
        and data["delta_count"] == len(entries) == len(expected_rows)
        and data["seen_delta_count"] == seen
        and data["counts"] == ({"filing.admitted": seen} if seen else {})
        and data["complete"] is complete
        and (data["next_cursor"] is None if complete else
             isinstance(data["next_cursor"], str) and bool(data["next_cursor"]))
        and len({e["record_ref"] for e in entries}) == len(entries)
    ):
        return False
    for entry, source in zip(entries, expected_rows):
        if not (
            set(entry) == {"record_type", "record_ref", "context", "subject", "kind", "issuer_vintage"}
            and entry["record_type"] == "delta" and entry["context"] == "CELL-FIL"
            and entry["kind"] == "filing.admitted" and entry["subject"] == source["fact"]
            and entry["issuer_vintage"] == source["issuer"]
            and len(entry["record_ref"]) == 64 and all(c in "0123456789abcdef" for c in entry["record_ref"])
        ):
            return False
    return True


def _filing_changes(data, start, end, rows, direct):
    """The exact admitted facts plus their authorized capture and respondent."""
    steps = data["steps"]
    if not (
        data["question_id"] == "Q-DATA-03" and data["pinned_anchor"] == end
        and data["authority_unchanged"] is True and data["answered_by_expected_refusal"] is False
        and data["next_action"] is None and data["steps_executed"] == len(steps) == 1
        and steps[0]["verb"] == "anchor.diff" and steps[0]["class"] == "read"
        and steps[0]["ok"] is True and steps[0]["envelope"]["anchor"] == end
        and _filing_diff(direct, start, end, rows)
    ):
        return False
    enriched = [
        dict(entry, company_id="C001060", source_key="fixture.one", raw_sha256=row["sha"])
        for entry, row in zip(direct["entries"], rows)
    ]
    return steps[0]["envelope"]["data"] == dict(direct, entries=enriched)


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl099-", dir="/tmp"))
    binaries = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True))
                for k in ("fpline", "fplined")}
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in binaries.items()}
    pins.update(stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                registry=tl.blake3_file(str(ROOT / "registries/gates.toml")))
    pins["question_registry"] = tl.blake3_file(str(ROOT / "registries/questions.toml"))
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    inventory = os.environ.get("FPLINE_TEST_INVENTORY")
    pins["fixtures"] = tl.blake3_file(inventory or __file__)
    inputs = {"manifest": pins["fixtures"]}
    log = tl.TestlogWriter(
        bead="BD-099", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
        start_inputs=pins, git_label=label, replay_argv=["bash", "tests/e2e/gate_data_02.sh"])
    proc = anchor = None

    def emit(step, ok, execution=None, elapsed=0, refusal=None, evidence=None):
        question = step.startswith(("question.", "restart.question", "vintage."))
        source = "spec:BD-048" if question else ("spec:BD-099" if refusal else "fixture:" + pins["fixtures"])
        diff = step.startswith("diff.")
        if diff:
            source = "spec:BD-027"
        log.emit(step=step, gate=None if question or diff else GATE, stage=None, inputs={**inputs, **(evidence or {})},
                 expected={"t": "bool", "v": True, "src": source},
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

    def question(row, cut, when=None):
        words = ["question", "run", "Q-DATA-02", "--fact-id", row["fact"], "--as-of", cut]
        if when is not None:
            words.extend(["--cut-unix-secs", str(when)])
        return words

    answers = {}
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
            first, amended = rows
            first["issuer"] = {"kind": "originally_filed", "revision": None}
            amended["issuer"] = {"kind": "amended", "revision": 1}
            a, b, c = first["before"], first["cut"], amended["cut"]
            def changes(subject, start=a, end=c):
                return ["question", "run", "Q-DATA-03", "--subject", subject, "--from", start, "--to", end]

            def diff(start, end, limit=100):
                return ["anchor", "diff", "--from", start, "--to", end, "--kind", "filing.admitted",
                        "--limit", str(limit)]
            current = ["gate", "run", GATE, "--cut", rows[-1]["cut"]]
            if epoch:
                invoke("diff.restart", diff(a, c), lambda d: d == whole and _filing_diff(d, a, c, rows))
                invoke("restart.question.changes", changes("fixture.one"),
                       lambda d: d == by_source and _filing_changes(d, a, c, rows, whole))
                invoke("restart.trace", current + ["--expected-digest", full["trace_digest"]],
                       lambda d: d == full)
                for row in rows:
                    invoke("restart.question", question(row, row["cut"], row["decision"]),
                           lambda d: d == answers[row["fact"]])
            else:
                original = invoke("diff.original", diff(a, b), lambda d: _filing_diff(d, a, b, [first]))
                revision = invoke("diff.amendment", diff(b, c), lambda d: _filing_diff(d, b, c, [amended]))
                whole = invoke("diff.full", diff(a, c), lambda d: _filing_diff(d, a, c, rows)
                               and d["entries"] == original["entries"] + revision["entries"])
                identity = invoke("diff.identity", diff(b, b), lambda d: _filing_diff(d, b, b, []))
                by_source = invoke("question.changes.source", changes("fixture.one"),
                                   lambda d: _filing_changes(d, a, c, rows, whole))
                invoke("question.changes.cid", changes("C001060", b),
                       lambda d: _filing_changes(d, b, c, [amended], revision))
                invoke("question.changes.original", changes("C001060", a, b),
                       lambda d: _filing_changes(d, a, b, [first], original))
                invoke("question.changes.identity", changes("fixture.one", b, b),
                       lambda d: _filing_changes(d, b, b, [], identity))
                empty = dict(whole, counts={}, entries=[], delta_count=0, seen_delta_count=0)
                invoke("question.changes.unrelated", changes("fixture.other"),
                       lambda d: _filing_changes(d, a, c, [], empty))
                page = invoke("diff.page", diff(a, c, 1), lambda d: _filing_diff(d, a, c, [first], complete=False)
                              and d["entries"] == original["entries"])
                resume = diff(a, c, 7) + ["--cursor", page["next_cursor"]]
                invoke("diff.bad_filter", resume + ["--subject", first["fact"]],
                       lambda d: not set(d).intersection({"entries", "counts", "next_cursor"}), expected=(7, 305))
                invoke("diff.page", resume, lambda d: _filing_diff(d, a, c, [amended], seen=2)
                       and d["entries"] == revision["entries"])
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
                    version = invoke("vintage.retained", [
                        "survey", "vintage", "get", "--fact-id", row["fact"], "--anchor", row["cut"],
                        "--cut-unix-secs", str(row["decision"])],
                        lambda d: d["input_basis"] == "retained_filing" and d["issuer_vintage"] == row["issuer"]
                        and d["fact_digest"] == row["digest"] and d["cell_fil_seq"] == row["admission"],
                        evidence=evidence)
                    answers[row["fact"]] = invoke("question.trace", question(row, row["cut"], row["decision"]),
                        lambda d: _verified_question(d, row, proof, version), evidence=evidence)
                invoke("question.exact", question(first, amended["cut"]),
                       lambda d: d["read_label"] == "exact_admission" and d["cut_unix_secs"] is None
                       and d["fact_id"] == first["fact"] and d["issuer_vintage"]["kind"] == "originally_filed")
                invoke("question.before_admission", question(amended, first["cut"]),
                       lambda d: _no_partial_trace(d, first["cut"], 246))
                invoke("question.before_availability", question(amended, amended["cut"], first["decision"]),
                       lambda d: _no_partial_trace(d, amended["cut"], 208))
                invoke("question.superseded", question(first, amended["cut"], amended["decision"]),
                       lambda d: _no_partial_trace(d, amended["cut"], 207), expected=(3, 207))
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
