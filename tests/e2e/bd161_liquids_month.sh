#!/usr/bin/env bash
set -euo pipefail

# BD-161 end-to-end synthetic liquids month & KA-LIQ-02..05 FMT-TESTLOG-1 harness.
# Never invokes cargo build locally when BATCH_PROBE_BIN is set (macOS smoke-test safe).

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

if [[ -z "${BATCH_PROBE_BIN:-}" ]]; then
  echo "ERROR: BATCH_PROBE_BIN must point to the compiled fpline-batch e2e_bd_161_liquids test binary" >&2
  exit 2
fi

LOG_OUT="${FPLINE_TESTLOG_OUT:-${REPO_ROOT}/.bd161_liquids_month.ndjson}"
CAS_DIR="${BD161_CAS_DIR:-$(dirname "${LOG_OUT}")/bd161_cas}"

export PYTHONPATH="${SCRIPT_DIR}${PYTHONPATH:+:${PYTHONPATH}}"
export FPLINE_E2E_REPO_ROOT="${REPO_ROOT}"
export FPLINE_E2E_PROBE_BIN="${BATCH_PROBE_BIN}"
export FPLINE_E2E_LOG_PATH="${LOG_OUT}"
export FPLINE_E2E_CAS_DIR="${CAS_DIR}"
export FPLINE_E2E_SCRIPT_PATH="${SCRIPT_DIR}/bd161_liquids_month.sh"

exec python3 "${SCRIPT_DIR}/bd161_liquids_month.py"
