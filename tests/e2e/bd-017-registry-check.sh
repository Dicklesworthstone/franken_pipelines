#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
log="${FPLINE_TESTLOG_OUT:-${TMPDIR:-/tmp}/fpline-e2e/bd-017-registry-check.ndjson}"
probe="${FPLINE_REGISTRY_TEST_BIN:-${XTASK_BIN:-}}"
if [[ -z "$probe" || ! -x "$probe" ]]; then
  echo "BD-017 requires the executable provided by its Cargo integration wrapper" >&2
  exit 1
fi
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$script_dir/bd-017-registry-check.py" "$probe" "$log"
