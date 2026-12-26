"""BD-029 independent reader for the lab probe's case logs and parent run."""

import datetime
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import tomllib

import cargo_parent
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
LAB = ROOT / "fixtures/lab"
PROTOCOL = "ref.reserve_commit_publish.v1"
BOUNDARIES = ["reserve", "commit", "publish"]
BEAD = "BD-029"
STEPS = ["run.start", "ci.seed_matrix_0_999", "basic_schedule.writer_restart",
         "basic_schedule.projection_restart", "basic_schedule.harvest_cancellation",
         "replay.planted_failing_seed_777", "dpor.sample_boundary_coverage", "run.end"]
STORAGE_FAULTS = {"lost_write", "reordered_write", "torn_segment", "flush_error",
                  "failed_dir_publish"}


def require(ok, context):
    if not ok:
        raise ValueError(context)


def raw(pin):
    require(tl.BLAKE3_RE.fullmatch(pin), "invalid lab digest")
    return bytes.fromhex(pin[7:])


def le(n):
    return n.to_bytes(8, "little")


def frame(data):
    return le(len(data)) + data


def frame_texts(*fields):
    return b"".join([frame(field.encode()) for field in fields])


def case_step(seed, recipe):
    return f"ci.{seed:03}.{recipe['id'].replace('-', '_')}"


RANGES = [(n, f"ci_{n:03}_{n + 99:03}") for n in range(0, 1000, 100)]


def child(path, role):
    return path.with_name(f"{path.name}.{role}.ndjson")


def fixtures():
    files = [LAB / "protocol-faults.toml", LAB / "basic-schedules/manifest.toml",
             LAB / "oracles-asupersync-0.7.0.toml"]
    catalog, basic, oracles = [tomllib.loads(p.read_text(encoding="utf-8")) for p in files]
    recipes = catalog["recipe"]
    names = set(oracles["oracles"])
    require(catalog["protocol_id"] == PROTOCOL and catalog["boundaries"] == BOUNDARIES
            and catalog["ci_seed_start"] == 0 and catalog["ci_seed_end_inclusive"] == 999
            and catalog["ci_seed_count"] == 1000 and catalog["nightly_dpor_cases"] == 10000
            and len(recipes) == len({case_step(0, r) for r in recipes}) == 20
            and all([r["ci_matrix"] is True for r in recipes])
            and [r["id"] for r in recipes if r["class"] == "none"] == ["no-fault"],
            "incomplete reference catalog")
    require(len(names) == len(oracles["oracles"]) == oracles["runtime_fed_count"] == 12
            and oracles["asupersync_version"] == "0.7.0", "runtime oracle registry drift")
    require(["basic_schedule." + s["id"] for s in basic["schedule"]] == STEPS[2:5]
            and basic["seed"] == 42, "basic schedule registry drift")
    controls = {}
    for r in recipes:
        if r["class"] != "none":
            controls.setdefault(r["class"], set()).add(r["control"])
    digests = [tl.blake3_bytes(path.read_bytes()) for path in files]
    library = dict(library_digest=digests[0],
                   classes={c: dict(controls=sorted(v), trials=1) for c, v in controls.items()})
    pins = dict(stack_lock=tl.blake3_bytes((ROOT / "franken-stack.lock").read_bytes()),
                registry=tl.blake3_bytes((ROOT / "registries/budgets.toml").read_bytes()),
                fixtures=tl.blake3_bytes(b"".join([raw(d) for d in digests])), mutation_library=digests[0])
    return recipes, basic["schedule"], names, library, pins


def read_log(path, library, required=frozenset()):
    data = path.read_bytes()
    digests = tl.validate_log_bytes(data, expected_bead=BEAD, expected_bin_digests={},
                                    log_path=path, fault_library=library,
                                    require_fault_steps=required)
    rows = [json.loads(line) for line in tl.ndjson_lines(data)]
    for row in rows:
        require(list(row) == tl.CANONICAL_KEYS and row["vt_ns"] is not None,
                f"{path.name} incomplete record {row['seq']}")
    return rows, digests


