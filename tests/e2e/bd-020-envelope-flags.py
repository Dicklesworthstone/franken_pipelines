"""Run FMT-ENV-1 goldens and retain a digest-bound golden-stage evidence package."""
import copy
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import time

from bd020_schema import EnvelopeSchema, InvalidFrame, load_frame, load_json
import testlog_v1 as tl

ROOT = Path(os.environ["FPLINE_E2E_REPO_ROOT"])
BIN = Path(os.environ["FPLINE_E2E_PROBE_BIN"]).resolve()
LOG = Path(os.environ["FPLINE_E2E_LOG_PATH"])
FIXTURES = ROOT / "fixtures/golden/envelope/v1"
SCRIPT = os.environ["FPLINE_E2E_SCRIPT_PATH"]
GATE = "GATE-CORE-02"
STAGE = GATE + "/M0/golden"
BUILD_PROFILE = "library-contract"
SOURCE = "spec:FMT-ENV-1/BD-020"
POPULATION = 10_000
os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "none")


def digest(value):
    return tl.blake3_bytes(tl.canonical_json(value).encode("utf-8"))


def pins():
    rule_paths = (
        "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
        "crates/fpline-envelope/CONTRACT.md",
        "docs/delivery/decisions/odr_profile_activation_20261202_01.md",
        "planning/draft/REGISTRIES.md",
    )
    runner_paths = [SCRIPT, __file__, tl.__file__, str(Path(__file__).with_name("bd020_schema.py"))]
    flags = ROOT / "registries/flags.toml"
    if not flags.is_file():
        flags = ROOT / "planning/draft/REGISTRIES.md"
    return {
        "bin:fpline_envelope_test": tl.blake3_file(str(BIN)),
        "fixtures": tl.blake3_file(str(FIXTURES / "manifest.json")),
        "registry": tl.blake3_file(str(ROOT / "registries/budgets.toml")),
        "flag_registry": tl.blake3_file(str(flags)),
        "schema": tl.blake3_file(str(FIXTURES / "schema.json")),
        "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock")),
        "profiles": tl.blake3_file(str(ROOT / "registries/build_profiles.toml")),
        "rules": digest({path: tl.blake3_file(str(ROOT / path)) for path in rule_paths}),
        "runner": digest({Path(path).name: tl.blake3_file(path) for path in runner_paths}),
    }


def candidate_identity(input_pins):
    revision, revision_digest = tl.commit_digest(str(ROOT), list(input_pins.values()))
    compiled = os.environ.get("FPLINE_E2E_BUILD_SOURCE", "")
    if revision == "snapshot":
        if not (ROOT / ".git").exists() and re.fullmatch(r"[0-9a-f]{40}", compiled):
            return compiled, tl.blake3_bytes(compiled.encode("ascii")), "rch_build_source"
        return None, revision_digest, "unbound_snapshot"
    if compiled == revision and re.fullmatch(r"[0-9a-f]{40}", compiled):
        return revision, revision_digest, "matching_rch_build_source"
    if compiled:
        return revision, revision_digest, "build_source_mismatch"
    return revision, revision_digest, "checkout_observed"


def emit(writer, step, passed, elapsed, reason=None, execution=None, seed=None,
         fault=None, expected=None, observed=None):
    writer.emit(
        step=step, inputs=writer.records[0]["inputs"],
        expected=expected if expected is not None else {"t": "bool", "v": True, "src": SOURCE},
        observed=observed if observed is not None else {"t": "bool", "v": passed}, cmp_op="eq",
        verdict="PASS" if passed else "FAIL", decision="measured",
        reason=None if passed else reason, refusal=None, fault=fault,
        exec_rec=execution, elapsed_ms=elapsed, seed=seed, gate=GATE, stage=STAGE,
    )


def count_map(counts):
    return {"t": "map", "v": {key: {"t": "int", "v": str(count)} for key, count in counts.items()}}


