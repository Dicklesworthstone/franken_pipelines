#!/usr/bin/env bash
# The role-scorer M2 integration test supplies its own executable.
set -euo pipefail
exec python3 -B "$(dirname -- "$0")/bd477_replay.py" "$@"
