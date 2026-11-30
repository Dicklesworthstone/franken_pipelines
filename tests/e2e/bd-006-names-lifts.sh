#!/usr/bin/env bash
# BD-006 end-to-end verification script (§41.7, §42.1-§42.5, §57.2, §57.7 rules 3 & 9, PR7).
#
# Usage:
#   tests/e2e/bd-006-names-lifts.sh [LOG_OUT_PATH]
#
# Environment:
#   XTASK_BIN     Optional path to a prebuilt xtask executable (passed by
#                 xtask/tests/e2e_bd_006.rs via CARGO_BIN_EXE_xtask). When set,
#                 this script never invokes `cargo build`.
#   BIG_SCRATCH   Default parent directory for the emitted FMT-TESTLOG-1 NDJSON log
#                 when LOG_OUT_PATH is omitted.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
LOG_PATH="${1:-$DEFAULT_LOG_DIR/bd-006-names-lifts.ndjson}"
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
  echo "bd-006-e2e: xtask binary not executable at $BIN" >&2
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
import sys
import tomllib

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
XTASK_BIN = os.environ["FPLINE_E2E_XTASK_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


def compute_candidate_digest(root: str) -> str:
    """Recompute candidate manifest digest independently of xtask."""
    seen: set[str] = set()
    root_cargo = os.path.join(root, "Cargo.toml")
    with open(root_cargo, "rb") as f:
        ws = tomllib.load(f).get("workspace", {})
    for member in ws.get("members", []):
        seen.add(f"{member}/Cargo.toml")
    for parent in ("crates", "satellites"):
        pdir = os.path.join(root, parent)
        if os.path.isdir(pdir):
            for sub in sorted(os.listdir(pdir)):
                rel = f"{parent}/{sub}/Cargo.toml"
                if os.path.isfile(os.path.join(root, rel)):
                    seen.add(rel)
    buf = bytearray()
    for rel in sorted(seen):
        buf.extend(rel.encode("utf-8"))
        buf.append(0)
        with open(os.path.join(root, rel), "rb") as f:
            buf.extend(f.read())
        buf.append(0)
    return tl.blake3_bytes(bytes(buf))


def typed_digest_or_str(val: str) -> dict[str, str]:
    if tl.BLAKE3_RE.match(val):
        return {"t": "digest", "v": val}
    return {"t": "str", "v": val or "missing"}


bin_digest = tl.blake3_file(XTASK_BIN)

# Cross-check shared pure-Python BLAKE3 against `xtask check-budgets --hash`.
crosswalk_rel = "data/golden/bd-006/crosswalk-42.1.toml"
crosswalk_digest = tl.blake3_file(fpath(crosswalk_rel))
hash_proc, _, _ = tl.run_binary(
    "xtask", XTASK_BIN, bin_digest, ["check-budgets", "--hash", crosswalk_rel], REPO_ROOT
)
xt_crosswalk_digest = hash_proc.stdout.strip()
if hash_proc.returncode != 0 or crosswalk_digest != xt_crosswalk_digest:
    print(
        f"FATAL: BLAKE3 mismatch between testlog_v1 ({crosswalk_digest}) and xtask ({xt_crosswalk_digest})",
        file=sys.stderr,
    )
    sys.exit(1)

fixtures_digest = tl.blake3_file(fpath("data/golden/bd-006/digests.blake3"))
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
lifts_digest = tl.blake3_file(fpath("registries/lifts.toml"))
git_label, commit_dig = tl.commit_digest(
    REPO_ROOT, [stack_lock_digest, budgets_digest, lifts_digest, fixtures_digest]
)

with open(fpath("registries/budgets.toml"), "rb") as f:
    budget_rows = tomllib.load(f).get("crate", [])
exp_total_rows = len(budget_rows)
exp_active_rows = sum(1 for r in budget_rows if r.get("status") == "active")
exp_planned_rows = sum(1 for r in budget_rows if r.get("status") == "planned")
exp_candidate_digest = compute_candidate_digest(REPO_ROOT)

writer = tl.TestlogWriter(
    bead="BD-006",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="bootstrap-xtask",
    start_inputs={
        "bin:xtask": bin_digest,
        "commit": commit_dig,
        "fixtures": fixtures_digest,
        "lifts": lifts_digest,
        "registry": budgets_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

# 1. Clean workspace GATE-NAME-01 pre-verb stage (with candidate and registry digests)
argv = [
    "check-names",
    "--root", ".",
    "--budgets", "registries/budgets.toml",
    "--crosswalk", crosswalk_rel,
    "--json",
]
proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
obs_cand = str(parsed.get("candidate_digest", ""))
obs_b_dig = str(parsed.get("budgets_digest", ""))
obs_cw_dig = str(parsed.get("crosswalk_digest", ""))
ok = (
    proc.returncode == 0
    and parsed.get("verdict") == "PASS"
    and parsed.get("total_rows") == 75
    and exp_total_rows == 75
    and parsed.get("active_rows") == exp_active_rows
    and exp_active_rows >= 1
    and parsed.get("planned_rows") == exp_planned_rows
    and parsed.get("synonyms") == 21
    and obs_b_dig == budgets_digest
    and obs_cw_dig == crosswalk_digest
    and obs_cand == exp_candidate_digest
)
writer.emit(
    step="names.clean_workspace",
    inputs={
        "budgets": budgets_digest,
        "crosswalk": crosswalk_digest,
        "root_manifest": tl.blake3_file(fpath("Cargo.toml")),
        "xtask_manifest": tl.blake3_file(fpath("xtask/Cargo.toml")),
    },
    expected={
        "t": "map",
        "v": {
            "active_rows": {"t": "int", "v": str(exp_active_rows)},
            "budgets_digest": {"t": "digest", "v": budgets_digest},
            "candidate_digest": {"t": "digest", "v": exp_candidate_digest},
            "crosswalk_digest": {"t": "digest", "v": crosswalk_digest},
            "planned_rows": {"t": "int", "v": str(exp_planned_rows)},
            "synonyms": {"t": "int", "v": "21"},
            "total_rows": {"t": "int", "v": "75"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": f"fixture:{crosswalk_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "active_rows": {"t": "int", "v": str(parsed.get("active_rows", -1))},
            "budgets_digest": typed_digest_or_str(obs_b_dig),
            "candidate_digest": typed_digest_or_str(obs_cand),
            "crosswalk_digest": typed_digest_or_str(obs_cw_dig),
            "planned_rows": {"t": "int", "v": str(parsed.get("planned_rows", -1))},
            "synonyms": {"t": "int", "v": str(parsed.get("synonyms", -1))},
            "total_rows": {"t": "int", "v": str(parsed.get("total_rows", -1))},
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

# 2. Clean M0 workspace check-lifts (confirms schema_version = 2 and zero frankensim lifts)
argv = ["check-lifts", "--root", ".", "--lifts", "registries/lifts.toml", "--json"]
proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
obs_l_dig = str(parsed.get("lifts_digest", ""))
ok = (
    proc.returncode == 0
    and parsed.get("verdict") == "PASS"
    and parsed.get("schema_version") == 2
    and parsed.get("lift_count") == 0
    and obs_l_dig == lifts_digest
)
writer.emit(
    step="lifts.clean_m0_zero_frankensim",
    inputs={"lifts": lifts_digest},
    expected={
        "t": "map",
        "v": {
            "lift_count": {"t": "int", "v": "0"},
            "lifts_digest": {"t": "digest", "v": lifts_digest},
            "schema_version": {"t": "int", "v": "2"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": "spec:BD-006",
    },
    observed={
        "t": "map",
        "v": {
            "lift_count": {"t": "int", "v": str(parsed.get("lift_count", -1))},
            "lifts_digest": typed_digest_or_str(obs_l_dig),
            "schema_version": {"t": "int", "v": str(parsed.get("schema_version", -1))},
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

# 3. Synthetic schema-2 lift-pair fixture (positive bidirectional + SHA-256 + guard_test check)
pair_lifts_rel = "data/fixtures/bd-006/lift-pair/lifts.toml"
pair_up_rel = "data/fixtures/bd-006/lift-pair/upstream/crates/synthetic-demo/src/math.rs"
pair_tgt_rel = "data/fixtures/bd-006/lift-pair/workspace/crates/fpline-synth-demo/src/math.rs"
argv = [
    "check-lifts",
    "--root", "data/fixtures/bd-006/lift-pair/workspace",
    "--lifts", pair_lifts_rel,
    "--upstream", "data/fixtures/bd-006/lift-pair/upstream",
    "--allow-lifts",
    "--json",
]
proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
ok = (
    proc.returncode == 0
    and parsed.get("verdict") == "PASS"
    and parsed.get("schema_version") == 2
    and parsed.get("lift_count") == 1
)
writer.emit(
    step="lifts.synthetic_pair_valid",
    inputs={
        "lifts_fixture": tl.blake3_file(fpath(pair_lifts_rel)),
        "target_file": tl.blake3_file(fpath(pair_tgt_rel)),
        "upstream_file": tl.blake3_file(fpath(pair_up_rel)),
    },
    expected={
        "t": "map",
        "v": {
            "lift_count": {"t": "int", "v": "1"},
            "schema_version": {"t": "int", "v": "2"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": f"fixture:{fixtures_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "lift_count": {"t": "int", "v": str(parsed.get("lift_count", -1))},
            "schema_version": {"t": "int", "v": str(parsed.get("schema_version", -1))},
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

# 4-7. Seeded check-names mismatch fixtures (log exact offending crate name + diagnostic code)
name_mutations = [
    (
        "mutation.names_synonym_survey_calib",
        "retired_synonym_crate",
        0,
        "data/fixtures/bd-006/ws-synonym-survey-calib",
        "data/fixtures/bd-006/ws-synonym-survey-calib/crates/fpline-survey-calib/Cargo.toml",
        "retired_synonym_crate",
        "fpline-survey-calib",
        ["retired_synonym_crate", "fpline-survey-calib", "fpline-harvest::calib"],
    ),
    (
        "mutation.names_not_a_crate_scored",
        "not_a_crate",
        1,
        "data/fixtures/bd-006/ws-not-a-crate-scored",
        "data/fixtures/bd-006/ws-not-a-crate-scored/crates/fpline-scored/Cargo.toml",
        "not_a_crate",
        "fpline-scored",
        ["not_a_crate", "fpline-scored"],
    ),
    (
        "mutation.names_undeclared_crate",
        "undeclared_crate",
        2,
        "data/fixtures/bd-006/ws-undeclared-crate",
        "data/fixtures/bd-006/ws-undeclared-crate/crates/fpline-mystery/Cargo.toml",
        "undeclared_crate",
        "fpline-mystery",
        ["undeclared_crate", "fpline-mystery"],
    ),
    (
        "mutation.names_planned_in_active",
        "active_name_planned_crate",
        3,
        "data/fixtures/bd-006/ws-planned-in-active",
        "data/fixtures/bd-006/ws-planned-in-active/crates/fpline-cryo/Cargo.toml",
        "active_name_planned_crate",
        "fpline-cryo",
        ["active_name_planned_crate", "fpline-cryo"],
    ),
]

for (
    step_name,
    fault_class,
    trial_idx,
    ws_rel,
    manifest_rel,
    diag_code,
    offending_name,
    required_tokens,
) in name_mutations:
    argv = [
        "check-names",
        "--root", ws_rel,
        "--budgets", "registries/budgets.toml",
        "--crosswalk", crosswalk_rel,
        "--no-contract-files",
        "--json",
    ]
    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    errors = parsed.get("errors", [])
    matched = [e for e in errors if all(tok in e for tok in required_tokens)]
    caught = proc.returncode != 0 and parsed.get("verdict") == "FAIL" and len(matched) >= 1
    writer.emit(
        step=step_name,
        inputs={
            "budgets": budgets_digest,
            "crosswalk": crosswalk_digest,
            "mutation_manifest": tl.blake3_file(fpath(manifest_rel)),
        },
        expected={
            "t": "map",
            "v": {
                "diagnostic_code": {"t": "str", "v": diag_code},
                "offending": {"t": "str", "v": offending_name},
                "outcome": {"t": "enum", "of": "mutation_outcome", "v": "caught"},
            },
            "src": "spec:BD-006",
        },
        observed={
            "t": "map",
            "v": {
                "diagnostic_code": {"t": "str", "v": diag_code if caught else "missed"},
                "offending": {"t": "str", "v": offending_name if caught else "none"},
                "outcome": {"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
            },
        },
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"{fault_class} missed (tokens={required_tokens}): {'; '.join(errors)[:350]}",
        refusal=None,
        fault={
            "class": fault_class,
            "library": fixtures_digest,
            "trial": trial_idx,
            "control": "xtask.check-names" if caught else "missed",
        },
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

# 8-12. Seeded check-lifts mismatch fixtures (log exact offending target row + diagnostic code)
lift_mutations = [
    (
        "mutation.lifts_mismatched_header",
        "mismatched_lift_header",
        4,
        "data/fixtures/bd-006/lift-mismatched-header",
        "data/fixtures/bd-006/lift-mismatched-header/lifts.toml",
        None,
        "data/fixtures/bd-006/lift-mismatched-header/crates/fpline-synth-demo/src/math.rs",
        "mismatched_lift_header",
        "crates/fpline-synth-demo/src/math.rs",
    ),
    (
        "mutation.lifts_orphan_row",
        "orphan_lift_row",
        5,
        "data/fixtures/bd-006/lift-orphan-row",
        "data/fixtures/bd-006/lift-orphan-row/lifts.toml",
        None,
        "data/fixtures/bd-006/lift-orphan-row/crates/fpline-synth-demo/src/math.rs",
        "orphan_lift_row",
        "crates/fpline-synth-demo/src/math.rs",
    ),
    (
        "mutation.lifts_missing_row",
        "missing_lift_row",
        6,
        "data/fixtures/bd-006/lift-missing-row",
        "data/fixtures/bd-006/lift-missing-row/lifts.toml",
        None,
        "data/fixtures/bd-006/lift-missing-row/crates/fpline-synth-demo/src/math.rs",
        "missing_lift_row",
        "crates/fpline-synth-demo/src/math.rs",
    ),
    (
        "mutation.lifts_bad_commit",
        "bad_commit",
        7,
        "data/fixtures/bd-006/lift-bad-commit",
        "data/fixtures/bd-006/lift-bad-commit/lifts.toml",
        None,
        "data/fixtures/bd-006/lift-bad-commit/crates/fpline-synth-demo/src/math.rs",
        "bad_commit",
        "crates/fpline-synth-demo/src/math.rs",
    ),
    (
        "mutation.lifts_sha256_drift",
        "sha256_drift",
        8,
        "data/fixtures/bd-006/lift-sha256-drift/workspace",
        "data/fixtures/bd-006/lift-sha256-drift/lifts.toml",
        "data/fixtures/bd-006/lift-sha256-drift/upstream",
        "data/fixtures/bd-006/lift-sha256-drift/upstream/crates/synthetic-demo/src/math.rs",
        "sha256_drift",
        "crates/fpline-synth-demo/src/math.rs",
    ),
]

for (
    step_name,
    fault_class,
    trial_idx,
    root_rel,
    lifts_rel,
    upstream_rel,
    mutated_file_rel,
    diag_code,
    offending_row,
) in lift_mutations:
    argv = [
        "check-lifts",
        "--root", root_rel,
        "--lifts", lifts_rel,
        "--allow-lifts",
        "--json",
    ]
    if upstream_rel is not None:
        argv.extend(["--upstream", upstream_rel])
    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    errors = parsed.get("errors", [])
    matched = [e for e in errors if diag_code in e and offending_row in e]
    caught = proc.returncode != 0 and parsed.get("verdict") == "FAIL" and len(matched) >= 1
    writer.emit(
        step=step_name,
        inputs={
            "lifts_fixture": tl.blake3_file(fpath(lifts_rel)),
            "mutation_file": tl.blake3_file(fpath(mutated_file_rel)),
        },
        expected={
            "t": "map",
            "v": {
                "diagnostic_code": {"t": "str", "v": diag_code},
                "offending": {"t": "str", "v": offending_row},
                "outcome": {"t": "enum", "of": "mutation_outcome", "v": "caught"},
            },
            "src": "spec:BD-006",
        },
        observed={
            "t": "map",
            "v": {
                "diagnostic_code": {"t": "str", "v": diag_code if caught else "missed"},
                "offending": {"t": "str", "v": offending_row if caught else "none"},
                "outcome": {"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
            },
        },
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"{fault_class} missed ({diag_code} / {offending_row}): {'; '.join(errors)[:350]}",
        refusal=None,
        fault={
            "class": fault_class,
            "library": fixtures_digest,
            "trial": trial_idx,
            "control": "xtask.check-lifts" if caught else "missed",
        },
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if receipt["verdict"] != "PASS":
    sys.exit(1)
PY
