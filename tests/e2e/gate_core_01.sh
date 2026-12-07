#!/usr/bin/env bash
set -euo pipefail

# BD-040: GATE-CORE-01 (PO-CORE-01..04) early compiled testlog/1 runner.
# Runs the pre-built gate_core_01 probe binary supplied via FPLINE_BD040_PROBE_BIN
# (never invokes cargo build when FPLINE_BD040_PROBE_BIN is set).

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
PY_DRIVER="${SCRIPT_DIR}/gate_core_01.py"
LOG_PATH="${FPLINE_TESTLOG_OUT:-${TMPDIR:-/tmp}/fpline-bd040-gate-core-01.ndjson}"

if [[ -z "${FPLINE_BD040_PROBE_BIN:-}" ]]; then
  echo "error: FPLINE_BD040_PROBE_BIN must point to the compiled gate_core_01_bd_040 binary" >&2
  exit 2
fi

export FPLINE_E2E_REPO_ROOT="${REPO_ROOT}"
export FPLINE_E2E_PROBE_BIN="${FPLINE_BD040_PROBE_BIN}"
export FPLINE_E2E_LOG_PATH="${LOG_PATH}"
export FPLINE_E2E_SCRIPT_PATH="tests/e2e/gate_core_01.sh"

exec python3 -I "${PY_DRIVER}"