def value(tv):
    if tv["t"] == "map":
        return {k: value(v) for k, v in tv["v"].items()}
    if tv["t"] == "int":
        return int(tv["v"])
    return tv["v"]


def expected_case(seed, recipe, base):
    target, kind = recipe["boundary"], recipe["class"]
    boundaries = BOUNDARIES
    if target != "none" and kind != "replay":
        boundaries = BOUNDARIES[:BOUNDARIES.index(target) + 1]
    source = tl.blake3_bytes(le(seed))
    initial = tl.blake3_bytes(b"ref-initial-state")
    fields = [PROTOCOL, "commit", "lab-only", "ci.default", recipe["id"], "off"]
    identity = (b"fpline.lab.case_identity.v1\0" + le(seed)
                + frame_texts(*fields)
                + raw(source) + raw(initial) + raw(base["commit"]) + raw(base["stack_lock"]))
    inputs = dict(case_identity=tl.blake3_bytes(identity), input=source, initial_state=initial,
                  code=base["commit"], stack_lock=base["stack_lock"])
    durable = target == "none" or kind == "replay" or (
        target == "publish" and kind != "failed_dir_publish")
    state = b"fpline.lab.fs_state.v2\0" + le(int(durable))
    if durable:
        state += frame(f"/lab/cell-fil/seg-{seed:06}.bin".encode())
        state += frame(f"v1|{PROTOCOL}|{seed}|{source[7:]}".encode())
    return boundaries, inputs, tl.blake3_bytes(state)


def expected_trace(seed, recipe, bounds, inputs):
    """Encode the declared authority events without consulting either trace."""
    batch = f"bat_lab_{seed:04}"
    kind, target = recipe["class"], recipe["boundary"]
    events = []

    def event(boundary, name, detail, refusal=None):
        t = (BOUNDARIES.index(boundary) + 1) * 1_000_000
        fields = frame_texts(boundary, name, batch, detail)
        result = b"\0" if refusal is None else (
            b"\1" + refusal[0].to_bytes(2, "little") + bytes([refusal[1]]))
        events.append(le(len(events) + 1) + le(t) + fields + result)

    details = dict(reserve="lease_reserved", commit="stage_and_flush", publish="anchor_published")
    for boundary in bounds:
        if boundary == "publish" and kind == "failed_dir_publish":
            event("publish", "fault.dir_publish", recipe["control"], (542, 4))
            continue
        event(boundary, "boundary." + boundary, details[boundary])
        if target == boundary:
            if kind in STORAGE_FAULTS:
                event(boundary, "fault.persist", recipe["control"], (542, 4))
            else:
                refusal = (505, 9) if kind == "partition" else None
                event(boundary, "fault." + kind, recipe["control"], refusal)
        if boundary == "commit" and "publish" in bounds and kind != "failed_dir_publish":
            payload = f"v1|{PROTOCOL}|{seed}|{inputs['input'][7:]}".encode()
            event(boundary, "durable.committed", tl.blake3_hex(payload))
    header = frame_texts(PROTOCOL, "ci.default", recipe["id"])
    return tl.blake3_bytes(b"fpline.lab.trace.v1\0" + le(seed) + header
                           + raw(inputs["case_identity"]) + le(len(events)) + b"".join(events))


