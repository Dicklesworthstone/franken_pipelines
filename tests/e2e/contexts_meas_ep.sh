#!/usr/bin/env bash
# BD-110 E2E harness: Contexts CELL-MEAS and CELL-EP over live fplined Unix socket.
# Never invokes cargo build when FPLINED_BIN or XTASK_BIN is supplied.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
OUT_LOG="${1:-${FPLINE_TESTLOG_OUT:-${REPO_ROOT}/target/e2e-bd-110-contexts-meas-ep.ndjson}}"
FPLINED="${FPLINED_BIN:-${XTASK_BIN:-}}"

if [[ -z "${FPLINED}" ]]; then
  echo "ERROR: set FPLINED_BIN to a compiled fplined binary (no local cargo build)" >&2
  exit 2
fi

mkdir -p "$(dirname "${OUT_LOG}")"
exec python3 "${SCRIPT_DIR}/contexts_meas_ep.py" "${REPO_ROOT}" "${FPLINED}" "${OUT_LOG}"
