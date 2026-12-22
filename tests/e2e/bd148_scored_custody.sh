#!/usr/bin/env bash
# The BD-148 integration test supplies the isolated scorer and lab controller.
set -euo pipefail
exec python3 -B "$(dirname -- "$0")/bd148_scored_custody.py" "$@"
