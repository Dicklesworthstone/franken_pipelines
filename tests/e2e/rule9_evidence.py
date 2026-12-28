"""Rule 9 candidate intake. No registration, ledger writes or producer commands from log data."""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
import time

import testlog_v1 as tl

EARLY_BEADS = ("BD-010", "BD-021", "BD-030", "BD-031", "BD-039", "BD-040")
GATES = {
    "BD-010": ("GATE-SCOPE-01",),
    "BD-021": ("GATE-UNITS-01", "GATE-DET-01"),
    "BD-030": ("GATE-CORE-10",),
    "BD-031": ("GATE-TRENCH-LAB-01",),
    "BD-039": ("GATE-CORE-16", "GATE-COUP-02"),
    "BD-040": ("GATE-CORE-01",),
}
MAX_LOG = 32 * 1024 * 1024
# CanonicalGates.build_stage_catalogue uses the milestone for unstaged gates.
NAMED_STAGES = {"GATE-SCOPE-01": "M0/profiles", "GATE-COUP-02": "M0/live-dependency"}
VERIFIED_TESTLOGS = {"review_testlog", "ratebase_testlog"}
CLOSE_PIN = re.compile(r"\b(?:test[-_ ]?log(?:[-_ ]digest)?|log_digest)\b[\s:=\x60]*(?:blake3:)?([0-9a-f]{64})\b", re.I)


def sweep_closure(rows):
    """Follow only blocking edges. Ambiguous close notes need review, never an implicit PASS."""
    graph = {}
    for row in rows:
        if row["id"] in graph:
            raise ValueError("duplicate issue in Rule 9 graph")
        graph[row["id"]] = row
    roots = [key for key, row in graph.items() if row.get("external_ref") == "BD-276"]
    if len(roots) != 1:
        raise ValueError("expected one BD-276 graph root")
    seen, active, sweep, unresolved, pending = set(), set(), {}, [], []
    producers = set()

    def visit(key):
        if key in active or key not in graph:
            raise ValueError("cyclic or incomplete Rule 9 dependencies")
        if key in seen:
            return
        active.add(key)
        row = graph[key]
        for edge in row.get("dependencies", []):
            if edge["type"] == "blocks":
                visit(edge["depends_on_id"])
        active.remove(key)
        seen.add(key)
        if key == roots[0]:
            return
        bead = row["external_ref"]
        if not tl.BEAD_RE.fullmatch(bead) or bead in producers or bead == "BD-276":
            raise ValueError("invalid or duplicate upstream bead reference")
        producers.add(bead)
        if row["status"] != "closed":
            pending.append(bead)
        else:
            reason = row.get("close_reason") or ""
            pins = set(CLOSE_PIN.findall(reason))
            if len(pins) == 1:
                sweep[bead] = "blake3:" + pins.pop().lower()
            elif pins or not re.search(r"\bgtr_[A-Za-z0-9_-]+", reason):
                unresolved.append(bead)

    visit(roots[0])
    return {"upstream": len(seen) - 1, "sweep": dict(sorted(sweep.items())),
            "absent": sorted((set(EARLY_BEADS) | {"BD-042", "BD-097"}) - producers),
            "unresolved": sorted(unresolved), "pending": sorted(pending)}


def protect_inputs(destination, graph, directory, producers):
    dest = destination.resolve()
    if dest == graph.resolve() or any(
            dest == (directory / folder / f"{bead}.ndjson").resolve()
            for folder in ("", "rerun", "repeat") for bead in producers):
        raise ValueError("qualification output would overwrite candidate evidence")


def snapshot(path: Path):
    if path.is_symlink():
        raise ValueError("Rule 9 log cannot be a symlink")
    if not path.exists():
        return None
    if not path.is_file() or path.stat().st_size > MAX_LOG:
        raise ValueError("Rule 9 requires a bounded regular log")
    with path.open("rb") as stream:
        raw = stream.read(MAX_LOG + 1)
    if len(raw) > MAX_LOG:
        raise ValueError("oversized Rule 9 log")
    return raw


def probe_execution(args, digest, env, exit_code):
    return {
        "bin": "testlog", "bin_digest": digest, "argv": ["testlog", *args],
        "env": {key: env[key] for key in ("FPLINE_BD276_SOURCE", "LANG", "TZ")},
        "exit": exit_code, "signal": None, "outcome": "exit_no_envelope",
        "envelope_digest": None, "envelope_event": None, "anchor_before": None, "anchor_after": None, "certs": [],
    }


