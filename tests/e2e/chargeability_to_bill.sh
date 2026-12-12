#!/usr/bin/env bash
# BD-320 end-to-end verification script (`fpline-tariff` chargeability selector):
# Replays all three §19.6 chronologies (NGA §4 notice, <=5-month suspension ->
# EffectiveSubjectToRefund + NL-18 exposure, superseding amendment), ICA 18 CFR
# 342.3(a) oil route (OPEN-TRF-2 suspension unknown), BD-098 GATE-CORE-06
# operative remand without vacatur, and refusal matrix (700/705/108/221/222/307).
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
        echo "chargeability_to_bill.sh: unknown argument: $1" >&2
        exit 2
      fi
      ;;
  esac
done

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
if [[ -z "$LOG_PATH" ]]; then
  LOG_PATH="$DEFAULT_LOG_DIR/bd-320-chargeability.ndjson"
fi
mkdir -p "$(dirname -- "$LOG_PATH")"

PROBE_BIN="${BD320_PROBE_BIN:-}"
if [[ -z "$PROBE_BIN" && -n "${XTASK_BIN:-}" ]]; then
  PROBE_BIN="$XTASK_BIN"
fi
if [[ -z "$PROBE_BIN" ]]; then
  echo "chargeability_to_bill.sh: set BD320_PROBE_BIN (via cargo test -p fpline-tariff --test e2e_bd_320_chargeability)" >&2
  exit 1
fi
if [[ ! -x "$PROBE_BIN" ]]; then
  echo "chargeability_to_bill.sh: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_PROBE_BIN="$PROBE_BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

exec python3 "${SCRIPT_DIR}/chargeability_to_bill.py"
