"""Independent reader for local staging evidence. No M1 acceptance is issued."""
import datetime
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile
import time

import bd_147_golden as oracle
from bd_031 import read_cas as read_object
import cargo_parent
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
BEAD = "BD-147"
GATE = "GATE-GYM-RESUME-01"
FILES = {
    "registry": "registries/refusals.toml",
    "gates": "registries/gates.toml",
    "stack_lock": "franken-stack.lock",
    "fixtures": "fixtures/gym/world/discovery.tsv",
    "reference": "tests/e2e/bd_147_golden.py",
    "catalog": "crates/fpline-coupon/tests/rule9/faults.rs",
    "probe": "crates/fpline-service/tests/e2e_bd_147.rs",
    "driver": "tests/e2e/bd_147.py",
    "script": "tests/e2e/bd_147.sh",
    "harness": "tests/e2e/testlog_v1.py",
    "oracle_cas": "tests/e2e/bd_031.py",
    "lab": "crates/fpline-lab/src/runner.rs",
    "storage": "crates/fpline-service/src/gym_storage.rs",
    "campaign": "crates/fpline-service/tests/gym_world/campaign.rs",
    "station": "crates/fpline-service/tests/gym_world/station.rs",
    "controls": "crates/fpline-service/tests/gym_world/controls.rs",
    "episode": "fixtures/gym/episode_spec/v0/discovery_episode.bin",
    "envelope": "fixtures/gym/action_envelope/v0/prepare_action.bin",
    "observation": "fixtures/gym/observation/v0/actor_claim_with_untrusted.bin",
    "step_result": "fixtures/gym/step_result/v0/evaluation_committed.bin",
    "lib": "crates/fpline-gym-world/src/lib.rs",
    "model": "crates/fpline-gym-world/src/model.rs",
    "journal": "crates/fpline-gym-world/src/journal.rs",
    "session": "crates/fpline-gym-world/src/session.rs",
    "engine": "crates/fpline-gym-world/src/engine.rs",
    "clock": "crates/fpline-gym-world/src/clock.rs",
}
CONTROLS = {
    "before_release": "admitted_turn_replay",
    "after_release": "discard_unpublished_release",
    "after_dispatch": "single_durable_cut",
    "after_cut": "committed_reply_replay",
}
LIBRARY = dict(library_digest=tl.blake3_bytes(b"bd147.local_resume_library.v1"),
               classes={k: dict(controls=[v], trials=1000) for k, v in CONTROLS.items()})
REFUSALS = (305, 560, 561, 603, 604, 605, 606, 607, 621)


def require(value, what):
    if not value:
        raise ValueError(what)


def decode(data, label):
    try:
        return json.loads(data)
    except (json.JSONDecodeError, UnicodeError) as exc:
        raise ValueError(f"V-02 malformed {label}") from exc


def read_cas(store, root):
    require(tl.BLAKE3_RE.fullmatch(root), "V-18 invalid CAS reference")
    manifest = store / "roots" / (root[7:] + ".root")
    raw = manifest.read_bytes()
    require(16 <= len(raw) <= 16 + 78 + 40 * 16
            and struct.unpack("<I", raw[-4:])[0] == oracle.crc32c(raw[12:-4]),
            "V-18 CAS manifest CRC32C")
    value = read_object(store, root)
    require(raw == manifest.read_bytes(), "V-18 CAS manifest changed")
    return value


def reference():
    answer = oracle.answer()
    header = "decision\tat\tlog\tactions\tobservations\tc0\tc1\ttf_scheduler\tmf_ops_lead"
    expected = [header]
    for row in answer:
        fields = [str(row[k]) for k in header.split("\t")[:7]]
        fields += [row["replies"].get(k, "-") for k in oracle.SEATS]
        expected.append("\t".join(fields))
    require((ROOT / FILES["fixtures"]).read_text().splitlines() == expected, "V-18 golden roots")
    return answer


def sources():
    pins = {k: tl.blake3_file(str(ROOT / path)) for k, path in FILES.items()}
    pins["mutation_library"] = LIBRARY["library_digest"]
    revision, _ = tl.commit_digest(str(ROOT), list(pins.values()))
    if revision != "snapshot":
        paths = [*FILES.values(), "tests/e2e/cargo_parent.py", "tests/e2e/bd_029.py"]
        for args in [["ls-files", "--error-unmatch", "--"], ["diff", "--quiet", revision, "--"]]:
            if subprocess.run(["git", *args, *paths], cwd=ROOT, capture_output=True,
                              timeout=60, check=False).returncode:
                revision = "snapshot"
                break
    if revision == "snapshot":
        revision += "-" + tl.blake3_hex(tl.canonical_json(sorted(pins.items())).encode())
    pins["commit"] = tl.blake3_bytes(revision.encode())
    return pins, revision


