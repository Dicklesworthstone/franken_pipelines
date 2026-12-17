#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${FPLINE_BIN:?provide the candidate CLI}" "${FPLINED_BIN:?provide the candidate daemon}"
: "${FPLINE_TESTLOG_OUT:?provide a fresh log path}"
exec python3 -B tests/e2e/bd_974.py
