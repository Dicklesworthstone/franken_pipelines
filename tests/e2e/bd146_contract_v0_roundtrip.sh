#!/usr/bin/env bash
# BD-146 end-to-end verification script (`fpline-gym-contract` v0 schemas):
# Runs the compiled `fpline-gym-contract` verifier binary across all nine
# `fixtures/gym/<object>/v0/` discovery, confirmation, and access-pair bundles,
# checking canonical encode/decode BLAKE3 equality, forbidden-field actor lint,
# D-02 HardFalse flag refusal across all ten flags, Observation access_class != actor
# refusal (FPLINE-REF-602), and unknown schema/version refusal.
#
# Usage:
#   tests/e2e/bd146_contract_v0_roundtrip.sh [--log-out PATH] [LOG_OUT_PATH]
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
        echo "bd146_contract_v0_roundtrip.sh: unknown argument: $1" >&2
        exit 2
      fi
      ;;
  esac
done

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
if [[ -z "$LOG_PATH" ]]; then
  LOG_PATH="$DEFAULT_LOG_DIR/bd-146-gym-contract-v0.ndjson"
fi
mkdir -p "$(dirname -- "$LOG_PATH")"

PROBE_BIN="${BD146_PROBE_BIN:-}"
if [[ -z "$PROBE_BIN" && -n "${XTASK_BIN:-}" ]]; then
  PROBE_BIN="$XTASK_BIN"
fi
if [[ -z "$PROBE_BIN" ]]; then
  echo "bd146_contract_v0_roundtrip.sh: set BD146_PROBE_BIN (via cargo test -p fpline-gym-contract --test e2e_bd_146_contract)" >&2
  exit 1
fi
if [[ ! -x "$PROBE_BIN" ]]; then
  echo "bd146_contract_v0_roundtrip.sh: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_PROBE_BIN="$PROBE_BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

exec python3 "${SCRIPT_DIR}/bd146_contract_v0_roundtrip.py"
