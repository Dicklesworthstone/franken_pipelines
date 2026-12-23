#!/usr/bin/env bash
set -euo pipefail
: "${FPLINE_TESTLOG_OUT:?supply a fresh evidence path}"
: "${FPLINED_BIN:=${XTASK_BIN:?use the BD-141 Cargo integration target}}"
export FPLINED_BIN
exec python3 -B "$(dirname -- "$0")/bd-141-firm-ladder.py"
