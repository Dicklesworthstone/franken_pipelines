#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 2 || -z ${XTASK_BIN:-} ]]; then
    echo 'Usage: XTASK_BIN=/path/to/xtask bd-008-aggregate.sh RECEIPT_DIR CANDIDATE_SHA' >&2
    exit 2
fi
receipts=$(cd "$1" && pwd -P)
candidate=$2
case "$XTASK_BIN" in
    /*) ;;
    *) XTASK_BIN="$PWD/$XTASK_BIN" ;;
esac
cd "$(dirname "$0")/../.."
if [[ "$candidate" != "$(git rev-parse --verify HEAD)" ]]; then
    echo 'BD-008 aggregate candidate differs from this checkout' >&2
    exit 1
fi

# Keep BD-009 as a prerequisite to the final aggregate, with its own local logs.
lint_receipts=$(mktemp -d "$receipts/plan-lint.XXXXXX")
plan_lint() {
    local path
    local -a primary=(COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md)
    local -a draft=()
    while IFS= read -r path; do primary+=("$path"); done < <(find docs -type f -name '*.md' | LC_ALL=C sort)
    while IFS= read -r path; do primary+=("$path"); done < <(find crates -maxdepth 2 -type f -name CONTRACT.md | LC_ALL=C sort)
    while IFS= read -r path; do draft+=("$path"); done < <(find planning/draft -maxdepth 1 -type f -name 'P*.md' | LC_ALL=C sort)
    draft+=(planning/PLAN_SPINE.md)
    python3 planning/tools/plan_lint.py --check-scope planning/tools/plan_lint_scope.toml --root . --json |
        tee "$lint_receipts/scope.json" || return
    python3 planning/tools/plan_lint.py --source auto --require-lmeaning --require-reg-parity --require-owner-inventory \
        --render-manifest planning/tools/plan_render_manifest.json "${primary[@]}" |
        tee "$lint_receipts/pass1.ndjson" || return
    python3 planning/tools/plan_lint.py --source auto --require-lmeaning --require-reg-parity "${draft[@]}" |
        tee "$lint_receipts/pass2.ndjson" || return
    python3 planning/tools/plan_lint.py --self-test --json | tee "$lint_receipts/self-test.json" || return
    FPLINE_TESTLOG_OUT="$lint_receipts/bd-009.ndjson" bash tests/e2e/bd-009-plan-lint.sh || return
    for path in scope.json pass1.ndjson pass2.ndjson self-test.json bd-009.ndjson; do
        test -s "$lint_receipts/$path" || return 1
    done
}

lint_result=success
plan_lint || lint_result=failure
"$XTASK_BIN" check-ci --aggregate-receipts "$receipts" --require-live \
    --candidate-rev "$candidate" --plan-lint-result "$lint_result" \
    --out "$receipts/aggregate.json" --json
test -s "$receipts/aggregate.json"
