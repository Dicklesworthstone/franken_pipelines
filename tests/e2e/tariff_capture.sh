#!/usr/bin/env bash
# The Rust integration tests supply real in-process replies from the same build.
set -euo pipefail
: "${FPLINED_BIN:=${XTASK_BIN:?supply same-candidate fplined}}"
: "${FPLINE_TESTLOG_OUT:?supply the evidence log path}"
export FPLINED_BIN PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/tariff_capture.py"
