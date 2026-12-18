#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
exec python3 -B "$root/satellites/fpline-fa-conformance/tests/tracker_activity.py"
