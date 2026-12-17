#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${FPLINED_BIN:?provide candidate daemon}" "${FPLINE_BIN:?provide candidate CLI}"
: "${FPLINE_TESTLOG_OUT:?provide a fresh log path}"
exec python3 -B tests/e2e/bd_976.py
