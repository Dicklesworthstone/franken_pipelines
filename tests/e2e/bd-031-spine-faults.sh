#!/usr/bin/env bash
# BD-031 M0 candidate-only rehearsal. Cargo supplies the compiled integration probe.
set -euo pipefail
exec python3 -B "$(dirname -- "$0")/bd_031.py" "$@"
