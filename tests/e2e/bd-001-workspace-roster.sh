#!/usr/bin/env bash
# BD-001 end-to-end workspace scaffold and roster admission script.
# Emits canonical FMT-TESTLOG-1 (`fpline.testlog/1`) NDJSON records, self-validates
# every emitted record (BD-042 pre-harness requirement), and cites exact BLAKE3 digests.
# Never logs secrets, credentials, or licence permission prose.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"

if [[ -n "${XTASK_BIN:-}" ]]; then
    RESOLVED_XTASK="$XTASK_BIN"
else
    cargo build -p xtask --manifest-path "$REPO_ROOT/Cargo.toml" >&2
    TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}"
    RESOLVED_XTASK="$TARGET_DIR/debug/xtask"
fi

if [[ ! -x "$RESOLVED_XTASK" ]]; then
    echo "bd-001-e2e: xtask binary not found or not executable at $RESOLVED_XTASK" >&2
    exit 1
fi

SCRATCH_BASE="${BIG_SCRATCH:-${TMPDIR:-/tmp}}"
mkdir -p "$SCRATCH_BASE"
WORK_DIR="$(mktemp -d "$SCRATCH_BASE/fpline-bd001.XXXXXX")"
cleanup() {
    rm -rf "$WORK_DIR"
}
trap cleanup EXIT

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_XTASK_BIN="$RESOLVED_XTASK"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/bd-001-workspace-roster.sh"
export FPLINE_E2E_WORK_DIR="$WORK_DIR"
export FPLINE_E2E_LOG_OUT="${FPLINE_TESTLOG_OUT:-$SCRATCH_BASE/bd-001-workspace-roster-$$.ndjson}"

python3 "${SCRIPT_DIR}/bd-001-workspace-roster.py"
