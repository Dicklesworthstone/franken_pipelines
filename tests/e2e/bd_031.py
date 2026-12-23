"""BD-031 independent M0 rehearsal reader. All evidence stays on the test worker."""

import datetime
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import time
import tomllib

import bd_029 as lab
import cargo_parent
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
BEAD = "BD-031"
SCRIPT = "tests/e2e/bd-031-spine-faults.sh"
TESTS = "crates/fpline-coupon/tests/"
FILES = dict(registry="registries/refusals.toml", stack_lock="franken-stack.lock",
             posting="registries/automata/posting.toml", lab_library="fixtures/lab/protocol-faults.toml",
             fixtures="fixtures/trench/bd031-rehearsal.toml", driver="tests/e2e/bd_031.py",
             probe=TESTS + "e2e_bd_031.rs", catalog=TESTS + "rule9/faults.rs",
             cases=TESTS + "bd031/cases.rs", repairs=TESTS + "bd031/repairs.rs",
             evidence=TESTS + "bd031/evidence.rs")
CONTROLS = {
    "lost_unflushed_write": "po_trench_9_checksum_and_crash_rollback",
    "reordered_unflushed_write": "po_trench_9_flush_barrier",
    "torn_segment": "f2a_quarantine_no_rewrite",
    "failed_dir_publish": "po_trench_9_dir_sync_rollback",
    "flush_error": "writer_degraded_542_and_505",
    "lost_cas_chunk": "ob_seal_abort_or_restage",
    "duplicate_apply": "idempotent_batch_dedup",
    "mid_commit_crash": "f2b_staged_tx_stop_and_repair",
}
LIBRARY = dict(library_digest=tl.blake3_bytes(b"bd031.spine_fault_library.v1"),
               classes={k: dict(controls=[v], trials=1000) for k, v in CONTROLS.items()})
ACTIONS = ("lost_write_rollback", "reordered_rollback", "torn_quarantined", "rename_rolled_back",
           "flush_degraded", "seal_aborted", "original_disposition", "staged_stop")
DAMAGE = {
    "corrupt_before_receipt": ("recorded_loss_copy_for_review", 542),
    "uncommitted_torn_tail": ("quarantined_resumed", None),
    "staged_tx_ambiguous": ("stopped_reviewed_after_561", 561),
}
STATUS = "candidate_only_unsupported"
raw = lab.raw
require = lab.require
le = lab.le
pin = tl.blake3_bytes


def sources():
    config = tomllib.loads((ROOT / FILES["fixtures"]).read_text(encoding="utf-8"))
    require(config["schema"] == "fpline.bd031.rehearsal/1" and config["seeds"] == 1000
            and config["classes"] == list(CONTROLS) and config["cas_abort_residue_mod_16"] == 5
            and config["cas_commit_residue_mod_16"] == 13, "unexpected schedule")
    pins = {k: tl.blake3_file(str(ROOT / p)) for k, p in FILES.items()}
    pins["mutation_library"] = LIBRARY["library_digest"]
    for group, cases in [(9, list(CONTROLS)[:5]), (10, list(DAMAGE))]:
        for i, case in enumerate(cases, 1):
            path = ROOT / f"fixtures/trench/po-trench-{group}/{i:02}_{case}.toml"
            data = path.read_bytes()
            fixture = tomllib.loads(data.decode())
            require(fixture["id"] == case and fixture["bead"] == BEAD
                    and pin(data) == config["fixtures"][case], f"changed {case} fixture")
            pins["fixture_" + case] = pin(data)
    catalog = {r["id"]: r for r in lab.fixtures()[0]}
    recipes = [catalog[name] for name in config["recipes"]]
    require([r["class"] for r in recipes] == [
        "lost_write", "reordered_write", "torn_segment", "failed_dir_publish",
        "flush_error", "lost_write", "duplicate_apply", "crash"], "recipe substitution")
    revision, _ = tl.commit_digest(str(ROOT), list(pins.values()))
    if revision != "snapshot":
        # Only attach a revision to a tracked, unchanged producer. Other
        # agents may have unrelated changes in this shared repository.
        paths = [*FILES.values(), SCRIPT, "tests/e2e/bd_029.py", "tests/e2e/testlog_v1.py"]
        listed = subprocess.run(["git", "ls-files", "--error-unmatch", "--", *paths],
                                cwd=ROOT, capture_output=True, check=False)
        delta = subprocess.run(["git", "diff", "--quiet", revision, "--", *paths],
                               cwd=ROOT, capture_output=True, check=False)
        if listed.returncode or delta.returncode:
            revision = "snapshot"
    if revision == "snapshot":
        # A source-only RCH transfer cannot supply a commit for qualification.
        revision = "snapshot-" + tl.blake3_hex(tl.canonical_json(sorted(pins.items())).encode())
    pins["commit"] = pin(revision.encode())
    return config, pins, recipes, revision


