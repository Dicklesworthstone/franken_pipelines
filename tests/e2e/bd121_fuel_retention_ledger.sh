#!/usr/bin/env bash
# The filing_fuel integration test supplies actual service replies from a
# synthetic XBRL admission, a restart and an independent absence case.
set -euo pipefail
: "${FPLINED_BIN:=${XTASK_BIN:?supply same-candidate fplined}}"
: "${FPLINE_TESTLOG_OUT:?supply the evidence log path}"
export FPLINED_BIN PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/bd121_fuel_retention_ledger.py"
