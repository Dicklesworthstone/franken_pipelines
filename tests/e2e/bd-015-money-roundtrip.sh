#!/usr/bin/env bash
# Run one Cargo-built lane, or compare two independently produced NDJSON logs.
set -euo pipefail
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
log="${FPLINE_TESTLOG_OUT:-${TMPDIR:-/tmp}/fpline-e2e/bd-015-money-roundtrip.ndjson}"
export PYTHONDONTWRITEBYTECODE=1

if [[ "${1:-}" == "--compare-lanes" && "$#" -eq 6 ]]; then
  exec python3 "$script_dir/bd-015-money-roundtrip.py" compare "$log" "$2" "$3" "$4" "$5" "$6"
fi

if [[ "$#" -ne 0 ]]; then
  echo "Usage: $0 [--compare-lanes CANDIDATE CUSTODY.json TRUSTED_SHA256 LANE_A.ndjson LANE_B.ndjson]" >&2
  echo "TRUSTED_SHA256 is the independent build custodian's sha256:<hex> manifest digest." >&2
  exit 2
fi
probe="${FPLINE_MONEY_TEST_BIN:-${XTASK_BIN:-}}"
if [[ -z "$probe" || ! -x "$probe" ]]; then
  echo "BD-015 requires the executable provided by its Cargo integration wrapper" >&2
  exit 2
fi
exec python3 "$script_dir/bd-015-money-roundtrip.py" run "$log" "$probe"
