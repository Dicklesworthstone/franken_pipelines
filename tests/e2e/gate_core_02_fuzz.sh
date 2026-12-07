#!/usr/bin/env bash
# BD-101 (GATE-CORE-02/M0/export_fuzz) end-to-end export fuzzing & planted-control script.
#
# Usage:
#   tests/e2e/gate_core_02_fuzz.sh [LOG_OUT_PATH]
#
# Environment:
#   FPLINE_BD101_PROBE_BIN  Prebuilt compiled test probe binary (passed via
#                           std::env::current_exe() from fpline-coupon). When set,
#                           this script never invokes cargo build.
#   FPLINE_BIN              Optional path to prebuilt `fpline` CLI binary for live
#                           handler-layer NDJSON sweeps.
#   FPLINE_BD101_TOTAL_EXPORTS    Target serializer exports (default 1000000 for gate run).
#   FPLINE_BD101_MIN_PER_VARIANT  Minimum exports per roster variant (default 1000).
#   FPLINE_BD101_SEED_LO          Decimal u64 base seed (default 13619168371783794689).
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd101-export-fuzz.ndjson}}"
mkdir -p "$(dirname -- "$LOG_PATH")"

PROBE_BIN="${FPLINE_BD101_PROBE_BIN:-${XTASK_BIN:-}}"
if [[ -z "$PROBE_BIN" ]]; then
  echo "gate-core-02-fuzz: FPLINE_BD101_PROBE_BIN must be set (no local cargo build)" >&2
  exit 1
fi
if [[ ! -x "$PROBE_BIN" ]]; then
  echo "gate-core-02-fuzz: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_PROBE_BIN="$PROBE_BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

exec python3 "${SCRIPT_DIR}/gate_core_02_fuzz.py"
