#!/usr/bin/env bash
# BD-091 E2E script: Form 6 Page 700 re-render (C001060 2021-2025 synthetic M0 smoke fixture),
# shared concept map v0, line-8 diff, section 28.10 assurance guard, GATE-FILE-04 static check,
# GATE-FILE-05 smoke wording subset (22 sentences; full 300-pair corpus awaits BD-264), and 4 faults.
# Cross-validated by BOTH BD-042's Rust validator and tests/e2e/testlog_v1.py.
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
RAW_LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd091_stamp_p700.ndjson}}"
LOG_PATH="$(abs_from_caller "$RAW_LOG_PATH")"
while [[ "$LOG_PATH" != "/" && "$LOG_PATH" == */ ]]; do LOG_PATH="${LOG_PATH%/}"; done
if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "bd091_stamp_p700: refusing symlink or directory log path $LOG_PATH" >&2
  exit 1
fi
mkdir -p "$(dirname -- "$LOG_PATH")"

RAW_PROBE_BIN="${FPLINE_BD091_PROBE_BIN:-${XTASK_BIN:-}}"
if [[ -z "$RAW_PROBE_BIN" ]]; then
  echo "bd091_stamp_p700: set FPLINE_BD091_PROBE_BIN (or run via cargo test -p fpline-coupon --test e2e_bd_091)" >&2
  exit 1
fi
PROBE_BIN="$(abs_from_caller "$RAW_PROBE_BIN")"
if [[ ! -x "$PROBE_BIN" ]]; then
  echo "bd091_stamp_p700: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

XTASK_OPT=""
if [[ -n "${FPLINE_BD091_XTASK_BIN:-}" ]]; then
  XTASK_OPT="$(abs_from_caller "$FPLINE_BD091_XTASK_BIN")"
elif [[ -n "${FPLINE_XTASK_BIN:-}" ]]; then
  XTASK_OPT="$(abs_from_caller "$FPLINE_XTASK_BIN")"
elif [[ -n "${FPLINE_BD091_PROBE_BIN:-}" && -n "${XTASK_BIN:-}" ]]; then
  XTASK_OPT="$(abs_from_caller "$XTASK_BIN")"
fi
if [[ -n "$XTASK_OPT" && ! -x "$XTASK_OPT" ]]; then
  echo "bd091_stamp_p700: xtask binary not executable at $XTASK_OPT" >&2
  exit 1
fi

cd "$REPO_ROOT" || exit 1

TS="$(date -u +%Y-%m-%dT%H:%M:%S).000Z"
RUN_ID="BD-091.$(date -u +%Y%m%dT%H%M%SZ).a09157a0"
SCRATCH_BASE="${BIG_SCRATCH:-${TMPDIR:-/tmp}}"
mkdir -p "$SCRATCH_BASE"
ERR_FILE="$(mktemp "$SCRATCH_BASE/bd091_err.XXXXXX")"
TMP_LOG="$(mktemp "$(dirname -- "$LOG_PATH")/.bd091_log.XXXXXX")"
trap 'rm -f "$ERR_FILE" "$TMP_LOG"' EXIT

set +e
OUT="$(FPLINE_BD091_LOG_PATH="$TMP_LOG" \
  FPLINE_BD091_RUN_ID="$RUN_ID" \
  FPLINE_BD091_TS="$TS" \
  FPLINE_BD091_XTASK_BIN="$XTASK_OPT" \
  "$PROBE_BIN" --exact bd091_probe_stamp_p700 --ignored --nocapture 2>"$ERR_FILE")"
BIN_RC=$?
set -e

if [[ $BIN_RC -ne 0 ]]; then
  ERR_TXT="$(cat "$ERR_FILE" 2>/dev/null || true)"
  echo "bd091_stamp_p700: probe exited with code $BIN_RC: $ERR_TXT" >&2
  exit "$BIN_RC"
fi

