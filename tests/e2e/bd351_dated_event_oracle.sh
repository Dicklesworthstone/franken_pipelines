#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.." || exit 1
exec python3 -B tests/e2e/bd351_dated_event_oracle.py