def probe(binary, digest, raw, source, *, store_manifest=False):
    target = "bd276_store_manifest" if store_manifest else "bd276_rust_validator_probe"
    marker = b"FPLINE_BD276_MANIFEST:" if store_manifest else b"FPLINE_BD276_VALIDATE:"
    args = ["--exact", target, "--ignored", "--nocapture"]
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "TZ": "UTC", "LANG": "C.UTF-8",
           "FPLINE_BD276_CAS": os.environ["FPLINE_BD276_CAS"], "FPLINE_BD276_SOURCE": source}
    if os.environ.get("FPLINE_BD276_ORACLES"):
        env["FPLINE_BD276_ORACLES"] = os.environ["FPLINE_BD276_ORACLES"]
    t0 = time.monotonic_ns()
    proc = subprocess.run([binary, *args], input=raw, capture_output=True, env=env, timeout=90, check=False)
    elapsed = (time.monotonic_ns() - t0) / 1_000_000
    # On a worker that runs tests on one thread, libtest prints `test <target> ... ` and then the probe's first line on
    # the same line, so the marker is not always at the start (as 4c0f366f found in eight other drivers).
    reports = [json.loads(line.split(marker, 1)[1]) for line in proc.stdout.splitlines() if marker in line]
    if len(reports) != 1 or proc.returncode not in (0, 8):
        raise RuntimeError(f"{target} exited {proc.returncode} with {len(reports)} reports")
    report = reports[0]
    if store_manifest:
        if proc.returncode or report["digest"] != tl.blake3_bytes(raw):
            raise RuntimeError("qualification manifest storage mismatch")
    else:
        valid = proc.returncode == 0
        if (report["exit_code"] != proc.returncode or report["valid"] is not valid
                or bool(report["failures"]) == valid or report["log_digest"] != tl.blake3_bytes(raw)
                or not tl.BLAKE3_RE.fullmatch(report["report_digest"])):
            raise RuntimeError("inconsistent testlog validator report")
        for failure in report["failures"]:
            if not re.fullmatch(r"V-(?:0[1-9]|1[0-9]|2[0-2])", failure["rule"]):
                raise RuntimeError("unexpected validator rule")
        if not valid:
            report["log_invalid"] = "log_invalid:" + report["failures"][0]["rule"]
    if not tl.BLAKE3_RE.fullmatch(report["cas_root"]):
        raise RuntimeError("missing CAS root")
    execution = probe_execution(args, digest, env, proc.returncode)
    return proc.returncode, report, execution, elapsed


def inspect_source(raw, bead, report, commit, stack, fixtures, close_pin=None):
    """A sound stream can still be a failed test, another producer, or another cut."""
    if not report["valid"]:
        return "invalid_log"
    lines = tl.ndjson_lines(raw)
    start, end = json.loads(lines[0]), json.loads(lines[-1])
    if report["log_digest"] in fixtures or start["bead"] != bead:
        return "wrong_cut"
    if close_pin and close_pin not in (report["log_digest"], report["cas_root"]):
        return "missing_provenance"
    if end["verdict"] != "PASS":
        return "not_pass"
    inputs = start["inputs"]
    if inputs.get("commit") != commit or inputs.get("stack_lock") != stack:
        return "wrong_cut"
    pins = {key[4:]: value for key, value in inputs.items() if key.startswith("bin:")}
    try:
        pair = tl.validate_log_bytes(raw, expected_bead=bead, expected_bin_digests=pins)
    except (AssertionError, ValueError, KeyError, TypeError):
        return "invalid_log"
    if pair != (report["log_digest"], report["trace_digest"]):
        return "invalid_log"
    return None


def comparable(original, replacement):
    """Keep the fixture inputs and every recorded seed across a changed commit."""
    def pins(raw):
        rows = [json.loads(line) for line in tl.ndjson_lines(raw)]
        base = rows[0]["inputs"]
        return (rows[0]["bead"], base["fixtures"], base.get("mutation_library"),
                [(row["step"], row["seed"]) for row in rows[1:-1]])
    try:
        return pins(original) == pins(replacement)
    except (AssertionError, ValueError, KeyError, TypeError, IndexError):
        return False


