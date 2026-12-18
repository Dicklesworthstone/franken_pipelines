#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${FPLINE_BIN:?supply the matching CLI}" "${FPLINED_BIN:?supply the candidate daemon}"
: "${FPLINE_TESTLOG_OUT:?supply a fresh log path}"
exec python3 -B tests/e2e/bd_997.py --settlement
