#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
log="${FPLINE_TESTLOG_OUT:-${TMPDIR:-/tmp}/fpline-e2e/bd-397-gate-evaluator-kernel.ndjson}"
probe="${FPLINE_GATE_EVAL_BIN:-${XTASK_BIN:-}}"
if [[ -z "$probe" || ! -x "$probe" ]]; then
  echo "BD-397 requires FPLINE_GATE_EVAL_BIN (or XTASK_BIN) pointing to the compiled harness binary" >&2
  exit 1
fi
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$script_dir/gate_evaluator_kernel.py" "$probe" "$log"
