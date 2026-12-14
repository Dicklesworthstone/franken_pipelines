#!/usr/bin/env bash
set -euo pipefail
probe="${FPLINE_CAS_TEST_BIN:-${XTASK_BIN:-}}"
: "${FPLINE_TESTLOG_OUT:?supply a BD-024 test log path}"
if [[ "$probe" != /usr/bin/false ]]; then
    if [[ ! "$probe" =~ ^/.*/deps/e2e_bd_024-[0-9a-f]+$ || ! -x "$probe" ||
          ( -d /proc/$$ && ! "$probe" -ef /proc/$PPID/exe ) ]]; then
        echo "BD-024 requires the launching Cargo integration test executable" >&2
        exit 2
    fi
fi
if [[ -L "$FPLINE_TESTLOG_OUT" || -d "$FPLINE_TESTLOG_OUT" ]]; then
    echo "BD-024 requires a regular log destination" >&2
    exit 2
fi
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$(dirname -- "$0")/bd_024.py" "$probe" "$FPLINE_TESTLOG_OUT"
