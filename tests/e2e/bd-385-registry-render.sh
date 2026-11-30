#!/usr/bin/env bash
# BD-385 end-to-end verification script (`planning/tools/plan_render.py`).
# Reuses the shared FMT-TESTLOG-1 emitter & self-validator (`tests/e2e/testlog_v1.py`).
# Pure Python stdlib + bash + coreutils: never invokes cargo build.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
FIXTURE_DIR="${REPO_ROOT}/data/fixtures/bd-385"
PLAN_RENDER_SCRIPT="${PLAN_RENDER_SCRIPT:-${REPO_ROOT}/planning/tools/plan_render.py}"
PLAN_RENDER_BIN="${PLAN_RENDER_BIN:-}"
PYTHON_BIN="${PYTHON_BIN:-python3}"
LOG_OUT="${FPLINE_TESTLOG_OUT:-}"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --log-out)
            LOG_OUT="$2"
            shift 2
            ;;
        --plan-render-bin)
            PLAN_RENDER_BIN="$2"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 [--log-out <path>] [--plan-render-bin <path>] [<log_out>]"
            exit 0
            ;;
        *)
            if [[ -z "${LOG_OUT}" ]]; then
                LOG_OUT="$1"
                shift
            else
                echo "bd-385-registry-render.sh: unknown argument: $1" >&2
                exit 2
            fi
            ;;
    esac
done

WORK_BASE="$(mktemp -d "${BIG_SCRATCH:-${TMPDIR:-/tmp}}/bd-385-e2e.XXXXXX")"
cleanup() {
    rm -rf "${WORK_BASE}"
}
trap cleanup EXIT

if [[ -z "${LOG_OUT}" ]]; then
    LOG_OUT="${WORK_BASE}/bd-385.testlog.ndjson"
else
    mkdir -p "$(dirname "${LOG_OUT}")"
fi

if [[ -n "${PLAN_RENDER_BIN}" ]]; then
    if [[ ! -x "${PLAN_RENDER_BIN}" ]]; then
        echo "bd-385-registry-render.sh: PLAN_RENDER_BIN not executable at ${PLAN_RENDER_BIN}" >&2
        exit 1
    fi
elif [[ ! -f "${PLAN_RENDER_SCRIPT}" ]]; then
    echo "bd-385-registry-render.sh: renderer script not found at ${PLAN_RENDER_SCRIPT}" >&2
    exit 1
fi

status=0
"${PYTHON_BIN}" "${SCRIPT_DIR}/bd-385-registry-render.py" \
    "${SCRIPT_DIR}" \
    "${REPO_ROOT}" \
    "${FIXTURE_DIR}" \
    "${PLAN_RENDER_SCRIPT}" \
    "${PLAN_RENDER_BIN}" \
    "${PYTHON_BIN}" \
    "${WORK_BASE}" \
    "${LOG_OUT}" \
    "${BASH_SOURCE[0]}" || status=$?
exit "${status}"
