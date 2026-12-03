#!/usr/bin/env bash
# BD-009 end-to-end verification script (`planning/tools/plan_lint.py` & GATE-PLAN-LINT-01).
# Reuses the shared FMT-TESTLOG-1 emitter & self-validator (`tests/e2e/testlog_v1.py`).
# Pure Python stdlib + bash + coreutils: never invokes cargo build.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
FIXTURE_DIR="${REPO_ROOT}/data/fixtures/bd-009"
PLAN_LINT_SCRIPT="${PLAN_LINT_SCRIPT:-${REPO_ROOT}/planning/tools/plan_lint.py}"
PLAN_RENDER_SCRIPT="${PLAN_RENDER_SCRIPT:-${REPO_ROOT}/planning/tools/plan_render.py}"
PLAN_LINT_BIN="${PLAN_LINT_BIN:-}"
PYTHON_BIN="${PYTHON_BIN:-python3}"
LOG_OUT="${FPLINE_TESTLOG_OUT:-}"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --log-out)
            LOG_OUT="$2"
            shift 2
            ;;
        --plan-lint-bin)
            PLAN_LINT_BIN="$2"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 [--log-out <path>] [--plan-lint-bin <path>] [<log_out>]"
            exit 0
            ;;
        *)
            if [[ -z "${LOG_OUT}" ]]; then
                LOG_OUT="$1"
                shift
            else
                echo "bd-009-plan-lint.sh: unknown argument: $1" >&2
                exit 2
            fi
            ;;
    esac
done

WORK_BASE="$(mktemp -d "${BIG_SCRATCH:-${TMPDIR:-/tmp}}/bd-009-e2e.XXXXXX")"
cleanup() {
    rm -rf "${WORK_BASE}"
}
trap cleanup EXIT

if [[ -z "${LOG_OUT}" ]]; then
    LOG_OUT="${WORK_BASE}/bd-009.testlog.ndjson"
else
    mkdir -p "$(dirname "${LOG_OUT}")"
fi

if [[ -n "${PLAN_LINT_BIN}" ]]; then
    if [[ ! -x "${PLAN_LINT_BIN}" ]]; then
        echo "bd-009-plan-lint.sh: PLAN_LINT_BIN not executable at ${PLAN_LINT_BIN}" >&2
        exit 1
    fi
elif [[ ! -f "${PLAN_LINT_SCRIPT}" ]]; then
    echo "bd-009-plan-lint.sh: linter script not found at ${PLAN_LINT_SCRIPT}" >&2
    exit 1
fi

status=0
"${PYTHON_BIN}" "${SCRIPT_DIR}/bd-009-plan-lint.py" \
    "${SCRIPT_DIR}" \
    "${REPO_ROOT}" \
    "${FIXTURE_DIR}" \
    "${PLAN_LINT_SCRIPT}" \
    "${PLAN_RENDER_SCRIPT}" \
    "${PLAN_LINT_BIN}" \
    "${PYTHON_BIN}" \
    "${WORK_BASE}" \
    "${LOG_OUT}" \
    "${BASH_SOURCE[0]}" || status=$?
exit "${status}"
