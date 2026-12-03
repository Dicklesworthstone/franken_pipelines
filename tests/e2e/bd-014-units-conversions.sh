#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "$script_dir/../.." && pwd)"
log_path="${FPLINE_TESTLOG_OUT:-${TMPDIR:-/tmp}/fpline-e2e/bd-014-units-conversions.ndjson}"
probe="${FPLINE_UNITS_TEST_BIN:-${XTASK_BIN:-}}"
if [[ -z "$probe" || ! -x "$probe" ]]; then
  echo "BD-014 requires the executable provided by its Cargo integration wrapper" >&2
  exit 1
fi
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$script_dir/bd-014-units-conversions.py" "$repo_root" "$probe" "$log_path"
