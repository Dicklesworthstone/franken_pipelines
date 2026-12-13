#!/usr/bin/env bash
# BD-308 uses separate directories on one worker. BD-239 qualifies host loss.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
daemon=${FPLINED_BIN:-${XTASK_BIN:-}}
cli=${FPLINE_BIN:-}
if [[ ! -f "$daemon" || ! -x "$daemon" ]]; then
  echo "Set FPLINED_BIN to the built fplined executable." >&2
  exit 2
fi
if [[ -n "$cli" || "${FPLINE_REQUIRE_CLI_BIN:-0}" == 1 ]]; then
  if [[ ! -f "$cli" || ! -x "$cli" ]]; then
    echo "Set FPLINE_BIN to the built fpline executable." >&2
    exit 2
  fi
fi
log=${1:-${FPLINE_TESTLOG_OUT:-}}
if [[ -z "$log" ]]; then
  log="$(mktemp -d "${BIG_SCRATCH:-${TMPDIR:-/tmp}}/bd308.XXXXXXXX")/roundtrip.ndjson"
fi
export PYTHONPATH="$here/..${PYTHONPATH:+:$PYTHONPATH}"
exec python3 -B "$here/erb_roundtrip.py" "$daemon" "$cli" "$log"
