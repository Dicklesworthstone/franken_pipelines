#!/usr/bin/env bash
# The scorer-profile Cargo integration test supplies its own probe binary.
set -euo pipefail
exec python3 -B "$(dirname -- "$0")/bd_147.py" "$@"
