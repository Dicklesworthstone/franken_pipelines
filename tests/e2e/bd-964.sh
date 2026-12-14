#!/usr/bin/env bash
set -euo pipefail
: "${FPLINE_BIN:?supply same-candidate fpline}"
: "${FPLINED_BIN:?supply same-candidate fplined}"
: "${FPLINE_TESTLOG_OUT:?supply a fresh log path}"
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/bd_964.py" "$@"
