#!/usr/bin/env bash
# BD-003 end-to-end verification script (GATE-SCOPE-01: check-layers + check-scope,
# §42.2–§42.4, §45.7, §51.10, §57.2, §57.7 rules 3 & 9, PR2, PR7).
#
# Usage:
#   tests/e2e/bd-003-layers-scope.sh [LOG_OUT_PATH]
#
# Environment:
#   XTASK_BIN     Optional path to a prebuilt xtask executable (passed by
#                 xtask/tests/e2e_bd_003.rs via CARGO_BIN_EXE_xtask). When set,
#                 this script never invokes `cargo build`.
#   BIG_SCRATCH   Default parent directory for the emitted FMT-TESTLOG-1 NDJSON log
#                 when LOG_OUT_PATH is omitted.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
LOG_PATH="${1:-$DEFAULT_LOG_DIR/bd-003-layers-scope.ndjson}"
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
  echo "bd-003-e2e: xtask binary not executable at $BIN" >&2
  exit 1
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_XTASK_BIN="$BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

python3 - <<'PY'
import ast
import json
import os
import subprocess
import sys

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
XTASK_BIN = os.environ["FPLINE_E2E_XTASK_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]
FIX_ROOT = os.path.join(REPO_ROOT, "data", "fixtures", "bd-003")


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


def parse_flat_array_toml(path: str, table_name: str) -> list[dict]:
    """Minimal stdlib-only parser for flat `[[<table>]]` TOML files (Python 3.9+ safe)."""
    items: list[dict] = []
    curr: dict | None = None
    header = f"[[{table_name}]]"
    with open(path, "r", encoding="utf-8") as f:
        for raw in f:
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            if line == header:
                curr = {}
                items.append(curr)
                continue
            if curr is None or "=" not in line:
                continue
            key, val_s = line.split("=", 1)
            key = key.strip()
            val_s = val_s.strip()
            if val_s == "true":
                val = True
            elif val_s == "false":
                val = False
            elif val_s.startswith("[") or val_s.startswith('"'):
                val = ast.literal_eval(val_s)
            else:
                val = int(val_s)
            curr[key] = val
    return items


# 0. Cross-check shared pure-Python BLAKE3 against `xtask check-budgets --hash`.
manifest_path = os.path.join(FIX_ROOT, "manifest.toml")
expected_path = os.path.join(FIX_ROOT, "expected_verdicts.toml")
template_path = fpath("docs/adr/BUDGET-AMEND-template.md")

py_expected_digest = tl.blake3_file(expected_path)
xt_expected_digest = subprocess.check_output(
    [XTASK_BIN, "check-budgets", "--hash", "data/fixtures/bd-003/expected_verdicts.toml"],
    cwd=REPO_ROOT,
    text=True,
).strip()
if py_expected_digest != xt_expected_digest:
    print(
        f"FATAL: BLAKE3 mismatch between testlog_v1 ({py_expected_digest}) and xtask ({xt_expected_digest})",
        file=sys.stderr,
    )
    sys.exit(1)

bin_digest = tl.blake3_file(XTASK_BIN)
manifest_digest = tl.blake3_file(manifest_path)
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
profiles_digest = tl.blake3_file(fpath("registries/build_profiles.toml"))
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
template_digest = tl.blake3_file(template_path)

git_label, commit_dig = tl.commit_digest(
    REPO_ROOT,
    [stack_lock_digest, budgets_digest, profiles_digest, manifest_digest],
)

writer = tl.TestlogWriter(
    bead="BD-003",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="m0",
    start_inputs={
        "bin:xtask": bin_digest,
        "commit": commit_dig,
        "fixtures": manifest_digest,
        "registry": budgets_digest,
        "registry:build_profiles": profiles_digest,
        "stack_lock": stack_lock_digest,
        "template": template_digest,
    },
    git_label=git_label,
)

# Step 1: Verify pinned BLAKE3 fixture manifest and BUDGET-AMEND ADR template fields.
t0 = tl.time.monotonic_ns()
manifest_rows = parse_flat_array_toml(manifest_path, "file")
digest_mismatches: list[str] = []
for row in manifest_rows:
    full = os.path.join(FIX_ROOT, row["path"])
    if not os.path.isfile(full):
        digest_mismatches.append(f"missing:{row['path']}")
        continue
    actual = tl.blake3_file(full)
    if actual != row["blake3"]:
        digest_mismatches.append(f"mismatch:{row['path']}")

with open(template_path, "r", encoding="utf-8") as tf:
    tmpl_text = tf.read()
required_tmpl_tokens = [
    "BUDGET-AMEND-",
    "**Record ID:**",
    "**Crate:**",
    "**Current kLOC:**",
    "**Proposed kLOC:**",
    "**Raise-or-Split:**",
    "**Consuming beads affected:**",
    "## Reason",
    "115%",
]
missing_tmpl = [tok for tok in required_tmpl_tokens if tok not in tmpl_text]
dt_verify = (tl.time.monotonic_ns() - t0) / 1_000_000.0
pin_ok = len(manifest_rows) > 0 and not digest_mismatches and not missing_tmpl

writer.emit(
    step="fixtures.verify_blake3_pins_and_template",
    inputs={
        "expected_verdicts": py_expected_digest,
        "manifest": manifest_digest,
        "template": template_digest,
    },
    expected={
        "t": "map",
        "v": {
            "digest_mismatches": {"t": "int", "v": "0"},
            "missing_template_fields": {"t": "int", "v": "0"},
        },
        "src": f"fixture:{manifest_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "digest_mismatches": {"t": "int", "v": str(len(digest_mismatches))},
            "missing_template_fields": {"t": "int", "v": str(len(missing_tmpl))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if pin_ok else "FAIL",
    decision="accepted" if pin_ok else "refused",
    reason=None if pin_ok else f"mismatches={digest_mismatches[:5]} missing_tmpl={missing_tmpl}",
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_verify,
    gate="GATE-SCOPE-01",
    stage="GATE-SCOPE-01/M0/fixtures",
)


def run_case(case: dict, step_prefix: str, trial_idx: int | None) -> None:
    check = case["check"]
    profile = case["profile"]
    profiles_rel = os.path.join("data", "fixtures", "bd-003", case["profiles_file"])
    meta_rel = os.path.join("data", "fixtures", "bd-003", case["metadata"])
    fix_root_rel = os.path.join("data", "fixtures", "bd-003", case["fixture_root"])
    budgets_rel = os.path.join("data", "fixtures", "bd-003", "budgets.toml")

    argv = [
        check,
        "--budgets", budgets_rel,
        "--profiles", profiles_rel,
        "--profile", profile,
        "--metadata", f"{profile}={meta_rel}",
        "--fixture-root", fix_root_rel,
        "--repo-root", ".",
        "--json",
    ]
    if check == "check-layers" and case.get("skip_disk_contracts", False):
        argv.append("--skip-disk-contracts")
    if "variances" in case:
        argv.extend(["--variances", os.path.join("data", "fixtures", "bd-003", case["variances"])])
    if "adr_dir" in case:
        argv.extend(["--adr-dir", os.path.join("data", "fixtures", "bd-003", case["adr_dir"])])

    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
    stdout_text = proc.stdout.strip()
    stderr_text = proc.stderr.strip()
    combined = stdout_text + "\n" + stderr_text
    no_ref_code = "FPLINE-REF-" not in combined

    parsed = json.loads(stdout_text) if stdout_text.startswith("{") else {}
    observed_verdict = str(parsed.get("verdict", "ERR"))

    # Collect diagnostic check names from parsed JSON
    diag_checks: set[str] = set()
    for pr in parsed.get("profiles", []):
        for d in pr.get("diagnostics", []):
            if "check" in d:
                diag_checks.add(d["check"])

    expected_verdict = case["expected_verdict"]
    expected_exit = int(case["expected_exit"])
    req_checks = list(case.get("expected_checks", []))
    req_subs = list(case.get("expected_substrings", []))

    checks_ok = all(c in diag_checks for c in req_checks)
    subs_ok = all(s in combined for s in req_subs)
    verdict_ok = (
        proc.returncode == expected_exit
        and observed_verdict == expected_verdict
        and checks_ok
        and subs_ok
        and no_ref_code
    )

    # Extra semantic assertions for clean scope runs (GateRecord + D-12 + variance classes)
    extra_note = ""
    if check == "check-scope" and expected_verdict == "PASS" and verdict_ok:
        prs = parsed.get("profiles", [])
        if not prs:
            verdict_ok = False
            extra_note = "empty profiles array"
        else:
            pr0 = prs[0]
            gr = pr0.get("gate_record", {})
            ci = pr0.get("closure_inspection", {})
            units_row = next((c for c in pr0.get("crates", []) if c.get("crate") == "fpline-units"), None)
            if gr.get("gate_id") != "GATE-SCOPE-01":
                verdict_ok = False
                extra_note = "missing GateRecord gate_id=GATE-SCOPE-01"
            elif ci.get("certifies_rider_free") is not False:
                verdict_ok = False
                extra_note = "closure_inspection must set certifies_rider_free=false"
            elif not units_row or (units_row.get("variance") or {}).get("class") != 5:
                verdict_ok = False
                extra_note = "expected unclassified fpline-units to report open class 5 variance"

    # Anti-false-pass check: 115%/116% ceiling fixtures MUST prove BUDGET-AMEND-001 was loaded
    # AND the hard 1.15x ceiling still blocked even with the valid ADR attached (PR2).
    if case["id"] in ("seeded_exact_115x_with_adr", "seeded_over_116x_with_adr") and verdict_ok:
        prs = parsed.get("profiles", [])
        env_row = next(
            (c for c in (prs[0].get("crates", []) if prs else []) if c.get("crate") == "fpline-envelope"),
            None,
        )
        if not env_row or env_row.get("budget_amend_adr") != "BUDGET-AMEND-001" or env_row.get("threshold") != "block_ceiling":
            verdict_ok = False
            extra_note = f"ceiling test must prove BUDGET-AMEND-001 loaded and threshold=block_ceiling; got {env_row}"

    is_mutation = expected_verdict == "FAIL"
    step_name = f"{step_prefix}.{case['id']}"
    inputs_map = {
        "budgets": tl.blake3_file(fpath(budgets_rel)),
        "expected_verdicts": py_expected_digest,
        "metadata": tl.blake3_file(fpath(meta_rel)),
        "profiles": tl.blake3_file(fpath(profiles_rel)),
    }

    if is_mutation:
        fault_class = case.get("fault_class", case["id"])
        writer.emit(
            step=step_name,
            inputs=inputs_map,
            expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": f"fixture:{py_expected_digest}"},
            observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if verdict_ok else "missed"},
            cmp_op="eq",
            verdict="PASS" if verdict_ok else "FAIL",
            decision="caught" if verdict_ok else "missed",
            reason=None if verdict_ok else (
                f"rc={proc.returncode} verdict={observed_verdict} diag_checks={sorted(diag_checks)} "
                f"req_checks={req_checks} req_subs={req_subs} no_ref={no_ref_code} {extra_note}"
            )[:500],
            refusal=None,
            fault={
                "class": fault_class,
                "library": manifest_digest,
                "trial": int(trial_idx or 0),
                "control": f"xtask.{check}" if verdict_ok else "missed",
            },
            exec_rec=exec_rec,
            elapsed_ms=dt,
            gate="GATE-SCOPE-01",
            stage=f"GATE-SCOPE-01/{profile}/{case['id']}",
        )
    else:
        writer.emit(
            step=step_name,
            inputs=inputs_map,
            expected={
                "t": "map",
                "v": {
                    "exit": {"t": "int", "v": str(expected_exit)},
                    "verdict": {"t": "str", "v": expected_verdict},
                },
                "src": f"fixture:{py_expected_digest}",
            },
            observed={
                "t": "map",
                "v": {
                    "exit": {"t": "int", "v": str(proc.returncode)},
                    "verdict": {"t": "str", "v": observed_verdict},
                },
            },
            cmp_op="eq",
            verdict="PASS" if verdict_ok else "FAIL",
            decision="accepted" if verdict_ok else "refused",
            reason=None if verdict_ok else f"{extra_note} {combined}"[:500],
            refusal=None,
            fault=None,
            exec_rec=exec_rec,
            elapsed_ms=dt,
            gate="GATE-SCOPE-01",
            stage=f"GATE-SCOPE-01/{profile}/{step_prefix}",
        )


cases = parse_flat_array_toml(expected_path, "case")
clean_cases = [c for c in cases if c["expected_verdict"] == "PASS"]
seeded_cases = [c for c in cases if c["expected_verdict"] == "FAIL"]

# Phase 1: Clean M0 profiles pass both check-layers and check-scope --json.
for c in clean_cases:
    run_case(c, "clean", None)

# Phase 2: Apply each seeded violation fixture in turn and expect exact CI failure.
for idx, c in enumerate(seeded_cases):
    run_case(c, "mutation", idx)

# Phase 3: Restore clean M0 profiles and confirm both check-layers and check-scope pass again.
for c in clean_cases:
    run_case(c, "restore", None)

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if (
    receipt["verdict"] != "PASS"
    or receipt.get("steps_not_run", 1) != 0
    or receipt.get("steps_pass", 0) <= 0
    or receipt.get("steps_fail", 1) != 0
):
    sys.exit(1)
PY
