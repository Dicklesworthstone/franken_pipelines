#!/usr/bin/env bash
# BD-013 end-to-end verification script (`fpline-formats`: FPLN binary framing,
# Castagnoli CRC32C RFC 3720 vectors, FMT-QTY-1, FMT-TESTLOG-1, N/N-1 dispatch,
# cargo-fuzz harness & manifest). Adapted to upstream `fpline-formats`.
#
# Usage:
#   tests/e2e/bd-013-formats-codec.sh [LOG_OUT_PATH]
#
# Environment:
#   FPLINE_FORMATS_TEST_BIN  Prebuilt compiled `e2e_bd_013` test binary (passed by
#                            crates/fpline-formats/tests/e2e_bd_013.rs via current_exe()).
#                            Never invokes `cargo build`.
#   XTASK_BIN                If set (e.g. /usr/bin/false in Mac smoke runs) without
#                            FPLINE_FORMATS_TEST_BIN, runs in no-compile smoke mode.
#   FPLINE_TESTLOG_OUT       Optional NDJSON log output path.
#   FPLINE_LANE_RECEIPT_OUT  Optional output path for this lane's digest receipt JSON.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

LOG_PATH="${FPLINE_TESTLOG_OUT:-}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --log-out)
      LOG_PATH="${2:-}"
      shift 2
      ;;
    -h|--help)
      echo "Usage: $0 [LOG_OUT_PATH]"
      exit 0
      ;;
    *)
      if [[ -z "$LOG_PATH" ]]; then
        LOG_PATH="$1"
        shift
      else
        echo "bd-013-formats-codec.sh: unknown argument: $1" >&2
        exit 2
      fi
      ;;
  esac
done

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
if [[ -z "$LOG_PATH" ]]; then
  LOG_PATH="$DEFAULT_LOG_DIR/bd-013-formats-codec.ndjson"
fi
mkdir -p "$(dirname -- "$LOG_PATH")"

PROBE_BIN="${FPLINE_FORMATS_TEST_BIN:-}"
if [[ -z "$PROBE_BIN" && -n "${XTASK_BIN:-}" ]]; then
  PROBE_BIN="$XTASK_BIN"
fi
if [[ -z "$PROBE_BIN" ]]; then
  echo "bd-013-formats-codec.sh: set FPLINE_FORMATS_TEST_BIN (via cargo test -p fpline-formats --test e2e_bd_013)" >&2
  exit 1
fi
if [[ ! -x "$PROBE_BIN" ]]; then
  echo "bd-013-formats-codec.sh: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_PROBE_BIN="$PROBE_BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export FPLINE_E2E_RECEIPT_OUT="${FPLINE_LANE_RECEIPT_OUT:-}"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

