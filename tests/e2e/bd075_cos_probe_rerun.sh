#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
exec python3 -I -B "$root/tests/e2e/bd075_cos_probe_rerun.py" "$@"
