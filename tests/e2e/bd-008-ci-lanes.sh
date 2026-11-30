#!/usr/bin/env bash
# BD-008 end-to-end verification script (CI lanes L1-L4, ADRs, golden rulings,
# roster-first gate, BDF-010 receipts, seeded L3 failure propagation; FMT-TESTLOG-1).
#
# Usage:
#   tests/e2e/bd-008-ci-lanes.sh [LOG_OUT_PATH]
#
# Environment:
#   XTASK_BIN     Prebuilt xtask binary (passed by xtask/tests/e2e_bd_008.rs via
#                 CARGO_BIN_EXE_xtask). When set, this script never calls `cargo build`.
#   BIG_SCRATCH   Default parent directory for the emitted FMT-TESTLOG-1 NDJSON log.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd-008-ci-lanes.ndjson}}"
mkdir -p "$(dirname -- "$LOG_PATH")"

if [[ -n "${XTASK_BIN:-}" ]]; then
  BIN="$XTASK_BIN"
elif [[ -x "$REPO_ROOT/target/debug/xtask" ]]; then
  BIN="$REPO_ROOT/target/debug/xtask"
elif [[ -x "$REPO_ROOT/target/release/xtask" ]]; then
  BIN="$REPO_ROOT/target/release/xtask"
else
  cargo build -p xtask
  BIN="$REPO_ROOT/target/debug/xtask"
fi

if [[ ! -x "$BIN" ]]; then
  echo "bd-008-e2e: xtask binary not executable at $BIN" >&2
  exit 1
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_XTASK_BIN="$BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

exec python3 "${SCRIPT_DIR}/bd-008-ci-lanes.py"
