#!/usr/bin/env bash
set -euo pipefail
: "${FPLINE_MANIFEST_BIN:=${XTASK_BIN:?supply the same-candidate fplined with m0 and m1}}"
: "${FPLINE_TESTLOG_OUT:?supply the test log path}"
export FPLINE_MANIFEST_BIN PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/fuel_clause_manifest_replay.py"
