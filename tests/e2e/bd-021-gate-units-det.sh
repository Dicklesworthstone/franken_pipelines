#!/usr/bin/env bash
# BD-021 E2E script: GATE-UNITS-01 (KA-SUB-01..05, 08, FMT-QTY-1, check-claims) and M0 GATE-DET-01
# (official BLAKE3 vectors, 10,000-input KA-SUB-12 corpus, determinism classifications).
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
RAW_LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd-021-gate-units-det.ndjson}}"
LOG_PATH="$(abs_from_caller "$RAW_LOG_PATH")"
while [[ "$LOG_PATH" != "/" && "$LOG_PATH" == */ ]]; do LOG_PATH="${LOG_PATH%/}"; done
if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "bd-021-gate-units-det: refusing symlink or directory log path $LOG_PATH" >&2
  exit 1
fi
mkdir -p "$(dirname -- "$LOG_PATH")"

RAW_PROBE_BIN="${FPLINE_BD021_PROBE_BIN:-${XTASK_BIN:-}}"
if [[ -z "$RAW_PROBE_BIN" ]]; then
  echo "bd-021-gate-units-det: set FPLINE_BD021_PROBE_BIN (or run via cargo test -p fpline-coupon --test e2e_bd_021)" >&2
  exit 1
fi
PROBE_BIN="$(abs_from_caller "$RAW_PROBE_BIN")"
if [[ ! -x "$PROBE_BIN" ]]; then
  echo "bd-021-gate-units-det: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

XTASK_OPT=""
if [[ -n "${FPLINE_BD021_XTASK_BIN:-}" ]]; then
  XTASK_OPT="$(abs_from_caller "$FPLINE_BD021_XTASK_BIN")"
elif [[ -n "${FPLINE_XTASK_BIN:-}" ]]; then
  XTASK_OPT="$(abs_from_caller "$FPLINE_XTASK_BIN")"
elif [[ -n "${FPLINE_BD021_PROBE_BIN:-}" && -n "${XTASK_BIN:-}" ]]; then
  XTASK_OPT="$(abs_from_caller "$XTASK_BIN")"
fi
if [[ -n "$XTASK_OPT" && ! -x "$XTASK_OPT" ]]; then
  echo "bd-021-gate-units-det: xtask binary not executable at $XTASK_OPT" >&2
  exit 1
fi

cd "$REPO_ROOT" || exit 1

TS="$(date -u +%Y-%m-%dT%H:%M:%S).000Z"
RUN_ID="BD-021.$(date -u +%Y%m%dT%H%M%SZ).a021de70"
SCRATCH_BASE="${BIG_SCRATCH:-${TMPDIR:-/tmp}}"
mkdir -p "$SCRATCH_BASE"
ERR_FILE="$(mktemp "$SCRATCH_BASE/bd021_err.XXXXXX")"
TMP_LOG="$(mktemp "$(dirname -- "$LOG_PATH")/.bd021_log.XXXXXX")"
trap 'rm -f "$ERR_FILE" "$TMP_LOG"' EXIT

set +e
OUT="$(FPLINE_BD021_LOG_PATH="$TMP_LOG" \
  FPLINE_BD021_RUN_ID="$RUN_ID" \
  FPLINE_BD021_TS="$TS" \
  FPLINE_BD021_XTASK_BIN="$XTASK_OPT" \
  "$PROBE_BIN" --exact bd021_probe_gate_units_det --ignored --nocapture 2>"$ERR_FILE")"
BIN_RC=$?
set -e

if [[ $BIN_RC -ne 0 ]]; then
  ERR_TXT="$(cat "$ERR_FILE" 2>/dev/null || true)"
  echo "bd-021-gate-units-det: probe exited with code $BIN_RC: $ERR_TXT" >&2
  exit "$BIN_RC"
fi

SUMMARY_LINE="$({ printf '%s\n' "$OUT" | grep '^FPLINE_BD021_SUMMARY:' || true; } | tail -n 1 | sed 's/^FPLINE_BD021_SUMMARY://')"
if [[ -z "$SUMMARY_LINE" ]]; then
  echo "bd-021-gate-units-det: probe stdout missing FPLINE_BD021_SUMMARY line" >&2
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
if not summary.get("rust_validator_ok") or summary.get("civil_rows") != 109938 or summary.get("blake3_vectors") != 35 or summary.get("verdict") != "PASS":
    bad = [
        (r.get("seq"), r.get("step"), r.get("verdict"), r.get("reason"), r.get("observed"))
        for r in (json.loads(ln) for ln in tl.ndjson_lines(log_path.read_bytes()))
        if r.get("verdict") != "PASS"
    ]
    raise SystemExit(f"bd-021-gate-units-det: unexpected summary {summary}; failing_steps={bad}")
disk_bytes = log_path.read_bytes()
lines = tl.ndjson_lines(disk_bytes)
start = json.loads(lines[0])
bin_digs = {"xtask": tl.blake3_file(pathlib.Path(xtask_opt))} if xtask_opt else {}
logged_bins = {k[4:]: v for k, v in start["inputs"].items() if k.startswith("bin:")}
if logged_bins != bin_digs:
    raise SystemExit(f"bd-021-gate-units-det: bin digest mismatch {logged_bins} != {bin_digs}")
if xtask_opt and summary.get("xtask_check_claims_ran") is not True:
    raise SystemExit(f"bd-021-gate-units-det: expected xtask_check_claims_ran=True when xtask provided: {summary}")
log_dig, trace_dig = tl.validate_log_bytes(disk_bytes, expected_bead="BD-021", expected_bin_digests=bin_digs, log_path=log_path)
if log_dig != summary["raw_log_digest"]:
    raise SystemExit(f"bd-021-gate-units-det: raw_log_digest mismatch {log_dig} != {summary['raw_log_digest']}")
if trace_dig != summary["trace_digest"]:
    raise SystemExit(f"bd-021-gate-units-det: trace_digest mismatch {trace_dig} != {summary['trace_digest']}")
steps = {json.loads(ln)["step"] for ln in lines}
req = ["run.start", "ka.ka_sub_01", "ka.ka_sub_02", "ka.ka_sub_03", "ka.ka_sub_04", "ka.ka_sub_05", "ka.ka_sub_08", "det.blake3_vectors", "det.ka_sub_12", "prop.roundtrip", "refuse.support_mismatch", "refuse.basis_mismatch", "refuse.missing_hv", "refuse.currency_mismatch", "refuse.gauge_pressure", "refuse.undeclared_unit", "refuse.gas_day_boundary", "refuse.missing_tolerance", "det.classification_complete", "run.end"]
if xtask_opt:
    req.append("exec.xtask_check_claims")
for r in req:
    if r not in steps:
        raise SystemExit(f"bd-021-gate-units-det: missing step {r}")
print(json.dumps(summary, sort_keys=True, separators=(",", ":")))
PY
if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "bd-021-gate-units-det: refusing symlink or directory log path $LOG_PATH" >&2
  exit 1
fi
mv -f "$TMP_LOG" "$LOG_PATH"
