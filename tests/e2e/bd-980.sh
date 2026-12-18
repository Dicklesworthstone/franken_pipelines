#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${FPLINE_BIN:?supply the candidate CLI}" "${FPLINED_BIN:?supply the same candidate daemon}"
: "${FPLINE_TESTLOG_OUT:?supply a fresh log path}"
exec python3 -B tests/e2e/bd_980.py
