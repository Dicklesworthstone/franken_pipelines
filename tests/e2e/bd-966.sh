#!/usr/bin/env bash
set -euo pipefail
: "${FPLINED_BIN:?supply the Cargo fplined executable}"
: "${FPLINE_BIN:?supply same-candidate fpline}"
: "${XTASK_BIN:?supply same-candidate xtask}"
: "${FPLINE_TESTLOG_OUT:?supply a fresh log path}"
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/bd_966.py"
