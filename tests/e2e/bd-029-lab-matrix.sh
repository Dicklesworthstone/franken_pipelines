#!/usr/bin/env bash
# Usage: bd-029-lab-matrix.sh [LOG_OUT_PATH]. The Cargo integration test provides
# FPLINE_LAB_PROBE_BIN. FPLINE_DPOR_RUNS defaults to 100 (nightly 10000).
set -euo pipefail
exec python3 -B "$(dirname "$0")/bd_029.py" "$@"
