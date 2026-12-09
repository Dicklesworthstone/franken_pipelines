#!/usr/bin/env bash
# BD-031 M0 Trench spine fault-injection rehearsal E2E script (seeds 0..999 across both
# Linux PosixFsyncDir and Darwin DarwinFullFsync candidate BackendManifests, 5 PO-TRENCH-9
# classes, 3 PO-TRENCH-10 F2 dispositions, zero source rewrites, staged evidence only).
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
CALLER_PWD="$(pwd)"

abs_from_caller() {
  case "$1" in
    /*) printf '%s\n' "$1" ;;
    *)  printf '%s/%s\n' "$CALLER_PWD" "$1" ;;
  esac
}

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
RAW_LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd-031-spine-faults.ndjson}}"
LOG_PATH="$(abs_from_caller "$RAW_LOG_PATH")"
mkdir -p "$(dirname -- "$LOG_PATH")"

RAW_PROBE_BIN="${FPLINE_BD031_PROBE_BIN:-${XTASK_BIN:-}}"
if [[ -z "$RAW_PROBE_BIN" ]]; then
  echo "bd-031-e2e: set FPLINE_BD031_PROBE_BIN (or run via cargo test -p fpline-coupon --test e2e_bd_031)" >&2
  exit 1
fi
PROBE_BIN="$(abs_from_caller "$RAW_PROBE_BIN")"
if [[ ! -x "$PROBE_BIN" ]]; then
  echo "bd-031-e2e: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

cd "$REPO_ROOT" || exit 1

TS="$(date -u +%Y-%m-%dT%H:%M:%S).000Z"
RUN_ID="BD-031.$(date -u +%Y%m%dT%H%M%SZ).c031f00d"
SCRATCH_BASE="${BIG_SCRATCH:-${TMPDIR:-/tmp}}"
mkdir -p "$SCRATCH_BASE"
ERR_FILE="$(mktemp "$SCRATCH_BASE/bd031_err.XXXXXX")"
trap 'rm -f "$ERR_FILE"' EXIT

set +e
OUT="$(FPLINE_BD031_LOG_PATH="$LOG_PATH" \
  FPLINE_BD031_RUN_ID="$RUN_ID" \
  FPLINE_BD031_TS="$TS" \
  "$PROBE_BIN" --exact bd031_probe_emit_e2e_log --ignored --nocapture 2>"$ERR_FILE")"
BIN_RC=$?
set -e

if [[ $BIN_RC -ne 0 ]]; then
  ERR_TXT="$(cat "$ERR_FILE" 2>/dev/null || true)"
  echo "bd-031-e2e: probe exited with code $BIN_RC: $ERR_TXT" >&2
  exit "$BIN_RC"
fi

SUMMARY_LINE="$({ printf '%s\n' "$OUT" | grep '^FPLINE_BD031_SUMMARY:' || true; } | tail -n 1 | sed 's/^FPLINE_BD031_SUMMARY://')"
if [[ -z "$SUMMARY_LINE" ]]; then
  echo "bd-031-e2e: probe stdout missing FPLINE_BD031_SUMMARY line" >&2
  exit 8
fi

export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"
python3 - "$LOG_PATH" "$SUMMARY_LINE" <<'PY'
import json
import pathlib
import sys

import testlog_v1 as tl

log_path = pathlib.Path(sys.argv[1])
summary = json.loads(sys.argv[2])
for k in ("seeds_per_mode", "modes", "divergences", "duplicate_applies", "obligation_leaks", "source_rewrites", "cell_gate_unchanged", "rust_validator_ok", "support_status", "log_digest", "verdict"):
    if k not in summary:
        raise SystemExit(f"bd-031-e2e: missing key {k}")
if (
    summary["seeds_per_mode"] != 1000
    or summary["modes"] != 2
    or summary["divergences"] != 0
    or summary["duplicate_applies"] != 0
    or summary["obligation_leaks"] != 0
    or summary["source_rewrites"] != 0
    or not summary["cell_gate_unchanged"]
    or not summary["rust_validator_ok"]
    or summary["support_status"] != "candidate_only_unsupported"
    or summary["verdict"] != "PASS"
):
    raise SystemExit(f"bd-031-e2e: invalid rehearsal summary {summary}")
disk_bytes = log_path.read_bytes()
lines = tl.ndjson_lines(disk_bytes)
start = json.loads(lines[0])
mut_lib = start["inputs"]["mutation_library"]
fault_lib = {
    "library_digest": mut_lib,
    "classes": {
        "lost_unflushed_write": {"controls": ["po_trench_9_checksum_and_crash_rollback"], "trials": 1000},
        "reordered_unflushed_write": {"controls": ["po_trench_9_flush_barrier"], "trials": 1000},
        "torn_segment": {"controls": ["f2a_quarantine_no_rewrite"], "trials": 1000},
        "failed_dir_publish": {"controls": ["po_trench_9_dir_sync_rollback"], "trials": 1000},
        "flush_error": {"controls": ["writer_degraded_542_and_505"], "trials": 1000},
        "lost_cas_chunk": {"controls": ["ob_seal_abort_or_restage"], "trials": 1000},
        "duplicate_apply": {"controls": ["idempotent_batch_dedup"], "trials": 1000},
        "mid_commit_crash": {"controls": ["f2b_staged_tx_stop_and_repair"], "trials": 1000},
    },
}
log_dig, trace_dig = tl.validate_log_bytes(disk_bytes, expected_bead="BD-031", expected_bin_digests={}, fault_library=fault_lib, log_path=log_path)
if log_dig != summary.get("raw_log_digest"):
    raise SystemExit(f"bd-031-e2e: raw_log_digest mismatch {log_dig} != {summary.get('raw_log_digest')}")
if not (isinstance(summary.get("log_digest"), str) and summary["log_digest"].startswith("blake3:") and len(summary["log_digest"]) == 71):
    raise SystemExit(f"bd-031-e2e: invalid CAS log_digest {summary.get('log_digest')!r}")
if trace_dig != summary["trace_digest"]:
    raise SystemExit(f"bd-031-e2e: trace_digest mismatch {trace_dig} != {summary['trace_digest']}")
print(json.dumps(summary, sort_keys=True, separators=(",", ":")))
PY
