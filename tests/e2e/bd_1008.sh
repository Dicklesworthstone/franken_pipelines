#!/usr/bin/env bash
# BD-1008. Run the compiled tariff reader with no answers on its input.
set -euo pipefail
cd "$(dirname "$0")/../.." || exit 1
exec python3 -B tests/e2e/bd_1008.py
