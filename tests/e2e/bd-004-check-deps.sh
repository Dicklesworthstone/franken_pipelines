#!/usr/bin/env bash
# BD-004 end-to-end verification script (`xtask check-deps` + `cargo deny`).
# Emits canonical FMT-TESTLOG-1 (`fpline.testlog/1`) NDJSON, one record per step,
# carrying PR7/BD-042 fields (`decision`, `observed`, `verdict`, `inputs`, `inputs_digest`,
# typed nullable `refusal` & `fault`, and top-level tagged `seed: {kind, value}`),
# self-validates every record (V-01..V-22 baseline), and prints exact log and trace digests.
#
# When `XTASK_BIN` is provided (e.g. from `xtask/tests/e2e_bd_004.rs`), this script NEVER
# invokes `cargo build` and uses only bash, python3 stdlib, coreutils, and `cargo-deny`.
# Missing `cargo-deny` is ALWAYS a hard FAIL ("cargo-deny not found"), never NOT-RUN.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
FIXTURE_DIR="${REPO_ROOT}/data/fixtures/bd-004"
DENY_TOML="${REPO_ROOT}/deny.toml"
PROFILES_TOML="${REPO_ROOT}/registries/build_profiles.toml"
STACK_LOCK="${REPO_ROOT}/franken-stack.lock"

XTASK_BIN="${XTASK_BIN:-}"
LOG_OUT="${FPLINE_TESTLOG_OUT:-}"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --xtask-bin)
            XTASK_BIN="$2"
            shift 2
            ;;
        --log-out)
            LOG_OUT="$2"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 [--xtask-bin <path>] [--log-out <path>] [<log_out>]"
            exit 0
            ;;
        *)
            if [[ -z "${LOG_OUT}" ]]; then
                LOG_OUT="$1"
                shift
            else
                echo "bd-004-check-deps.sh: unknown argument: $1" >&2
                exit 2
            fi
            ;;
    esac
done

UTC_STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
RUN_HEX="$(python3 -c 'import secrets; print(secrets.token_hex(4))')"
RUN_ID="BD-004.${UTC_STAMP}.${RUN_HEX}"

WORK_BASE="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/bd-004-e2e-${RUN_ID}"
mkdir -p "${WORK_BASE}/expanded"
if [[ -z "${LOG_OUT}" ]]; then
    LOG_OUT="${WORK_BASE}/bd-004.testlog.ndjson"
else
    mkdir -p "$(dirname "${LOG_OUT}")"
fi

if [[ -z "${XTASK_BIN}" ]]; then
    (cd "${REPO_ROOT}" && cargo build -p xtask --quiet)
    TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
    XTASK_BIN="${TARGET_DIR}/debug/xtask"
fi

if [[ ! -x "${XTASK_BIN}" ]]; then
    echo "bd-004-check-deps.sh: xtask binary not executable at ${XTASK_BIN}" >&2
    exit 1
fi

HAS_CARGO_DENY=0
CARGO_DENY_BIN=""
if command -v cargo-deny >/dev/null 2>&1; then
    HAS_CARGO_DENY=1
    CARGO_DENY_BIN="$(command -v cargo-deny)"
fi

exec python3 "${SCRIPT_DIR}/bd-004-check-deps.py" \
    "${REPO_ROOT}" \
    "${FIXTURE_DIR}" \
    "${DENY_TOML}" \
    "${PROFILES_TOML}" \
    "${STACK_LOCK}" \
    "${XTASK_BIN}" \
    "${WORK_BASE}" \
    "${LOG_OUT}" \
    "${RUN_ID}" \
    "${BASH_SOURCE[0]}" \
    "${HAS_CARGO_DENY}" \
    "${CARGO_DENY_BIN}"
