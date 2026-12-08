#!/usr/bin/env bash
# BD-029 LabRuntime CI matrix, planted failure replay, and 100-case DPOR sample E2E script.
#
# Usage:
#   tests/e2e/bd-029-lab-matrix.sh [LOG_OUT_PATH]
#
# Environment:
#   FPLINE_LAB_PROBE_BIN  Prebuilt compiled test executable (e2e_bd_029) exposing the ignored
#                         probe `bd029_probe_emit_e2e_log` (passed by e2e_bd_029.rs via
#                         std::env::current_exe()). Never invokes `cargo build` when set.
#   FPLINE_TESTLOG_OUT    Optional default output path for the emitted FMT-TESTLOG-1 NDJSON log.
#   FPLINE_DPOR_RUNS      Optional DPOR sample case count (default 100, range 1..=10000).
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd-029-lab-matrix.ndjson}}"
DPOR_RUNS="${FPLINE_DPOR_RUNS:-100}"
mkdir -p "$(dirname -- "$LOG_PATH")"

PROBE_BIN="${FPLINE_LAB_PROBE_BIN:-${FPLINE_LAB_BIN:-}}"
if [[ -z "$PROBE_BIN" ]]; then
  echo "bd-029-e2e: set FPLINE_LAB_PROBE_BIN (or run via cargo test -p fpline-lab --test e2e_bd_029)" >&2
  exit 1
fi

if [[ ! -x "$PROBE_BIN" ]]; then
  echo "bd-029-e2e: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

TS="$(date -u +%Y-%m-%dT%H:%M:%S).000Z"
RUN_ID="BD-029.$(date -u +%Y%m%dT%H%M%SZ).lab"
ERR_FILE="$(mktemp)"
trap 'rm -f "$ERR_FILE"' EXIT

set +e
OUT="$(FPLINE_BD029_LOG_PATH="$LOG_PATH" \
  FPLINE_BD029_DPOR_RUNS="$DPOR_RUNS" \
  FPLINE_BD029_RUN_ID="$RUN_ID" \
  FPLINE_BD029_TS="$TS" \
  "$PROBE_BIN" --exact bd029_probe_emit_e2e_log --ignored --nocapture 2>"$ERR_FILE")"
BIN_RC=$?
set -e

if [[ $BIN_RC -ne 0 ]]; then
  ERR_TXT="$(cat "$ERR_FILE" 2>/dev/null || true)"
  echo "bd-029-e2e: probe exited with code $BIN_RC: $ERR_TXT" >&2
  exit "$BIN_RC"
fi

SUMMARY_LINE="$(printf '%s\n' "$OUT" | grep '^FPLINE_BD029_SUMMARY:' | tail -n 1 | sed 's/^FPLINE_BD029_SUMMARY://')"
if [[ -z "$SUMMARY_LINE" ]]; then
  echo "bd-029-e2e: probe stdout missing FPLINE_BD029_SUMMARY line" >&2
  exit 8
fi

export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

# Self-check FMT-TESTLOG-1 field completeness + full testlog_v1 V-01..V-22 validator.
python3 - "$LOG_PATH" "$SUMMARY_LINE" "$DPOR_RUNS" <<'PY'
import json
import pathlib
import sys

import testlog_v1 as tl

log_path = pathlib.Path(sys.argv[1])
summary_raw = sys.argv[2].strip()
expected_dpor = int(sys.argv[3])

REQUIRED_KEYS = [
    "schema", "ts", "run_id", "seq", "bead", "gate", "stage", "step", "seed",
    "inputs", "inputs_digest", "expected", "observed", "cmp", "tolerance_id",
    "verdict", "decision", "reason", "refusal", "fault", "exec", "vt_ns",
    "elapsed_ms", "crash_pack",
]

summary = json.loads(summary_raw)
for k in (
    "log_digest", "matrix_trace_digest", "ci_seeds", "ci_cases",
    "dpor_runs", "dpor_unique_classes", "nightly_dpor_cases", "verdict",
):
    if k not in summary:
        raise SystemExit(f"bd-029-e2e: summary missing key {k}")
if summary["ci_seeds"] != 1000 or summary["ci_cases"] != 4000:
    raise SystemExit(f"bd-029-e2e: unexpected CI matrix counts {summary}")
if summary["dpor_runs"] != expected_dpor or summary["nightly_dpor_cases"] != 10000:
    raise SystemExit(f"bd-029-e2e: unexpected DPOR counts {summary}")
if expected_dpor >= 10 and summary["dpor_unique_classes"] < 2:
    raise SystemExit(f"bd-029-e2e: expected >=2 DPOR classes, got {summary['dpor_unique_classes']}")
if summary["verdict"] != "PASS":
    raise SystemExit(f"bd-029-e2e: non-PASS verdict {summary['verdict']}")

if not log_path.is_file():
    raise SystemExit(f"bd-029-e2e: missing log file {log_path}")

disk_bytes = log_path.read_bytes()
log_digest, trace_digest = tl.validate_log_bytes(
    disk_bytes,
    expected_bead="BD-029",
    expected_bin_digests={},
    log_path=log_path,
)
if log_digest != summary["log_digest"]:
    raise SystemExit(f"bd-029-e2e: log_digest mismatch {log_digest} != {summary['log_digest']}")

lines = disk_bytes.decode("utf-8").splitlines()
if len(lines) < 8:
    raise SystemExit(f"bd-029-e2e: expected >= 8 records, got {len(lines)}")

steps = set()
for idx, raw in enumerate(lines):
    rec = json.loads(raw)
    if list(rec.keys()) != REQUIRED_KEYS:
        raise SystemExit(f"bd-029-e2e: seq {idx} non-canonical keys {list(rec.keys())}")
    if rec["verdict"] != "PASS":
        raise SystemExit(f"bd-029-e2e: seq {idx} ({rec['step']}) verdict={rec['verdict']}")
    if rec["vt_ns"] is None:
        raise SystemExit(f"bd-029-e2e: seq {idx} missing vt_ns")
    steps.add(rec["step"])

for required in (
    "run.start",
    "ci.seed_matrix_0_999",
    "basic_schedule.writer_restart",
    "basic_schedule.projection_restart",
    "basic_schedule.harvest_cancellation",
    "replay.planted_failing_seed_777",
    "dpor.sample_boundary_coverage",
    "run.end",
):
    if required not in steps:
        raise SystemExit(f"bd-029-e2e: missing required step {required}")

summary["trace_digest"] = trace_digest
print(json.dumps(summary, sort_keys=True, separators=(",", ":")))
PY
