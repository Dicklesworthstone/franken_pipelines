#!/usr/bin/env bash
# BD-001 end-to-end workspace scaffold and roster admission script.
# Emits canonical FMT-TESTLOG-1 (`fpline.testlog/1`) NDJSON records, self-validates
# every emitted record (BD-042 pre-harness requirement), and cites exact BLAKE3 digests.
# Never logs secrets, credentials, or licence permission prose.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"

if [[ -n "${XTASK_BIN:-}" ]]; then
    RESOLVED_XTASK="$XTASK_BIN"
else
    cargo build -p xtask --manifest-path "$REPO_ROOT/Cargo.toml" >&2
    TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}"
    RESOLVED_XTASK="$TARGET_DIR/debug/xtask"
fi

if [[ ! -x "$RESOLVED_XTASK" ]]; then
    echo "bd-001-e2e: xtask binary not found or not executable at $RESOLVED_XTASK" >&2
    exit 1
fi

SCRATCH_BASE="${BIG_SCRATCH:-${TMPDIR:-/tmp}}"
mkdir -p "$SCRATCH_BASE"
WORK_DIR="$(mktemp -d "$SCRATCH_BASE/fpline-bd001.XXXXXX")"
cleanup() {
    rm -rf "$WORK_DIR"
}
trap cleanup EXIT

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_XTASK_BIN="$RESOLVED_XTASK"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/bd-001-workspace-roster.sh"
export FPLINE_E2E_WORK_DIR="$WORK_DIR"
export FPLINE_E2E_LOG_OUT="${FPLINE_TESTLOG_OUT:-$SCRATCH_BASE/bd-001-workspace-roster-$$.ndjson}"

python3 - <<'PY'
import datetime
import hashlib
import json
import os
import platform
import re
import socket
import subprocess
import sys
import time
import unicodedata
from pathlib import Path

REPO_ROOT = Path(os.environ["FPLINE_E2E_REPO_ROOT"])
XTASK_BIN = Path(os.environ["FPLINE_E2E_XTASK_BIN"])
SCRIPT_PATH = Path(os.environ["FPLINE_E2E_SCRIPT_PATH"])
WORK_DIR = Path(os.environ["FPLINE_E2E_WORK_DIR"])
LOG_OUT = Path(os.environ["FPLINE_E2E_LOG_OUT"])

EXPECTED_KEYS = [
    "schema",
    "ts",
    "run_id",
    "seq",
    "bead",
    "gate",
    "stage",
    "step",
    "seed",
    "inputs",
    "inputs_digest",
    "expected",
    "observed",
    "cmp",
    "tolerance_id",
    "verdict",
    "decision",
    "reason",
    "refusal",
    "fault",
    "exec",
    "vt_ns",
    "elapsed_ms",
    "crash_pack",
]

STEP_RE = re.compile(r"^[a-z0-9_]+(\.[a-z0-9_]+)*$")
RUN_ID_RE = re.compile(r"^[A-Za-z0-9._:-]{8,128}$")
DIGEST_RE = re.compile(r"^(blake3|sha256):[0-9a-f]{64}$")
TS_RE = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$")


def now_utc_ms() -> str:
    dt = datetime.datetime.now(datetime.timezone.utc)
    return dt.strftime("%Y-%m-%dT%H:%M:%S.") + f"{dt.microsecond // 1000:03d}Z"


def canonical_json(obj) -> str:
    raw = json.dumps(obj, ensure_ascii=False, separators=(",", ":"), sort_keys=False)
    return unicodedata.normalize("NFC", raw)


def blake3_bytes(data: bytes) -> str:
    res = subprocess.run(
        [str(XTASK_BIN), "check-scaffold", "--blake3", "-"],
        input=data,
        capture_output=True,
        check=True,
    )
    digest = res.stdout.decode("utf-8").strip()
    if not DIGEST_RE.match(digest):
        raise RuntimeError(f"invalid blake3 output from xtask: {digest!r}")
    return digest


def blake3_file(path: Path) -> str:
    res = subprocess.run(
        [str(XTASK_BIN), "check-scaffold", "--blake3", str(path)],
        capture_output=True,
        check=True,
    )
    digest = res.stdout.decode("utf-8").strip()
    if not DIGEST_RE.match(digest):
        raise RuntimeError(f"invalid blake3 output for {path}: {digest!r}")
    return digest


def git_head_digest() -> str:
    res = subprocess.run(
        ["git", "-C", str(REPO_ROOT), "rev-parse", "HEAD"],
        capture_output=True,
        text=True,
    )
    head_str = res.stdout.strip() if res.returncode == 0 else "uncommitted"
    return "sha256:" + hashlib.sha256(head_str.encode("utf-8")).hexdigest()


