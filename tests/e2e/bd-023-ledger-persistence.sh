#!/usr/bin/env bash
set -euo pipefail
export FPLINED_BIN="${FPLINED_BIN:-${XTASK_BIN:-}}"
export FPLINE_BD023_PROBE_BIN="${FPLINE_BD023_PROBE_BIN:-${XTASK_BIN:-}}"
: "${FPLINED_BIN:?supply the same-candidate fplined}"
: "${FPLINE_BD023_PROBE_BIN:?supply the Cargo e2e_bd_023 test binary}"
: "${FPLINE_TESTLOG_OUT:?supply the test log path}"
if [[ -L "$FPLINE_TESTLOG_OUT" || -d "$FPLINE_TESTLOG_OUT" ]]; then
    echo "BD-023 requires a regular test log path" >&2
    exit 2
fi

# A Cargo test can invoke itself in probe mode. Never treat an unrelated
# environment-supplied program as the probe. The smoke run only exercises failure.
probe="$FPLINE_BD023_PROBE_BIN"
if [[ "$probe" != /usr/bin/false ]]; then
    if [[ ! "$probe" =~ ^/.*/deps/e2e_bd_023-[0-9a-f]+$ || ! -x "$probe" ||
          ! "$FPLINED_BIN" -ef "$(dirname "$probe")/../fplined" ||
          ( -d /proc/$$ && ! "$probe" -ef /proc/$PPID/exe ) ]]; then
        echo "BD-023 requires the launching Cargo test and its sibling fplined" >&2
        exit 2
    fi
elif [[ "$FPLINED_BIN" != /usr/bin/false ]]; then
    echo "BD-023 requires both smoke binaries to be false" >&2
    exit 2
fi
unset FPLINE_SESSION_SECRET
scratch="$(mktemp -d /tmp/fp23-XXXXXXXX)"
rc=0
output="$(FPLINE_BD023_PROBE_DIR="$scratch/probe" timeout 90s "$probe" --exact ledger_persistence --nocapture)" || rc=$?
exec python3 -B "$(dirname "$0")/bd_023.py" "$scratch" "$rc" <<<"$output"
