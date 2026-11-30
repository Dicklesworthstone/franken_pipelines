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

exec python3 "${SCRIPT_DIR}/bd-013-formats-codec.py"
