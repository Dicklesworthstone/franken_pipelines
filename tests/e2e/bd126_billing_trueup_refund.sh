#!/usr/bin/env bash
set -euo pipefail
: "${FPLINE_BIN:=${XTASK_BIN:?supply same-candidate fpline}}"
: "${FPLINED_BIN:=${XTASK_BIN:?supply same-candidate fplined}}"
: "${FPLINE_TESTLOG_OUT:?supply output path}"
export FPLINE_BIN FPLINED_BIN PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname "$0")/bd126_billing_trueup_refund.py"