SUMMARY_LINE="$({ printf '%s\n' "$OUT" | grep -o 'FPLINE_BD091_SUMMARY:.*' || true; } | tail -n 1 | sed 's/^FPLINE_BD091_SUMMARY://')"
if [[ -z "$SUMMARY_LINE" ]]; then
  echo "bd091_stamp_p700: probe stdout missing FPLINE_BD091_SUMMARY line" >&2
  exit 8
fi

export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"
python3 - "$TMP_LOG" "$SUMMARY_LINE" "$XTASK_OPT" <<'PY'
import json
import pathlib
import sys

import testlog_v1 as tl

log_path = pathlib.Path(sys.argv[1])
summary = json.loads(sys.argv[2])
xtask_opt = sys.argv[3]
if (
    not summary.get("rust_validator_ok")
    or summary.get("rendered_years") != 5
    or summary.get("wording_total") != 22
    or summary.get("wording_fn") != 0
    or summary.get("wording_fp") != 0
    or summary.get("faults_caught") != 4
    or summary.get("verdict") != "PASS"
    or (bool(xtask_opt) and summary.get("xtask_check_flags_ran") is not True)
):
    raise SystemExit(f"bd091_stamp_p700: unexpected summary {summary}")

disk_bytes = log_path.read_bytes()
lines = tl.ndjson_lines(disk_bytes)
start = json.loads(lines[0])
bin_digs = {"xtask": tl.blake3_file(pathlib.Path(xtask_opt))} if xtask_opt else {}
logged_bins = {k[4:]: v for k, v in start["inputs"].items() if k.startswith("bin:")}
if logged_bins != bin_digs:
    raise SystemExit(f"bd091_stamp_p700: bin digest mismatch {logged_bins} != {bin_digs}")
fault_lib = {
    "library_digest": tl.blake3_bytes(b"bd091.stamp_fault_library.v1"),
    "classes": {
        "flag_assertion": {"controls": ["gate_file_04_and_ref_307"], "trials": 1},
        "plugged_line_9": {"controls": ["inv_file_03_gap_check_ref_107"], "trials": 1},
        "concept_map_line8_drift": {"controls": ["inv_file_04_rerender_diff"], "trials": 1},
        "banned_wording": {"controls": ["gate_file_05_wording_lint_ref_307"], "trials": 1},
    },
}
log_dig, trace_dig = tl.validate_log_bytes(
    disk_bytes,
    expected_bead="BD-091",
    expected_bin_digests=bin_digs,
    fault_library=fault_lib,
    log_path=log_path,
)
if log_dig != summary["raw_log_digest"]:
    raise SystemExit(f"bd091_stamp_p700: raw_log_digest mismatch {log_dig} != {summary['raw_log_digest']}")
if trace_dig != summary["trace_digest"]:
    raise SystemExit(f"bd091_stamp_p700: trace_digest mismatch {trace_dig} != {summary['trace_digest']}")

steps = {json.loads(ln)["step"] for ln in lines}
req = [
    "run.start",
    "render.c001060.2021",
    "render.c001060.2022",
    "render.c001060.2023",
    "render.c001060.2024",
    "render.c001060.2025",
    "render.diff.l8",
    "guard.m0_pending",
    "guard.renderer_fail_oracle_pass",
    "guard.all_pass_assured",
    "flags.static",
    "wording.stamp_subset",
    "render.fault.flag_assertion",
    "render.fault.plugged_line_9",
    "render.fault.concept_map_line8_drift",
    "render.fault.banned_wording",
    "run.end",
]
for r in req:
    if r not in steps:
        raise SystemExit(f"bd091_stamp_p700: missing required step {r}")
print(json.dumps(summary, sort_keys=True, separators=(",", ":")))
PY
if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "bd091_stamp_p700: refusing symlink or directory log path $LOG_PATH" >&2
  exit 1
fi
mv -f "$TMP_LOG" "$LOG_PATH"