def check_case(row, seed, recipe, base, names):
    step = case_step(seed, recipe)
    target, kind, control = recipe["boundary"], recipe["class"], recipe["control"]
    bounds, inputs, state = expected_case(seed, recipe, base)
    active = kind != "none"
    require(row["step"] == step and row["seed"] == {"kind": "lab", "value": str(seed)}
            and row["inputs"] == inputs and row["verdict"] == "PASS", f"{step} identity or verdict")
    fault = dict(library=base["mutation_library"], trial=0, control=control,
                 **{"class": kind}) if active else None
    require(row["fault"] == fault and row["decision"] == ("caught" if active else "admitted"),
            f"{step} control")
    expected = dict(batch=f"bat_lab_{seed:04}", control=control, exact_replay=True,
                    oracles_passed=True, target=target, target_reached=True)
    obs = value(row["observed"])
    require(row["cmp"] == "eq" and row["expected"]["src"] == "spec:BD-029"
            and value(row["expected"]) == expected, f"{step} invalid expectation")
    for key, item in expected.items():
        require(obs[key] == item and isinstance(obs[key], type(item)), f"{step} mismatch in {key}")
    require(obs["branch"] == (f"{target}:{kind}" if active else "complete")
            and obs["boundaries"] == ",".join(bounds) and obs["scheduler_steps"] > 0
            and int(row["vt_ns"]) == obs["replay_vt_ns"] == len(bounds) * 1_000_000,
            f"{step} schedule")
    require(obs["trace"] == obs["replay_trace"] == expected_trace(seed, recipe, bounds, inputs)
            and obs["state"] == obs["replay_state"] == state,
            f"{step} trace or durable cut")
    require(set(obs["oracles"]) == names, f"{step} oracle registry")
    for name, event in obs["oracles"].items():
        require(event["passed"] is True, f"{step} failed {name} observation")
        for field in ("events", "entities"):
            require(type(event[field]) is int and event[field] >= 0, f"{step} invalid {name} {field}")
    refusal, status = None, None
    if kind == "partition":
        refusal, status = dict(code="FPLINE-REF-505", title="Indeterminate"), 9
    elif kind in STORAGE_FAULTS:
        refusal, status = dict(code="FPLINE-REF-542", title="WriterDegraded"), 4
    require(row["refusal"] == refusal and obs.get("refusal_exit") == status, f"{step} refusal")
    encoded = (le(seed) + raw(inputs["case_identity"]) + raw(obs["trace"]) + raw(state)
               + raw(obs["replay_trace"]) + raw(obs["replay_state"]) + b"PASS\0")
    return bounds, encoded


