#!/usr/bin/env bash
set -euo pipefail
: "${FPLINED_BIN:?provide the candidate fplined}"
: "${FPLINE_TESTLOG_OUT:?provide a fresh test log path}"
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/bd-963.py"
