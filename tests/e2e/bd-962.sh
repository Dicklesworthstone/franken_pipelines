#!/usr/bin/env bash
set -euo pipefail
: "${FPLINE_BIN:?supply the same-candidate fpline}"
: "${FPLINED_BIN:?supply the same-candidate fplined}"
: "${FPLINE_TESTLOG_OUT:?supply the test log path}"
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/bd_962.py"