def manifest(os_name, model):
    data = (f"schema=1\nos={os_name}\narch={model['arch']}\nfilesystem={model['filesystem']}\n"
            f"flush_mode={model['flush_mode']}\nsupport_status={STATUS}\n").encode()
    require(pin(data) == model["manifest"], "backend manifest changed")
    identity = (f"bd031.model.v1\nhost={model['host']}\ndevice={model['device']}\n"
                f"manifest={model['manifest']}\n").encode()
    return data, identity


def leaf(i, chunk):
    return raw(pin(b"fpline.cas.v1.leaf\0" + struct.pack("<II", i, len(chunk)) + raw(pin(chunk))))


def object_root(data, size):
    # All evidence objects fit one FMT-CAS-1 fanout level.
    chunks = [data[i:i + size] for i in range(0, len(data), size)] or [b""]
    require(len(chunks) <= 16, "object exceeds evidence bound")
    leaves = [leaf(i, c) for i, c in enumerate(chunks)]
    if len(leaves) == 1:
        return "blake3:" + leaves[0].hex()
    return pin(b"fpline.cas.v1.node\0\1" + struct.pack("<I", len(leaves)) + b"".join(leaves))


def read_cas(store, root):
    frame = (store / "roots" / (raw(root).hex() + ".root")).read_bytes()
    body = frame[12:-4]
    require(struct.unpack("<4sHHI", frame[:12]) == (b"FPLN", 0xCA51, 1, len(body))
            and body[:32] == raw(root), "wrong CAS manifest")
    total, levels, sha, count = struct.unpack("<QB32sI", body[32:77])
    require(1 <= count <= 16 and levels == (1 if count == 1 else 2)
            and len(body) == 78 + 40 * count and body[-1] == 0, "noncanonical CAS shape")
    data = bytearray()
    for index, (i, size, content) in enumerate(struct.iter_unpack("<II32s", body[77:-1])):
        chunk = (store / "chunks" / (content.hex() + ".chunk")).read_bytes()
        require(i == index and len(chunk) == size and raw(pin(chunk)) == content, "bad CAS chunk")
        data.extend(chunk)
    result = bytes(data)
    require(len(data) == total and hashlib.sha256(result).digest() == sha
            and object_root(result, 4 * 1024 * 1024) == root, "CAS root mismatch")
    return result


def unpack(payload):
    entries = {}
    pos = 0
    while pos < len(payload):
        n, = struct.unpack_from("<H", payload, pos)
        pos += 2
        name = payload[pos:pos + n].decode()
        pos += n
        length, = struct.unpack_from("<Q", payload, pos)
        pos += 8
        require(name and name not in entries and pos + length <= len(payload), "invalid archive entry")
        entries[name] = payload[pos:pos + length]
        pos += length
    return entries


def expected_filing(i):
    event = "abort" if i % 2 else "post_timely"
    data = f"{i:04}|{1000 + i}|{event}".encode()
    row = le(i) + raw(pin(data)) + leaf(0, data) + (1000 + i).to_bytes(16, "little") + bytes([i % 2])
    return data, row


def refusal(code):
    if code is None:
        return None
    return {"code": f"FPLINE-REF-{code}", "title": {
        505: "Indeterminate", 542: "WriterDegraded", 561: "StaleAnchor"}[code]}


def fault(case, trial):
    return {"class": case, "control": CONTROLS[case], "library": LIBRARY["library_digest"], "trial": trial}


