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
CALLER_PWD="$(pwd)"

abs_from_caller() {
  case "$1" in
    /*) printf '%s\n' "$1" ;;
    *)  printf '%s/%s\n' "$CALLER_PWD" "$1" ;;
  esac
}

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
RAW_LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd-029-lab-matrix.ndjson}}"
LOG_PATH="$(abs_from_caller "$RAW_LOG_PATH")"
DPOR_RUNS="${FPLINE_DPOR_RUNS:-100}"
mkdir -p "$(dirname -- "$LOG_PATH")"

RAW_PROBE_BIN="${FPLINE_LAB_PROBE_BIN:-${FPLINE_LAB_BIN:-}}"
if [[ -z "$RAW_PROBE_BIN" ]]; then
  echo "bd-029-e2e: set FPLINE_LAB_PROBE_BIN (or run via cargo test -p fpline-lab --test e2e_bd_029)" >&2
  exit 1
fi
PROBE_BIN="$(abs_from_caller "$RAW_PROBE_BIN")"

cd "$REPO_ROOT" || exit 1

if [[ ! -x "$PROBE_BIN" ]]; then
  echo "bd-029-e2e: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

TS="$(date -u +%Y-%m-%dT%H:%M:%S).000Z"
RUN_ID="BD-029.$(date -u +%Y%m%dT%H%M%SZ).lab"
SCRATCH_BASE="${BIG_SCRATCH:-${TMPDIR:-/tmp}}"
mkdir -p "$SCRATCH_BASE"
ERR_FILE="$(mktemp "$SCRATCH_BASE/bd029_err.XXXXXX")"
STAGE_DIR="$(mktemp -d "$SCRATCH_BASE/bd029_stage.XXXXXX")"
STAGE_LOG="$STAGE_DIR/bd029.ndjson"
trap 'rm -rf "$ERR_FILE" "$STAGE_DIR"' EXIT

set +e
OUT="$(FPLINE_BD029_LOG_PATH="$STAGE_LOG" \
  FPLINE_BD029_DPOR_RUNS="$DPOR_RUNS" \
  FPLINE_BD029_RUN_ID="$RUN_ID" \
  FPLINE_BD029_TS="$TS" \
  "$PROBE_BIN" --exact bd029_probe_emit_e2e_log --ignored --nocapture 2>"$ERR_FILE")"
BIN_RC=$?
set -e

PUB_OK=0
if [[ -f "$STAGE_LOG" ]]; then
  if [[ -L "$LOG_PATH" ]]; then
    echo "bd-029-e2e: refusing symlink at log destination $LOG_PATH" >&2
    exit 8
  fi
  PUB_TMP=""
  if PUB_TMP="$(mktemp "$(dirname -- "$LOG_PATH")/.bd029_pub.XXXXXX" 2>/dev/null)"; then
    if cp "$STAGE_LOG" "$PUB_TMP" 2>/dev/null && mv -f "$PUB_TMP" "$LOG_PATH" 2>/dev/null; then
      PUB_TMP=""
      PUB_OK=1
    else
      rm -f "$PUB_TMP"
      echo "bd-029-e2e: warning: could not publish staged log to $LOG_PATH" >&2
    fi
  else
    echo "bd-029-e2e: warning: could not create temp file in $(dirname -- "$LOG_PATH")" >&2
  fi
fi

export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

if [[ $BIN_RC -ne 0 ]]; then
  if [[ -f "$STAGE_LOG" ]]; then
    if ! python3 - "$STAGE_LOG" <<'PY' >&2
import pathlib, sys, tomllib, testlog_v1 as tl
p = pathlib.Path(sys.argv[1])
ft_path = pathlib.Path("fixtures/lab/protocol-faults.toml")
ft = tomllib.loads(ft_path.read_text(encoding="utf-8"))
cm = {}
for row in ft["recipe"]:
    if row["class"] != "none":
        cm.setdefault(row["class"], set()).add(row["control"])
fl = {"library_digest": tl.blake3_bytes(ft_path.read_bytes()), "classes": {c: {"controls": sorted(v), "trials": 1} for c, v in cm.items()}}
try:
    tl.validate_log_bytes(p.read_bytes(), expected_bead="BD-029", expected_bin_digests={}, fault_library=fl, log_path=p)
except Exception as exc:
    print(f"bd-029-e2e: failing log validation rejected: {exc}")
    sys.exit(8)
print(f"bd-029-e2e: failing log validated cleanly at {p}")
PY
    then
      echo "bd-029-e2e: failing log failed FMT-TESTLOG-1 validation" >&2
    fi
  fi
  ERR_TXT="$(cat "$ERR_FILE" 2>/dev/null || true)"
  echo "bd-029-e2e: probe exited with code $BIN_RC: $ERR_TXT" >&2
  exit "$BIN_RC"
fi

if [[ $PUB_OK -ne 1 ]]; then
  echo "bd-029-e2e: refusing success because staged log was not published to $LOG_PATH" >&2
  exit 1
fi

SUMMARY_LINE="$({ printf '%s\n' "$OUT" | grep '^FPLINE_BD029_SUMMARY:' || true; } | tail -n 1 | sed 's/^FPLINE_BD029_SUMMARY://')"
if [[ -z "$SUMMARY_LINE" ]]; then
  echo "bd-029-e2e: probe stdout missing FPLINE_BD029_SUMMARY line" >&2
  exit 8
fi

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
    "dpor_runs", "dpor_unique_classes", "dpor_distinct_orders", "nightly_dpor_cases", "verdict",
):
    if k not in summary:
        raise SystemExit(f"bd-029-e2e: summary missing key {k}")
if summary["ci_seeds"] != 1000 or summary["ci_cases"] != 20000:
    raise SystemExit(f"bd-029-e2e: unexpected CI matrix counts {summary}")
if summary["dpor_runs"] != expected_dpor or summary["nightly_dpor_cases"] != 10000:
    raise SystemExit(f"bd-029-e2e: unexpected DPOR counts {summary}")
if summary["dpor_unique_classes"] < 1:
    raise SystemExit(f"bd-029-e2e: expected >=1 DPOR class, got {summary['dpor_unique_classes']}")
if expected_dpor >= 10 and summary["dpor_distinct_orders"] < 2:
    raise SystemExit(f"bd-029-e2e: expected >=2 DPOR orders, got {summary['dpor_distinct_orders']}")
if summary["verdict"] != "PASS":
    raise SystemExit(f"bd-029-e2e: non-PASS verdict {summary['verdict']}")

if not log_path.is_file():
    raise SystemExit(f"bd-029-e2e: missing log file {log_path}")

disk_bytes = log_path.read_bytes()
lines = tl.ndjson_lines(disk_bytes)
import tomllib
fault_toml_path = pathlib.Path("fixtures/lab/protocol-faults.toml")
fault_toml_bytes = fault_toml_path.read_bytes()
fault_toml = tomllib.loads(fault_toml_bytes.decode("utf-8"))
cls_map = {}
for row in fault_toml["recipe"]:
    if row["class"] != "none":
        cls_map.setdefault(row["class"], set()).add(row["control"])
fault_library = {
    "library_digest": tl.blake3_bytes(fault_toml_bytes),
    "classes": {c: {"controls": sorted(ctrls), "trials": 1} for c, ctrls in cls_map.items()},
}
log_digest, trace_digest = tl.validate_log_bytes(
    disk_bytes,
    expected_bead="BD-029",
    expected_bin_digests={},
    fault_library=fault_library,
    log_path=log_path,
)
if log_digest != summary["log_digest"]:
    raise SystemExit(f"bd-029-e2e: log_digest mismatch {log_digest} != {summary['log_digest']}")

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
