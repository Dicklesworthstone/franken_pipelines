#!/usr/bin/env bash
# BD-116 (`IW-10`): Live check-twin parity, non-claiming keys, also_failing[],
# stale-witness 561 refresh, and Q-AGENT-04 FIX-SIM-1 E2E harness.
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
RAW_LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd-116-check-twins.ndjson}}"
while [[ "$RAW_LOG_PATH" != "/" && "$RAW_LOG_PATH" == */ ]]; do
  RAW_LOG_PATH="${RAW_LOG_PATH%/}"
done
LOG_PATH="$(abs_from_caller "$RAW_LOG_PATH")"
if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "check_twins: log path must not be a symlink or directory: $LOG_PATH" >&2
  exit 1
fi
LOG_DIR="$(dirname -- "$LOG_PATH")"
mkdir -p "$LOG_DIR"

RAW_FPLINED_BIN="${FPLINED_BIN:-${XTASK_BIN:-}}"
if [[ -z "$RAW_FPLINED_BIN" ]]; then
  echo "check_twins: set FPLINED_BIN" >&2
  exit 1
fi
FPLINED_RESOLVED="$(abs_from_caller "$RAW_FPLINED_BIN")"
if [[ ! -f "$FPLINED_RESOLVED" || ! -x "$FPLINED_RESOLVED" ]]; then
  echo "check_twins: fplined binary not executable file at $FPLINED_RESOLVED" >&2
  exit 1
fi

FPLINE_RESOLVED=""
if [[ -n "${FPLINE_BIN:-}" ]]; then
  FPLINE_RESOLVED="$(abs_from_caller "$FPLINE_BIN")"
  if [[ ! -f "$FPLINE_RESOLVED" || ! -x "$FPLINE_RESOLVED" ]]; then
    echo "check_twins: fpline binary not executable file at $FPLINE_RESOLVED" >&2
    exit 1
  fi
fi

TMP_LOG="$(mktemp "$LOG_DIR/.bd116_check_twins.XXXXXX")"
trap 'rm -f "$TMP_LOG" "${TMP_LOG}".*.crash_pack.json' EXIT

export PYTHONPATH="$REPO_ROOT/tests/e2e${PYTHONPATH:+:$PYTHONPATH}"
rc=0
python3 "$SCRIPT_DIR/check_twins.py" "$REPO_ROOT" "$TMP_LOG" "$FPLINED_RESOLVED" "$FPLINE_RESOLVED" || rc=$?

if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "check_twins: log path became a symlink or directory: $LOG_PATH" >&2
  exit 1
fi
if [[ -s "$TMP_LOG" ]]; then
  mv -f "$TMP_LOG" "$LOG_PATH"
fi
exit "$rc"
