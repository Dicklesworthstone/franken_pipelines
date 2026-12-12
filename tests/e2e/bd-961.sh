#!/usr/bin/env bash
set -euo pipefail
: "${FPLINE_BIN:?supply the same-candidate fpline}"
: "${FPLINED_BIN:?supply the same-candidate fplined}"
: "${XTASK_BIN:?supply the same-candidate xtask}"
: "${FPLINE_TESTLOG_OUT:?supply the test log path}"
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/bd_961.py"
