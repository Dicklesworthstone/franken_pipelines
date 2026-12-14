#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
exec python3 -B "$root/tests/e2e/fa_conformance_harness.py"