def selected_citations(check, records, gate, candidate, report):
    """Join the actual gate.check selection to gate.show on its immutable record ID."""
    if (check.get("commit") != candidate or check.get("milestone") != "M0"
            or check.get("build_profile") != "m0" or check.get("delivery_stopped") is not False):
        return []
    stages = [r for r in check["stages"] if r["gate_id"] == gate]
    if len(stages) != 1 or stages[0]["stage"] != NAMED_STAGES.get(gate, "M0"):
        return []
    selected = []
    for stage in stages:
        rid = stage["selected_record_id"]
        matches = [r for r in records if r["record_id"] == rid]
        if stage["satisfied"] is not True or stage["missing_reason"] is not None or len(matches) != 1:
            return []
        row = matches[0]
        if not (isinstance(rid, str) and re.fullmatch(r"gtr_[A-Za-z0-9_-]+", rid)
                and row["gate_id"] == gate and row["stage"] == stage["stage"]
                and row["scope"] == "m0" and row["subject"] == f"subject:{gate}/{stage['stage']}"
                and row["commit"] == candidate and row["build_profile"] == "m0"
                and row["outcome"] == "PASS" and type(row["measured_denominators"]) is int
                and row["measured_denominators"] > 0 and row["log_error"] is None
                and row["log_evidence"] in VERIFIED_TESTLOGS
                and "blake3:" + row["log_digest"] == report["cas_root"]
                and "blake3:" + row["trace_digest"] == report["trace_digest"]):
            return []
        selected.append(rid)
    return selected


def rehearsal_citation(records, candidate, report, subject):
    """A dedicated candidate subject is independent of the M1 persistence stage."""
    if not subject or subject in ("*", "M0", "M1", "subject:GATE-TRENCH-LAB-01/M1"):
        return []
    matches = [row for row in records if row["gate_id"] == "GATE-TRENCH-LAB-01"
               and row["commit"] == candidate and row["subject"] == subject
               and row["stage"] == "M0" and row["scope"] == "m0" and row["build_profile"] == "m0"]
    if not matches:
        return []
    latest = max(row["seq"] for row in matches)
    current = [row for row in matches if row["seq"] == latest]
    if len(current) != 1:
        return []
    row = current[0]
    if (row["outcome"] != "PASS" or type(row["measured_denominators"]) is not int
            or row["measured_denominators"] < 1000
            or row["log_error"] is not None or row["log_evidence"] not in VERIFIED_TESTLOGS
            or "blake3:" + row["log_digest"] != report["cas_root"]
            or "blake3:" + row["trace_digest"] != report["trace_digest"]
            or not re.fullmatch(r"gtr_[A-Za-z0-9_-]+", row["record_id"])):
        return []
    return [row["record_id"]]


def covered_runner(root, start):
    import tomllib

    with (root / "docs/delivery/roster.toml").open("rb") as src:
        roster = tomllib.load(src)
    try:
        values = start["observed"]["v"]["runner"]["v"]
        who, family, odr = (values[key]["v"] for key in ("operator", "model_family", "odr"))
    except (KeyError, TypeError):
        return False
    return any(r["covered"] and r["operator"] == who and r["model_family"] == family
               and r.get("owner_decision_ref") == odr and "test" in r["assigned_scope"]
               for r in roster["runner"]) and any(
        d["decision_id"] == odr and d["question"] == "b" and who in d["covered_operators"]
        and family in d["covered_model_families"] and "test" in d["covered_scope"] for d in roster["decision"]
    )