python3 - <<'PY'
import hashlib
import json
import os
import subprocess
import sys
import tomllib

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
PROBE_BIN = os.environ["FPLINE_E2E_PROBE_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]
RECEIPT_OUT = os.environ.get("FPLINE_E2E_RECEIPT_OUT", "")


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


def sha256_file(path: str) -> str:
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def parse_probe_json(stdout: str) -> dict:
    for line in stdout.splitlines():
        if line.startswith("BD013_JSON:"):
            try:
                return json.loads(line[len("BD013_JSON:"):])
            except Exception:
                return {}
    return {}


def run_probe(argv_tail: list[str], timeout_s: float = 120.0) -> tuple[subprocess.CompletedProcess[str], dict, float]:
    resolved = os.path.realpath(PROBE_BIN)
    env_allow = tl.allowlisted_env()
    t0 = tl.time.monotonic_ns()
    proc = subprocess.run(
        [resolved, *argv_tail],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
        shell=False,
        timeout=timeout_s,
    )
    dt_ms = (tl.time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = proc.returncode if proc.returncode >= 0 else None
    exec_rec = {
        "bin": "fpline_formats_test",
        "bin_digest": probe_digest,
        "argv": ["fpline_formats_test", *argv_tail],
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
    return proc, exec_rec, dt_ms


# Independent pure-Python Castagnoli CRC32C oracle (RFC 3720 polynomial 0x82F63B78)
_CRC_TBL: list[int] = []
for _i in range(256):
    _c = _i
    for _ in range(8):
        _c = ((_c >> 1) ^ 0x82F63B78) if (_c & 1) else (_c >> 1)
    _CRC_TBL.append(_c)


def py_crc32c(data: bytes) -> int:
    c = 0xFFFFFFFF
    for b in data:
        c = (c >> 8) ^ _CRC_TBL[(c ^ b) & 0xFF]
    return (~c) & 0xFFFFFFFF


probe_digest = tl.blake3_file(PROBE_BIN)
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
root_cargo_digest = tl.blake3_file(fpath("Cargo.toml"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
fuzz_reg_digest = tl.blake3_file(fpath("registries/fuzz_targets.toml"))
contract_digest = tl.blake3_file(fpath("crates/fpline-formats/CONTRACT.md"))
fuzz_cargo_digest = tl.blake3_file(fpath("crates/fpline-formats/fuzz/Cargo.toml"))
fuzz_lock_digest = tl.blake3_file(fpath("crates/fpline-formats/fuzz/Cargo.lock"))
harness_digest = tl.blake3_file(fpath("crates/fpline-formats/fuzz/fuzz_targets/fpln_codec.rs"))
driver_digest = tl.blake3_file(fpath("crates/fpline-formats/fuzz/fuzz_targets/fpln_codec_driver.rs"))
manifest_json_digest = tl.blake3_file(fpath("fixtures/golden/formats/manifest.json"))
protocol_ndjson_digest = tl.blake3_file(fpath("fixtures/golden/formats/fmt-testlog-1/v1/protocol.ndjson"))

git_label, commit_dig = tl.commit_digest(
    REPO_ROOT,
    [stack_lock_digest, budgets_digest, fuzz_reg_digest, manifest_json_digest],
)

writer = tl.TestlogWriter(
    bead="BD-013",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="m0",
    start_inputs={
        "bin:fpline_formats_test": probe_digest,
        "commit": commit_dig,
        "contract": contract_digest,
        "fixtures": manifest_json_digest,
        "fuzz_cargo": fuzz_cargo_digest,
        "fuzz_driver": driver_digest,
        "fuzz_harness": harness_digest,
        "fuzz_lock": fuzz_lock_digest,
        "fuzz_registry": fuzz_reg_digest,
        "registry": budgets_digest,
        "root_cargo": root_cargo_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

# ----------------------------------------------------------------------------
# Step 1: Verify all 15 fixtures/golden/formats/manifest.json pins (SHA-256 + BLAKE3),
#         budgets.toml active, CONTRACT.md 10 sections, fuzz_targets.toml + fuzz/Cargo.toml,
#         and root Cargo.toml exclude.
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
gov_errors: list[str] = []
files_verified = 0
seed_entries: dict[str, str] = {}

with open(fpath("fixtures/golden/formats/manifest.json"), "r", encoding="utf-8") as f:
    mf = json.load(f)
for row in mf.get("fixtures", []):
    rel = row["path"]
    p = fpath(os.path.join("fixtures/golden/formats", rel))
    if not os.path.isfile(p):
        gov_errors.append(f"missing fixture {rel}")
        continue
    if os.path.getsize(p) != row["bytes"]:
        gov_errors.append(f"{rel} byte size mismatch")
    if sha256_file(p) != row["sha256"]:
        gov_errors.append(f"{rel} sha256 mismatch")
    b3 = tl.blake3_file(p)
    if b3 != f"blake3:{row['blake3']}":
        gov_errors.append(f"{rel} blake3 mismatch")
    seed_entries[rel] = b3
    files_verified += 1

expected_corpus_digest = tl.blake3_bytes(
    tl.canonical_json({k: seed_entries[k] for k in sorted(seed_entries)}).encode("utf-8")
)

with open(fpath("registries/budgets.toml"), "rb") as f:
    b_doc = tomllib.load(f)
fmt_row = next((c for c in b_doc.get("crate", []) if c.get("crate") == "fpline-formats"), None)
if not fmt_row or fmt_row.get("status") != "active" or fmt_row.get("contract") != "crates/fpline-formats/CONTRACT.md":
    gov_errors.append("budgets.toml fpline-formats must be active with crates/fpline-formats/CONTRACT.md")

with open(fpath("Cargo.toml"), "rb") as f:
    rc_doc = tomllib.load(f)
if "crates/fpline-formats/fuzz" not in rc_doc.get("workspace", {}).get("exclude", []):
    gov_errors.append("root Cargo.toml missing exclude crates/fpline-formats/fuzz")

with open(fpath("crates/fpline-formats/fuzz/Cargo.toml"), "rb") as f:
    fc_doc = tomllib.load(f)
if fc_doc.get("package", {}).get("metadata", {}).get("cargo-fuzz") is not True:
    gov_errors.append("fuzz/Cargo.toml missing [package.metadata] cargo-fuzz = true")
bins = fc_doc.get("bin", [])
if not any(b.get("name") == "fpln_codec" and b.get("path") == "fuzz_targets/fpln_codec.rs" for b in bins):
    gov_errors.append("fuzz/Cargo.toml missing [[bin]] fpln_codec")

with open(fpath("crates/fpline-formats/fuzz/Cargo.lock"), "rb") as f:
    fl_doc = tomllib.load(f)
if not any(p.get("name") == "libfuzzer-sys" and p.get("version") == "0.4.13" for p in fl_doc.get("package", [])):
    gov_errors.append("fuzz/Cargo.lock missing pinned libfuzzer-sys 0.4.13")

with open(fpath("crates/fpline-formats/fuzz/fuzz_targets/fpln_codec.rs"), "r", encoding="utf-8") as f:
    if "fpln_codec_driver::fuzz_one_input" not in f.read():
        gov_errors.append("fpln_codec.rs must call shared fpln_codec_driver::fuzz_one_input")

with open(fpath(".github/workflows/ci.yml"), "r", encoding="utf-8") as f:
    if "cargo check --locked --manifest-path crates/fpline-formats/fuzz/Cargo.toml --all-targets" not in f.read():
        gov_errors.append("ci.yml missing locked compile-check for crates/fpline-formats/fuzz")

with open(fpath("registries/fuzz_targets.toml"), "rb") as f:
    fr_doc = tomllib.load(f)
fpln_tgt = next((t for t in fr_doc.get("target", []) if t.get("target_id") == "fpln_codec"), None)
if not fpln_tgt:
    gov_errors.append("fuzz_targets.toml missing fpln_codec row")
else:
    if fpln_tgt.get("status") != "implemented":
        gov_errors.append("fuzz_targets.toml fpln_codec status != implemented")
    if fpln_tgt.get("harness") != "crates/fpline-formats/fuzz/fuzz_targets/fpln_codec.rs":
        gov_errors.append("fuzz_targets.toml fpln_codec harness mismatch")
    if fpln_tgt.get("corpus_digest") != expected_corpus_digest:
        gov_errors.append(f"fuzz_targets.toml corpus_digest {fpln_tgt.get('corpus_digest')} != {expected_corpus_digest}")
    if fpln_tgt.get("inputs_executed") != 0:
        gov_errors.append("fuzz_targets.toml inputs_executed must remain 0 until external 24h run")

with open(fpath("crates/fpline-formats/CONTRACT.md"), "r", encoding="utf-8") as f:
    ctext = f.read()
pos = -1
for h in [
    "## Purpose", "## Inputs", "## Outputs", "## Invariants", "## Refusals",
    "## Determinism class", "## Evidence class of outputs", "## Validity domain",
    "## Oracles", "## Known gaps",
]:
    idx = ctext.find(h)
    if idx < 0 or idx <= pos:
        gov_errors.append(f"CONTRACT.md missing/misordered {h}")
    else:
        pos = idx

dt_m = (tl.time.monotonic_ns() - t0) / 1_000_000.0
m_ok = len(gov_errors) == 0 and files_verified == 15
writer.emit(
    step="goldens.manifest_and_governance",
    inputs={
        "contract": contract_digest,
        "fixtures": manifest_json_digest,
        "fuzz_cargo": fuzz_cargo_digest,
        "fuzz_driver": driver_digest,
        "fuzz_harness": harness_digest,
        "fuzz_lock": fuzz_lock_digest,
        "fuzz_registry": fuzz_reg_digest,
        "registry": budgets_digest,
        "root_cargo": root_cargo_digest,
    },
    expected={
        "t": "map",
        "v": {"errors": {"t": "int", "v": "0"}, "files_verified": {"t": "int", "v": "15"}},
        "src": "spec:BD-013",
    },
    observed={
        "t": "map",
        "v": {"errors": {"t": "int", "v": str(len(gov_errors))}, "files_verified": {"t": "int", "v": str(files_verified)}},
    },
    cmp_op="eq",
    verdict="PASS" if m_ok else "FAIL",
    decision="accepted" if m_ok else "refused",
    reason=None if m_ok else "; ".join(gov_errors)[:400],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_m,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/formats-manifests",
)

# ----------------------------------------------------------------------------
# Step 2: RFC 3720 / iSCSI CRC32C independent pure-Python oracle cross-check
# ----------------------------------------------------------------------------
iscsi_pdu = bytes([
    0x01, 0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x14, 0x00, 0x00, 0x00, 0x18,
    0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
])
exp_crc = {
    "check": f"0x{py_crc32c(b'123456789'):08x}",
    "dec32": f"0x{py_crc32c(bytes(range(31, -1, -1))):08x}",
    "empty": f"0x{py_crc32c(b''):08x}",
    "inc32": f"0x{py_crc32c(bytes(range(32))):08x}",
    "iscsi_read10": f"0x{py_crc32c(iscsi_pdu):08x}",
    "ones32": f"0x{py_crc32c(bytes([0xFF] * 32)):08x}",
    "zeros32": f"0x{py_crc32c(bytes(32)):08x}",
}
assert exp_crc["check"] == "0xe3069283" and exp_crc["iscsi_read10"] == "0xd9963a56"

proc_crc, exec_crc, dt_crc = run_probe(["--exact", "bd013_probe_crc32c_vectors", "--ignored", "--nocapture"])
crc_obs = parse_probe_json(proc_crc.stdout)
crc_ok = (
    proc_crc.returncode == 0
    and crc_obs.get("verdict") == "PASS"
    and all(crc_obs.get(k) == v for k, v in exp_crc.items())
)
writer.emit(
    step="crc32c.rfc3720_independent_oracle",
    inputs={"bin:fpline_formats_test": probe_digest},
    expected={"t": "map", "v": {k: {"t": "str", "v": v} for k, v in sorted(exp_crc.items())}, "src": "spec:RFC3720-AppB4"},
    observed={"t": "map", "v": {k: {"t": "str", "v": str(crc_obs.get(k, "missing"))} for k in sorted(exp_crc.keys())}},
    cmp_op="eq",
    verdict="PASS" if crc_ok else "FAIL",
    decision="accepted" if crc_ok else "refused",
    reason=None if crc_ok else f"rc={proc_crc.returncode} stdout={proc_crc.stdout[:200]} stderr={proc_crc.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_crc,
    elapsed_ms=dt_crc,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/crc32c",
)

# ----------------------------------------------------------------------------
# Step 3: FMT-QTY-1 v1 all 11 goldens round-trip + scale distinction + exactness
# ----------------------------------------------------------------------------
proc_qty, exec_qty, dt_qty = run_probe(["--exact", "bd013_probe_qty_goldens", "--ignored", "--nocapture"])
qty_obs = parse_probe_json(proc_qty.stdout)
qty_ok = (
    proc_qty.returncode == 0
    and qty_obs.get("verdict") == "PASS"
    and qty_obs.get("count") == 11
    and qty_obs.get("scale_distinct") is True
    and qty_obs.get("exact_2_60_plus_1") is True
)
writer.emit(
    step="qty.fmt_qty_1_v1_goldens_roundtrip",
    inputs={"fixtures": manifest_json_digest},
    expected={
        "t": "map",
        "v": {"count": {"t": "int", "v": "11"}, "exact_2_60_plus_1": {"t": "bool", "v": True}, "scale_distinct": {"t": "bool", "v": True}},
        "src": f"fixture:{manifest_json_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "count": {"t": "int", "v": str(qty_obs.get("count", -1))},
            "exact_2_60_plus_1": {"t": "bool", "v": bool(qty_obs.get("exact_2_60_plus_1"))},
            "scale_distinct": {"t": "bool", "v": bool(qty_obs.get("scale_distinct"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if qty_ok else "FAIL",
    decision="accepted" if qty_ok else "refused",
    reason=None if qty_ok else f"rc={proc_qty.returncode} stdout={proc_qty.stdout[:200]} stderr={proc_qty.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_qty,
    elapsed_ms=dt_qty,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/fmt-qty-1",
)

# ----------------------------------------------------------------------------
# Step 4: N / N-1 dispatch, N-2 ArchivedDecoderRequired, and v2->v3 migration
# ----------------------------------------------------------------------------
proc_kd, exec_kd, dt_kd = run_probe(["--exact", "bd013_probe_kit_dispatch", "--ignored", "--nocapture"])
kd_obs = parse_probe_json(proc_kd.stdout)
kd_ok = (
    proc_kd.returncode == 0
    and kd_obs.get("verdict") == "PASS"
    and kd_obs.get("v1_archived_value") == 73
    and kd_obs.get("v2_live_value") == 73
    and kd_obs.get("v3_live_value") == 73
    and kd_obs.get("n_minus_2_archived_error") is True
    and kd_obs.get("migration_exact") is True
)
writer.emit(
    step="dispatch.n_and_n_minus_1_and_archived",
    inputs={"fixtures": manifest_json_digest},
    expected={
        "t": "map",
        "v": {
            "migration_exact": {"t": "bool", "v": True},
            "n_minus_2_archived_error": {"t": "bool", "v": True},
            "v1_archived_value": {"t": "int", "v": "73"},
            "v2_live_value": {"t": "int", "v": "73"},
            "v3_live_value": {"t": "int", "v": "73"},
        },
        "src": f"fixture:{manifest_json_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "migration_exact": {"t": "bool", "v": bool(kd_obs.get("migration_exact"))},
            "n_minus_2_archived_error": {"t": "bool", "v": bool(kd_obs.get("n_minus_2_archived_error"))},
            "v1_archived_value": {"t": "int", "v": str(kd_obs.get("v1_archived_value", -1))},
            "v2_live_value": {"t": "int", "v": str(kd_obs.get("v2_live_value", -1))},
            "v3_live_value": {"t": "int", "v": str(kd_obs.get("v3_live_value", -1))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if kd_ok else "FAIL",
    decision="accepted" if kd_ok else "refused",
    reason=None if kd_ok else f"rc={proc_kd.returncode} stdout={proc_kd.stdout[:200]} stderr={proc_kd.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_kd,
    elapsed_ms=dt_kd,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/dispatch",
)

# ----------------------------------------------------------------------------
# Step 5: FMT-TESTLOG-1 v1 protocol golden round-trip, sealed commitment, NFC
# ----------------------------------------------------------------------------
proc_tl, exec_tl, dt_tl = run_probe(["--exact", "bd013_probe_testlog_v1", "--ignored", "--nocapture"])
tl_obs = parse_probe_json(proc_tl.stdout)
tl_ok = (
    proc_tl.returncode == 0
    and tl_obs.get("verdict") == "PASS"
    and tl_obs.get("records") == 3
    and tl_obs.get("sealed_commitment") is True
    and tl_obs.get("seed_commitment_rejected") is True
    and tl_obs.get("non_nfc_rejected") is True
    and tl_obs.get("golden_blake3") == protocol_ndjson_digest
)
writer.emit(
    step="testlog.fmt_testlog_1_v1_protocol",
    inputs={"protocol_ndjson": protocol_ndjson_digest},
    expected={
        "t": "map",
        "v": {
            "non_nfc_rejected": {"t": "bool", "v": True},
            "records": {"t": "int", "v": "3"},
            "sealed_commitment": {"t": "bool", "v": True},
            "seed_commitment_rejected": {"t": "bool", "v": True},
        },
        "src": f"fixture:{protocol_ndjson_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "non_nfc_rejected": {"t": "bool", "v": bool(tl_obs.get("non_nfc_rejected"))},
            "records": {"t": "int", "v": str(tl_obs.get("records", -1))},
            "sealed_commitment": {"t": "bool", "v": bool(tl_obs.get("sealed_commitment"))},
            "seed_commitment_rejected": {"t": "bool", "v": bool(tl_obs.get("seed_commitment_rejected"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if tl_ok else "FAIL",
    decision="accepted" if tl_ok else "refused",
    reason=None if tl_ok else f"rc={proc_tl.returncode} stdout={proc_tl.stdout[:200]} stderr={proc_tl.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_tl,
    elapsed_ms=dt_tl,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/fmt-testlog-1",
)

# ----------------------------------------------------------------------------
# Steps 6-12: Corruption-class delete-guard mutation steps (7 classes)
# ----------------------------------------------------------------------------
proc_mut, exec_mut, dt_mut = run_probe(["--exact", "bd013_probe_mutations", "--ignored", "--nocapture"])
mut_obs = parse_probe_json(proc_mut.stdout)

mutation_specs = [
    ("mutation.crc_bitflip", "crc_bitflip", 0, "CodecError::Checksum"),
    ("mutation.truncated", "truncated", 1, "CodecError::Truncated"),
    ("mutation.bad_magic", "bad_magic", 2, "CodecError::BadMagic"),
    ("mutation.unsupported_version", "unsupported_version", 3, "CodecError::UnsupportedVersion"),
    ("mutation.oversized_length", "oversized_length", 4, "CodecError::LengthLimit"),
    ("mutation.trailing_bytes_and_duplicate_key", "trailing_and_duplicate", 5, "CodecError::TrailingBytes+DuplicateKey"),
    ("mutation.canonical_float_nan_and_neg_zero", "canonical_float", 6, "CodecError::NonCanonical(float)"),
]

for step_name, key, trial_idx, control_name in mutation_specs:
    caught = proc_mut.returncode == 0 and mut_obs.get("verdict") == "PASS" and mut_obs.get(key) is True
    writer.emit(
        step=step_name,
        inputs={"fixtures": manifest_json_digest},
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-013"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"rc={proc_mut.returncode} key={key} val={mut_obs.get(key)} stderr={proc_mut.stderr[:200]}",
        refusal=None,
        fault={
            "class": key,
            "library": manifest_json_digest,
            "trial": trial_idx,
            "control": control_name if caught else "missed",
        },
        exec_rec=exec_mut,
        elapsed_ms=round(dt_mut / len(mutation_specs), 3),
        gate="GATE-DET-01",
        stage=f"GATE-DET-01/M0/{key}",
    )

# ----------------------------------------------------------------------------
# Step 13: Deterministic seeded fuzz smoke over upstream decoders (not a 24h soak)
# ----------------------------------------------------------------------------
proc_fz, exec_fz, dt_fz = run_probe(["--exact", "bd013_probe_fuzz_smoke", "--ignored", "--nocapture"])
fz_obs = parse_probe_json(proc_fz.stdout)
fz_ok = (
    proc_fz.returncode == 0
    and fz_obs.get("verdict") == "PASS"
    and fz_obs.get("cases") == 5000
    and fz_obs.get("crashes") == 0
)
writer.emit(
    step="fuzz.fpln_codec_seeded_smoke",
    inputs={
        "fuzz_cargo": fuzz_cargo_digest,
        "fuzz_driver": driver_digest,
        "fuzz_harness": harness_digest,
        "fuzz_lock": fuzz_lock_digest,
        "fuzz_registry": fuzz_reg_digest,
    },
    expected={
        "t": "map",
        "v": {"cases": {"t": "int", "v": "5000"}, "crashes": {"t": "int", "v": "0"}},
        "src": "spec:BD-013-smoke",
    },
    observed={
        "t": "map",
        "v": {"cases": {"t": "int", "v": str(fz_obs.get("cases", -1))}, "crashes": {"t": "int", "v": str(fz_obs.get("crashes", -1))}},
    },
    cmp_op="eq",
    verdict="PASS" if fz_ok else "FAIL",
    decision="accepted" if fz_ok else "refused",
    reason=None if fz_ok else f"rc={proc_fz.returncode} obs={fz_obs} stderr={proc_fz.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_fz,
    elapsed_ms=dt_fz,
    gate="GATE-SEC-01",
    stage="GATE-SEC-01/M0/fpln-codec-smoke",
    seed={"kind": "generator", "value": str(0xBD00_0013_F022_0001)},
)

# ----------------------------------------------------------------------------
# Step 14: Emit and validate lane digest receipt (no self-compare)
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
lane_receipt = {
    "corpus_digest": expected_corpus_digest,
    "crc32c_check": str(crc_obs.get("check", "missing")),
    "crc32c_iscsi_read10": str(crc_obs.get("iscsi_read10", "missing")),
    "lane_machine": tl.detect_lane(),
    "qty_all_goldens_blake3": str(qty_obs.get("all_goldens_blake3", "missing")),
    "schema": "fpline.bd013_lane_receipt/1",
    "testlog_golden_blake3": str(tl_obs.get("golden_blake3", "missing")),
}
if RECEIPT_OUT:
    os.makedirs(os.path.dirname(os.path.abspath(RECEIPT_OUT)), exist_ok=True)
    with open(RECEIPT_OUT, "w", encoding="utf-8") as rf:
        rf.write(tl.canonical_json(lane_receipt) + "\n")

lane_errs: list[str] = []
if not (crc_ok and qty_ok and kd_ok and tl_ok):
    lane_errs.append("lane receipt incomplete (one or more codec steps failed)")
if not tl.BLAKE3_RE.match(lane_receipt["qty_all_goldens_blake3"]):
    lane_errs.append("invalid qty_all_goldens_blake3")
if not tl.BLAKE3_RE.match(lane_receipt["testlog_golden_blake3"]):
    lane_errs.append("invalid testlog_golden_blake3")

dt_lane = (tl.time.monotonic_ns() - t0) / 1_000_000.0
lane_ok = len(lane_errs) == 0
lane_receipt_digest = tl.blake3_bytes(tl.canonical_json(lane_receipt).encode("utf-8"))

writer.emit(
    step="lane.emit_and_validate_receipt",
    inputs={"lane_receipt": lane_receipt_digest},
    expected={"t": "map", "v": {"errors": {"t": "int", "v": "0"}, "verdict": {"t": "str", "v": "PASS"}}, "src": "spec:BD-013"},
    observed={"t": "map", "v": {"errors": {"t": "int", "v": str(len(lane_errs))}, "lane": {"t": "str", "v": tl.detect_lane()}, "verdict": {"t": "str", "v": "PASS" if lane_ok else "FAIL"}}},
    cmp_op="eq",
    verdict="PASS" if lane_ok else "FAIL",
    decision="accepted" if lane_ok else "refused",
    reason=None if lane_ok else "; ".join(lane_errs)[:400],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_lane,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/formats-lane",
)

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if (
    receipt["verdict"] != "PASS"
    or receipt.get("steps_not_run", 1) != 0
    or receipt.get("steps_pass", 0) <= 0
    or receipt.get("steps_fail", 1) != 0
):
    for rec in writer.records:
        if rec.get("verdict") != "PASS" and rec.get("step") not in ("run.start", "run.end"):
            print(
                f"FAIL seq={rec.get('seq')} step={rec.get('step')} "
                f"verdict={rec.get('verdict')} reason={rec.get('reason')}",
                file=sys.stderr,
            )
    sys.exit(1)
PY
