#!/usr/bin/env bash
# BD-082 (GATE-RB-04) & BD-043 (FaultLibrary V-10) end-to-end 10-step mutation gate script.
#
# Usage:
#   tests/e2e/bd082_gate_rb_04.sh [LOG_OUT_PATH]
#
# Environment:
#   FPLINE_BD082_PROBE_BIN  Prebuilt compiled test probe binary (passed via
#                           std::env::current_exe() from fpline-ratebase). When set,
#                           this script never invokes cargo build.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd082-gate-rb-04.ndjson}}"
mkdir -p "$(dirname -- "$LOG_PATH")"

PROBE_BIN="${FPLINE_BD082_PROBE_BIN:-${XTASK_BIN:-}}"
if [[ -z "$PROBE_BIN" ]]; then
  echo "bd082-gate-rb-04: FPLINE_BD082_PROBE_BIN must be set (no local cargo build)" >&2
  exit 1
fi
if [[ ! -x "$PROBE_BIN" ]]; then
  echo "bd082-gate-rb-04: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_PROBE_BIN="$PROBE_BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

exec python3 "${SCRIPT_DIR}/bd082_gate_rb_04.py"
