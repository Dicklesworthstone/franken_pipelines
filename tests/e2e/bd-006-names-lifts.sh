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
LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd-006-names-lifts.ndjson}}"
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
import tempfile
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

crosswalk_rel = "data/golden/bd-006/crosswalk-42.1.toml"
crosswalk_digest = tl.blake3_file(fpath(crosswalk_rel))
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

# 0. Cross-check shared pure-Python BLAKE3 against `xtask check-budgets --hash`.
hash_proc, hash_exec, hash_dt = tl.run_binary(
    "xtask", XTASK_BIN, bin_digest, ["check-budgets", "--hash", crosswalk_rel], REPO_ROOT
)
xt_crosswalk_digest = hash_proc.stdout.strip()
hash_ok = hash_proc.returncode == 0 and crosswalk_digest == xt_crosswalk_digest
writer.emit(
    step="blake3.cross_check_xtask",
    inputs={"crosswalk": crosswalk_digest},
    expected={"t": "digest", "v": crosswalk_digest, "src": f"fixture:{fixtures_digest}"},
    observed=typed_digest_or_str(xt_crosswalk_digest),
    cmp_op="eq",
    verdict="PASS" if hash_ok else "FAIL",
    decision="accepted" if hash_ok else "refused",
    reason=None if hash_ok else f"BLAKE3 mismatch: py={crosswalk_digest} xtask={xt_crosswalk_digest!r}",
    refusal=None,
    fault=None,
    exec_rec=hash_exec,
    elapsed_ms=hash_dt,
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

# 13-22. Rework items 6.1-6.3 via real CLI invocations over isolated scratch fixtures:
#   - 6.1: D-32 manifest negatives (publish=true, bad prefix, undeclared binary) and --verbs negatives
#   - 6.2: guard_test comment/wrong-module rejection
#   - 6.3: Provenance origin/source/licence mismatches, missing-file orphan_lift_row, and [[analogue]]
with tempfile.TemporaryDirectory(prefix="fpline-bd006-e2e-") as tmpdir:
    def write_file(rel_under_tmp: str, content: str) -> str:
        abs_p = os.path.join(tmpdir, rel_under_tmp)
        os.makedirs(os.path.dirname(abs_p), exist_ok=True)
        with open(abs_p, "w", encoding="utf-8") as fh:
            fh.write(content)
        return abs_p

    # 6.1a: D-32 manifest negatives through `xtask check-names` CLI
    d32_cases = [
        (
            "mutation.names_d32_publish_not_false",
            "d32_publish_not_false",
            9,
            "ws-d32-pub",
            '[workspace]\nmembers = ["xtask"]\nresolver = "2"\n',
            '[package]\nname = "xtask"\nversion = "0.1.0"\nedition = "2024"\npublish = true\n',
            None,
            "d32_publish_not_false",
            "xtask/Cargo.toml",
        ),
        (
            "mutation.names_d32_bad_prefix",
            "d32_bad_prefix",
            10,
            "ws-d32-prefix",
            '[workspace]\nmembers = ["xtask", "crates/fmine-core"]\nresolver = "2"\n[workspace.package]\npublish = false\n',
            '[package]\nname = "xtask"\nversion = "0.1.0"\nedition = "2024"\npublish.workspace = true\n',
            (
                "crates/fmine-core/Cargo.toml",
                '[package]\nname = "fmine-core"\nversion = "0.1.0"\nedition = "2024"\npublish.workspace = true\n',
            ),
            "d32_bad_prefix",
            "fmine-core",
        ),
        (
            "mutation.names_d32_undeclared_binary",
            "d32_undeclared_binary",
            11,
            "ws-d32-bin",
            '[workspace]\nmembers = ["xtask"]\nresolver = "2"\n[workspace.package]\npublish = false\n',
            '[package]\nname = "xtask"\nversion = "0.1.0"\nedition = "2024"\npublish.workspace = true\n\n[[bin]]\nname = "fpline-rogue"\npath = "src/main.rs"\n',
            None,
            "d32_undeclared_binary",
            "fpline-rogue",
        ),
    ]
    for step_name, fault_class, trial_idx, ws_sub, root_toml, xtask_toml, extra, diag_code, offending in d32_cases:
        write_file(f"{ws_sub}/Cargo.toml", root_toml)
        xt_p = write_file(f"{ws_sub}/xtask/Cargo.toml", xtask_toml)
        write_file(f"{ws_sub}/xtask/src/main.rs", "fn main() {}\n")
        mut_p = xt_p
        if extra is not None:
            mut_p = write_file(f"{ws_sub}/{extra[0]}", extra[1])
        ws_dir = os.path.join(tmpdir, ws_sub)
        argv = [
            "check-names", "--root", ws_dir,
            "--budgets", "registries/budgets.toml",
            "--crosswalk", crosswalk_rel,
            "--no-contract-files", "--json",
        ]
        proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
        parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
        errors = parsed.get("errors", [])
        caught = (
            proc.returncode != 0
            and parsed.get("verdict") == "FAIL"
            and any(diag_code in e and offending in e for e in errors)
        )
        writer.emit(
            step=step_name,
            inputs={
                "budgets": budgets_digest,
                "crosswalk": crosswalk_digest,
                "mutation_manifest": tl.blake3_file(mut_p),
            },
            expected={
                "t": "map",
                "v": {
                    "diagnostic_code": {"t": "str", "v": diag_code},
                    "offending": {"t": "str", "v": offending},
                    "outcome": {"t": "enum", "of": "mutation_outcome", "v": "caught"},
                },
                "src": "spec:BD-006",
            },
            observed={
                "t": "map",
                "v": {
                    "diagnostic_code": {"t": "str", "v": diag_code if caught else "missed"},
                    "offending": {"t": "str", "v": offending if caught else "none"},
                    "outcome": {"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
                },
            },
            cmp_op="eq",
            verdict="PASS" if caught else "FAIL",
            decision="caught" if caught else "missed",
            reason=None if caught else f"{fault_class} missed: {'; '.join(errors)[:350]}",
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

    # 6.1b: `--verbs` negative through `xtask check-names` CLI
    bad_verbs_p = write_file(
        "verbs-bad.toml",
        '[[verb]]\nnoun = "ledger"\nenv_vars = ["FMINE_CAS_ROOT"]\nformat_magic = "FMNE"\ncrate = "fpline-survey-calib"\n',
    )
    argv = [
        "check-names", "--root", ".",
        "--budgets", "registries/budgets.toml",
        "--crosswalk", crosswalk_rel,
        "--verbs", bad_verbs_p, "--json",
    ]
    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    errors = parsed.get("errors", [])
    req_codes = ["forbidden_cli_noun", "d32_bad_env_var", "d32_bad_format_magic", "verb_non_canonical_crate"]
    caught = (
        proc.returncode != 0
        and parsed.get("verdict") == "FAIL"
        and all(any(code in e for e in errors) for code in req_codes)
    )
    writer.emit(
        step="mutation.names_verbs_d32_and_forbidden_noun",
        inputs={
            "budgets": budgets_digest,
            "crosswalk": crosswalk_digest,
            "verbs_fixture": tl.blake3_file(bad_verbs_p),
        },
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-006"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"verbs check missed ({req_codes}): {'; '.join(errors)[:350]}",
        refusal=None,
        fault={
            "class": "verbs_d32_and_forbidden_noun",
            "library": fixtures_digest,
            "trial": 12,
            "control": "xtask.check-names" if caught else "missed",
        },
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

    # 6.2 & 6.3: check-lifts CLI negatives (comment/wrong-mod guard_test, origin/source/licence mismatches, missing-file orphan)
    base_lifts = (
        'schema_version = 2\n\n[[lift]]\n'
        'source = "crates/synthetic-demo/src/math.rs"\n'
        'commit = "0123456789abcdef0123456789abcdef01234567"\n'
        'sha256_at_lift = "aaf211beb6d0844b634dbd1c64827088db81e09fd0efcec603a95a89f9dd192c"\n'
        'licence = "LicenseRef-Synthetic-Test-Only"\n'
        'target = "crates/fpline-synth-demo/src/math.rs"\n'
        'guard_test = "math::tests::synthetic_guard_identity"\n'
    )
    valid_hdr = (
        "//! Provenance: frankensim crates/synthetic-demo/src/math.rs @ "
        "0123456789abcdef0123456789abcdef01234567; licence LicenseRef-Synthetic-Test-Only; "
        "Changes: synthetic; Left out: none\n"
    )
    valid_guard_body = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn synthetic_guard_identity() {}\n}\n"

    extra_lift_negs = [
        (
            "mutation.lifts_guard_comment_and_wrong_mod",
            "missing_guard_test",
            13,
            "lifts-guard-fake",
            valid_hdr + "mod tests {\n    // #[test] fn synthetic_guard_identity() {}\n}\nmod wrong_tests {\n    #[test]\n    fn synthetic_guard_identity() {}\n}\n",
            "missing_guard_test",
            "synthetic_guard_identity",
        ),
        (
            "mutation.lifts_header_bad_origin",
            "mismatched_lift_origin",
            14,
            "lifts-bad-origin",
            valid_hdr.replace("frankensim ", "otherrepo ", 1) + valid_guard_body,
            "mismatched_lift_header",
            "origin",
        ),
        (
            "mutation.lifts_header_bad_source",
            "mismatched_lift_source",
            15,
            "lifts-bad-source",
            valid_hdr.replace("src/math.rs", "src/wrong.rs", 1) + valid_guard_body,
            "mismatched_lift_header",
            "source",
        ),
        (
            "mutation.lifts_header_bad_licence",
            "mismatched_lift_licence",
            16,
            "lifts-bad-licence",
            valid_hdr.replace("LicenseRef-Synthetic-Test-Only", "MIT", 1) + valid_guard_body,
            "mismatched_lift_header",
            "licence",
        ),
        (
            "mutation.lifts_orphan_missing_file",
            "orphan_lift_row_missing_file",
            17,
            "lifts-orphan-missing",
            None,
            "orphan_lift_row",
            "does not exist on disk",
        ),
    ]
    for step_name, fault_class, trial_idx, sub, rs_body, diag_code, detail_tok in extra_lift_negs:
        lifts_p = write_file(f"{sub}/lifts.toml", base_lifts)
        ws_dir = os.path.join(tmpdir, sub, "ws")
        os.makedirs(os.path.join(ws_dir, "crates", "fpline-synth-demo", "src"), exist_ok=True)
        in_map = {"lifts_fixture": tl.blake3_file(lifts_p)}
        if rs_body is not None:
            rs_p = write_file(f"{sub}/ws/crates/fpline-synth-demo/src/math.rs", rs_body)
            in_map["mutation_file"] = tl.blake3_file(rs_p)
        argv = ["check-lifts", "--root", ws_dir, "--lifts", lifts_p, "--allow-lifts", "--json"]
        proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
        parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
        errors = parsed.get("errors", [])
        caught = (
            proc.returncode != 0
            and parsed.get("verdict") == "FAIL"
            and any(diag_code in e and detail_tok in e for e in errors)
        )
        writer.emit(
            step=step_name,
            inputs=in_map,
            expected={
                "t": "map",
                "v": {
                    "diagnostic_code": {"t": "str", "v": diag_code},
                    "outcome": {"t": "enum", "of": "mutation_outcome", "v": "caught"},
                },
                "src": "spec:BD-006",
            },
            observed={
                "t": "map",
                "v": {
                    "diagnostic_code": {"t": "str", "v": diag_code if caught else "missed"},
                    "outcome": {"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
                },
            },
            cmp_op="eq",
            verdict="PASS" if caught else "FAIL",
            decision="caught" if caught else "missed",
            reason=None if caught else f"{fault_class} missed ({diag_code} / {detail_tok}): {'; '.join(errors)[:350]}",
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

    # 6.3b: [[analogue]] positive (M0 mode) and orphan negative via CLI
    an_ws = os.path.join(tmpdir, "analogue-ws")
    an_tgt = write_file("analogue-ws/crates/fpline-core/src/hash.rs", "// Original rider-free BLAKE3 wrapper.\n")
    an_ok_lifts = write_file(
        "lifts-analogue-ok.toml",
        'schema_version = 2\n\n[[analogue]]\ntarget = "crates/fpline-core/src/hash.rs"\n'
        'upstream = "crates/fs-blake3/src/lib.rs"\nnote = "Original crates.io blake3 wrapper"\n',
    )
    proc, exec_rec, dt = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest,
        ["check-lifts", "--root", an_ws, "--lifts", an_ok_lifts, "--json"],
        REPO_ROOT,
    )
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    ok = proc.returncode == 0 and parsed.get("verdict") == "PASS" and parsed.get("analogue_count") == 1
    writer.emit(
        step="lifts.analogue_valid",
        inputs={
            "analogue_target": tl.blake3_file(an_tgt),
            "lifts_fixture": tl.blake3_file(an_ok_lifts),
        },
        expected={
            "t": "map",
            "v": {
                "analogue_count": {"t": "int", "v": "1"},
                "verdict": {"t": "str", "v": "PASS"},
            },
            "src": "spec:BD-006",
        },
        observed={
            "t": "map",
            "v": {
                "analogue_count": {"t": "int", "v": str(parsed.get("analogue_count", -1))},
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

    an_bad_lifts = write_file(
        "lifts-analogue-orphan.toml",
        'schema_version = 2\n\n[[analogue]]\ntarget = "crates/fpline-core/src/missing_analogue.rs"\n'
        'upstream = "crates/fs-blake3/src/lib.rs"\nnote = "Missing target must fail"\n',
    )
    proc, exec_rec, dt = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest,
        ["check-lifts", "--root", an_ws, "--lifts", an_bad_lifts, "--json"],
        REPO_ROOT,
    )
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    errors = parsed.get("errors", [])
    caught = (
        proc.returncode != 0
        and parsed.get("verdict") == "FAIL"
        and any("orphan_analogue_row" in e for e in errors)
    )
    writer.emit(
        step="mutation.lifts_analogue_orphan",
        inputs={"lifts_fixture": tl.blake3_file(an_bad_lifts)},
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-006"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"orphan_analogue_row missed: {'; '.join(errors)[:350]}",
        refusal=None,
        fault={
            "class": "orphan_analogue_row",
            "library": fixtures_digest,
            "trial": 18,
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