def validate_run(path, summary, run_id, runs, config):
    recipes, schedules, names, library, pins = config
    rows, (digest, trace) = read_log(path, library, frozenset(STEPS[2:6]))
    require([r["step"] for r in rows] == STEPS, "parent steps")
    for row in rows:
        require(row["verdict"] == "PASS" and row["run_id"] == run_id, row["step"])
    base = rows[0]["inputs"]
    require(base == dict(pins, commit=base["commit"]) == rows[-1]["inputs"]
            and value(rows[0]["observed"])["runtime_fed_oracles"] == 12, "run.start pins")
    dpor = value(rows[6]["observed"])
    require(dpor["all_boundaries_visited"] is True and dpor["multi_order_ok"] is True
            and dpor["executed_runs"] == runs and dpor["nightly_configured"] == 10000
            and dpor["violations"] == 0 and dpor["unique_classes"] >= 1
            and dpor["distinct_orders"] >= (2 if runs >= 10 else 1), "DPOR coverage")
    parent = rows[1]["inputs"]
    hits = dict.fromkeys(BOUNDARIES, 0)
    matrix = bytearray(b"fpline.lab.ci_matrix.v3\0" + le(len(recipes)))
    logs = {}
    total_vt = 0
    for first, role in RANGES:
        seeds = range(first, first + 100)
        required = {case_step(s, r) for s in seeds for r in recipes if r["class"] != "none"}
        part, (log_pin, trace_pin) = read_log(child(path, role), library, required)
        child_id = f"BD-029.ci.{first:03}." + tl.blake3_hex(run_id.encode())
        require(len(part) == 2002 and part[0]["run_id"] == child_id
                and part[0]["inputs"] == part[-1]["inputs"] == base and parent[role] == trace_pin
                and value(part[0]["observed"]) == dict(first_seed=first, last_seed=first + 99,
                                                      runtime_fed_oracles=12),
                f"{role} wrong range or trace")
        duration = 0
        for i, row in enumerate(part[1:-1]):
            offset, index = divmod(i, len(recipes))
            reached, fragment = check_case(row, first + offset, recipes[index], base, names)
            matrix.extend(fragment)
            duration += int(row["vt_ns"])
            for boundary in reached:
                hits[boundary] += 1
        require(int(part[-1]["vt_ns"]) == duration, f"{role} elapsed virtual time")
        total_vt += duration
        logs[role] = dict(log_digest=log_pin, trace_digest=trace_pin)
        del part

    matrix_digest = tl.blake3_bytes(bytes(matrix))
    require(parent == dict(base, matrix_digest=matrix_digest, **{
        key: log["trace_digest"] for key, log in logs.items()
    }) and int(rows[1]["vt_ns"]) == total_vt == int(rows[-1]["vt_ns"]), "matrix identity")
    # The probe's matrix row also states all_boundaries_ge_1000 (main.rs); the driver holds it to its own recount.
    require(min(hits.values()) >= 1000, "boundary hits below 1000")
    counts = dict(seed_count=1000, total_cases=20000, exact_replays=20000, passed_cases=20000,
                  failed_cases=0, recipe_count=20, all_boundaries_ge_1000=True)
    require(value(rows[1]["expected"]) == counts and value(rows[1]["observed"])
            == dict(counts, **{"hits_" + k: v for k, v in hits.items()}), "matrix coverage")
    authority = bytearray(b"fpline.lab.e2e_trace.v1\0" + raw(matrix_digest))
    for key in sorted(logs):
        authority.extend(logs[key]["trace_digest"].encode())
    for row, schedule in zip(rows[2:5], schedules, strict=True):
        obs = value(row["observed"])
        pin = schedule["pinned_trace_digest"]
        require(obs["trace_digest"] == value(row["expected"])["trace_digest"] == pin
                and obs["oracles_count"] == 12 and obs["oracles_all_passed"] is True
                and row["seed"] == dict(kind="lab", value="42")
                and row["fault"]["class"] == schedule["fault_class"]
                and row["fault"]["control"] == schedule["control"], row["step"])
        authority.extend(raw(pin))
    replay = rows[5]
    planted = replay["inputs"]["planted_trace"]
    require(replay["decision"] == "failure_reproduced_exact"
            and replay["seed"] == dict(kind="lab", value="777")
            and replay["fault"]["control"] == "missed" and replay["fault"]["class"] == "torn_segment"
            and replay["refusal"] == dict(code="FPLINE-REF-542", title="WriterDegraded")
            and value(replay["expected"]) == value(replay["observed"]) == planted,
            "planted failure did not replay exactly")
    authority.extend(raw(planted))
    authority.extend(raw(rows[6]["inputs"]["dpor_summary"]))
    require(summary == dict(bead=BEAD, run_id=run_id, records=8, ci_seeds=1000, ci_cases=20000,
                            dpor_runs=runs, dpor_unique_classes=dpor["unique_classes"],
                            dpor_distinct_orders=dpor["distinct_orders"], nightly_dpor_cases=10000,
                            log_digest=digest, matrix_trace_digest=tl.blake3_bytes(bytes(authority)),
                            verdict="PASS"), "summary disagrees with the log")
    return dict(summary, trace_digest=trace, ci_logs=logs)


def log_process_failure(stage, out, pins, argv, rc, elapsed_ms):
    """Record an actual failed process when the compiled probe produced no run."""
    pin = tl.blake3_file(argv[0])
    start = dict(pins, **{"bin:lab": pin}, driver=tl.blake3_file(__file__))
    label, start["commit"] = tl.commit_digest(str(ROOT), list(start.values()))
    writer = tl.TestlogWriter(BEAD, str(ROOT), __file__, "lab-only", start, label,
                              replay_argv=["bash", "tests/e2e/bd-029-lab-matrix.sh"])
    execution = dict(bin="lab", bin_digest=pin, argv=argv, env={}, exit=rc if rc >= 0 else None,
                     signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal",
                     envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None,
                     certs=[])
    writer.emit(step="exec.lab", inputs={"bin:lab": pin}, expected=None,
                observed=dict(t="int", v=str(rc)), cmp_op="none", verdict="FAIL", decision="rejected",
                reason="lab probe failed before publishing the matrix", refusal=None, fault=None,
                exec_rec=execution, elapsed_ms=elapsed_ms)
    result = writer.finish_and_write(str(stage))
    pack = tl.crash_pack_path(stage, writer.run_id)
    if pack.is_file():
        os.link(pack, tl.crash_pack_path(out, writer.run_id))
    result["log_path"] = str(out)
    print(tl.canonical_json(result))


