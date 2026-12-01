#!/usr/bin/env bash
# BD-012 end-to-end verification script (GATE-DET-01 M0 hash + det half, §0.3, §6.3,
# §39.4, §40.2 FD-CORE-00, §41.7, §43.1, §43.4, §57.2, REVIEW-falsepass-3 12.1–12.5).
#
# Usage:
#   tests/e2e/bd-012-core-determinism.sh [LOG_OUT_PATH]
#   tests/e2e/bd-012-core-determinism.sh --compare-only LANE_A.json LANE_B.json
#   tests/e2e/bd-012-core-determinism.sh [LOG_OUT_PATH] --compare-lanes LANE_A.json LANE_B.json
#
# Environment:
#   FPLINE_CORE_TEST_BIN   Prebuilt compiled `e2e_bd_012` test binary (passed by
#                          crates/fpline-core/tests/e2e_bd_012.rs via current_exe()).
#   FPLINE_CARGO_BIN       Active toolchain `cargo` binary used on the worker for offline
#                          `cargo clippy --offline` on throwaway crates.
#   FPLINE_TESTLOG_OUT     Optional NDJSON log output path.
#   FPLINE_LANE_RECEIPT_OUT Optional output path for this lane's observed digest receipt JSON.
#   XTASK_BIN              If set to /usr/bin/false without FPLINE_CORE_TEST_BIN, forces
#                          no-compile Mac smoke mode.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

LOG_PATH="${FPLINE_TESTLOG_OUT:-}"
COMPARE_A=""
COMPARE_B=""
COMPARE_ONLY="0"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --compare-lanes)
      if [[ $# -lt 3 || -z "${2:-}" || -z "${3:-}" ]]; then
        echo "$1 requires two receipt JSON paths" >&2
        exit 2
      fi
      COMPARE_A="$2"
      COMPARE_B="$3"
      shift 3
      ;;
    --compare-only)
      if [[ $# -lt 3 || -z "${2:-}" || -z "${3:-}" ]]; then
        echo "$1 requires two receipt JSON paths" >&2
        exit 2
      fi
      COMPARE_A="$2"
      COMPARE_B="$3"
      COMPARE_ONLY="1"
      shift 3
      ;;
    --log-out)
      LOG_PATH="${2:-}"
      shift 2
      ;;
    -h|--help)
      echo "Usage: $0 [LOG_OUT_PATH] [--compare-lanes LANE_A.json LANE_B.json] [--compare-only LANE_A.json LANE_B.json]"
      exit 0
      ;;
    *)
      if [[ -z "$LOG_PATH" ]]; then
        LOG_PATH="$1"
        shift
      else
        echo "bd-012-core-determinism.sh: unknown argument: $1" >&2
        exit 2
      fi
      ;;
  esac
done

if [[ "$COMPARE_ONLY" == "1" ]]; then
  FPLINE_E2E_REPO_ROOT="$REPO_ROOT" exec python3 "${SCRIPT_DIR}/bd-012-core-determinism.py" --compare-only "$COMPARE_A" "$COMPARE_B"
fi

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
if [[ -z "$LOG_PATH" ]]; then
  LOG_PATH="$DEFAULT_LOG_DIR/bd-012-core-determinism.ndjson"
fi
mkdir -p "$(dirname -- "$LOG_PATH")"

PROBE_BIN="${FPLINE_CORE_TEST_BIN:-}"
if [[ -z "$PROBE_BIN" && -n "${XTASK_BIN:-}" ]]; then
  PROBE_BIN="$XTASK_BIN"
fi
if [[ -z "$PROBE_BIN" ]]; then
  echo "bd-012-core-determinism.sh: set FPLINE_CORE_TEST_BIN (via cargo test -p fpline-core --test e2e_bd_012)" >&2
  exit 1
fi
if [[ ! -x "$PROBE_BIN" ]]; then
  echo "bd-012-core-determinism.sh: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

if [[ "$PROBE_BIN" == "/usr/bin/false" || "${XTASK_BIN:-}" == "/usr/bin/false" ]]; then
  CARGO_BIN="/usr/bin/false"
else
  RAW_CARGO="${FPLINE_CARGO_BIN:-${CARGO:-cargo}}"
  if [[ -x "$RAW_CARGO" ]]; then
    CARGO_BIN="$RAW_CARGO"
  else
    CARGO_BIN="$(command -v "$RAW_CARGO" || true)"
  fi
  if [[ -z "$CARGO_BIN" || ! -x "$CARGO_BIN" ]]; then
    CARGO_BIN="/usr/bin/false"
  fi
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_PROBE_BIN="$PROBE_BIN"
export FPLINE_E2E_CARGO_BIN="$CARGO_BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export FPLINE_E2E_RECEIPT_OUT="${FPLINE_LANE_RECEIPT_OUT:-}"
export FPLINE_E2E_COMPARE_A="$COMPARE_A"
export FPLINE_E2E_COMPARE_B="$COMPARE_B"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

exec python3 "${SCRIPT_DIR}/bd-012-core-determinism.py"
