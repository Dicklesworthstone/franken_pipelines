#!/usr/bin/env bash
# BD-106 fault E2E harness (GATE-COUP-02/M0/live-dependency): invokes the compiled
# fpline-coupon probe and cross-validates the emitted FMT-TESTLOG-1 stream via
# tests/fault/m0/live_dependency.py + tests/e2e/testlog_v1.py.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../../.." && pwd)"
CALLER_PWD="$(pwd)"

abs_from_caller() {
  case "$1" in
    /*) printf '%s\n' "$1" ;;
    *)  printf '%s/%s\n' "$CALLER_PWD" "$1" ;;
  esac
}

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
RAW_LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd106_live_dependency.ndjson}}"
LOG_PATH="$(abs_from_caller "$RAW_LOG_PATH")"
while [[ "$LOG_PATH" != "/" && "$LOG_PATH" == */ ]]; do LOG_PATH="${LOG_PATH%/}"; done
if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "live_dependency: refusing symlink or directory log path $LOG_PATH" >&2
  exit 1
fi
mkdir -p "$(dirname -- "$LOG_PATH")"

RAW_PROBE_BIN="${FPLINE_BD106_PROBE_BIN:-${XTASK_BIN:-}}"
if [[ -z "$RAW_PROBE_BIN" ]]; then
  echo "live_dependency: set FPLINE_BD106_PROBE_BIN (or run via cargo test -p fpline-coupon --test e2e_bd_106)" >&2
  exit 1
fi
PROBE_BIN="$(abs_from_caller "$RAW_PROBE_BIN")"
if [[ ! -f "$PROBE_BIN" || ! -x "$PROBE_BIN" ]]; then
  echo "live_dependency: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

cd "$REPO_ROOT" || exit 1

TS="$(date -u +%Y-%m-%dT%H:%M:%S).000Z"
RUN_ID="BD-106.$(date -u +%Y%m%dT%H%M%SZ).b106d3e0"
SCRATCH_BASE="${BIG_SCRATCH:-${TMPDIR:-/tmp}}"
mkdir -p "$SCRATCH_BASE"
ERR_FILE="$(mktemp "$SCRATCH_BASE/bd106_err.XXXXXX")"
TMP_LOG="$(mktemp "$(dirname -- "$LOG_PATH")/.bd106_log.XXXXXX")"
trap 'rm -f "$ERR_FILE" "$TMP_LOG"' EXIT

set +e
OUT="$(FPLINE_BD106_LOG_PATH="$TMP_LOG" \
  FPLINE_BD106_RUN_ID="$RUN_ID" \
  FPLINE_BD106_TS="$TS" \
  "$PROBE_BIN" --exact bd106_probe_live_dependency --ignored --nocapture 2>"$ERR_FILE")"
BIN_RC=$?
set -e

if [[ $BIN_RC -ne 0 ]]; then
  ERR_TXT="$(cat "$ERR_FILE" 2>/dev/null || true)"
  echo "live_dependency: probe exited with code $BIN_RC: $ERR_TXT" >&2
  exit "$BIN_RC"
fi

SUMMARY_LINE="$({ printf '%s\n' "$OUT" | grep -o 'FPLINE_BD106_SUMMARY:.*' || true; } | tail -n 1 | sed 's/^FPLINE_BD106_SUMMARY://')"
if [[ -z "$SUMMARY_LINE" ]]; then
  echo "live_dependency: probe stdout missing FPLINE_BD106_SUMMARY line" >&2
  exit 8
fi

export PYTHONPATH="$REPO_ROOT/tests/e2e${PYTHONPATH:+:$PYTHONPATH}"
python3 "$SCRIPT_DIR/live_dependency.py" "$TMP_LOG" "$SUMMARY_LINE" "$PROBE_BIN"

if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "live_dependency: refusing symlink or directory log path $LOG_PATH" >&2
  exit 1
fi
mv -f "$TMP_LOG" "$LOG_PATH"