def probe_path():
    selected = os.environ.get("FPLINE_LAB_PROBE_BIN") or os.environ.get("FPLINE_LAB_BIN")
    if not selected and os.environ.get("XTASK_BIN") == "/usr/bin/false":
        return "/usr/bin/false"
    require(selected, "the e2e_bd_029 Cargo integration test is required")
    parent = cargo_parent.executable()
    require(parent == Path(selected).absolute() and cargo_parent.profile_dir(parent)
            and parent.name.startswith("e2e_bd_029-"), "unexpected Cargo lab probe")
    return str(parent)


def main():
    require(len(sys.argv) <= 2, "expected at most one output path")
    selection = os.environ.get("FPLINE_DPOR_RUNS", "100")
    runs = int(selection)
    require(str(runs) == selection and 1 <= runs <= 10000, "DPOR sample must be in 1..=10000")
    probe = probe_path()
    target = sys.argv[1] if len(sys.argv) == 2 else os.environ.get("FPLINE_TESTLOG_OUT")
    if not target:
        scratch = os.environ.get("BIG_SCRATCH") or tempfile.gettempdir()
        target = Path(tempfile.mkdtemp(prefix="fpline-lab-", dir=scratch)) / "bd-029.ndjson"
    out = Path(target).absolute()
    out.parent.mkdir(parents=True, exist_ok=True)
    for destination in [out] + [child(out, role) for _, role in RANGES]:
        require(not os.path.lexists(destination), f"output already exists at {destination}")
    config = fixtures()
    stage = Path(tempfile.mkdtemp(prefix=".bd029-", dir=out.parent)) / "run.ndjson"
    now = datetime.datetime.now(datetime.timezone.utc)
    run_id = f"BD-029.{now:%Y%m%dT%H%M%S%fZ}.lab.{os.getpid()}"
    ts = now.isoformat(timespec="milliseconds").replace("+00:00", "Z")
    argv = [str(probe), "--exact", "bd029_probe_emit_e2e_log", "--ignored", "--nocapture",
            "--test-threads=1"]
    start = time.monotonic_ns()
    run = subprocess.run(argv, cwd=ROOT, capture_output=True, check=False, env=dict(
        os.environ, FPLINE_BD029_LOG_PATH=str(stage), FPLINE_BD029_DPOR_RUNS=selection,
        FPLINE_BD029_RUN_ID=run_id, FPLINE_BD029_TS=ts))
    elapsed = (time.monotonic_ns() - start) / 1_000_000
    if run.returncode:
        print(f"bd-029-e2e probe exited with code {run.returncode}", file=sys.stderr)
        if not stage.is_file():
            log_process_failure(stage, out, config[-1], argv, run.returncode, elapsed)
        else:
            read_log(stage, config[-2])
        for _, role in RANGES:
            partial = child(stage, role)
            if partial.is_file():
                read_log(partial, config[-2])
                os.link(partial, child(out, role))
        os.link(stage, out)
        print(f"failure evidence retained in {stage.parent}", file=sys.stderr)
        return run.returncode if run.returncode > 0 else 128 - run.returncode
    marker = b"FPLINE_BD029_SUMMARY:"
    lines = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
    require(len(lines) == 1, f"missing or duplicate probe result in {stage.parent}")
    result = validate_run(stage, json.loads(lines[0]), run_id, runs, config)
    # Publish the parent last. No existing evidence is replaced on a repeat run.
    for _, role in RANGES:
        os.link(child(stage, role), child(out, role))
    os.link(stage, out)
    print(json.dumps(result, sort_keys=True, separators=(",", ":")))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, IndexError, TypeError, AssertionError) as exc:
        print(f"bd-029-e2e validation failed ({exc})", file=sys.stderr)
        sys.exit(8)