def compare(row, name, seed, decision, injection=None, code=None):
    require(row["step"] == name and row["seed"] == seed and row["decision"] == decision
            and row["fault"] == injection and row["refusal"] == refusal(code)
            and row["verdict"] == "PASS" and row["reason"] is None and row["cmp"] == "eq"
            and row["expected"] == dict(row["observed"], src="spec:BD-031"),
            f"{name} control, refusal or outcome")
    return row["inputs"], row["observed"]

def check_case(row, seed, os_name, model, identity, bundle, recipe, base):
    idx = seed % 8
    name = f"fault.{os_name}.{seed:04}"
    code = (542, 542, 542, 505, 542, None, None, 505)[idx]
    inputs, obs = compare(row, name, dict(kind="lab", value=str(seed)), "caught",
                          fault(list(CONTROLS)[idx], seed), code)
    parts = unpack(bundle)
    data, baseline = expected_filing(seed)
    action = "seal_restaged" if seed % 16 == 13 else ACTIONS[idx]
    require(pin(bundle) == inputs["evidence"] and parts["action"] == action.encode()
            and parts["filing"] == data and pin(data) == inputs["filing"]
            and object_root(data, 32) == inputs["cas_root"]
            and parts["segment_before"] == parts["segment_after"]
            and pin(parts["segment_before"]) == inputs["segment_before"] == inputs["segment_after"]
            and pin(parts["anchor"]) == inputs["anchor"]
            and pin(parts["writer"]) == inputs["writer_manifest"]
            and pin(identity) == inputs["model_identity"] and model["manifest"] == inputs["backend_manifest"],
            f"{name} incomplete baseline or recovered evidence")
    receipt = parts["receipt"].decode().split("|")
    batch = f"fil-{seed:04}"
    require(receipt == ["CELL-FIL", batch, "1", inputs["ledger"][7:], inputs["mmr"][7:],
                        inputs["writer_manifest"][7:], "gen-000001.seg"], f"{name} receipt mismatch")
    affected = f"next-{seed:04}"
    if idx == 5:
        affected = object_root(parts["staged_payload"], 32)
        require(parts["staged_payload"] == f"bd031|{seed:04}|staged-filing-evidence|second-chunk".encode()
                and inputs["staged_root"] == affected and raw(affected) in parts["resolved_seal"],
                f"{name} seal")
    elif idx == 6:
        affected = batch
    elif idx == 7:
        affected = f"tx-{seed:04}"
        require(affected.encode() in parts["staged_member"]
                and parts["ambiguous_tail"] == parts["staged_member"] + b"\1\0", f"{name} staged cut")
    elif idx == 2:
        require(parts["uncommitted_tail"] == parts["segment_before"] + b"\x09\0", f"{name} torn tail")
    elif idx == 3:
        require(affected.encode() in parts["before_dir_sync"]
                and affected.encode() not in parts["segment_after"], f"{name} directory sync")
    roles = ("ledger", "segment_before", "mmr", "cas_root", "filing", "projection", "anchor", "posting")
    state = pin(b"bd031.state.v1\0" + b"".join([raw(inputs[k]) for k in roles]))
    expected = dict(context="CELL-FIL+CELL-AUD" if idx == 7 else "CELL-FIL", batch=batch,
                    affected=affected, action=action, boundary=recipe["boundary"], head=state,
                    posting="aborted" if seed % 2 else "committed", cents=1000 + seed)
    require(lab.value(obs) == expected, f"{name} incorrect recovered state")
    fields = lab.frame_texts(lab.PROTOCOL, "commit", "lab-only", "ci.default", recipe["id"], "off")
    case = pin(b"fpline.lab.case_identity.v1\0" + le(seed) + fields + raw(inputs["filing"])
               + raw(pin(raw(model["manifest"]) + raw(state))) + raw(base["commit"]) + raw(base["stack_lock"]))
    bounds = lab.BOUNDARIES[:lab.BOUNDARIES.index(recipe["boundary"]) + 1]
    trace = lab.expected_trace(seed, recipe, bounds, dict(case_identity=case, input=inputs["filing"]))
    header = parts["lab_trace"].splitlines()[0].decode().split("|")
    replay = pin(b"bd031.replay.v1\0" + raw(model["manifest"]) + raw(state) + raw(trace)
                 + action.encode() + affected.encode())
    require(case == inputs["case"] and trace == inputs["lab_trace"] and inputs["replay"] == replay
            and header[:6] == ["FPLINE-LAB-TRACE/1", str(seed), lab.PROTOCOL, "ci.default", recipe["id"], case[7:]]
            and len(parts["lab_trace"].splitlines()) == int(header[6]) + 1
            and row["vt_ns"] == str(len(bounds) * 1_000_000), f"{name} lab identity or replay")
    return baseline, raw(inputs["anchor"]), raw(replay)


