#!/usr/bin/env bash
# BD-420: Independent Ratebase runner and shipped CLI evidence join E2E.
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
RAW_LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd-420-ratebase-parity.ndjson}}"
while [[ "$RAW_LOG_PATH" != "/" && "$RAW_LOG_PATH" == */ ]]; do
  RAW_LOG_PATH="${RAW_LOG_PATH%/}"
done
LOG_PATH="$(abs_from_caller "$RAW_LOG_PATH")"
if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "ratebase_runner_cli_parity: log path must not be a symlink or directory: $LOG_PATH" >&2
  exit 1
fi
LOG_DIR="$(dirname -- "$LOG_PATH")"
mkdir -p "$LOG_DIR"

RAW_FPLINED_BIN="${FPLINED_BIN:-${XTASK_BIN:-}}"
if [[ -z "$RAW_FPLINED_BIN" ]]; then
  echo "ratebase_runner_cli_parity: set FPLINED_BIN" >&2
  exit 1
fi
FPLINED_RESOLVED="$(abs_from_caller "$RAW_FPLINED_BIN")"
if [[ ! -f "$FPLINED_RESOLVED" || ! -x "$FPLINED_RESOLVED" ]]; then
  echo "ratebase_runner_cli_parity: fplined binary not executable file at $FPLINED_RESOLVED" >&2
  exit 1
fi

FPLINE_RESOLVED=""
if [[ -n "${FPLINE_BIN:-}" ]]; then
  FPLINE_RESOLVED="$(abs_from_caller "$FPLINE_BIN")"
  if [[ ! -f "$FPLINE_RESOLVED" || ! -x "$FPLINE_RESOLVED" ]]; then
    echo "ratebase_runner_cli_parity: fpline binary not executable file at $FPLINE_RESOLVED" >&2
    exit 1
  fi
fi

TMP_LOG="$(mktemp "$LOG_DIR/.bd420_parity.XXXXXX")"
trap 'rm -f "$TMP_LOG" "${TMP_LOG}".*.crash_pack.json' EXIT

export PYTHONPATH="$REPO_ROOT/tests/e2e${PYTHONPATH:+:$PYTHONPATH}"
rc=0
python3 "$SCRIPT_DIR/ratebase_runner_cli_parity.py" "$REPO_ROOT" "$TMP_LOG" "$FPLINED_RESOLVED" "$FPLINE_RESOLVED" || rc=$?

if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "ratebase_runner_cli_parity: log path became a symlink or directory: $LOG_PATH" >&2
  exit 1
fi
if [[ -s "$TMP_LOG" ]]; then
  mv -f "$TMP_LOG" "$LOG_PATH"
fi
exit "$rc"
