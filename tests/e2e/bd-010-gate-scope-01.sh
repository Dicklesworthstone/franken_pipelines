#!/usr/bin/env bash
set -euo pipefail
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd "$script_dir/../.."
export PYTHONDONTWRITEBYTECODE=1
bin="${XTASK_BIN:-target/debug/xtask}"
log="${1:-${FPLINE_TESTLOG_OUT:-${TMPDIR:-/tmp}/fpline-e2e/bd-010-gate-scope.ndjson}}"
exec python3 "$script_dir/bd-010-gate-scope-01.py" --xtask "$bin" --log "$log"