def check_mode(rows, os_name, model, store, recipes, base, revision):
    seed = {"kind": "generator", "value": "0", "range": {"lo": "0", "hi": "999"}}
    pins, observed = compare(rows[-1], "rehearsal." + os_name, seed, "unsupported")
    backend, identity = manifest(os_name, model)
    archive = read_cas(store, pins["archive"])
    require(pin(archive) == pins["archive_bytes"], "archive digest")
    entries = unpack(archive)
    require(list(entries) == ["backend", "identity"] + [f"{i:04}" for i in range(1000)]
            and entries["backend"] == backend and entries["identity"] == identity, "incomplete archive")
    baseline = bytearray(b"bd031.baseline.v1\0" + raw(model["manifest"]))
    anchors = bytearray()
    replays = bytearray()
    for i, row in enumerate(rows[:-1]):
        known, anchor, replay = check_case(row, i, os_name, model, identity, entries[f"{i:04}"],
                                           recipes[i % 8], base)
        baseline.extend(known)
        anchors.extend(anchor)
        replays.extend(replay)
    subject = pin(identity + f"candidate={revision}\nanchors={tl.blake3_hex(bytes(anchors))}\n".encode())
    require(pins["subject"] == subject and pins["backend_manifest"] == model["manifest"]
            and pins["model_identity"] == pin(identity)
            and pins["baseline"] == model["baseline"] == pin(bytes(baseline))
            and pins["anchors"] == pin(bytes(anchors)) and pins["mode_digest"] == pin(bytes(replays)),
            "candidate inputs changed")
    values = observed["v"]
    counts = values["outcomes"]
    require(counts == dict(t="counts", n="1000", **{"pass": "1000", "fail": "0", "not_run": "0"}),
            "mode totals")
    data = {k: lab.value(v) for k, v in values.items() if k != "outcomes"}
    expected = {k: model[k] for k in ("arch", "host", "device", "filesystem", "flush_mode", "baseline")}
    expected.update(candidate=revision, os=os_name, support_status=STATUS, deployment="unsupported",
                    evidence_kind="m0_model_rehearsal", per_class=dict.fromkeys(CONTROLS, 125),
                    missing_adr="missing_support_adr", other_adr="adr_cites_different_backend",
                    rehearsal_as_m1="m0_rehearsal_cannot_close_m1_gate")
    for item in ("candidate", "anchors", "host", "device", "filesystem", "flush_mode"):
        expected["different_" + item] = "ineligible"
    require(data == expected, f"{os_name} admission or dispatch mismatch")
    return dict(data, **pins, seeds=1000)


def check_damage(rows, store):
    for row, (case, (action, code)) in zip(rows, DAMAGE.items(), strict=True):
        decision = "recorded_loss" if code == 542 else "repaired"
        pins, out = compare(row, "po_trench_10." + case, dict(kind="fixture", value=case),
                            decision, code=code)
        evidence = unpack(read_cas(store, pins["archive"]))
        require(lab.value(out) == action and evidence["source"] == evidence["retained"]
                and pin(evidence["source"]) == pins["source"] == pins["retained"]
                and pin(evidence["anchor"]) == pins["anchor"], f"{case} source rewrite")
        receipt = read_cas(store, pins["receipt"]).decode().splitlines()
        require(receipt[1] == "CELL-FIL" and receipt[2] == ("2" if code == 542 else "1"), "receipt cut")
        if code == 542:
            require("plan" not in pins and pin(evidence["reconstruction_candidate"]) == pins["restored"]
                    and pins["restored"] != pins["source"], "loss must preserve reviewed copy separately")
        else:
            require(pin(evidence["reviewed_plan"]) == pins["plan"]
                    and pin(evidence["new_generation"]) == pins["restored"]
                    and evidence["new_generation"] + b"\x0b\0" == evidence["source"], "repair publication")
            if code == 561:
                require(pin(evidence["superseded_plan"]) != pins["plan"], "stale repair plan reused")

