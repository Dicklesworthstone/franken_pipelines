#!/usr/bin/env bash
# BD-021. Collect one M0 measurement or compare the BD-008 four-lane matrix.
set -euo pipefail
exec python3 -B "$(dirname -- "$0")/bd_021.py" "$@"