def run_candidate(root, out_log, binary, seal):
    """Read producer artifacts, never the shape directory, and query a single ledger cut."""
    directory = Path(os.environ["FPLINE_RULE9_LOG_DIR"])
    if not os.environ["FPLINE_RULE9_LOG_DIR"] or not directory.is_dir() or directory.is_symlink():
        raise ValueError("expected a candidate log directory")
    candidate = os.environ["FPLINE_RULE9_COMMIT"]
    if not re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", candidate):
        raise ValueError("FPLINE_RULE9_COMMIT must be a full commit id")
    graph = Path(os.environ.get("FPLINE_RULE9_GRAPH", root / ".beads/issues.jsonl"))
    graph_bytes = graph.read_bytes()
    closure = sweep_closure(json.loads(line) for line in graph_bytes.splitlines() if line.strip())
    corpus = root / "data/fixtures/testlog"
    fixtures = {row["outputs_digest"] for row in json.loads((corpus / "capture_records.json").read_bytes())["records"]}
    producers = sorted(set(EARLY_BEADS) | closure["sweep"].keys())
    protect_inputs(Path(os.environ.get("FPLINE_BD276_DEST", out_log)), graph, directory, producers)
    probe_pin = tl.blake3_file(binary)
    pins = {
        "bin:testlog": probe_pin, "commit": tl.blake3_bytes(candidate.encode()),
        "stack_lock": tl.blake3_file(str(root / "franken-stack.lock")),
        "registry": tl.blake3_file(str(root / "registries/gates.toml")),
        "fixtures": tl.blake3_file(str(root / "docs/delivery/roster.toml")),
        "graph": tl.blake3_bytes(graph_bytes), "reader": tl.blake3_file(__file__),
        "corpus": tl.blake3_file(str(corpus / "capture_records.json")),
    }
    originals = {}
    for bead in producers:
        for folder in ("", "rerun", "repeat"):
            path = directory / folder / f"{bead}.ndjson"
            raw = snapshot(path)
            if raw is not None:
                role = f"{folder or 'log'}:{bead}"
                pins[role] = tl.blake3_bytes(raw)
                originals[role] = path

    def read_pinned(role):
        if role not in originals:
            return None
        raw = snapshot(originals[role])
        if raw is None or tl.blake3_bytes(raw) != pins[role]:
            raise RuntimeError(f"{role} changed after run.start")
        return raw
    # Public reads only. Require a single explicit as-of cut even when the
    # daemon is concurrently accepting new receipts.
    client = None
    anchor = os.environ.get("FPLINE_RULE9_ANCHOR")
    if anchor:
        from keys_m0_matrix import Client
        cli = os.environ["FPLINE_BIN"]
        if not cli:
            raise ValueError("FPLINE_BIN must name the real CLI")
        pins["bin:fpline"] = tl.blake3_file(cli)
        pins["anchor"] = tl.blake3_bytes(anchor.encode())
        client = Client(Path(os.environ["FPLINE_RULE9_SOCKET"]), cli, pins["bin:fpline"])
        credential = Path(os.environ["FPLINE_RULE9_CREDENTIAL"])
    writer = tl.TestlogWriter("BD-276", str(root), str(root / "tests/e2e/rule9_qualification"),
                              "m0", pins, candidate)
    sources, qualified = {}, {}

    def emit(step, value, *, reason=None, inputs=None, execution=None, ms=0.0, refusal=None):
        writer.emit(step=step, inputs=inputs or {}, expected=None,
                    observed=None if value is None else tl.capture_typed_value(value),
                    cmp_op="none", verdict="NOT-RUN" if reason else "PASS",
                    decision="refused" if refusal or (execution and execution["exit"]) else
                             ("none" if reason else "accepted"),
                    reason=reason, refusal=refusal, fault=None, exec_rec=execution, elapsed_ms=ms)

    def query(step, args):
        started = time.monotonic_ns()
        verb = ".".join(args[:2])
        rc, envelope, _, execution, _ = client.invoke(
            credential, [*args, "--as-of", anchor], verb, {}, None, anchor_before=anchor)
        refusal = envelope.get("refusal")
        ok = (rc == 0 and envelope.get("event") == "result" and envelope.get("verb") == verb
              and envelope.get("anchor") == anchor and not refusal)
        response = envelope.get("data") if ok else None
        emit(step, bool(ok), reason=None if ok else "no_citation", execution=execution,
             ms=(time.monotonic_ns() - started) / 1_000_000,
             refusal={"code": refusal["code"], "title": refusal["title"]} if refusal else None)
        return response

    def validate(bead, raw, step, original=False):
        rc, report, execution, ms = probe(binary, probe_pin, raw, bead)
        reason = inspect_source(raw, bead, report, pins["commit"], pins["stack_lock"], fixtures,
                                closure["sweep"].get(bead) if original else None)
        if reason is None and (report["build_pin"] != pins["commit"]
                               or not covered_runner(root, json.loads(tl.ndjson_lines(raw)[0]))):
            reason = "missing_provenance"
        report["reason"] = reason
        source_pins = {"source": report["log_digest"], "report": report["report_digest"]}
        if report["valid"]:
            source_pins.update(log_cas=report["cas_root"], trace=report["trace_digest"])
        elif original and report["archived"] and f"rerun:{bead}" in originals:
            # The historical refusal is part of the audit trail. Only the
            # replacement can earn a validation pass for this producer.
            emit(step + ".history", report["failures"], inputs={**source_pins, "history": report["cas_root"]},
                 execution=execution, ms=ms)
            return report
        observed = (tl.capture_typed_value(report["failures"]) if rc else
                    {"t": "counts", "n": "1", "pass": "1", "fail": "0", "not_run": "0"})
        writer.emit(step=step, inputs=source_pins, observed=observed,
                    expected={"t": "counts", "n": "1", "pass": "1", "fail": "0",
                              "not_run": "0", "src": "spec:BD-042"},
                    cmp_op="eq", verdict="PASS" if not rc else "NOT-RUN",
                    decision="refused" if rc else "accepted", reason="invalid_log" if rc else None,
                    refusal=None, fault=None, exec_rec=execution, elapsed_ms=ms)
        return report

    check = query("gtr.check.m0", ["gate", "check", "--milestone", "M0", "--commit", candidate]) if client else None
    runner_ok = covered_runner(root, writer.records[0])
    emit("qualification.runner", runner_ok, reason=None if runner_ok else "missing_provenance")
    for bead in producers:
        suffix = bead.lower().replace("-", "_")
        group = ("qual." if bead in EARLY_BEADS else "sweep.") + suffix
        entry = sources[bead] = {"checked": 0, "invalid": 0, "reruns": 0, "citations": []}
        raw = read_pinned(f"log:{bead}")
        if raw is None:
            entry["reason"] = "no_log"
            emit(group + ".locate", None, reason="no_log")
            continue
        digest = pins[f"log:{bead}"]
        emit(group + ".locate", digest, inputs={"source": digest})
        report = entry["original"] = validate(bead, raw, group + ".validate", original=True)
        entry["checked"] = 1
        entry["invalid"] = int(not report["valid"])
        reason = report["reason"]
        if reason:
            # Replacements are produced separately by the registered runner.
            # Never execute a command from an untrusted log or close note.
            rerun = read_pinned(f"rerun:{bead}")
            repeat = read_pinned(f"repeat:{bead}")
            if rerun is not None:
                original = report
                emit(group + ".rerun", pins[f"rerun:{bead}"], inputs={"rerun": pins[f"rerun:{bead}"]})
                report = entry["rerun"] = validate(bead, rerun, group + ".revalidate")
                entry["reruns"] = 1
                entry["checked"] += 1
                entry["invalid"] += int(not report["valid"])
                reason = report["reason"]
                close_pin = closure["sweep"].get(bead)
                if (not original["valid"] and not original["archived"]
                        or close_pin and close_pin not in (original["log_digest"], original["cas_root"])
                        or original["log_digest"] in fixtures):
                    reason = "missing_provenance"
                if not reason and not comparable(raw, rerun):
                    reason = "trace_mismatch"
                if not reason and repeat is None:
                    reason = "no_replay"
                if not reason:
                    second = entry["repeat"] = validate(bead, repeat, group + ".repeat")
                    entry["checked"] += 1
                    entry["reruns"] += 1
                    entry["invalid"] += int(not second["valid"])
                    same_cut = (original["valid"] and
                                json.loads(tl.ndjson_lines(raw)[0])["inputs"] == json.loads(tl.ndjson_lines(rerun)[0])["inputs"])
                    entry["original_trace"] = ("comparable" if same_cut else
                                               "changed_manifest" if original["valid"] else "invalid_log")
                    if (second["reason"] or not comparable(rerun, repeat)
                            or second["trace_digest"] != report["trace_digest"]
                            or (same_cut and original["trace_digest"] != report["trace_digest"])):
                        reason = "trace_mismatch"
                emit(group + ".trace_check", reason is None, reason=reason)
            else:
                emit(group + ".rerun", None, reason="no_replay")
        if not reason and bead in GATES:
            for gate in GATES[bead]:
                shown = query(group + ".show." + gate.lower().replace("-", "_"), ["gate", "show", gate]) if check else None
                # BD-031 is a separate rehearsal. A generic M0 or M1 pass
                # cannot supply the missing rehearsal subject.
                ids = []
                if shown and shown["gate_id"] == gate:
                    if bead == "BD-031":
                        ids = rehearsal_citation(shown["records"], candidate, report,
                                                 os.environ.get("FPLINE_RULE9_REHEARSAL_SUBJECT"))
                    else:
                        ids = selected_citations(check, shown["records"], gate, candidate, report)
                if not ids:
                    reason = "no_citation"
                entry["citations"].extend(ids)
        entry["reason"] = reason
        emit(group + ".cite_check", entry["citations"], reason=reason)
        if not reason:
            qualified[bead] = report["cas_root"]

    covered = not closure["pending"] and not closure["unresolved"] and not closure["absent"]
    emit("sweep.coverage", {key: len(closure[key]) for key in ("sweep", "pending", "unresolved", "absent")},
         reason=None if covered else "unverified_closure")
    return seal(writer, out_log, binary, probe_pin, {
        "bead": "BD-276", "mode": "candidate", "sources": sources, "closure": closure,
        "qualified": qualified, "eligible": covered and len(qualified) == len(producers) and not writer.step_not_run,
    })
