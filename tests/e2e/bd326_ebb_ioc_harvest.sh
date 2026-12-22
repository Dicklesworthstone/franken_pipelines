#!/usr/bin/env bash
set -euo pipefail
: "${FPLINE_TESTLOG_OUT:?supply a fresh evidence path}"
: "${FPLINED_BIN:=${XTASK_BIN:?supply matching fplined from the Cargo integration test}}"
export FPLINED_BIN
exec python3 -B "$(dirname -- "$0")/bd326_ebb_ioc_harvest.py"
