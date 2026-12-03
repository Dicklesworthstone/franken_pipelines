#!/usr/bin/env bash
# BD-007 end-to-end verification script (§6.5, §38.11, §52.3, §57.2, PR1/PR2/PR7).
#
# Usage:
#   tests/e2e/bd-007-flags-claims.sh [LOG_OUT_PATH]
#
# Environment:
#   XTASK_BIN          Optional path to a prebuilt xtask executable (passed by
#                      xtask/tests/e2e_bd_007.rs via CARGO_BIN_EXE_xtask). When set,
#                      this script never invokes `cargo build`.
#   FPLINE_TESTLOG_OUT Optional path for the emitted FMT-TESTLOG-1 NDJSON log
#                      when LOG_OUT_PATH is omitted.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

DEFAULT_LOG_DIR="${TMPDIR:-/tmp}/fpline-e2e"
LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd-007-flags-claims.ndjson}}"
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
  echo "bd-007-e2e: xtask binary not executable at $BIN" >&2
  exit 1
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_XTASK_BIN="$BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

exec python3 "${SCRIPT_DIR}/bd-007-flags-claims.py"
