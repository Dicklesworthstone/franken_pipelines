#!/usr/bin/env bash
# Run only a prebuilt Cargo test executable; no local compilation or fallback.
set -euo pipefail
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
PROBE_BIN="${FPLINE_ENVELOPE_TEST_BIN:-${XTASK_BIN:-}}"
if [[ -z "$PROBE_BIN" || ! -x "$PROBE_BIN" ]]; then
  echo "Set FPLINE_ENVELOPE_TEST_BIN via cargo test -p fpline-envelope --test goldens" >&2
  exit 2
fi
export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_PROBE_BIN="$PROBE_BIN"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/bd-020-envelope-flags.sh"
export FPLINE_E2E_LOG_PATH="${FPLINE_TESTLOG_OUT:-${TMPDIR:-/tmp}/fpline-bd020.ndjson}"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"
export PYTHONDONTWRITEBYTECODE=1
exec python3 "$SCRIPT_DIR/bd-020-envelope-flags.py"