def inspect_fixtures():
    manifest = load_json((FIXTURES / "manifest.json").read_bytes())
    positive = manifest["files"].keys() - {"schema.json"}
    negative = manifest["invalid_files"].keys()
    on_disk = {str(path.relative_to(FIXTURES)) for path in FIXTURES.rglob("*.ndjson")}
    if not positive or not negative or positive & negative or positive | negative != on_disk:
        raise ValueError("manifest does not identify exactly every positive and negative frame")
    for group in ("files", "invalid_files"):
        for name, hashes in manifest[group].items():
            raw = (FIXTURES / name).read_bytes()
            if hashlib.sha256(raw).hexdigest() != hashes["sha256"]:
                raise ValueError(f"{name}: SHA-256 fixture digest mismatch")
            if tl.blake3_hex(raw) != hashes["blake3"]:
                raise ValueError(f"{name}: BLAKE3 fixture digest mismatch")

    schema = EnvelopeSchema(load_json((FIXTURES / "schema.json").read_bytes()))
    for name in sorted(positive):
        frame = load_frame((FIXTURES / name).read_bytes())
        try:
            schema.validate(frame)
        except InvalidFrame as error:
            raise ValueError(f"{name}: {error}") from error
        for flag in frame["flags"]:
            for substitute in (True, 0):
                changed = copy.deepcopy(frame)
                changed["flags"][flag] = substitute
                expect_invalid(schema, changed, f"{name}: {flag}={substitute!r}")
            changed = copy.deepcopy(frame)
            del changed["flags"][flag]
            expect_invalid(schema, changed, f"{name}: missing {flag}")
    for name in sorted(negative):
        expect_invalid(schema, load_frame((FIXTURES / name).read_bytes()), name)
    return len(positive), len(negative)


def expect_invalid(schema, instance, case):
    try:
        schema.validate(instance)
    except InvalidFrame:
        return
    raise ValueError(f"{case}: invalid frame passed the shipped schema")


def measure_probes(writer, input_pins):
    probes = [
        ("goldens.roundtrip", "independent_golden_bytes_and_digests"),
        ("flags.mutations", "every_flag_rejects_true_missing_and_numeric_values"),
        ("framing.negative", "duplicate_fields_and_abnormal_framing_refuse"),
        ("paging.append", "capped_page_continues_the_pinned_cut_after_append"),
        ("exports.seeded", "seeded_export_mutations_preserve_exact_payloads"),
    ]
    for step, probe in probes:
        args = ["--exact", probe, "--ignored", "--nocapture"]
        started = time.monotonic_ns()
        counts = None
        try:
            process = subprocess.run(
                [str(BIN), *args], cwd=ROOT, text=True, capture_output=True,
                check=False, timeout=120,
            )
            marker = f"BD020_OK:{probe}"
            passed = process.returncode == 0 and any(line.endswith(marker) for line in process.stdout.splitlines())
            signal = -process.returncode if process.returncode < 0 else None
            execution = {
                "bin": "fpline_envelope_test",
                "bin_digest": input_pins["bin:fpline_envelope_test"],
                "argv": ["fpline_envelope_test", *args], "env": tl.allowlisted_env(),
                "exit": process.returncode if signal is None else None, "signal": signal,
                "outcome": "signal" if signal is not None else "exit_no_envelope",
                "envelope_digest": None, "envelope_event": None,
                "anchor_before": None, "anchor_after": None, "certs": [],
            }
            if step == "exports.seeded":
                matches = re.findall(r"\bBD020_COUNTS:(\d+),(\d+),(\d+)$", process.stdout, re.MULTILINE)
                if len(matches) == 1:
                    keys = ("population", "true_rejected", "missing_rejected")
                    counts = dict(zip(keys, map(int, matches[0]), strict=True))
            reason = f"Compiled probe {probe} failed or returned no completion marker."
            if not passed:
                print(f"{probe}:\n{process.stdout}\n{process.stderr}", file=sys.stderr)
        except (OSError, subprocess.TimeoutExpired) as error:
            passed, execution, reason = False, None, str(error)
        elapsed = (time.monotonic_ns() - started) / 1e6
        if step == "exports.seeded":
            expected = dict.fromkeys(("population", "true_rejected", "missing_rejected"), POPULATION)
            complete = counts == expected
            emit(writer, step, passed and complete, elapsed,
                 reason if not passed else "seeded export counts disagree with the required population",
                 execution, {"kind": "generator", "value": str(0xBD0000205EED0001)},
                 expected=count_map(expected) | {"src": SOURCE},
                 observed=count_map(counts or {}),
                 fault={"class": "true_and_missing_flags", "library": input_pins["fixtures"],
                        "trial": 0, "control": "Envelope::decode_line" if passed and complete else "missed"})
        else:
            emit(writer, step, passed, elapsed, reason, execution)


