#!/usr/bin/env bash
# BD-127: Real-binary E2E verification for RegHazard (rhz_), rate-event calendar,
# INV-TRF-04 (151), multi-vintage 221 + explicit replay, and Gym sealed-law 601.
# Never invokes cargo build when FPLINED_BIN is set.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
OUT_LOG="${1:-${FPLINE_TESTLOG_OUT:-${REPO_ROOT}/target/e2e-bd127-reghazard.ndjson}}"
mkdir -p "$(dirname "${OUT_LOG}")"

if [[ -z "${FPLINED_BIN:-}" ]]; then
  echo "bd127_reghazard_calendar.sh: FPLINED_BIN must be set to a prebuilt fplined binary" >&2
  exit 2
fi

exec python3 "${SCRIPT_DIR}/bd127_reghazard_calendar.py" \
  "${REPO_ROOT}" "${FPLINED_BIN}" "${FPLINE_BIN:-}" "${OUT_LOG}"
