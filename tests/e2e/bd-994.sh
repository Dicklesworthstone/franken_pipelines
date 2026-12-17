#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${XTASK_BIN:?provide the candidate xtask}" "${FPLINE_TESTLOG_OUT:?provide a fresh log path}"
exec python3 -B tests/e2e/bd_994.py