def detect_lane() -> str:
    sysname = platform.system().lower()
    machine = platform.machine().lower()
    if sysname == "darwin" and machine in ("arm64", "aarch64"):
        return "aarch64-darwin"
    if sysname == "linux" and machine in ("x86_64", "amd64"):
        return "x86_64-linux"
    return f"{machine}-{sysname}"


def allowed_env() -> dict:
    out = {}
    for k in sorted(os.environ.keys()):
        if k in ("TZ", "LANG") or (
            k.startswith("FPLINE_")
            and not any(s in k.upper() for s in ("TOKEN", "SECRET", "KEY", "PASS"))
            and not k.startswith("FPLINE_E2E_")
        ):
            out[k] = os.environ[k]
    return out


BIN_DIGEST = blake3_file(XTASK_BIN)
HARNESS_DIGEST = blake3_file(SCRIPT_PATH)
RUN_STAMP = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
RUN_SUFFIX = hashlib.sha256(
    f"{RUN_STAMP}:{os.getpid()}:{time.monotonic_ns()}".encode("utf-8")
).hexdigest()[:8]
RUN_ID = f"BD-001.{RUN_STAMP}.{RUN_SUFFIX}"

records = []
step_pass = 0
step_fail = 0
step_not_run = 0
forbidden_tokens_for_redaction_check = []


def make_record(
    step: str,
    inputs: dict,
    expected,
    observed,
    cmp_op: str,
    verdict: str,
    decision: str,
    reason,
    exec_rec,
    elapsed_ms: float,
    refusal=None,
    fault=None,
    crash_pack=None,
):
    sorted_inputs = {k: inputs[k] for k in sorted(inputs.keys())}
    inputs_digest = blake3_bytes(canonical_json(sorted_inputs).encode("utf-8"))
    rec = {
        "schema": "fpline.testlog/1",
        "ts": now_utc_ms(),
        "run_id": RUN_ID,
        "seq": len(records),
        "bead": "BD-001",
        "gate": None,
        "stage": None,
        "step": step,
        "seed": {"kind": "none", "value": None},
        "inputs": sorted_inputs,
        "inputs_digest": inputs_digest,
        "expected": expected,
        "observed": observed,
        "cmp": cmp_op,
        "tolerance_id": None,
        "verdict": verdict,
        "decision": decision,
        "reason": reason,
        "refusal": refusal,
        "fault": fault,
        "exec": exec_rec,
        "vt_ns": None,
        "elapsed_ms": round(max(0.0, elapsed_ms), 3),
        "crash_pack": crash_pack,
    }
    records.append(rec)
    return rec