def canonical_trace(records):
    trace = [{k: v for k, v in row.items() if k not in ("ts", "run_id", "elapsed_ms", "crash_pack")}
             for row in records]
    observed = trace[0]["observed"]
    stable = {k: v for k, v in observed["v"].items() if k not in ("host", "runner")}
    trace[0]["observed"] = observed | {"v": stable}
    return ("\n".join(map(tl.canonical_json, trace)) + "\n").encode("utf-8")


def retain_receipt(summary, records, input_pins, revision, identity):
    raw_log = LOG.read_bytes()
    directory = LOG.parent / summary["run_id"]
    objects = directory / "cas-import"
    objects.mkdir(parents=True)
    citations = {}
    for kind, payload in (("log", raw_log), ("trace", canonical_trace(records))):
        expected = summary[f"{kind}_digest"]
        if tl.blake3_bytes(payload) != expected:
            raise ValueError(f"{kind} bytes disagree with the FMT-TESTLOG-1 validator")
        dest = objects / expected.removeprefix("blake3:")
        with dest.open("xb") as output:
            output.write(payload)
        if tl.blake3_file(str(dest)) != expected:
            raise ValueError(f"{kind} CAS import bytes disagree with the expected digest")
        citations[kind] = {"digest": expected, "path": str(dest)}
    receipt = {
        "schema": "fpline.golden_stage_receipt/1",
        "gate_id": GATE, "stage_id": STAGE, "stage_kind": "golden", "acceptance_class": "pass",
        "verdict": "NOT-RUN", "eligible": False,
        "library_verdict": summary["verdict"], "build_profile": BUILD_PROFILE,
        "eligibility_reason": "The library probe supplies no resolved shipped profile. A NOT-ACTIVE M0 profile cannot contribute a golden witness.",
        "candidate_commit": revision, "candidate_identity": identity,
        "candidate_digest": input_pins["commit"], "profiles_digest": input_pins["profiles"],
        "registry_digest": input_pins["flag_registry"], "shipped_profiles": [],
        "schemas": {"FMT-ENV-1/v1": input_pins["schema"]}, "rules_digest": input_pins["rules"],
        "inputs": input_pins, "anchor": digest(input_pins), "run_id": summary["run_id"],
        "log_digest": summary["log_digest"], "trace_digest": summary["trace_digest"],
        "cas_import": {"state": "pending", "objects": citations},
    }
    path = directory / "golden-stage.json"
    payload = (tl.canonical_json(receipt) + "\n").encode("utf-8")
    with path.open("xb") as output:
        output.write(payload)
    return {"receipt_path": str(path), "receipt_digest": tl.blake3_bytes(payload), "receipt": receipt}


def main():
    input_pins = pins()
    revision, commit, identity = candidate_identity(input_pins)
    input_pins["commit"] = commit
    # testlog V-10 checks each fault record's library against this pin; the seeded export names the fixtures.
    input_pins["mutation_library"] = input_pins["fixtures"]
    writer = tl.TestlogWriter("BD-020", str(ROOT), SCRIPT, BUILD_PROFILE, input_pins,
                              revision or "snapshot")
    started = time.monotonic_ns()
    try:
        positive, negative = inspect_fixtures()
        counts = {"positive_frames": positive, "negative_frames": negative}
        emit(writer, "fixtures.validate", True, (time.monotonic_ns() - started) / 1e6,
             expected=count_map(counts) | {"src": SOURCE}, observed=count_map(counts))
    except (AssertionError, KeyError, OSError, TypeError, ValueError) as error:
        emit(writer, "fixtures.validate", False, (time.monotonic_ns() - started) / 1e6, str(error))
    measure_probes(writer, input_pins)
    summary = writer.finish_and_write(str(LOG))
    summary.update(retain_receipt(summary, writer.records, input_pins, revision, identity))
    print(tl.canonical_json(summary))
    return int(summary["verdict"] != "PASS")


if __name__ == "__main__":
    sys.exit(main())
