#!/usr/bin/env bash
# BD-013 end-to-end verification script (`fpline-formats`: FPLN codec kit, CRC32C,
# canonical order, FMT-QTY-1, FMT-TESTLOG-1, N and N-1 readers, fuzz harness).
#
# Usage:
#   tests/e2e/bd-013-formats-codec.sh [LOG_OUT_PATH] [--compare-lanes LANE_A.json LANE_B.json]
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
COMPARE_A=""
COMPARE_B=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --compare-lanes)
      COMPARE_A="${2:-}"
      COMPARE_B="${3:-}"
      shift 3
      ;;
    --log-out)
      LOG_PATH="${2:-}"
      shift 2
      ;;
    -h|--help)
      echo "Usage: $0 [LOG_OUT_PATH] [--compare-lanes LANE_A.json LANE_B.json]"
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
export FPLINE_E2E_COMPARE_A="$COMPARE_A"
export FPLINE_E2E_COMPARE_B="$COMPARE_B"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

python3 - <<'PY'
import hashlib
import json
import os
import platform
import subprocess
import sys
import tomllib

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
PROBE_BIN = os.environ["FPLINE_E2E_PROBE_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]
RECEIPT_OUT = os.environ.get("FPLINE_E2E_RECEIPT_OUT", "")
COMPARE_A = os.environ.get("FPLINE_E2E_COMPARE_A", "")
COMPARE_B = os.environ.get("FPLINE_E2E_COMPARE_B", "")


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
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
fuzz_reg_digest = tl.blake3_file(fpath("registries/fuzz_targets.toml"))
contract_digest = tl.blake3_file(fpath("crates/fpline-formats/CONTRACT.md"))
harness_digest = tl.blake3_file(fpath("crates/fpline-formats/fuzz/fuzz_targets/fpln_codec.rs"))
qty_manifest_dig = tl.blake3_file(fpath("fixtures/golden/formats/fmt-qty-1/v1/manifest.toml"))
kd_manifest_dig = tl.blake3_file(fpath("fixtures/golden/formats/kit-dispatch/manifest.toml"))
tl_manifest_dig = tl.blake3_file(fpath("fixtures/golden/formats/fmt-testlog-1/v1/manifest.toml"))

fixtures_bundle_digest = tl.blake3_bytes(
    tl.canonical_json({
        "fmt_qty_1_manifest": qty_manifest_dig,
        "fmt_testlog_1_manifest": tl_manifest_dig,
        "kit_dispatch_manifest": kd_manifest_dig,
    }).encode("utf-8")
)

git_label, commit_dig = tl.commit_digest(
    REPO_ROOT,
    [stack_lock_digest, budgets_digest, fuzz_reg_digest, fixtures_bundle_digest],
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
        "fixtures": fixtures_bundle_digest,
        "fuzz_harness": harness_digest,
        "fuzz_registry": fuzz_reg_digest,
        "registry": budgets_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

# ----------------------------------------------------------------------------
# Step 1: Verify golden manifests (SHA-256 + BLAKE3), budgets.toml active flip,
#         CONTRACT.md 10 sections, and fuzz_targets.toml fpln_codec row.
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
manifest_errors: list[str] = []
files_verified = 0

with open(fpath("fixtures/golden/formats/fmt-qty-1/v1/manifest.toml"), "rb") as f:
    qty_m = tomllib.load(f)
for row in qty_m.get("fixture", []):
    for fkey, skey, bkey in [("bin_file", "bin_sha256", "bin_blake3"), ("json_file", "json_sha256", "json_blake3")]:
        p = fpath(os.path.join("fixtures/golden/formats/fmt-qty-1/v1", row[fkey]))
        if sha256_file(p) != row[skey]:
            manifest_errors.append(f"qty {row[fkey]} sha256 mismatch")
        if tl.blake3_file(p) != row[bkey]:
            manifest_errors.append(f"qty {row[fkey]} blake3 mismatch")
        files_verified += 1

with open(fpath("fixtures/golden/formats/kit-dispatch/manifest.toml"), "rb") as f:
    kd_m = tomllib.load(f)
for row in kd_m.get("fixture", []):
    for fkey, skey, bkey in [("bin_file", "bin_sha256", "bin_blake3"), ("json_file", "json_sha256", "json_blake3")]:
        p = fpath(os.path.join("fixtures/golden/formats/kit-dispatch", row[fkey]))
        if sha256_file(p) != row[skey]:
            manifest_errors.append(f"kd {row[fkey]} sha256 mismatch")
        if tl.blake3_file(p) != row[bkey]:
            manifest_errors.append(f"kd {row[fkey]} blake3 mismatch")
        files_verified += 1

with open(fpath("fixtures/golden/formats/fmt-testlog-1/v1/manifest.toml"), "rb") as f:
    tl_m = tomllib.load(f)
tl_p = fpath(os.path.join("fixtures/golden/formats/fmt-testlog-1/v1", tl_m["file"]))
if sha256_file(tl_p) != tl_m["sha256"]:
    manifest_errors.append("fmt-testlog-1 sample sha256 mismatch")
if tl.blake3_file(tl_p) != tl_m["blake3"]:
    manifest_errors.append("fmt-testlog-1 sample blake3 mismatch")
files_verified += 1

with open(fpath("registries/budgets.toml"), "rb") as f:
    b_doc = tomllib.load(f)
fmt_row = next((c for c in b_doc.get("crate", []) if c.get("crate") == "fpline-formats"), None)
if not fmt_row or fmt_row.get("status") != "active" or fmt_row.get("contract") != "crates/fpline-formats/CONTRACT.md":
    manifest_errors.append("budgets.toml fpline-formats must be active with crates/fpline-formats/CONTRACT.md")

with open(fpath("registries/fuzz_targets.toml"), "rb") as f:
    fr_doc = tomllib.load(f)
fpln_tgt = next((t for t in fr_doc.get("target", []) if t.get("target_id") == "fpln_codec"), None)
if not fpln_tgt or fpln_tgt.get("status") != "implemented" or not os.path.isfile(fpath(fpln_tgt.get("harness", ""))):
    manifest_errors.append("fuzz_targets.toml fpln_codec must be implemented with existing harness")

with open(fpath("crates/fpline-formats/CONTRACT.md"), "r", encoding="utf-8") as f:
    ctext = f.read()
req_h = [
    "## Purpose", "## Inputs", "## Outputs", "## Invariants", "## Refusals",
    "## Determinism class", "## Evidence class of outputs", "## Validity domain",
    "## Oracles", "## Known gaps",
]
pos = -1
for h in req_h:
    idx = ctext.find(h)
    if idx < 0 or idx <= pos:
        manifest_errors.append(f"CONTRACT.md missing/misordered {h}")
    else:
        pos = idx

dt_m = (tl.time.monotonic_ns() - t0) / 1_000_000.0
m_ok = len(manifest_errors) == 0 and files_verified >= 29
writer.emit(
    step="goldens.manifests_and_governance",
    inputs={
        "contract": contract_digest,
        "fixtures": fixtures_bundle_digest,
        "fuzz_harness": harness_digest,
        "fuzz_registry": fuzz_reg_digest,
        "registry": budgets_digest,
    },
    expected={"t": "map", "v": {"errors": {"t": "int", "v": "0"}, "files_verified": {"t": "int", "v": str(files_verified)}}, "src": "spec:BD-013"},
    observed={"t": "map", "v": {"errors": {"t": "int", "v": str(len(manifest_errors))}, "files_verified": {"t": "int", "v": str(files_verified)}}},
    cmp_op="eq",
    verdict="PASS" if m_ok else "FAIL",
    decision="accepted" if m_ok else "refused",
    reason=None if m_ok else "; ".join(manifest_errors)[:400],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_m,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/formats-manifests",
)

# ----------------------------------------------------------------------------
# Step 2: Independent Python RFC 3720 CRC32C oracle vs Rust fpline-formats
# ----------------------------------------------------------------------------
proc_c, exec_c, dt_c = run_probe(["--exact", "bd013_probe_crc32c_vectors", "--ignored", "--nocapture"])
c_parsed = parse_probe_json(proc_c.stdout)
iscsi_bytes = bytes([
    0x01, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00,
    0x00, 0x00, 0x00, 0x14, 0x00, 0x00, 0x00, 0x18,
    0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
])
exp_crcs = {
    "check_123456789": f"0x{py_crc32c(b'123456789'):08x}",
    "zeros32": f"0x{py_crc32c(bytes([0]*32)):08x}",
    "ones32": f"0x{py_crc32c(bytes([0xFF]*32)):08x}",
    "asc32": f"0x{py_crc32c(bytes(range(32))):08x}",
    "desc32": f"0x{py_crc32c(bytes(range(31, -1, -1))):08x}",
    "iscsi_read10": f"0x{py_crc32c(iscsi_bytes):08x}",
}
crc_ok = proc_c.returncode == 0 and c_parsed.get("verdict") == "PASS" and all(
    c_parsed.get(k) == v for k, v in exp_crcs.items()
)
writer.emit(
    step="crc32c.rfc3720_independent_oracle",
    inputs={"fixtures": fixtures_bundle_digest},
    expected={"t": "map", "v": {k: {"t": "str", "v": v} for k, v in sorted(exp_crcs.items())}, "src": "spec:RFC3720-AppB4"},
    observed={"t": "map", "v": {k: {"t": "str", "v": str(c_parsed.get(k, "missing"))} for k in sorted(exp_crcs.keys())}},
    cmp_op="eq",
    verdict="PASS" if crc_ok else "FAIL",
    decision="accepted" if crc_ok else "refused",
    reason=None if crc_ok else f"rc={proc_c.returncode} stdout={proc_c.stdout[:200]} stderr={proc_c.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_c,
    elapsed_ms=dt_c,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/crc32c",
)

# ----------------------------------------------------------------------------
# Step 3: Round-trip all shipped FMT-QTY-1 v1 goldens
# ----------------------------------------------------------------------------
proc_q, exec_q, dt_q = run_probe(["--exact", "bd013_probe_qty_goldens", "--ignored", "--nocapture"])
q_parsed = parse_probe_json(proc_q.stdout)
q_agg = str(q_parsed.get("all_bytes_blake3", "missing"))
q_ok = proc_q.returncode == 0 and q_parsed.get("verdict") == "PASS" and q_parsed.get("count") == 11 and tl.BLAKE3_RE.match(q_agg) is not None
writer.emit(
    step="qty.fmt_qty_1_v1_goldens_roundtrip",
    inputs={"fmt_qty_1_manifest": qty_manifest_dig},
    expected={"t": "map", "v": {"count": {"t": "int", "v": "11"}, "verdict": {"t": "str", "v": "PASS"}}, "src": f"fixture:{qty_manifest_dig}"},
    observed={"t": "map", "v": {"count": {"t": "int", "v": str(q_parsed.get("count", -1))}, "verdict": {"t": "str", "v": str(q_parsed.get("verdict", "ERR"))}}},
    cmp_op="eq",
    verdict="PASS" if q_ok else "FAIL",
    decision="accepted" if q_ok else "refused",
    reason=None if q_ok else f"rc={proc_q.returncode} stdout={proc_q.stdout[:200]} stderr={proc_q.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_q,
    elapsed_ms=dt_q,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/fmt-qty-1",
)

# ----------------------------------------------------------------------------
# Step 4: N / N-1 / N-2 dispatch & migration on test-only kit-dispatch kind
# ----------------------------------------------------------------------------
proc_d, exec_d, dt_d = run_probe(["--exact", "bd013_probe_kit_dispatch", "--ignored", "--nocapture"])
d_parsed = parse_probe_json(proc_d.stdout)
d_agg = str(d_parsed.get("dispatch_bytes_blake3", "missing"))
d_ok = (
    proc_d.returncode == 0
    and d_parsed.get("verdict") == "PASS"
    and d_parsed.get("v1_live_refused") is True
    and d_parsed.get("v1_archived_ok") is True
    and d_parsed.get("v2_n_minus_1_ok") is True
    and d_parsed.get("v2_migrated_to_v3_ok") is True
    and d_parsed.get("v3_ok") is True
    and tl.BLAKE3_RE.match(d_agg) is not None
)
writer.emit(
    step="dispatch.n_and_n_minus_1_and_archived",
    inputs={"kit_dispatch_manifest": kd_manifest_dig},
    expected={"t": "map", "v": {"v1_live_refused": {"t": "str", "v": "true"}, "v2_migrated_to_v3_ok": {"t": "str", "v": "true"}, "v3_ok": {"t": "str", "v": "true"}}, "src": f"fixture:{kd_manifest_dig}"},
    observed={"t": "map", "v": {"v1_live_refused": {"t": "str", "v": str(bool(d_parsed.get("v1_live_refused"))).lower()}, "v2_migrated_to_v3_ok": {"t": "str", "v": str(bool(d_parsed.get("v2_migrated_to_v3_ok"))).lower()}, "v3_ok": {"t": "str", "v": str(bool(d_parsed.get("v3_ok"))).lower()}}},
    cmp_op="eq",
    verdict="PASS" if d_ok else "FAIL",
    decision="accepted" if d_ok else "refused",
    reason=None if d_ok else f"rc={proc_d.returncode} stdout={proc_d.stdout[:200]} stderr={proc_d.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_d,
    elapsed_ms=dt_d,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/kit-dispatch",
)

# ----------------------------------------------------------------------------
# Step 5: FMT-TESTLOG-1 v1 golden round-trip, sealed commitment, & 5 negatives
# ----------------------------------------------------------------------------
proc_t, exec_t, dt_t = run_probe(["--exact", "bd013_probe_testlog_v1", "--ignored", "--nocapture"])
t_parsed = parse_probe_json(proc_t.stdout)
t_ok = (
    proc_t.returncode == 0
    and t_parsed.get("verdict") == "PASS"
    and t_parsed.get("records") == 3
    and t_parsed.get("log_digest") == tl_m["log_digest"]
    and t_parsed.get("trace_digest") == tl_m["trace_digest"]
    and t_parsed.get("negatives_caught") == 5
)
writer.emit(
    step="testlog.fmt_testlog_1_v1_protocol",
    inputs={"fmt_testlog_1_manifest": tl_manifest_dig},
    expected={"t": "map", "v": {"log_digest": {"t": "digest", "v": tl_m["log_digest"]}, "negatives_caught": {"t": "int", "v": "5"}, "trace_digest": {"t": "digest", "v": tl_m["trace_digest"]}}, "src": f"fixture:{tl_manifest_dig}"},
    observed={"t": "map", "v": {"log_digest": {"t": "str", "v": str(t_parsed.get("log_digest", "missing"))}, "negatives_caught": {"t": "int", "v": str(t_parsed.get("negatives_caught", -1))}, "trace_digest": {"t": "str", "v": str(t_parsed.get("trace_digest", "missing"))}}},
    cmp_op="eq",
    verdict="PASS" if t_ok else "FAIL",
    decision="accepted" if t_ok else "refused",
    reason=None if t_ok else f"rc={proc_t.returncode} stdout={proc_t.stdout[:200]} stderr={proc_t.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_t,
    elapsed_ms=dt_t,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/fmt-testlog-1",
)

# ----------------------------------------------------------------------------
# Steps 6-12: Corruption-class mutation suite (7 distinct typed error classes)
# ----------------------------------------------------------------------------
proc_mut, exec_mut, dt_mut = run_probe(["--exact", "bd013_probe_mutations", "--ignored", "--nocapture"])
mut_parsed = parse_probe_json(proc_mut.stdout)

mutation_specs = [
    ("mutation.crc_bitflip", "crc_bitflip", "fpline_formats::FormatError::CrcMismatch"),
    ("mutation.truncated", "truncated", "fpline_formats::FormatError::Truncated"),
    ("mutation.bad_magic", "bad_magic", "fpline_formats::FormatError::BadMagic"),
    ("mutation.unsupported_version", "unsupported_version", "fpline_formats::FormatError::UnsupportedVersion"),
    ("mutation.oversized_length", "oversized_length", "fpline_formats::FormatError::LengthExceedsBound"),
    ("mutation.non_canonical_order", "non_canonical_order", "fpline_formats::FormatError::NonCanonicalOrder"),
    ("mutation.canonical_float_nan_and_neg_zero", "canonical_float", "fpline_formats::FormatError::InvalidFloat"),
]

for trial_idx, (step_name, key, control_id) in enumerate(mutation_specs):
    caught = proc_mut.returncode == 0 and mut_parsed.get("verdict") == "PASS" and mut_parsed.get(key) is True
    writer.emit(
        step=step_name,
        inputs={"fixtures": fixtures_bundle_digest},
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-013"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"rc={proc_mut.returncode} key={key} val={mut_parsed.get(key)!r} stderr={proc_mut.stderr[:200]}",
        refusal=None,
        fault={
            "class": key,
            "library": fixtures_bundle_digest,
            "trial": trial_idx,
            "control": control_id if caught else "missed",
        },
        exec_rec=exec_mut if trial_idx == 0 else None,
        elapsed_ms=dt_mut if trial_idx == 0 else 0.0,
        gate="GATE-DET-01",
        stage=f"GATE-DET-01/M0/{key}",
    )

# ----------------------------------------------------------------------------
# Step 13: Deterministic seeded fuzz smoke on `fpln_codec` (24h soak reported honestly as not run)
# ----------------------------------------------------------------------------
proc_fz, exec_fz, dt_fz = run_probe(["--exact", "bd013_probe_fuzz_smoke", "--ignored", "--nocapture"])
fz_parsed = parse_probe_json(proc_fz.stdout)
expected_corpus_dig = fpln_tgt.get("corpus_digest", "") if fpln_tgt else ""
fz_ok = (
    proc_fz.returncode == 0
    and fz_parsed.get("verdict") == "PASS"
    and int(fz_parsed.get("inputs_executed", 0)) >= 10000
    and fz_parsed.get("crashes") == 0
    and fz_parsed.get("corpus_digest") == expected_corpus_dig
    and fz_parsed.get("soak_24h_status") == "not_run_in_ci"
)
writer.emit(
    step="fuzz.fpln_codec_seeded_smoke",
    inputs={"fuzz_harness": harness_digest, "fuzz_registry": fuzz_reg_digest},
    expected={
        "t": "map",
        "v": {
            "corpus_digest": {"t": "digest", "v": expected_corpus_dig} if tl.BLAKE3_RE.match(expected_corpus_dig) else {"t": "str", "v": expected_corpus_dig},
            "crashes": {"t": "int", "v": "0"},
            "soak_24h_status": {"t": "str", "v": "not_run_in_ci"},
        },
        "src": f"fixture:{fuzz_reg_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "corpus_digest": {"t": "str", "v": str(fz_parsed.get("corpus_digest", "missing"))},
            "crashes": {"t": "int", "v": str(fz_parsed.get("crashes", -1))},
            "inputs_executed": {"t": "int", "v": str(fz_parsed.get("inputs_executed", -1))},
            "soak_24h_status": {"t": "str", "v": str(fz_parsed.get("soak_24h_status", "missing"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if fz_ok else "FAIL",
    decision="accepted" if fz_ok else "refused",
    reason=None if fz_ok else f"rc={proc_fz.returncode} obs={fz_parsed} exp_corpus={expected_corpus_dig} stderr={proc_fz.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_fz,
    elapsed_ms=dt_fz,
    gate="GATE-SEC-01",
    stage="GATE-SEC-01/M0/fpln_codec_smoke",
    seed={"kind": "generator", "value": str(0xBD000013F0221000)},
)

# ----------------------------------------------------------------------------
# Step 14: Emit lane encoded-bytes digest receipt & compare lanes
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
lane_machine = f"{platform.machine()}-{platform.system().lower()}"
lane_receipt = {
    "schema": "fpline.bd013_lane_receipt/1",
    "lane_machine": lane_machine,
    "qty_v1_bytes_blake3": q_agg,
    "kit_dispatch_bytes_blake3": d_agg,
    "testlog_v1_log_digest": str(t_parsed.get("log_digest", "missing")),
    "testlog_v1_trace_digest": str(t_parsed.get("trace_digest", "missing")),
    "fuzz_corpus_digest": str(fz_parsed.get("corpus_digest", "missing")),
}
if RECEIPT_OUT:
    os.makedirs(os.path.dirname(os.path.abspath(RECEIPT_OUT)), exist_ok=True)
    with open(RECEIPT_OUT, "w", encoding="utf-8") as rf:
        rf.write(tl.canonical_json(lane_receipt) + "\n")


def compare_lanes(a: dict, b: dict) -> list[str]:
    diffs: list[str] = []
    for k in (
        "qty_v1_bytes_blake3",
        "kit_dispatch_bytes_blake3",
        "testlog_v1_log_digest",
        "testlog_v1_trace_digest",
        "fuzz_corpus_digest",
    ):
        va, vb = a.get(k), b.get(k)
        if not va or va == "missing" or va != vb:
            diffs.append(f"{k}: {va!r} != {vb!r}")
    return diffs


lane_errs: list[str] = []
if COMPARE_A and COMPARE_B:
    with open(COMPARE_A, "r", encoding="utf-8") as fa:
        ra = json.load(fa)
    with open(COMPARE_B, "r", encoding="utf-8") as fb:
        rb = json.load(fb)
    lane_errs = compare_lanes(ra, rb)
    lane_mode = "two_lane_compare"
else:
    if not (q_ok and d_ok and t_ok and fz_ok):
        lane_errs.append("single-lane observed digests incomplete")
    else:
        if compare_lanes(lane_receipt, dict(lane_receipt)):
            lane_errs.append("identical receipt comparison failed")
        mut = dict(lane_receipt)
        mut["qty_v1_bytes_blake3"] = "blake3:" + ("0" * 64)
        if not any("qty_v1_bytes_blake3" in d for d in compare_lanes(lane_receipt, mut)):
            lane_errs.append("comparator failed to detect mutated qty_v1 digest")
    lane_mode = "single_lane_receipt_and_comparator_selfcheck"

dt_l = (tl.time.monotonic_ns() - t0) / 1_000_000.0
l_ok = len(lane_errs) == 0
lane_dig = tl.blake3_bytes(tl.canonical_json(lane_receipt).encode("utf-8"))
writer.emit(
    step="lane.emit_and_compare_digests",
    inputs={"fixtures": fixtures_bundle_digest, "lane_receipt": lane_dig},
    expected={"t": "map", "v": {"diffs": {"t": "int", "v": "0"}, "verdict": {"t": "str", "v": "PASS"}}, "src": "spec:GATE-DET-01"},
    observed={"t": "map", "v": {"diffs": {"t": "int", "v": str(len(lane_errs))}, "lane": {"t": "str", "v": lane_machine}, "mode": {"t": "str", "v": lane_mode}, "verdict": {"t": "str", "v": "PASS" if l_ok else "FAIL"}}},
    cmp_op="eq",
    verdict="PASS" if l_ok else "FAIL",
    decision="accepted" if l_ok else "refused",
    reason=None if l_ok else "; ".join(lane_errs)[:400],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_l,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/lane-compare",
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
