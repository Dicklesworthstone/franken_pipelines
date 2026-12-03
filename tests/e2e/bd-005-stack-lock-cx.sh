#!/usr/bin/env bash
# BD-005 end-to-end verification script (`xtask check-stack-lock` + `xtask check-cx`).
# Reuses the shared FMT-TESTLOG-1 emitter & self-validator (`tests/e2e/testlog_v1.py`).
# Never calls `cargo build` when `XTASK_BIN` is provided; uses only bash, python3 stdlib,
# and coreutils so it runs cleanly on remote rch Linux workers.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
FIXTURE_DIR="${REPO_ROOT}/data/fixtures/bd-005"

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
                echo "bd-005-stack-lock-cx.sh: unknown argument: $1" >&2
                exit 2
            fi
            ;;
    esac
done

WORK_BASE="$(mktemp -d "${BIG_SCRATCH:-${TMPDIR:-/tmp}}/bd-005-e2e.XXXXXX")"
cleanup() {
    rm -rf "${WORK_BASE}"
}
trap cleanup EXIT

if [[ -z "${LOG_OUT}" ]]; then
    LOG_OUT="${WORK_BASE}/bd-005.testlog.ndjson"
else
    mkdir -p "$(dirname "${LOG_OUT}")"
fi

if [[ -z "${XTASK_BIN}" ]]; then
    (cd "${REPO_ROOT}" && cargo build -p xtask --quiet)
    TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
    XTASK_BIN="${TARGET_DIR}/debug/xtask"
fi

if [[ ! -x "${XTASK_BIN}" ]]; then
    echo "bd-005-stack-lock-cx.sh: xtask binary not executable at ${XTASK_BIN}" >&2
    exit 1
fi

status=0
python3 "${SCRIPT_DIR}/bd-005-stack-lock-cx.py" \
    "${SCRIPT_DIR}" \
    "${REPO_ROOT}" \
    "${FIXTURE_DIR}" \
    "${XTASK_BIN}" \
    "${WORK_BASE}" \
    "${LOG_OUT}" \
    "${BASH_SOURCE[0]}" || status=$?
exit "${status}"
