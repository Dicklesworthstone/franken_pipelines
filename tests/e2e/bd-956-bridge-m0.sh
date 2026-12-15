#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
exec python3 -I -B "$root/tests/e2e/bridge_m0.py" "$@"
