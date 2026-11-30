#!/usr/bin/env bash
# BD-002 end-to-end verification script (§0.2, §42.3, §42.4, §57.2, §57.7 rules 3 & 9, PR7).
#
# Usage:
#   tests/e2e/bd-002-contract-budgets.sh [LOG_OUT_PATH]
#
# Environment:
#   XTASK_BIN     Optional path to a prebuilt xtask executable (passed by
#                 xtask/tests/e2e_bd_002.rs via CARGO_BIN_EXE_xtask). When set,
#                 this script never invokes `cargo build`.
#   BIG_SCRATCH   Default parent directory for the emitted FMT-TESTLOG-1 NDJSON log
#                 when LOG_OUT_PATH is omitted.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
LOG_PATH="${1:-$DEFAULT_LOG_DIR/bd-002-contract-budgets.ndjson}"
mkdir -p "$(dirname -- "$LOG_PATH")"

if [[ -n "${XTASK_BIN:-}" ]]; then
  BIN="$XTASK_BIN"
elif [[ -x "$REPO_ROOT/target/debug/xtask" ]]; then
  BIN="$REPO_ROOT/target/debug/xtask"
elif [[ -x "$REPO_ROOT/target/release/xtask" ]]; then
  BIN="$REPO_ROOT/target/release/xtask"
else
  cargo build -p xtask
  BIN="$REPO_ROOT/target/debug/xtask"
fi

if [[ ! -x "$BIN" ]]; then
  echo "bd-002-e2e: xtask binary not executable at $BIN" >&2
  exit 1
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_XTASK_BIN="$BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

python3 - <<'PY'
import json
import os
import subprocess
import sys

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
XTASK_BIN = os.environ["FPLINE_E2E_XTASK_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]

def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)

# Cross-check shared pure-Python BLAKE3 against `xtask check-budgets --hash`.
golden_map_rel = "data/golden/bd-002/crate-map-42.3.md"
py_map_digest = tl.blake3_file(fpath(golden_map_rel))
xt_map_digest = subprocess.check_output(
    [XTASK_BIN, "check-budgets", "--hash", golden_map_rel],
    cwd=REPO_ROOT,
    text=True,
).strip()
if py_map_digest != xt_map_digest:
    print(f"FATAL: BLAKE3 mismatch between testlog_v1 ({py_map_digest}) and xtask ({xt_map_digest})", file=sys.stderr)
    sys.exit(1)

bin_digest = tl.blake3_file(XTASK_BIN)
fixtures_digest = tl.blake3_file(fpath("data/golden/bd-002/digests.blake3"))
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
totals_digest = tl.blake3_file(fpath("data/golden/bd-002/totals-42.4.json"))
git_label, commit_dig = tl.commit_digest(
    REPO_ROOT, [stack_lock_digest, budgets_digest, fixtures_digest]
)

