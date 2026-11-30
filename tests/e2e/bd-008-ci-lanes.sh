#!/usr/bin/env bash
# BD-008 end-to-end verification script (CI lanes L1-L4, ADRs, golden rulings,
# roster-first gate, BDF-010 receipts, seeded L3 failure propagation; FMT-TESTLOG-1).
#
# Usage:
#   tests/e2e/bd-008-ci-lanes.sh [LOG_OUT_PATH]
#
# Environment:
#   XTASK_BIN     Prebuilt xtask binary (passed by xtask/tests/e2e_bd_008.rs via
#                 CARGO_BIN_EXE_xtask). When set, this script never calls `cargo build`.
#   BIG_SCRATCH   Default parent directory for the emitted FMT-TESTLOG-1 NDJSON log.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
LOG_PATH="${1:-${FPLINE_TESTLOG_OUT:-$DEFAULT_LOG_DIR/bd-008-ci-lanes.ndjson}}"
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
  echo "bd-008-e2e: xtask binary not executable at $BIN" >&2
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
import shutil
import sys
import tempfile

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
XTASK_BIN = os.environ["FPLINE_E2E_XTASK_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]

REF_PREFIX = "FPLINE" + "-REF-"
GATE = "GATE-DET-01"
STAGE = "GATE-DET-01/M0/ci-lanes"

LANES = [
    ("L1", "x86_64-unknown-linux-gnu", "debug"),
    ("L2", "x86_64-unknown-linux-gnu", "release"),
    ("L3", "aarch64-apple-darwin", "debug"),
    ("L4", "aarch64-apple-darwin", "release"),
]


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


bin_digest = tl.blake3_file(XTASK_BIN)
lanes_digest = tl.blake3_file(fpath("docs/delivery/lanes.toml"))
wf_digest = tl.blake3_file(fpath(".github/workflows/ci.yml"))
roster_digest = tl.blake3_file(fpath("docs/delivery/roster.toml"))
lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
profiles_digest = tl.blake3_file(fpath("registries/build_profiles.toml"))
golden_mf_digest = tl.blake3_file(fpath("data/golden/bd-008/manifest.json"))
fixtures_mf_digest = tl.blake3_file(fpath("data/fixtures/bd-008/manifest.json"))
rulings_digest = tl.blake3_file(fpath("data/golden/bd-008/lead-rulings.md"))
git_label, commit_dig = tl.commit_digest(
    REPO_ROOT, [lanes_digest, wf_digest, lock_digest, golden_mf_digest]
)
cand_rev = git_label if len(git_label) >= 7 else "0000000"

writer = tl.TestlogWriter(
    bead="BD-008",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="bootstrap-xtask",
    start_inputs={
        "bin:xtask": bin_digest,
        "commit": commit_dig,
        "fixtures": fixtures_mf_digest,
        "golden_manifest": golden_mf_digest,
        "lanes": lanes_digest,
        "lead_rulings": rulings_digest,
        "registry": profiles_digest,
        "roster": roster_digest,
        "stack_lock": lock_digest,
        "workflow": wf_digest,
    },
    git_label=git_label,
)

base_inputs = {
    "bin:xtask": bin_digest,
    "lanes": lanes_digest,
    "roster": roster_digest,
    "stack_lock": lock_digest,
    "workflow": wf_digest,
}


def has_ref_leak(stdout: str, stderr: str) -> bool:
    return (REF_PREFIX in stdout) or (REF_PREFIX in stderr)


def run_step(
    *,
    step: str,
    argv: list[str],
    inputs: dict[str, str],
    expect_rc: int,
    expected_src: str,
    fault: dict | None = None,
    extra_check=None,
) -> tuple[bool, dict | None]:
    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
    leak = has_ref_leak(proc.stdout, proc.stderr)
    parsed = None
    out_s = proc.stdout.strip()
    if out_s.startswith("{"):
        try:
            parsed = json.loads(out_s)
        except json.JSONDecodeError:
            parsed = None
    rc_ok = proc.returncode == expect_rc
    extra_ok, extra_msg = (True, "")
    if extra_check is not None:
        extra_ok, extra_msg = extra_check(proc.stdout, proc.stderr, parsed)
    ok = rc_ok and (not leak) and extra_ok
    reason = None
    if not ok:
        parts = []
        if not rc_ok:
            parts.append(f"rc={proc.returncode} expected={expect_rc}")
        if leak:
            parts.append("leaked product refusal code in CI diagnostic")
        if not extra_ok:
            parts.append(extra_msg)
        reason = "; ".join(parts)
    if fault is not None:
        fault = dict(fault)
        if not ok:
            fault["control"] = "missed"
    writer.emit(
        step=step,
        inputs=inputs,
        expected={"src": expected_src, "rc": expect_rc, "no_product_refusal": True},
        observed={
            "rc": proc.returncode,
            "no_product_refusal": not leak,
            "verdict_json": parsed.get("verdict") if isinstance(parsed, dict) else None,
        },
        cmp_op="eq",
        verdict="PASS" if ok else "FAIL",
        decision="accepted" if expect_rc == 0 else "refused",
        reason=reason,
        refusal=None,
        fault=fault,
        exec_rec=exec_rec,
        elapsed_ms=dt,
        gate=GATE,
        stage=STAGE,
    )
    return ok, parsed


tmpdir = tempfile.mkdtemp(prefix="fpline-bd008-")
try:
    # 1. Live full verification: lanes, workflow, all 10 ADRs, golden rulings, roster.
    run_step(
        step="verify.live_all",
        argv=["check-ci", "--verify-all", "--json"],
        inputs={**base_inputs, "golden_manifest": golden_mf_digest, "lead_rulings": rulings_digest},
        expect_rc=0,
        expected_src="BD-008/live-verify-all",
        extra_check=lambda _o, _e, p: (isinstance(p, dict) and p.get("verdict") == "PASS", "verdict!=PASS"),
    )

    # 2. Pinned fixture suite verification (14 BLAKE3-pinned fixtures).
    run_step(
        step="verify.fixtures_suite",
        argv=["check-ci", "--verify-fixtures", "data/fixtures/bd-008", "--json"],
        inputs={**base_inputs, "fixtures_manifest": fixtures_mf_digest},
        expect_rc=0,
        expected_src="BD-008/fixtures-manifest",
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("pinned") == 14 and p.get("cases") == 14,
            f"unexpected fixture summary {p}",
        ),
    )

    # 3. Diff the 8 lead ADRs + naming ADR + ADR-RNG-01 against golden rulings.
    run_step(
        step="verify.adrs_against_golden",
        argv=["check-ci", "--check-adrs", "docs/adr", "--golden", "data/golden/bd-008", "--root", ".", "--json"],
        inputs={"bin:xtask": bin_digest, "golden_manifest": golden_mf_digest, "lead_rulings": rulings_digest},
        expect_rc=0,
        expected_src="BD-008/golden-lead-rulings",
        extra_check=lambda _o, _e, p: (isinstance(p, dict) and p.get("verdict") == "PASS", "adrs failed"),
    )

    # 4. Run all four tuples (L1-L4): repeatable BD-001 scaffold check + receipt emission & validation.
    green_dir = os.path.join(tmpdir, "green")
    os.makedirs(green_dir, exist_ok=True)
    checks_kv = os.path.join(tmpdir, "checks.kv")
    with open(checks_kv, "w", encoding="utf-8") as fh:
        fh.write("check-roster=PASS\ncheck-scaffold=PASS\ncheck-ci=PASS\n")

    lane_receipts: dict[str, dict] = {}
    for lid, tgt, mode in LANES:
        run_step(
            step=f"lane.{lid.lower()}.scaffold",
            argv=["check-scaffold", "--allow-populated-lock", "--target", tgt, "--json"],
            inputs={"bin:xtask": bin_digest, "stack_lock": lock_digest, "profiles": profiles_digest},
            expect_rc=0,
            expected_src=f"BD-008/repeatable-scaffold/{lid}",
        )
        out_file = os.path.join(green_dir, f"{lid}.json")
        ok, parsed = run_step(
            step=f"lane.{lid.lower()}.emit_receipt",
            argv=[
                "check-ci", "--emit-receipt", out_file,
                "--lane", lid, "--target", tgt, "--mode", mode,
                "--lanes", "docs/delivery/lanes.toml",
                "--roster", "docs/delivery/roster.toml",
                "--profiles", "registries/build_profiles.toml",
                "--stack-lock", "franken-stack.lock",
                "--plan", "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
                "--golden", "data/golden/bd-008",
                "--candidate-rev", cand_rev,
                "--runner-operator", "owner",
                "--runner-model-family", "gemini",
                "--build-scope", "uncovered",
                "--evidence-class", "local_synthetic",
                "--checks-file", checks_kv,
                "--verdict", "PASS",
                "--json",
            ],
            inputs={**base_inputs, "profiles": profiles_digest, "lead_rulings": rulings_digest},
            expect_rc=0,
            expected_src=f"BD-008/lane-receipt/{lid}",
            extra_check=lambda _o, _e, p, _lid=lid, _t=tgt, _m=mode: (
                isinstance(p, dict)
                and p.get("lane_id") == _lid
                and p.get("target") == _t
                and p.get("mode") == _m
                and p.get("toolchain") == "nightly-2026-08-31"
                and p.get("verdict") == "PASS",
                f"bad receipt for {_lid}: {p}",
            ),
        )
        if ok and isinstance(parsed, dict):
            lane_receipts[lid] = parsed

    # 5. Aggregate all four green receipts and assert identical Exact & BitwisePortable digests.
    agg_out = os.path.join(green_dir, "aggregate.json")
    run_step(
        step="aggregate.four_green",
        argv=[
            "check-ci", "--aggregate-receipts", green_dir,
            "--lanes", "docs/delivery/lanes.toml",
            "--out", agg_out, "--json",
        ],
        inputs=base_inputs,
        expect_rc=0,
        expected_src="BD-008/bdf-010-aggregate-4-lanes",
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict)
            and p.get("qualified") is True
            and p.get("verdict") == "PASS"
            and p.get("lanes_present") == ["L1", "L2", "L3", "L4"]
            and p.get("lanes_missing") == []
            and p.get("exact_digest") == lane_receipts.get("L1", {}).get("exact_digest")
            and p.get("bitwise_portable_digest") == lane_receipts.get("L1", {}).get("bitwise_portable_digest"),
            f"aggregate mismatch: {p}",
        ),
    )

    # 6. Metamorphic: re-run L1 at same revision & lock digest -> identical Exact & BitwisePortable digests.
    rerun_l1 = os.path.join(tmpdir, "rerun_L1.json")
    run_step(
        step="metamorphic.rerun_same_digests",
        argv=[
            "check-ci", "--emit-receipt", rerun_l1,
            "--lane", "L1", "--target", "x86_64-unknown-linux-gnu", "--mode", "debug",
            "--lanes", "docs/delivery/lanes.toml", "--roster", "docs/delivery/roster.toml",
            "--profiles", "registries/build_profiles.toml", "--stack-lock", "franken-stack.lock",
            "--plan", "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md", "--golden", "data/golden/bd-008",
            "--candidate-rev", cand_rev, "--runner-operator", "owner", "--runner-model-family", "gemini",
            "--build-scope", "uncovered", "--evidence-class", "local_synthetic",
            "--checks-file", checks_kv, "--verdict", "PASS", "--json",
        ],
        inputs=base_inputs,
        expect_rc=0,
        expected_src="BD-008/metamorphic-rerun-determinism",
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict)
            and p.get("exact_digest") == lane_receipts.get("L1", {}).get("exact_digest")
            and p.get("bitwise_portable_digest") == lane_receipts.get("L1", {}).get("bitwise_portable_digest"),
            "re-run digests drifted",
        ),
    )

    # 7. Metamorphic: reordered matrix preserves lane coverage and identity.
    reordered_dig = tl.blake3_file(fpath("data/fixtures/bd-008/lanes_reordered.toml"))
    run_step(
        step="metamorphic.matrix_reordered",
        argv=[
            "check-ci", "--check-matrix", "data/fixtures/bd-008/lanes_reordered.toml",
            "--workflow", ".github/workflows/ci.yml", "--json",
        ],
        inputs={"bin:xtask": bin_digest, "lanes_reordered": reordered_dig, "workflow": wf_digest},
        expect_rc=0,
        expected_src="BD-008/metamorphic-reorder",
    )

    # 8. Negative / mutation steps (all CI diagnostics, zero product refusal codes).
    # 8a. Seeded check failure on L3 must propagate to a FAIL aggregate.
    seeded_l3_dir = os.path.join(tmpdir, "seeded_l3")
    shutil.copytree(green_dir, seeded_l3_dir)
    for drop_name in ("aggregate.json",):
        dp = os.path.join(seeded_l3_dir, drop_name)
        if os.path.exists(dp):
            os.remove(dp)
    l3_fail_kv = os.path.join(tmpdir, "l3_fail.kv")
    with open(l3_fail_kv, "w", encoding="utf-8") as fh:
        fh.write("check-roster=PASS\ncheck-scaffold=PASS\ncheck-names=FAIL\n")
    run_step(
        step="mutation.seed_l3_emit",
        argv=[
            "check-ci", "--emit-receipt", os.path.join(seeded_l3_dir, "L3.json"),
            "--lane", "L3", "--target", "aarch64-apple-darwin", "--mode", "debug",
            "--lanes", "docs/delivery/lanes.toml", "--roster", "docs/delivery/roster.toml",
            "--profiles", "registries/build_profiles.toml", "--stack-lock", "franken-stack.lock",
            "--plan", "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md", "--golden", "data/golden/bd-008",
            "--candidate-rev", cand_rev, "--runner-operator", "owner", "--runner-model-family", "gemini",
            "--build-scope", "uncovered", "--evidence-class", "local_synthetic",
            "--checks-file", l3_fail_kv, "--verdict", "FAIL",
            "--diagnostic", "seeded_l3_check_failure", "--json",
        ],
        inputs=base_inputs,
        expect_rc=0,
        expected_src="BD-008/seeded-l3-fail-receipt",
        fault={"class": "seeded_lane_check_failure", "library": fixtures_mf_digest, "trial": 1, "control": "check-ci::emit-receipt"},
        extra_check=lambda _o, _e, p: (isinstance(p, dict) and p.get("verdict") == "FAIL", "L3 receipt must be FAIL"),
    )
    run_step(
        step="mutation.seed_l3_blocks_aggregate",
        argv=["check-ci", "--aggregate-receipts", seeded_l3_dir, "--lanes", "docs/delivery/lanes.toml", "--json"],
        inputs=base_inputs,
        expect_rc=1,
        expected_src="BD-008/seeded-l3-blocks-aggregate",
        fault={"class": "seeded_lane_check_failure", "library": fixtures_mf_digest, "trial": 2, "control": "check-ci::aggregate-receipts"},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("qualified") is False and p.get("verdict") == "FAIL"
            and any("ci_agg_lane_failed" in d for d in p.get("diagnostics", [])),
            f"seeded L3 failure did not block aggregate: {p}",
        ),
    )

    # 8b. Missing L4 (aarch64-apple-darwin release) disqualifies aggregate & matrix.
    missing_l4_dir = os.path.join(tmpdir, "missing_l4")
    shutil.copytree(green_dir, missing_l4_dir)
    for drop_name in ("aggregate.json", "L4.json"):
        dp = os.path.join(missing_l4_dir, drop_name)
        if os.path.exists(dp):
            os.remove(dp)
    run_step(
        step="mutation.missing_l4_aggregate",
        argv=["check-ci", "--aggregate-receipts", missing_l4_dir, "--lanes", "docs/delivery/lanes.toml", "--json"],
        inputs=base_inputs,
        expect_rc=1,
        expected_src="BD-008/missing-l4-aggregate",
        fault={"class": "missing_lane_receipt", "library": fixtures_mf_digest, "trial": 3, "control": "check-ci::aggregate-receipts"},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("qualified") is False and p.get("lanes_missing") == ["L4"],
            f"missing L4 not detected: {p}",
        ),
    )

    # 8c. Absent runner fails roster-first gate before compiling covered code.
    run_step(
        step="mutation.roster_absent_runner",
        argv=[
            "check-ci", "--check-runner", "--roster", "docs/delivery/roster.toml", "--workspace", ".",
            "--runner-operator", "unlisted-party", "--runner-model-family", "unknown-model",
            "--build-scope", "covered", "--require-listed", "--json",
        ],
        inputs={"bin:xtask": bin_digest, "roster": roster_digest},
        expect_rc=1,
        expected_src="BD-008/roster-first-absent-runner",
        fault={"class": "unadmitted_ci_runner", "library": fixtures_mf_digest, "trial": 4, "control": "check-ci::check-runner"},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("admitted") is False
            and "ci_runner_absent_from_roster" in (p.get("diagnostic") or ""),
            f"absent runner not blocked: {p}",
        ),
    )

    # 8d. Individual negative ADR, matrix, workflow, and receipt fixtures.
    neg_cases = [
        ("mutation.lanes_missing_l4", ["check-ci", "--check-matrix", "data/fixtures/bd-008/lanes_missing_l4.toml", "--json"], "data/fixtures/bd-008/lanes_missing_l4.toml", "missing_release_lane", 5),
        ("mutation.wf_no_cargo_deny_guard", ["check-ci", "--check-matrix", "docs/delivery/lanes.toml", "--workflow", "data/fixtures/bd-008/ci_missing_cargo_deny_guard.yml", "--json"], "data/fixtures/bd-008/ci_missing_cargo_deny_guard.yml", "missing_cargo_deny_guard", 6),
        ("mutation.wf_roster_after_test", ["check-ci", "--check-matrix", "docs/delivery/lanes.toml", "--workflow", "data/fixtures/bd-008/ci_roster_after_test.yml", "--json"], "data/fixtures/bd-008/ci_roster_after_test.yml", "late_roster_gate", 7),
        ("mutation.adr_lead_01_bad_rts", ["check-ci", "--check-adr-file", "ADR-LEAD-01", "data/fixtures/bd-008/adr_lead_01_bad_rts.md", "--json"], "data/fixtures/bd-008/adr_lead_01_bad_rts.md", "adr_contradicts_ruling", 8),
        ("mutation.adr_lead_04_bad_exit3", ["check-ci", "--check-adr-file", "ADR-LEAD-04", "data/fixtures/bd-008/adr_lead_04_bad_exit3.md", "--json"], "data/fixtures/bd-008/adr_lead_04_bad_exit3.md", "adr_contradicts_ruling", 9),
        ("mutation.adr_lead_05_dedicated", ["check-ci", "--check-adr-file", "ADR-LEAD-05", "data/fixtures/bd-008/adr_lead_05_bad_dedicated_code.md", "--json"], "data/fixtures/bd-008/adr_lead_05_bad_dedicated_code.md", "adr_contradicts_ruling", 10),
        ("mutation.adr_lead_03_no_prov", ["check-ci", "--check-adr-file", "ADR-LEAD-03", "data/fixtures/bd-008/adr_lead_03_missing_provenance.md", "--json"], "data/fixtures/bd-008/adr_lead_03_missing_provenance.md", "adr_missing_provenance", 11),
        ("mutation.adr_lead_08_no_l9_03", ["check-ci", "--check-adr-file", "ADR-LEAD-08", "data/fixtures/bd-008/adr_lead_08_missing_l9_03.md", "--json"], "data/fixtures/bd-008/adr_lead_08_missing_l9_03.md", "adr_missing_provenance", 12),
        ("mutation.adr_rng_01_no_trunc", ["check-ci", "--check-adr-file", "ADR-RNG-01", "data/fixtures/bd-008/adr_rng_01_missing_truncation.md", "--json"], "data/fixtures/bd-008/adr_rng_01_missing_truncation.md", "adr_missing_truncation", 13),
        ("mutation.receipt_no_toolchain", ["check-ci", "--validate-receipt", "data/fixtures/bd-008/receipt_missing_toolchain.json", "--json"], "data/fixtures/bd-008/receipt_missing_toolchain.json", "receipt_missing_toolchain", 14),
    ]
    for step_name, argv, fix_rel, fclass, trial in neg_cases:
        fix_dig = tl.blake3_file(fpath(fix_rel))
        run_step(
            step=step_name,
            argv=argv,
            inputs={"bin:xtask": bin_digest, "fixture": fix_dig, "fixtures_manifest": fixtures_mf_digest},
            expect_rc=1,
            expected_src=f"BD-008/{step_name}",
            fault={"class": fclass, "library": fixtures_mf_digest, "trial": trial, "control": "check-ci"},
            extra_check=lambda _o, _e, p: (isinstance(p, dict) and p.get("verdict") == "FAIL", "expected FAIL verdict"),
        )
finally:
    shutil.rmtree(tmpdir, ignore_errors=True)

summary = writer.finish_and_write(LOG_PATH)
print(json.dumps(summary, sort_keys=True, separators=(",", ":")))
sys.exit(0 if summary["verdict"] == "PASS" else 1)
PY
