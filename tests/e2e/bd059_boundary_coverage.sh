#!/usr/bin/env bash
set -euo pipefail
: "${FPLINE_BIN:=${XTASK_BIN:?supply the same-candidate fpline}}"
: "${FPLINED_BIN:=${XTASK_BIN:?supply the same-candidate fplined}}"
: "${FPLINE_TESTLOG_OUT:?supply the test log path}"
export FPLINE_BIN FPLINED_BIN PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/bd059_boundary_coverage.py"
