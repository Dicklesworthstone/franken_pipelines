"""BD-020 fixture/protocol smoke; this does not issue a delivery gate receipt."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

import testlog_v1 as tl

ROOT = Path(os.environ["FPLINE_E2E_REPO_ROOT"])
BIN = Path(os.environ["FPLINE_E2E_PROBE_BIN"]).resolve()
LOG = Path(os.environ["FPLINE_E2E_LOG_PATH"])
FIXTURES = ROOT / "fixtures/golden/envelope/v1"
SCRIPT = os.environ["FPLINE_E2E_SCRIPT_PATH"]
os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "none")
digests = {
    "bin:fpline_envelope_test": tl.blake3_file(str(BIN)),
    "fixtures": tl.blake3_file(str(FIXTURES / "manifest.json")),
    "registry": tl.blake3_file(str(ROOT / "registries/budgets.toml")),
    "schema": tl.blake3_file(str(FIXTURES / "schema.json")),
    "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock")),
    "driver": tl.blake3_file(__file__),
}
label, commit = tl.commit_digest(str(ROOT), list(digests.values()))
digests["commit"] = commit
writer = tl.TestlogWriter("BD-020", str(ROOT), SCRIPT, "m0-library-contract", digests, label)

def emit(step, passed, elapsed, reason=None, execution=None, seed=None, fault=None):
    writer.emit(
        step=step, inputs=digests, expected={"t": "bool", "v": True, "src": "spec:FMT-ENV-1/BD-020"},
        observed={"t": "bool", "v": passed}, cmp_op="eq",
        verdict="PASS" if passed else "FAIL", decision="measured",
        reason=None if passed else reason, refusal=None, fault=fault,
        exec_rec=execution, elapsed_ms=elapsed, seed=seed,
    )

started = time.monotonic_ns()
try:
    manifest = json.loads((FIXTURES / "manifest.json").read_text())
    for group in ("files", "invalid_files"):
        for name, hashes in manifest.get(group, {}).items():
            raw = (FIXTURES / name).read_bytes()
            if hashlib.sha256(raw).hexdigest() != hashes["sha256"]:
                raise ValueError(f"{name}: SHA-256 fixture digest mismatch")
            if tl.blake3_hex(raw) != hashes["blake3"]:
                raise ValueError(f"{name}: BLAKE3 fixture digest mismatch")
    emit("fixtures.digests", True, (time.monotonic_ns() - started) / 1e6)
except (AssertionError, OSError, ValueError) as error:
    emit("fixtures.digests", False, (time.monotonic_ns() - started) / 1e6, str(error))

probes = [
    ("goldens.roundtrip", "independent_golden_bytes_and_digests"),
    ("flags.mutations", "every_flag_rejects_true_missing_and_numeric_values"),
    ("framing.negative", "duplicate_fields_and_abnormal_framing_refuse"),
    ("exports.seeded", "seeded_export_mutations_preserve_exact_payloads"),
]
for step, probe in probes:
    args = ["--exact", probe, "--ignored", "--nocapture"]
    started = time.monotonic_ns()
    try:
        process = subprocess.run(
            [str(BIN), *args], cwd=ROOT, text=True, capture_output=True,
            check=False, timeout=120,
        )
        passed = process.returncode == 0 and f"BD020_OK:{probe}" in process.stdout
        signal = -process.returncode if process.returncode < 0 else None
        execution = {
            "bin": "fpline_envelope_test",
            "bin_digest": digests["bin:fpline_envelope_test"],
            "argv": ["fpline_envelope_test", *args], "env": tl.allowlisted_env(),
            "exit": process.returncode if signal is None else None, "signal": signal,
            "outcome": "signal" if signal is not None else "exit_no_envelope",
            "envelope_digest": None, "envelope_event": None,
            "anchor_before": None, "anchor_after": None, "certs": [],
        }
        reason = None if passed else f"Compiled probe {probe} failed or returned no completion marker."
        if not passed:
            print(f"{probe}:\n{process.stdout}\n{process.stderr}", file=sys.stderr)
    except (OSError, subprocess.TimeoutExpired) as error:
        passed, execution, reason = False, None, str(error)
    seed = {"kind": "generator", "value": str(0xBD0000205EED0001)} if step == "exports.seeded" else None
    emit(step, passed, (time.monotonic_ns() - started) / 1e6, reason, execution, seed)

LOG.parent.mkdir(parents=True, exist_ok=True)
summary = writer.finish_and_write(str(LOG))
print(json.dumps(summary, sort_keys=True))
sys.exit(0 if writer.step_fail == 0 and writer.step_not_run == 0 else 1)