def validate_run(path, store, summary, run_id, config, pins, recipes, revision):
    data = path.read_bytes()
    required = {f"fault.{o}.{i:04}" for o in ("linux", "macos") for i in range(1000)}
    required.add("fault.ledger_flush_error")
    digest, trace = tl.validate_log_bytes(
        data, expected_bead=BEAD, expected_bin_digests={}, log_path=path,
        fault_library=LIBRARY, require_fault_steps=frozenset(required), cas_crash_pack=True)
    rows = [json.loads(line) for line in tl.ndjson_lines(data)]
    require(len(rows) == 2008 and rows[0]["run_id"] == run_id and rows[-1]["verdict"] == "PASS",
            "incomplete rehearsal")
    base = rows[0]["inputs"]
    require({k: base[k] for k in pins} == pins and set(base) == set(pins) | {"runner_manifest", "runner_device"},
            "compiled inputs disagree with the source cut")
    start = rows[0]["observed"]["v"]
    require(start["runner"] == tl.runner_identity() and start["build_profile"]["v"] == "m0"
            and start["determinism_lane"]["v"] == tl.detect_lane()
            and start["harness"]["v"] == tl.blake3_file(str(ROOT / "crates/fpline-coupon/schema/testlog-1.json")),
            "runner or schema changed")
    require(read_cas(store, summary["log_digest"]) == data and summary["raw_log_digest"] == digest
            and summary["trace_digest"] == trace, "log CAS or trace mismatch")
    report = json.loads(read_cas(store, summary["validator_report"]))
    require(report["valid"] is True and report["log_digest"] == digest
            and report["cas_root"] == summary["log_digest"] and report["trace_digest"] == trace,
            "validator receipt mismatch")
    modes = []
    for n, os_name in enumerate(("linux", "macos")):
        start_index = 1 + 1001 * n
        modes.append(check_mode(rows[start_index:start_index + 1001], os_name, config[os_name],
                                store, recipes, base, revision))
    check_damage(rows[-5:-2], store)
    _, flush = compare(rows[-2], "fault.ledger_flush_error",
                       dict(kind="fixture", value="po-trench-9/05_flush_error"),
                       "caught", fault("flush_error", 0), 542)
    require(lab.value(flush) == "writer_degraded_definite_absent", "flush refusal not reconciled")
    require(summary == dict(seeds_per_mode=1000, modes=2, divergences=0, duplicate_applies=0,
                            obligation_leaks=0, source_rewrites=0, cell_gate_unchanged=True,
                            rust_validator_ok=True, support_status=STATUS, records=2008,
                            validator_report=summary["validator_report"], log_digest=summary["log_digest"],
                            raw_log_digest=digest, trace_digest=trace, verdict="PASS"), "unexpected summary")
    return dict(summary, run_id=run_id, candidate=revision, candidates=modes, input_digests=base,
                store=str(store), qualification="unregistered_m0_rehearsal")


def failure(stage, out, pins, revision, argv, rc, elapsed):
    binary = tl.blake3_file(argv[0])
    inputs = dict(pins, **{"bin:spine": binary})
    writer = tl.TestlogWriter(BEAD, str(ROOT), __file__, "m0", inputs, revision,
                              replay_argv=["bash", SCRIPT])
    execution = dict(bin="spine", bin_digest=binary, argv=argv, env={}, exit=rc if rc >= 0 else None,
                     signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal",
                     envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None,
                     certs=[])
    writer.emit(step="exec.spine", inputs={"bin:spine": binary}, expected=None,
                observed=dict(t="int", v=str(rc)), cmp_op="none", verdict="FAIL", decision="rejected",
                reason="spine probe failed before producing a rehearsal", refusal=None, fault=None,
                exec_rec=execution, elapsed_ms=elapsed)
    result = writer.finish_and_write(str(stage))
    pack = tl.crash_pack_path(stage, writer.run_id)
    require(pack.is_file(), "failed run must retain its crash pack")
    os.link(pack, tl.crash_pack_path(out, writer.run_id))
    result["log_path"] = str(out)
    print(tl.canonical_json(result))


