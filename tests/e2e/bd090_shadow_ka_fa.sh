#!/usr/bin/env bash
# BD-090 optional M0 shadow E2E script (FMT-TESTLOG-1).
# Runs fpline-fa-bridge outbox, shadow fold, trial balance check, KA-FA-01/02/04 smoke vectors,
# idempotent replay, and 4 planted fault controls via the compiled Cargo probe, then cross-validates
# the emitted NDJSON log with tests/e2e/testlog_v1.py.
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
RAW_LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd-090-shadow-ka-fa.ndjson}}"
while [[ "$RAW_LOG_PATH" != "/" && "$RAW_LOG_PATH" == */ ]]; do
  RAW_LOG_PATH="${RAW_LOG_PATH%/}"
done
LOG_PATH="$(abs_from_caller "$RAW_LOG_PATH")"
if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "bd090_shadow_ka_fa: log path must not be a symlink or directory: $LOG_PATH" >&2
  exit 1
fi
LOG_DIR="$(dirname -- "$LOG_PATH")"
mkdir -p "$LOG_DIR"

RAW_PROBE_BIN="${FPLINE_BD090_PROBE_BIN:-${XTASK_BIN:-}}"
if [[ -z "$RAW_PROBE_BIN" ]]; then
  echo "bd090_shadow_ka_fa: set FPLINE_BD090_PROBE_BIN (or run via cargo test -p fpline-coupon --test e2e_bd_090)" >&2
  exit 1
fi
PROBE_BIN="$(abs_from_caller "$RAW_PROBE_BIN")"
if [[ ! -f "$PROBE_BIN" || ! -x "$PROBE_BIN" ]]; then
  echo "bd090_shadow_ka_fa: probe binary not executable file at $PROBE_BIN" >&2
  exit 1
fi

cd "$REPO_ROOT" || exit 1

TS="$(date -u +%Y-%m-%dT%H:%M:%S).000Z"
RUN_SUFFIX="$(printf '%08x' "$(( ($$ * 2654435761) & 0xffffffff ))")"
RUN_ID="BD-090.$(date -u +%Y%m%dT%H%M%SZ).${RUN_SUFFIX}"
SCRATCH_BASE="${BIG_SCRATCH:-${TMPDIR:-/tmp}}"
mkdir -p "$SCRATCH_BASE"
ERR_FILE="$(mktemp "$SCRATCH_BASE/bd090_err.XXXXXX")"
TMP_LOG="$(mktemp "$LOG_DIR/.bd090_log.XXXXXX")"
trap 'rm -f "$ERR_FILE" "$TMP_LOG"' EXIT

set +e
OUT="$(FPLINE_BD090_LOG_PATH="$TMP_LOG" \
  FPLINE_BD090_RUN_ID="$RUN_ID" \
  FPLINE_BD090_TS="$TS" \
  "$PROBE_BIN" --exact bd090_probe_shadow_ka_fa --ignored --nocapture 2>"$ERR_FILE")"
BIN_RC=$?
set -e

if [[ $BIN_RC -ne 0 ]]; then
  ERR_TXT="$(cat "$ERR_FILE" 2>/dev/null || true)"
  echo "bd090_shadow_ka_fa: probe exited with code $BIN_RC: $ERR_TXT" >&2
  exit "$BIN_RC"
fi

SUMMARY_LINE="$({ printf '%s\n' "$OUT" | grep -o 'FPLINE_BD090_SUMMARY:.*' || true; } | tail -n 1 | sed 's/^FPLINE_BD090_SUMMARY://')"
if [[ -z "$SUMMARY_LINE" ]]; then
  echo "bd090_shadow_ka_fa: probe stdout missing FPLINE_BD090_SUMMARY line" >&2
  exit 8
fi

export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"
python3 "$SCRIPT_DIR/bd090_shadow_ka_fa.py" "$TMP_LOG" "$SUMMARY_LINE" "$PROBE_BIN"

if [[ -L "$LOG_PATH" || -d "$LOG_PATH" ]]; then
  echo "bd090_shadow_ka_fa: log path became a symlink or directory: $LOG_PATH" >&2
  exit 1
fi
mv -f "$TMP_LOG" "$LOG_PATH"
if [[ ! -f "$LOG_PATH" || -L "$LOG_PATH" ]]; then
  echo "bd090_shadow_ka_fa: staged log destination is not a regular file: $LOG_PATH" >&2
  exit 1
fi