writer = tl.TestlogWriter(
    bead="BD-002",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="bootstrap-xtask",
    start_inputs={
        "bin:xtask": bin_digest,
        "commit": commit_dig,
        "fixtures": fixtures_digest,
        "registry": budgets_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

# 1. Load registries/budgets.toml, diff against pinned §42.3 golden, recompute §42.4 totals
argv = [
    "check-budgets",
    "--budgets", "registries/budgets.toml",
    "--golden-map", "data/golden/bd-002/crate-map-42.3.md",
    "--golden-totals", "data/golden/bd-002/totals-42.4.json",
    "--repo-root", ".",
    "--json",
]
proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
ok = (
    proc.returncode == 0
    and parsed.get("verdict") == "PASS"
    and parsed.get("crates") == 75
    and parsed.get("active") == 1
    and parsed.get("planned") == 74
    and parsed.get("total_kloc_target") == 653.0
    and parsed.get("m0_crates") == 31
    and parsed.get("m0_kloc_target") == 290.0
    and parsed.get("cx_crates") == 8
    and parsed.get("cx_kloc_target") == 75.0
)
writer.emit(
    step="budgets.load_and_reconcile",
    inputs={
        "budgets": budgets_digest,
        "golden_map": py_map_digest,
        "golden_totals": totals_digest,
        "xtask_contract": tl.blake3_file(fpath("xtask/CONTRACT.md")),
    },
    expected={
        "t": "map",
        "v": {
            "crates": {"t": "int", "v": "75"},
            "m0_crates": {"t": "int", "v": "31"},
            "m0_kloc_target": {"t": "int", "v": "290"},
            "total_kloc_target": {"t": "int", "v": "653"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": f"fixture:{totals_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "crates": {"t": "int", "v": str(parsed.get("crates", -1))},
            "m0_crates": {"t": "int", "v": str(parsed.get("m0_crates", -1))},
            "m0_kloc_target": {"t": "int", "v": str(int(parsed.get("m0_kloc_target", -1)))},
            "total_kloc_target": {"t": "int", "v": str(int(parsed.get("total_kloc_target", -1)))},
            "verdict": {"t": "str", "v": str(parsed.get("verdict", "ERR"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok else "FAIL",
    decision="accepted" if ok else "refused",
    reason=None if ok else (proc.stderr.strip() or proc.stdout.strip())[:500],
    refusal=None,
    fault=None,
    exec_rec=exec_rec,
    elapsed_ms=dt,
)

# 2-4. Validate template, filled fixture, and active xtask/CONTRACT.md
for step_name, rel_path in [
    ("contract.validate_template", "docs/templates/CONTRACT.md"),
    ("contract.validate_filled", "data/fixtures/bd-002/contract-filled.md"),
    ("contract.validate_xtask", "xtask/CONTRACT.md"),
]:
    argv = ["check-contract", "--filled", "--json", rel_path]
    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    sec_count = parsed.get("files", [{}])[0].get("sections", 0)
    ok = proc.returncode == 0 and parsed.get("verdict") == "PASS" and sec_count == 10
    writer.emit(
        step=step_name,
        inputs={"contract": tl.blake3_file(fpath(rel_path))},
        expected={
            "t": "map",
            "v": {
                "sections": {"t": "int", "v": "10"},
                "verdict": {"t": "str", "v": "PASS"},
            },
            "src": "spec:BD-002",
        },
        observed={
            "t": "map",
            "v": {
                "sections": {"t": "int", "v": str(sec_count)},
                "verdict": {"t": "str", "v": str(parsed.get("verdict", "ERR"))},
            },
        },
        cmp_op="eq",
        verdict="PASS" if ok else "FAIL",
        decision="accepted" if ok else "refused",
        reason=None if ok else (proc.stderr.strip() or proc.stdout.strip())[:500],
        refusal=None,
        fault=None,
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

# 5. Negative mutation: omitted-section contract
mut_contract_rel = "data/fixtures/bd-002/contract-omitted-known-gaps.md"
proc, exec_rec, dt = tl.run_binary(
    "xtask", XTASK_BIN, bin_digest, ["check-contract", "--filled", "--json", mut_contract_rel], REPO_ROOT
)
parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
err_blob = " ".join(parsed.get("files", [{}])[0].get("errors", []))
caught = proc.returncode != 0 and parsed.get("verdict") == "FAIL" and "known gaps" in err_blob
writer.emit(
    step="mutation.contract_omitted_section",
    inputs={"mutation_fixture": tl.blake3_file(fpath(mut_contract_rel))},
    expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-002"},
    observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
    cmp_op="eq",
    verdict="PASS" if caught else "FAIL",
    decision="caught" if caught else "missed",
    reason=None if caught else f"omitted-section mutation missed: {proc.stdout.strip()[:400]}",
    refusal=None,
    fault={
        "class": "contract_omitted_section",
        "library": fixtures_digest,
        "trial": 0,
        "control": "xtask.check-contract" if caught else "missed",
    },
    exec_rec=exec_rec,
    elapsed_ms=dt,
)

# 6-9. Negative mutations on budgets.toml
budget_mutations = [
    (
        "mutation.budgets_76th_crate",
        "budgets_undeclared_76th_crate",
        1,
        "data/fixtures/bd-002/budgets-76th-crate.toml",
        ["fpline-wording", "BUDGET-AMEND"],
    ),
    (
        "mutation.budgets_swapped_milestone",
        "budgets_swapped_milestone",
        2,
        "data/fixtures/bd-002/budgets-swapped-milestone.toml",
        ["fpline-core", "fpline-crs", "first_ship"],
    ),
    (
        "mutation.budgets_equal_opposite_kloc",
        "budgets_equal_opposite_kloc",
        3,
        "data/fixtures/bd-002/budgets-equal-opposite-kloc.toml",
        ["fpline-core", "fpline-formats", "kloc_target"],
    ),
    (
        "mutation.budgets_dropped_dep_clause",
        "budgets_dropped_dep_clause",
        4,
        "data/fixtures/bd-002/budgets-dropped-dep-clause.toml",
        ["fpline-fa-bridge", "main_deps", "fpline-books"],
    ),
]

for step_name, fault_class, trial_idx, fixture_rel, required_tokens in budget_mutations:
    argv = [
        "check-budgets",
        "--budgets", fixture_rel,
        "--golden-map", "data/golden/bd-002/crate-map-42.3.md",
        "--golden-totals", "data/golden/bd-002/totals-42.4.json",
        "--repo-root", ".",
        "--json",
    ]
    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    err_blob = " ".join(parsed.get("errors", []))
    caught = (
        proc.returncode != 0
        and parsed.get("verdict") == "FAIL"
        and all(tok in err_blob for tok in required_tokens)
    )
    writer.emit(
        step=step_name,
        inputs={
            "golden_map": py_map_digest,
            "golden_totals": totals_digest,
            "mutation_fixture": tl.blake3_file(fpath(fixture_rel)),
        },
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-002"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"{fault_class} missed (tokens={required_tokens}): {err_blob[:350]}",
        refusal=None,
        fault={
            "class": fault_class,
            "library": fixtures_digest,
            "trial": trial_idx,
            "control": "xtask.check-budgets" if caught else "missed",
        },
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if receipt["verdict"] != "PASS":
    sys.exit(1)
PY