def fault(seed, i):
    name = tuple(CONTROLS)[(seed + seed//4 + i) % 4]
    return dict(library=LIBRARY["library_digest"], control=CONTROLS[name],
                trial=seed, **{"class": name})


def label(seed, i):
    return f"fault.local.{seed:04}.{i}.{fault(seed, i)['class']}"


def common(row, name, seed, decision):
    require(row["step"] == name and row["verdict"] == "PASS" and row["decision"] == decision
            and row["gate"] == GATE and row["stage"] is None and row["cmp"] == "eq"
            and row["tolerance_id"] is None and row["reason"] is None
            and row["expected"] == dict(row["observed"], src="spec:BD-147")
            and row["seed"] == dict(kind="lab", value=str(seed)), f"V-18 {name}")


def check_cut(row, seed, n, pins, answers):
    i = n-1
    name = label(seed, i)
    common(row, name, seed, "caught")
    require(row["fault"] == fault(seed, i) and row["refusal"] is None, f"V-10 {name}")
    inputs = row["inputs"]
    require(set(inputs) == {"fixtures", "initial", "first_schedule", "second_schedule"}
            and inputs["fixtures"] == pins["fixtures"]
            and inputs["initial"] == tl.blake3_bytes(f"local-trip-{seed}".encode())
            and inputs["first_schedule"] != inputs["second_schedule"], f"V-18 {name} case")
    fields = row["observed"]["v"]
    require(row["observed"]["t"] == "map" and len(fields) == 16, f"V-02 {name} fields")
    for key, val in dict(time=oracle.TIMES[n], decision=n, effects=2*n, open=5 if n < 3 else 0,
                         settled=0 if n < 3 else 5).items():
        require(fields[key] == dict(t="int", v=str(val)), f"V-18 {name} {key}")
    for key, val in dict(ended=n == 4, invalid=False, same_cut=True, integrated=False).items():
        require(fields[key] == dict(t="bool", v=val), f"V-18 {name} {key}")
    c0, c1 = oracle.columns(seed, n)
    for key, data in (("c0", c0), ("c1", c1)):
        require(fields[key] == dict(t="digest", v=tl.blake3_bytes(data)), f"V-18 {name} {key}")
    for key in ("actions", "observations", "log", *oracle.SEATS):
        if key == oracle.MF and seed % 4 == 3 and i == 1:
            require(fields[key] == dict(t="str", v="registered_timeout"), f"V-18 {name} fallback")
            continue
        require(fields[key]["t"] == "digest" and tl.BLAKE3_RE.fullmatch(fields[key]["v"]),
                f"V-18 {name} {key}")
        answer = answers[n]
        expected = answer["replies"][key] if key in oracle.SEATS else answer[key]
        require(fields[key]["v"] == "blake3:" + expected, f"V-18 {name} golden {key}")
    return inputs


def check(path, store, summary, run_id, pins, answers):
    require(summary["scope"] == "local_staging" and summary["integrated"] is False
            and (summary["episodes"], summary["crashes"], summary["timeouts"]) == (1000, 4000, 250),
            "V-18 local evidence cannot certify BD-328")
    data = path.read_bytes()
    registries = tl.TestlogRegistries(ROOT / "registries")
    required = frozenset(label(seed, i) for seed in range(1000) for i in range(4))
    flat, trace = tl.validate_log_bytes(
        data, expected_bead=BEAD, expected_bin_digests={}, log_path=path, registries=registries,
        fault_library=LIBRARY, require_fault_steps=required, cas_crash_pack=True)
    rows = [decode(line, "testlog row") for line in tl.ndjson_lines(data)]
    require(len(rows) == 4011 and rows[0]["run_id"] == run_id and rows[0]["inputs"] == pins
            and rows[-1]["verdict"] == "PASS", "V-18 incomplete local campaign")
    start = rows[0]["observed"]["v"]
    require(start["runner"] == tl.runner_identity() and start["build_profile"]["v"] == "m1"
            and start["determinism_lane"]["v"] == tl.detect_lane()
            and start["harness"]["v"] == tl.blake3_file(str(ROOT / "crates/fpline-coupon/schema/testlog-1.json")),
            "V-18 runner or schema")
    for seed in range(1000):
        expected = answers if seed == 0 else oracle.answer(seed)
        cases = [check_cut(rows[seed*4+n], seed, n, pins, expected) for n in range(1, 5)]
        require(all(case == cases[0] for case in cases), f"V-18 changed case at {seed}")
    for code, row in zip(REFUSALS, rows[4001:-1], strict=True):
        common(row, f"refusal.{code}", code, "refused")
        require(row["fault"] is None and row["refusal"]["code"] == f"FPLINE-REF-{code}"
                and row["observed"] == dict(t="int", v=str(code))
                and row["inputs"] == dict(fixtures=pins["fixtures"]), f"V-09 refusal {code}")
    require(read_cas(store, summary["log_digest"]) == data and summary["raw_log_digest"] == flat
            and summary["trace_digest"] == trace, "V-18 stored witness differs")
    report = decode(read_cas(store, summary["validator_report"]), "validator report")
    require(report["valid"] is True and report["log_digest"] == flat and report["failures"] == []
            and report["counts"] == dict(n="4009", **{"pass": "4009"}, fail="0", not_run="0")
            and report["cas_root"] == summary["log_digest"] and report["trace_digest"] == trace,
            "V-18 validator receipt")
    return dict(summary, gate=GATE, eligible=False, records=len(rows), store=str(store), run_id=run_id)

def process_failure(path, target, pins, revision, argv, rc, elapsed):
    binary = tl.blake3_file(argv[0])
    base = dict(pins, **{"bin:episode": binary})
    writer = tl.TestlogWriter(BEAD, str(ROOT), __file__, "m1", base, revision,
                              replay_argv=["bash", FILES["script"]])
    execution = dict(bin="episode", bin_digest=binary, argv=argv, env={},
                     exit=rc if rc >= 0 else None, signal=-rc if rc < 0 else None,
                     outcome="exit_no_envelope" if rc >= 0 else "signal", envelope_digest=None,
                     envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
    writer.emit(step="exec.episode", inputs={"bin:episode": binary}, expected=None,
                observed=dict(t="int", v=str(rc)), cmp_op="none", verdict="FAIL",
                decision="rejected", reason="episode probe failed before producing evidence",
                refusal=None, fault=None, exec_rec=execution, elapsed_ms=elapsed)
    result = writer.finish_and_write(str(path))
    pack = tl.crash_pack_path(path, writer.run_id)
    require(pack.is_file(), "V-21 missing failure pack")
    os.link(pack, tl.crash_pack_path(target, writer.run_id))
    print(tl.canonical_json(dict(result, log_path=str(target), eligible=False)))


def probe():
    selected = os.environ.get("FPLINE_BD147_PROBE_BIN")
    if not selected and os.environ.get("XTASK_BIN") == "/usr/bin/false":
        return "/usr/bin/false"
    require(selected, "the e2e_bd_147 Cargo integration probe is required")
    parent = cargo_parent.executable()
    require(parent == Path(selected).absolute() and cargo_parent.profile_dir(parent)
            and parent.name.startswith("e2e_bd_147-"), "V-12 unexpected Cargo probe")
    return str(parent)


def main():
    require(len(sys.argv) <= 2, "expected at most one output path")
    binary = probe()
    target = sys.argv[1] if len(sys.argv) == 2 else os.environ.get("FPLINE_TESTLOG_OUT")
    if not target:
        scratch = os.environ.get("BIG_SCRATCH") or tempfile.gettempdir()
        target = Path(tempfile.mkdtemp(prefix="bd147-", dir=scratch)) / "episode.ndjson"
    out = Path(target).absolute()
    out.parent.mkdir(parents=True, exist_ok=True)
    store = out.with_name(out.name + ".cas")
    require(not os.path.lexists(out) and not os.path.lexists(store), "evidence destination exists")
    pins, revision = sources()
    answers = reference()
    stage = Path(tempfile.mkdtemp(prefix=".bd147-", dir=out.parent)) / "local.ndjson"
    now = datetime.datetime.now(datetime.timezone.utc)
    run_id = f"BD-147.{now:%Y%m%dT%H%M%S%fZ}.local.{os.getpid()}"
    argv = [binary, "--exact", "bd147_local_probe", "--ignored", "--nocapture", "--test-threads=1"]
    runner = {"FPLINE_BD147_" + k.upper(): v["v"] for k, v in tl.runner_identity()["v"].items()}
    env = dict(os.environ, **runner, FPLINE_BD147_REVISION=revision, FPLINE_BD147_LANE=tl.detect_lane(),
               FPLINE_BD147_RUN_ID=run_id, FPLINE_BD147_TS=now.isoformat(timespec="milliseconds").replace("+00:00", "Z"),
               FPLINE_BD147_LOG_PATH=str(stage), FPLINE_BD147_STORE=str(store))
    start = time.monotonic_ns()
    result = subprocess.run(argv, cwd=ROOT, capture_output=True, timeout=3600, check=False, env=env)
    elapsed = (time.monotonic_ns() - start) / 1_000_000
    if result.returncode:
        print(f"BD-147 probe exited {result.returncode}, retained evidence at {stage.parent}", file=sys.stderr)
        if result.stderr:
            print(result.stderr.decode(errors="replace")[-2000:], file=sys.stderr)
        if not stage.is_file():
            process_failure(stage, out, pins, revision, argv, result.returncode, elapsed)
        else:
            tl.validate_log_bytes(stage.read_bytes(), expected_bead=BEAD, expected_bin_digests={},
                                  fault_library=LIBRARY, cas_crash_pack=True)
        os.link(stage, out)
        return 8
    marker = b"FPLINE_BD147_SUMMARY:"
    lines = [line.split(marker, 1)[1] for line in result.stdout.splitlines() if marker in line]
    require(len(lines) == 1, "V-18 missing or duplicate local receipt")
    checked = check(stage, store, decode(lines[0], "local receipt"), run_id, pins, answers)
    os.link(stage, out)
    print(tl.canonical_json(checked))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, IndexError, TypeError, AssertionError, struct.error,
            subprocess.TimeoutExpired) as exc:
        rule = re.search(r"\bV-\d\d\b", str(exc))
        print(f"log_invalid:{rule[0] if rule else 'V-02'} {exc}", file=sys.stderr)
        sys.exit(8)