def probe_path():
    selected = os.environ.get("FPLINE_BD031_PROBE_BIN")
    if not selected and os.environ.get("XTASK_BIN") == "/usr/bin/false":
        return "/usr/bin/false"
    require(selected, "the e2e_bd_031 Cargo integration probe is required")
    parent = cargo_parent.executable()
    require(parent == Path(selected).absolute() and cargo_parent.profile_dir(parent)
            and parent.name.startswith("e2e_bd_031-"), "unexpected Cargo spine probe")
    return str(parent)


def main():
    require(len(sys.argv) <= 2, "expected at most one output path")
    probe = probe_path()
    target = sys.argv[1] if len(sys.argv) == 2 else os.environ.get("FPLINE_TESTLOG_OUT")
    if not target:
        scratch = os.environ.get("BIG_SCRATCH") or tempfile.gettempdir()
        target = Path(tempfile.mkdtemp(prefix="fpline-spine-", dir=scratch)) / "bd-031.ndjson"
    out = Path(target).absolute()
    out.parent.mkdir(parents=True, exist_ok=True)
    store = out.with_name(out.name + ".cas")
    require(not os.path.lexists(out) and not os.path.lexists(store), "evidence destination exists")
    config, pins, recipes, revision = sources()
    stage = Path(tempfile.mkdtemp(prefix=".bd031-", dir=out.parent)) / "run.ndjson"
    now = datetime.datetime.now(datetime.timezone.utc)
    run_id = f"BD-031.{now:%Y%m%dT%H%M%S%fZ}.spine.{os.getpid()}"
    argv = [probe, "--exact", "bd031_probe_emit_e2e_log", "--ignored", "--nocapture", "--test-threads=1"]
    runner = {"FPLINE_BD031_" + k.upper(): v["v"] for k, v in tl.runner_identity()["v"].items()}
    env = dict(os.environ, **runner, FPLINE_BD031_REVISION=revision, FPLINE_BD031_LANE=tl.detect_lane(),
               FPLINE_BD031_RUN_ID=run_id, FPLINE_BD031_TS=now.isoformat(timespec="milliseconds").replace("+00:00", "Z"),
               FPLINE_BD031_LOG_PATH=str(stage), FPLINE_BD031_STORE=str(store))
    start = time.monotonic_ns()
    run = subprocess.run(argv, cwd=ROOT, capture_output=True, check=False, env=env)
    elapsed = (time.monotonic_ns() - start) / 1_000_000
    if run.returncode:
        print(f"bd-031 probe exited with code {run.returncode}, evidence at {stage.parent}", file=sys.stderr)
        # The evidence folder is on the worker that ran it; the panic text is only here.
        print(run.stderr.decode("utf-8", "replace")[-8000:], file=sys.stderr)
        if not stage.is_file():
            failure(stage, out, pins, revision, argv, run.returncode, elapsed)
        else:
            tl.validate_log_bytes(stage.read_bytes(), expected_bead=BEAD, expected_bin_digests={},
                                  fault_library=LIBRARY, cas_crash_pack=True)
        os.link(stage, out)
        return run.returncode if run.returncode > 0 else 128 - run.returncode
    marker = b"FPLINE_BD031_SUMMARY:"
    lines = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
    require(len(lines) == 1, f"missing or duplicate summary at {stage.parent}")
    checked = validate_run(stage, store, json.loads(lines[0]), run_id, config, pins, recipes, revision)
    os.link(stage, out)
    print(tl.canonical_json(checked))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, IndexError, TypeError, AssertionError, struct.error) as exc:
        print(f"bd-031-e2e validation failed ({exc})", file=sys.stderr)
        sys.exit(8)
