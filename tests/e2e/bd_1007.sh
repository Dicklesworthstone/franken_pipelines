#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.." || exit 1
exec python3 -B tests/e2e/bd_1007.py
