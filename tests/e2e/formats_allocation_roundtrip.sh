#!/usr/bin/env bash
# BD-816 end-to-end verification script: neutral S0 M1 allocation contract
# (`sch_` v1/v2, `ms_`, `alc_`, `FMT-CURTAIL-1` `curt_`, neutral `bil_` credit),
# cross-record curtailment citation stability, legacy N-1 replay without
# fabricating `curt_` or widening scope, fault matrix (unknown kind, version,
# truncation, CRC32C bit-flip, FPLINE-REF-184), fuzz smoke, and layer checks.
#
# Usage:
#   tests/e2e/formats_allocation_roundtrip.sh [--log-out PATH] [LOG_OUT_PATH]
#
# Environment:
#   BD816_PROBE_BIN     Prebuilt compiled `e2e_bd_816_allocation` test binary.
#                       Never invokes `cargo build`.
#   XTASK_BIN           Optional prebuilt `xtask` binary for live `check-layers`
#                       clean + seeded Gasday <-> Prover checks (or /usr/bin/false
#                       for Mac no-compile smoke runs when BD816_PROBE_BIN is unset).
#   FPLINE_TESTLOG_OUT  Optional NDJSON log output path.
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
      echo "Usage: $0 [--log-out PATH] [LOG_OUT_PATH]"
      exit 0
      ;;
    *)
      if [[ -z "$LOG_PATH" ]]; then
        LOG_PATH="$1"
        shift
      else
        echo "formats_allocation_roundtrip.sh: unknown argument: $1" >&2
        exit 2
      fi
      ;;
  esac
done

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
if [[ -z "$LOG_PATH" ]]; then
  LOG_PATH="$DEFAULT_LOG_DIR/bd-816-formats-allocation.ndjson"
fi
mkdir -p "$(dirname -- "$LOG_PATH")"

PROBE_BIN="${BD816_PROBE_BIN:-}"
if [[ -z "$PROBE_BIN" && -n "${XTASK_BIN:-}" ]]; then
  PROBE_BIN="$XTASK_BIN"
fi
if [[ -z "$PROBE_BIN" ]]; then
  echo "formats_allocation_roundtrip.sh: set BD816_PROBE_BIN (via cargo test -p fpline-formats --test e2e_bd_816_allocation)" >&2
  exit 1
fi
if [[ ! -x "$PROBE_BIN" ]]; then
  echo "formats_allocation_roundtrip.sh: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_PROBE_BIN="$PROBE_BIN"
export FPLINE_E2E_XTASK_BIN="${XTASK_BIN:-}"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

exec python3 "${SCRIPT_DIR}/formats_allocation_roundtrip.py"
