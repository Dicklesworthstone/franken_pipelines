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
      COMPARE_A="${2:-}"
      COMPARE_B="${3:-}"
      shift 3
      ;;
    --compare-only)
      COMPARE_A="${2:-}"
      COMPARE_B="${3:-}"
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
  export FPLINE_E2E_COMPARE_A="$COMPARE_A"
  export FPLINE_E2E_COMPARE_B="$COMPARE_B"
  python3 - <<'PY'
import json
import os
import sys

ca = os.environ.get("FPLINE_E2E_COMPARE_A", "")
cb = os.environ.get("FPLINE_E2E_COMPARE_B", "")
if not ca or not cb:
    print("ERROR: --compare-only requires two receipt JSON paths", file=sys.stderr)
    sys.exit(2)

with open(ca, "r", encoding="utf-8") as fa:
    ra = json.load(fa)
with open(cb, "r", encoding="utf-8") as fb:
    rb = json.load(fb)

errs: list[str] = []
expected_schema = "fpline.bd012_lane_receipt/1"
valid_profiles = ("debug", "release")
if ra.get("schema") != expected_schema or rb.get("schema") != expected_schema:
    errs.append(f"invalid_receipt_schema: {ra.get('schema')!r} vs {rb.get('schema')!r}")

id_a = (ra.get("lane_machine", ""), ra.get("lane_profile", ""))
id_b = (rb.get("lane_machine", ""), rb.get("lane_profile", ""))
if id_a[1] not in valid_profiles or id_b[1] not in valid_profiles:
    errs.append(f"invalid_lane_profile: {id_a[1]!r} vs {id_b[1]!r} (must be debug or release)")
if not id_a[0] or not id_b[0] or id_a == id_b:
    errs.append(f"same_lane_comparison_forbidden: {id_a!r} vs {id_b!r}")

tc_a, tc_b = ra.get("toolchain", ""), rb.get("toolchain", "")
if not tc_a or not tc_b or tc_a != tc_b:
    errs.append(f"toolchain_mismatch: {tc_a!r} != {tc_b!r}")

for k in (
    "blake3_vectors_all_outputs_blake3",
    "ka_sub_12_inputs_blake3",
    "ka_sub_12_output_blake3",
    "ka_sub_12_output_sha256",
    "exp_max_finite_bits",
    "ln_min_subnormal_bits",
):
    va, vb = ra.get(k), rb.get(k)
    if not va or va == "missing" or va != vb:
        errs.append(f"digest_drift({k}): {va!r} != {vb!r}")

if errs:
    print(json.dumps({"verdict": "FAIL", "errors": errs}, sort_keys=True), file=sys.stderr)
    sys.exit(1)
print(json.dumps({"verdict": "PASS", "lane_a": list(id_a), "lane_b": list(id_b), "toolchain": tc_a}, sort_keys=True))
PY
  exit $?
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
