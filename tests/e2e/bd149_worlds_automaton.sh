#!/usr/bin/env bash
set -euo pipefail
if [[ -n "${FPLINE_BD149_PROBE:-}" || "${1:-}" == "--approvals" ]]; then
    : "${FPLINE_TESTLOG_OUT:?supply output path}"
    exec python3 -B "$(dirname -- "$0")/bd149_approval.py"
fi
: "${FPLINE_BIN:=${XTASK_BIN:?supply same-candidate fpline}}"
: "${FPLINED_BIN:=${XTASK_BIN:?supply same-candidate fplined}}"
: "${FPLINE_TESTLOG_OUT:?supply output path}"
export FPLINE_BIN FPLINED_BIN PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/bd149_worlds_automaton.py"