def run_xtask(argv: list) -> tuple:
    env_allow = allowed_env()
    t0 = time.monotonic_ns()
    proc = subprocess.run(
        [str(XTASK_BIN), *argv],
        cwd=str(REPO_ROOT),
        capture_output=True,
        text=True,
    )
    elapsed_ms = (time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = proc.returncode if proc.returncode >= 0 else None
    exec_rec = {
        "bin": "xtask",
        "bin_digest": BIN_DIGEST,
        "argv": argv,
        "env": env_allow,
        "exit": exit_code,
        "signal": sig,
        "outcome": "signal" if sig is not None else "exit_no_envelope",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }
    return proc.returncode, proc.stdout, proc.stderr, exec_rec, elapsed_ms


def record_step_outcome(
    step: str,
    inputs: dict,
    expected_outcome: str,
    observed_outcome: str,
    exec_rec,
    elapsed_ms: float,
    extra_check_ok: bool = True,
    fail_reason: str = "",
    fault_class: str = "",
    fault_control: str = "",
):
    global step_pass, step_fail
    ok = (observed_outcome == expected_outcome) and extra_check_ok
    verdict = "PASS" if ok else "FAIL"
    if ok:
        step_pass += 1
        reason = None
    else:
        step_fail += 1
        reason = (fail_reason or f"expected {expected_outcome}, observed {observed_outcome}")[:512]
    fault_obj = None
    decision_val = observed_outcome
    if fault_class:
        caught = (observed_outcome == "refused") and extra_check_ok
        decision_val = "caught" if caught else "missed"
        fault_obj = {
            "class": fault_class,
            "library": HARNESS_DIGEST,
            "trial": 0,
            "control": fault_control if caught else "missed",
        }
    make_record(
        step=step,
        inputs=inputs,
        expected={
            "t": "enum",
            "of": "check_outcome",
            "v": expected_outcome,
            "src": "spec:BD-001",
        },
        observed={"t": "enum", "of": "check_outcome", "v": observed_outcome},
        cmp_op="eq",
        verdict=verdict,
        decision=decision_val,
        reason=reason,
        exec_rec=exec_rec,
        elapsed_ms=elapsed_ms,
        fault=fault_obj,
    )


# ----------------------------------------------------------------------------
# seq 0: run.start
# ----------------------------------------------------------------------------
t_start = time.monotonic_ns()
start_inputs = {
    "bin:xtask": BIN_DIGEST,
    "commit": git_head_digest(),
    "fixtures": blake3_file(REPO_ROOT / "data/fixtures/bd-001/manifest.toml"),
    "registry": blake3_file(REPO_ROOT / "data/fixtures/bd-001/build_profiles.toml"),
    "stack_lock": blake3_file(REPO_ROOT / "franken-stack.lock"),
}
start_observed = {
    "t": "map",
    "v": {
        "build_profile": {"t": "str", "v": "scaffold-only"},
        "determinism_lane": {"t": "str", "v": detect_lane()},
        "harness": {"t": "digest", "v": blake3_file(SCRIPT_PATH)},
        "host": {"t": "str", "v": socket.gethostname()},
        "runner": {
            "t": "map",
            "v": {
                "model_family": {
                    "t": "str",
                    "v": os.environ.get("FPLINE_RUNNER_MODEL_FAMILY", "unspecified"),
                },
                "odr": {
                    "t": "str",
                    "v": os.environ.get("FPLINE_RUNNER_ODR", "none"),
                },
                "operator": {
                    "t": "str",
                    "v": os.environ.get("FPLINE_RUNNER_OPERATOR", "owner"),
                },
            },
        },
    },
}
make_record(
    step="run.start",
    inputs=start_inputs,
    expected=None,
    observed=start_observed,
    cmp_op="none",
    verdict="PASS",
    decision="none",
    reason=None,
    exec_rec=None,
    elapsed_ms=(time.monotonic_ns() - t_start) / 1_000_000.0,
)

# ----------------------------------------------------------------------------
# Step 1: standalone scaffold checks for both targets
# ----------------------------------------------------------------------------
for step_name, triple in [
    ("scaffold.target_linux", "x86_64-unknown-linux-gnu"),
    ("scaffold.target_macos", "aarch64-apple-darwin"),
]:
    target_fixture = REPO_ROOT / "data/fixtures/bd-001/targets" / f"{triple}.toml"
    rc, stdout, stderr, exec_rec, ms = run_xtask(
        ["check-scaffold", "--root", str(REPO_ROOT), "--target", triple, "--allow-populated-lock", "--json"]
    )
    obs = "accepted" if rc == 0 else "refused"
    record_step_outcome(
        step=step_name,
        inputs={
            "root_cargo": blake3_file(REPO_ROOT / "Cargo.toml"),
            "stack_lock": blake3_file(REPO_ROOT / "franken-stack.lock"),
            "target_fixture": blake3_file(target_fixture),
            "toolchain": blake3_file(REPO_ROOT / "rust-toolchain.toml"),
        },
        expected_outcome="accepted",
        observed_outcome=obs,
        exec_rec=exec_rec,
        elapsed_ms=ms,
        fail_reason=stderr.strip(),
    )

# ----------------------------------------------------------------------------
# Step 2: verify empty-lock scaffold fixture (positive + negative) and golden toolchain diff
# ----------------------------------------------------------------------------
empty_lock_fixture = REPO_ROOT / "data/fixtures/bd-001/stack-lock-empty.toml"
empty_lock_ws = WORK_DIR / "empty-lock-scaffold"
empty_lock_ws.mkdir(parents=True, exist_ok=True)
(empty_lock_ws / "Cargo.toml").write_text(
    '[workspace]\nresolver = "3"\nmembers = []\n\n[workspace.package]\npublish = false\n',
    encoding="utf-8",
)
(empty_lock_ws / "rust-toolchain.toml").write_bytes((REPO_ROOT / "rust-toolchain.toml").read_bytes())
(empty_lock_ws / "franken-stack.lock").write_bytes(empty_lock_fixture.read_bytes())

rc, stdout, stderr, exec_rec, ms = run_xtask(
    ["check-scaffold", "--root", str(empty_lock_ws), "--skip-fixtures", "--json"]
)
obs = "accepted" if rc == 0 else "refused"
record_step_outcome(
    step="golden.lock_empty_scaffold",
    inputs={
        "empty_lock_fixture": blake3_file(empty_lock_fixture),
        "toolchain": blake3_file(REPO_ROOT / "rust-toolchain.toml"),
    },
    expected_outcome="accepted",
    observed_outcome=obs,
    exec_rec=exec_rec,
    elapsed_ms=ms,
    extra_check_ok=("FPLINE-REF-" not in (stdout + stderr)),
    fail_reason=stderr.strip(),
)

nonempty_lock_ws = WORK_DIR / "nonempty-lock-scaffold"
nonempty_lock_ws.mkdir(parents=True, exist_ok=True)
(nonempty_lock_ws / "Cargo.toml").write_bytes((empty_lock_ws / "Cargo.toml").read_bytes())
(nonempty_lock_ws / "rust-toolchain.toml").write_bytes((REPO_ROOT / "rust-toolchain.toml").read_bytes())
nonempty_lock_file = nonempty_lock_ws / "franken-stack.lock"
nonempty_lock_file.write_text(
    empty_lock_fixture.read_text(encoding="utf-8") + '\n[[foundation]]\nid = "FD-SEEDED-00"\n',
    encoding="utf-8",
)
rc, stdout, stderr, exec_rec, ms = run_xtask(
    ["check-scaffold", "--root", str(nonempty_lock_ws), "--skip-fixtures", "--json"]
)
obs = "accepted" if rc == 0 else "refused"
combined = stdout + "\n" + stderr
record_step_outcome(
    step="negative.lock_empty_rejects_row",
    inputs={"seeded_nonempty_lock": blake3_file(nonempty_lock_file)},
    expected_outcome="refused",
    observed_outcome=obs,
    exec_rec=exec_rec,
    elapsed_ms=ms,
    extra_check_ok=("scaffold_lock_not_empty" in combined and "FPLINE-REF-" not in combined),
    fail_reason=f"expected scaffold_lock_not_empty rejection without FPLINE-REF-; stderr={stderr.strip()}",
    fault_class="mutation.nonempty_scaffold_lock",
    fault_control="xtask:check-scaffold",
)

for step_name, live_rel, golden_rel in [
    ("golden.toolchain_diff", "rust-toolchain.toml", "data/fixtures/bd-001/toolchain.toml"),
]:
    t0 = time.monotonic_ns()
    live_path = REPO_ROOT / live_rel
    golden_path = REPO_ROOT / golden_rel
    live_bytes = live_path.read_bytes()
    golden_bytes = golden_path.read_bytes()
    live_digest = blake3_bytes(live_bytes)
    golden_digest = blake3_bytes(golden_bytes)
    ms = (time.monotonic_ns() - t0) / 1_000_000.0
    matched = (live_bytes == golden_bytes) and (live_digest == golden_digest)
    if matched:
        step_pass += 1
        verdict = "PASS"
        decision = "accepted"
        reason = None
    else:
        step_fail += 1
        verdict = "FAIL"
        decision = "refused"
        reason = f"{live_rel} diverged from golden {golden_rel}"
    make_record(
        step=step_name,
        inputs={"golden": golden_digest, "live": live_digest},
        expected={
            "t": "digest",
            "v": golden_digest,
            "src": f"fixture:{golden_digest}",
        },
        observed={"t": "digest", "v": live_digest},
        cmp_op="eq",
        verdict=verdict,
        decision=decision,
        reason=reason,
        exec_rec=None,
        elapsed_ms=ms,
    )

# Profile shell rejected when presented as a shipped profile manifest
shell_path = REPO_ROOT / "data/fixtures/bd-001/build_profiles.toml"
rc, stdout, stderr, exec_rec, ms = run_xtask(
    ["check-scaffold", "--check-shipped-profiles", str(shell_path)]
)
obs = "accepted" if rc == 0 else "refused"
record_step_outcome(
    step="golden.profile_shell_rejects_as_shipped",
    inputs={"profile_shell": blake3_file(shell_path)},
    expected_outcome="refused",
    observed_outcome=obs,
    exec_rec=exec_rec,
    elapsed_ms=ms,
    extra_check_ok=("missing_profile" in stderr and "FPLINE-REF-" not in stderr),
    fail_reason=f"expected missing_profile diagnostic without FPLINE-REF-; stderr={stderr.strip()}",
)

# ----------------------------------------------------------------------------
# Step 3: xtask check-roster on live roster and covered/uncovered/excluded/... fixtures
# ----------------------------------------------------------------------------
roster_cases = [
    ("roster.live", REPO_ROOT / "docs/delivery/roster.toml", "accepted", None),
    (
        "roster.covered",
        REPO_ROOT / "data/fixtures/bd-001/roster-covered.toml",
        "accepted",
        "odr_open_001_b_fixture_01",
    ),
    (
        "roster.uncovered",
        REPO_ROOT / "data/fixtures/bd-001/roster-uncovered.toml",
        "refused",
        "missing_decision_ref",
    ),
    (
        "roster.excluded",
        REPO_ROOT / "data/fixtures/bd-001/roster-excluded.toml",
        "refused",
        "excluded_model_family",
    ),
    (
        "roster.unknown_decision",
        REPO_ROOT / "data/fixtures/bd-001/roster-unknown-decision.toml",
        "refused",
        "unknown_decision",
    ),
    (
        "roster.wrong_question",
        REPO_ROOT / "data/fixtures/bd-001/roster-wrong-question.toml",
        "refused",
        "wrong_question",
    ),
    (
        "roster.scope_outside",
        REPO_ROOT / "data/fixtures/bd-001/roster-scope-outside.toml",
        "refused",
        "scope_outside_decision",
    ),
]

for step_name, rpath, expected_outcome, expected_marker in roster_cases:
    rc, stdout, stderr, exec_rec, ms = run_xtask(["check-roster", str(rpath), "--json"])
    obs = "accepted" if rc == 0 else "refused"
    combined = stdout + "\n" + stderr
    no_ref_code = "FPLINE-REF-" not in combined
    marker_ok = True if expected_marker is None else (expected_marker in combined)
    record_step_outcome(
        step=step_name,
        inputs={"roster": blake3_file(rpath)},
        expected_outcome=expected_outcome,
        observed_outcome=obs,
        exec_rec=exec_rec,
        elapsed_ms=ms,
        extra_check_ok=(no_ref_code and marker_ok),
        fail_reason=f"marker={expected_marker!r} missing or FPLINE-REF- emitted",
    )

# ----------------------------------------------------------------------------
# Step 4: seed a `publish = true` member manifest in temp workspace and expect rejection
# ----------------------------------------------------------------------------
seeded_ws = WORK_DIR / "seeded-publish-true"
(seeded_ws / "crates/fpline-seeded/src").mkdir(parents=True, exist_ok=True)
(seeded_ws / "Cargo.toml").write_text(
    '[workspace]\nresolver = "3"\nmembers = ["crates/fpline-seeded"]\n\n'
    '[workspace.package]\npublish = false\n',
    encoding="utf-8",
)
(seeded_ws / "rust-toolchain.toml").write_bytes((REPO_ROOT / "rust-toolchain.toml").read_bytes())
(seeded_ws / "franken-stack.lock").write_bytes((REPO_ROOT / "franken-stack.lock").read_bytes())
seeded_member = seeded_ws / "crates/fpline-seeded/Cargo.toml"
seeded_member.write_text(
    '[package]\nname = "fpline-seeded"\nversion = "0.0.1"\nedition = "2024"\npublish = true\n',
    encoding="utf-8",
)
(seeded_ws / "crates/fpline-seeded/src/lib.rs").write_text("", encoding="utf-8")

rc, stdout, stderr, exec_rec, ms = run_xtask(
    ["check-scaffold", "--root", str(seeded_ws), "--skip-fixtures", "--json"]
)
obs = "accepted" if rc == 0 else "refused"
combined = stdout + "\n" + stderr
record_step_outcome(
    step="negative.publish_true",
    inputs={
        "seeded_member": blake3_file(seeded_member),
        "seeded_root": blake3_file(seeded_ws / "Cargo.toml"),
    },
    expected_outcome="refused",
    observed_outcome=obs,
    exec_rec=exec_rec,
    elapsed_ms=ms,
    extra_check_ok=(
        "scaffold_publish_true_rejected" in combined
        and "crates/fpline-seeded/Cargo.toml" in combined
        and "FPLINE-REF-" not in combined
    ),
    fail_reason="expected scaffold_publish_true_rejected naming crates/fpline-seeded/Cargo.toml without FPLINE-REF-",
    fault_class="mutation.publish_true_manifest",
    fault_control="xtask:check-scaffold",
)

# Negative test (Item 3): reserved `fpipe` crate name rejected with scaffold_reserved_name_rejected
# Use a manifest path that does NOT contain "fpipe" so only the real name check can match.
fpipe_ws = WORK_DIR / "seeded-reserved-name"
(fpipe_ws / "crates/member_a/src").mkdir(parents=True, exist_ok=True)
(fpipe_ws / "Cargo.toml").write_text(
    '[workspace]\nresolver = "3"\nmembers = ["crates/member_a"]\n\n'
    '[workspace.package]\npublish = false\n',
    encoding="utf-8",
)
(fpipe_ws / "rust-toolchain.toml").write_bytes((REPO_ROOT / "rust-toolchain.toml").read_bytes())
(fpipe_ws / "franken-stack.lock").write_bytes((REPO_ROOT / "franken-stack.lock").read_bytes())
fpipe_member = fpipe_ws / "crates/member_a/Cargo.toml"
fpipe_member.write_text(
    '[package]\nname = "fpipe"\nversion = "0.0.1"\nedition = "2024"\npublish = false\n',
    encoding="utf-8",
)
(fpipe_ws / "crates/member_a/src/lib.rs").write_text("", encoding="utf-8")

rc, stdout, stderr, exec_rec, ms = run_xtask(
    ["check-scaffold", "--root", str(fpipe_ws), "--skip-fixtures", "--json"]
)
obs = "accepted" if rc == 0 else "refused"
combined = stdout + "\n" + stderr
record_step_outcome(
    step="negative.reserved_name_fpipe",
    inputs={
        "seeded_member": blake3_file(fpipe_member),
        "seeded_root": blake3_file(fpipe_ws / "Cargo.toml"),
    },
    expected_outcome="refused",
    observed_outcome=obs,
    exec_rec=exec_rec,
    elapsed_ms=ms,
    extra_check_ok=(
        "scaffold_reserved_name_rejected" in combined
        and "crate name `fpipe`" in combined
        and "crates/member_a/Cargo.toml" in combined
        and "FPLINE-REF-" not in combined
    ),
    fail_reason=f"expected scaffold_reserved_name_rejected for fpipe without FPLINE-REF-; got: {combined[:300]}",
    fault_class="mutation.reserved_name_fpipe",
    fault_control="xtask:check-scaffold",
)

# Negative test (Item 2a): pasted synthetic secret ONLY — rejected with credential/secret diagnostic, no echo
syn_secret = "sk-" + "proj-" + "SYNTHETICE2E0000000000000000"
forbidden_tokens_for_redaction_check.append(syn_secret)
secret_roster = WORK_DIR / "seeded-secret-only-roster.toml"
secret_roster.write_text(
    f'schema = 1\n# {syn_secret}\n'
    '[[runner]]\nrunner_id = "r-seeded-secret"\noperator = "owner"\n'
    'model_family = "gemini"\nassigned_scope = ["BD-001"]\n'
    'covered = false\nrecorded_at = "2026-11-29T19:45:00Z"\n',
    encoding="utf-8",
)
rc, stdout, stderr, exec_rec, ms = run_xtask(["check-roster", str(secret_roster), "--json"])
obs = "accepted" if rc == 0 else "refused"
combined = stdout + "\n" + stderr
secret_diag_ok = (
    (syn_secret not in combined)
    and "roster_forbidden_content" in combined
    and ("credential or key pattern detected" in combined or "secret token pattern detected" in combined)
    and "licence or permission prose" not in combined
    and "content redacted" in combined
    and "FPLINE-REF-" not in combined
)
record_step_outcome(
    step="negative.roster_secret_no_echo",
    inputs={"seeded_roster": blake3_file(secret_roster)},
    expected_outcome="refused",
    observed_outcome=obs,
    exec_rec=exec_rec,
    elapsed_ms=ms,
    extra_check_ok=secret_diag_ok,
    fail_reason=f"secret detector diagnostic missing or token echoed: {combined[:300]}",
    fault_class="mutation.roster_secret_credential",
    fault_control="xtask:check-roster.secret_detector",
)

# Negative test (Item 2b): pasted permission prose ONLY — rejected with permission-prose diagnostic, no echo
syn_perm = "express prior written permission granted to Restricted Parties"
forbidden_tokens_for_redaction_check.append(syn_perm)
perm_roster = WORK_DIR / "seeded-permission-only-roster.toml"
perm_roster.write_text(
    f'schema = 1\n# {syn_perm}\n'
    '[[runner]]\nrunner_id = "r-seeded-perm"\noperator = "owner"\n'
    'model_family = "gemini"\nassigned_scope = ["BD-001"]\n'
    'covered = false\nrecorded_at = "2026-11-29T19:45:00Z"\n',
    encoding="utf-8",
)
rc, stdout, stderr, exec_rec, ms = run_xtask(["check-roster", str(perm_roster), "--json"])
obs = "accepted" if rc == 0 else "refused"
combined = stdout + "\n" + stderr
perm_diag_ok = (
    (syn_perm not in combined)
    and "roster_forbidden_content" in combined
    and "licence or permission prose detected" in combined
    and "credential or key pattern" not in combined
    and "secret token pattern" not in combined
    and "content redacted" in combined
    and "FPLINE-REF-" not in combined
)
record_step_outcome(
    step="negative.roster_permission_prose_no_echo",
    inputs={"seeded_roster": blake3_file(perm_roster)},
    expected_outcome="refused",
    observed_outcome=obs,
    exec_rec=exec_rec,
    elapsed_ms=ms,
    extra_check_ok=perm_diag_ok,
    fail_reason=f"permission prose diagnostic missing or prose echoed: {combined[:300]}",
    fault_class="mutation.roster_permission_prose",
    fault_control="xtask:check-roster.permission_prose_detector",
)

# ----------------------------------------------------------------------------
# Final record: run.end
# ----------------------------------------------------------------------------
total_steps = step_pass + step_fail + step_not_run
end_verdict = "FAIL" if (step_fail > 0 or step_not_run > 0 or step_pass == 0) else "PASS"
crash_pack_digest = None
if end_verdict == "FAIL":
    crash_info = canonical_json(
        {"run_id": RUN_ID, "bead": "BD-001", "fail_count": step_fail, "not_run_count": step_not_run}
    ).encode("utf-8")
    crash_pack_digest = blake3_bytes(crash_info)

make_record(
    step="run.end",
    inputs={},
    expected=None,
    observed={
        "t": "counts",
        "n": str(total_steps),
        "pass": str(step_pass),
        "fail": str(step_fail),
        "not_run": str(step_not_run),
    },
    cmp_op="none",
    verdict=end_verdict,
    decision="accepted" if end_verdict == "PASS" else "refused",
    reason=None if end_verdict == "PASS" else f"{step_fail} failed, {step_not_run} not_run, {step_pass} passed",
    exec_rec=None,
    elapsed_ms=(time.monotonic_ns() - t_start) / 1_000_000.0,
    crash_pack=crash_pack_digest,
)

# ----------------------------------------------------------------------------
# Write NDJSON log and self-validate every FMT-TESTLOG-1 field & rule
# ----------------------------------------------------------------------------
LOG_OUT.parent.mkdir(parents=True, exist_ok=True)
lines = [canonical_json(r) for r in records]
log_bytes = ("\n".join(lines) + "\n").encode("utf-8")
LOG_OUT.write_bytes(log_bytes)

# Self-validation (BD-001 pre-BD-042 completeness check)
raw_text = log_bytes.decode("utf-8")
assert not raw_text.startswith("\ufeff"), "BOM forbidden"
raw_lines = raw_text.splitlines()
assert len(raw_lines) == len(records) and len(raw_lines) >= 2, "must have start/end brackets"
for tok in forbidden_tokens_for_redaction_check:
    assert tok not in raw_text, "forbidden secret/permission token leaked into NDJSON log"

trace_lines = []
VALID_SEED_KINDS = ("lab", "generator", "fixture", "commitment", "none")
VALID_SRC_PREFIXES = ("oracle:", "fixture:", "gate_row:", "spec:")
DECISION_RE = re.compile(r"^[a-z_]+$")
REFUSAL_CODE_RE = re.compile(r"^FPLINE-REF-\d{3}$")

for idx, line in enumerate(raw_lines):
    obj = json.loads(line)
    assert list(obj.keys()) == EXPECTED_KEYS, f"seq {idx}: key set/order mismatch"
    assert canonical_json(obj) == line, f"seq {idx}: non-canonical JSON line"
    assert obj["schema"] == "fpline.testlog/1", f"seq {idx}: wrong schema"
    assert TS_RE.match(obj["ts"]), f"seq {idx}: invalid ts"
    assert RUN_ID_RE.match(obj["run_id"]) and obj["run_id"] == RUN_ID, f"seq {idx}: invalid run_id"
    assert obj["seq"] == idx, f"seq {idx}: seq gap"
    assert obj["bead"] == "BD-001", f"seq {idx}: wrong bead"
    assert STEP_RE.match(obj["step"]), f"seq {idx}: invalid step id"
    assert isinstance(obj["seed"], dict) and list(obj["seed"].keys()) == ["kind", "value"], f"seq {idx}: seed shape"
    assert obj["seed"]["kind"] in VALID_SEED_KINDS, f"seq {idx}: seed kind"
    if obj["seed"]["kind"] == "none":
        assert obj["seed"]["value"] is None, f"seq {idx}: seed.value must be null when kind=none"
    else:
        assert isinstance(obj["seed"]["value"], str) and obj["seed"]["value"], f"seq {idx}: non-none seed must carry string value"
    assert isinstance(obj["inputs"], dict), f"seq {idx}: inputs"
    assert list(obj["inputs"].keys()) == sorted(obj["inputs"].keys()), f"seq {idx}: inputs keys unsorted"
    for in_role, in_dig in obj["inputs"].items():
        assert isinstance(in_dig, str) and DIGEST_RE.match(in_dig), f"seq {idx}: invalid input digest for {in_role!r}"
    expected_in_digest = blake3_bytes(canonical_json(obj["inputs"]).encode("utf-8"))
    assert obj["inputs_digest"] == expected_in_digest, f"seq {idx}: inputs_digest mismatch"
    if obj["expected"] is None:
        assert obj["cmp"] == "none", f"seq {idx}: cmp must be none when expected is null"
    else:
        assert isinstance(obj["expected"], dict), f"seq {idx}: expected must be typed object"
        src = obj["expected"].get("src")
        assert isinstance(src, str) and src.startswith(VALID_SRC_PREFIXES), f"seq {idx}: invalid expected.src (V-19)"
        assert obj["cmp"] != "none", f"seq {idx}: cmp must not be none when expected is present"
    if obj["cmp"] == "tol":
        assert isinstance(obj["tolerance_id"], str) and obj["tolerance_id"], f"seq {idx}: tolerance_id required for cmp=tol"
    else:
        assert obj["tolerance_id"] is None, f"seq {idx}: tolerance_id must be null when cmp!=tol"
    assert obj["verdict"] in ("PASS", "FAIL"), f"seq {idx}: verdict must be PASS or FAIL (NOT-RUN forbidden): {obj['verdict']!r}"
    assert isinstance(obj["decision"], str) and DECISION_RE.match(obj["decision"]), f"seq {idx}: invalid decision"
    if obj["verdict"] == "PASS":
        assert obj["reason"] is None, f"seq {idx}: reason must be null on PASS"
    else:
        assert isinstance(obj["reason"], str) and 0 < len(obj["reason"].encode("utf-8")) <= 512, f"seq {idx}: invalid reason"
    if obj["refusal"] is not None:
        assert isinstance(obj["refusal"], dict) and list(obj["refusal"].keys()) == ["code", "title"], f"seq {idx}: refusal shape"
        assert isinstance(obj["refusal"]["code"], str) and REFUSAL_CODE_RE.match(obj["refusal"]["code"]), f"seq {idx}: refusal code"
        assert isinstance(obj["refusal"]["title"], str) and obj["refusal"]["title"], f"seq {idx}: refusal title"
    if obj["fault"] is not None:
        assert isinstance(obj["fault"], dict) and list(obj["fault"].keys()) == ["class", "library", "trial", "control"], f"seq {idx}: fault shape"
        assert isinstance(obj["fault"]["class"], str) and obj["fault"]["class"], f"seq {idx}: fault.class"
        assert isinstance(obj["fault"]["library"], str) and DIGEST_RE.match(obj["fault"]["library"]), f"seq {idx}: fault.library"
        assert isinstance(obj["fault"]["trial"], int) and obj["fault"]["trial"] >= 0, f"seq {idx}: fault.trial"
        assert isinstance(obj["fault"]["control"], str) and obj["fault"]["control"], f"seq {idx}: fault.control"
    if obj["step"].startswith("negative."):
        assert obj["fault"] is not None, f"seq {idx}: seeded negative mutation step must populate fault"
    assert isinstance(obj["elapsed_ms"], (int, float)) and obj["elapsed_ms"] >= 0, f"seq {idx}: elapsed_ms"
    if obj["exec"] is not None:
        assert obj["exec"]["bin_digest"] == BIN_DIGEST, f"seq {idx}: exec bin_digest mismatch"
    if idx == 0:
        assert obj["step"] == "run.start"
    if idx == len(raw_lines) - 1:
        assert obj["step"] == "run.end"
        assert int(obj["observed"]["n"]) == len(raw_lines) - 2
        if obj["verdict"] == "PASS":
            assert int(obj["observed"]["not_run"]) == 0, "run.end PASS requires not_run == 0"
            assert int(obj["observed"]["fail"]) == 0, "run.end PASS requires fail == 0"
            assert int(obj["observed"]["pass"]) > 0, "run.end PASS requires pass > 0"

    # Build canonical trace representation (strip ts, run_id, elapsed_ms, crash_pack, host, runner)
    tr = {k: v for k, v in obj.items() if k not in ("ts", "run_id", "elapsed_ms", "crash_pack")}
    if idx == 0 and isinstance(tr.get("observed"), dict) and isinstance(tr["observed"].get("v"), dict):
        tr = dict(tr)
        obs_copy = dict(tr["observed"])
        v_copy = {k: v for k, v in obs_copy["v"].items() if k not in ("host", "runner")}
        obs_copy["v"] = v_copy
        tr["observed"] = obs_copy
    trace_lines.append(canonical_json(tr))

log_digest = blake3_bytes(log_bytes)
trace_digest = blake3_bytes(("\n".join(trace_lines) + "\n").encode("utf-8"))

print(
    canonical_json(
        {
            "bead": "BD-001",
            "run_id": RUN_ID,
            "verdict": end_verdict,
            "steps_total": total_steps,
            "steps_pass": step_pass,
            "steps_fail": step_fail,
            "log_path": str(LOG_OUT),
            "log_digest": log_digest,
            "trace_digest": trace_digest,
        }
    )
)

sys.exit(0 if end_verdict == "PASS" else 1)
PY
