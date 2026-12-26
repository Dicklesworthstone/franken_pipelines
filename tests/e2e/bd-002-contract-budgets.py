import json
import os
import shutil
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

golden_map_rel = "data/golden/bd-002/crate-map-42.3.md"
py_map_digest = tl.blake3_file(fpath(golden_map_rel))
bin_digest = tl.blake3_file(XTASK_BIN)
fixtures_digest = tl.blake3_file(fpath("data/golden/bd-002/digests.blake3"))
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
totals_digest = tl.blake3_file(fpath("data/golden/bd-002/totals-42.4.json"))
ws_cargo_digest = tl.blake3_file(fpath("Cargo.toml"))
git_label, commit_dig = tl.commit_digest(
    REPO_ROOT, [stack_lock_digest, budgets_digest, fixtures_digest]
)

# The root workspace and each standalone satellite have disjoint members.
# Derive expected names and contract paths from disk, independently of the
# active rows under test. Every satellite must own its manifest and lock.
with open(fpath("Cargo.toml"), "rb") as fh:
    ws_member_dirs = tomllib.load(fh).get("workspace", {}).get("members", [])
workspace_contracts: dict[str, str] = {}
satellite_inputs: dict[str, str] = {}
for mdir in ws_member_dirs:
    with open(fpath(os.path.join(mdir, "Cargo.toml")), "rb") as fh:
        name = tomllib.load(fh)["package"]["name"]
        if name in workspace_contracts or mdir.startswith("satellites/"):
            raise ValueError(f"duplicate or misplaced workspace package: {name}")
        workspace_contracts[name] = os.path.join(mdir, "CONTRACT.md")
if os.path.isdir(fpath("satellites")):
    for sub in sorted(os.listdir(fpath("satellites"))):
        mdir = os.path.join("satellites", sub)
        manifest = fpath(os.path.join(mdir, "Cargo.toml"))
        if not os.path.isfile(manifest):
            continue
        with open(manifest, "rb") as fh:
            package = tomllib.load(fh)
        name = package["package"]["name"]
        if name != sub or name in workspace_contracts or "workspace" not in package:
            raise ValueError(f"duplicate or misplaced satellite: {name}")
        workspace_contracts[name] = os.path.join(mdir, "CONTRACT.md")
        satellite_inputs[f"manifest:{name}"] = tl.blake3_file(manifest)
        satellite_inputs[f"lock:{name}"] = tl.blake3_file(fpath(os.path.join(mdir, "Cargo.lock")))
exp_ws_members = sorted(workspace_contracts)

with open(fpath("registries/budgets.toml"), "rb") as fh:
    live_budget_rows = tomllib.load(fh).get("crate", [])
live_active_rows = [r for r in live_budget_rows if r.get("status") == "active"]
live_planned_rows = [r for r in live_budget_rows if r.get("status") == "planned"]

writer = tl.TestlogWriter(
    bead="BD-002",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="bootstrap-xtask",
    start_inputs={
        "bin:xtask": bin_digest,
        "commit": commit_dig,
        "fixtures": fixtures_digest,
        "mutation_library": fixtures_digest,
        "registry": budgets_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

# 0a. Cross-check shared pure-Python BLAKE3 against `xtask check-budgets --hash`.
hash_proc, hash_exec, hash_dt = tl.run_binary(
    "xtask", XTASK_BIN, bin_digest, ["check-budgets", "--hash", golden_map_rel], REPO_ROOT
)
xt_map_digest = hash_proc.stdout.strip()
hash_ok = hash_proc.returncode == 0 and py_map_digest == xt_map_digest
writer.emit(
    step="blake3.cross_check_xtask",
    inputs={"golden_map": py_map_digest},
    expected={"t": "digest", "v": py_map_digest, "src": f"fixture:{fixtures_digest}"},
    observed={"t": "digest", "v": xt_map_digest} if tl.BLAKE3_RE.match(xt_map_digest) else {"t": "str", "v": xt_map_digest or "missing"},
    cmp_op="eq",
    verdict="PASS" if hash_ok else "FAIL",
    decision="accepted" if hash_ok else "refused",
    reason=None if hash_ok else f"BLAKE3 mismatch: py={py_map_digest} xtask={xt_map_digest!r}",
    refusal=None,
    fault=None,
    exec_rec=hash_exec,
    elapsed_ms=hash_dt,
)

# 0. Parse and compare EVERY pin in data/golden/bd-002/digests.blake3 (all 8 files).
digests_rel = "data/golden/bd-002/digests.blake3"
pin_entries: list[tuple[str, str]] = []
pin_mismatches: list[str] = []
with open(fpath(digests_rel), "r", encoding="utf-8") as fh:
    for line_no, raw in enumerate(fh, 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split(None, 1)
        if len(parts) != 2:
            pin_mismatches.append(f"line {line_no}: malformed `{line}`")
            continue
        exp_dig, rel_p = parts[0], parts[1].strip()
        pin_entries.append((exp_dig, rel_p))
        obs_dig = tl.blake3_file(fpath(rel_p))
        if obs_dig != exp_dig:
            pin_mismatches.append(f"{rel_p}: expected {exp_dig}, observed {obs_dig}")

pins_ok = len(pin_entries) == 8 and not pin_mismatches
writer.emit(
    step="digests.verify_all_8_pins",
    inputs={
        "digests_manifest": fixtures_digest,
        **{f"pin:{rel_p}": tl.blake3_file(fpath(rel_p)) for _, rel_p in pin_entries},
    },
    expected={
        "t": "map",
        "v": {
            "mismatches": {"t": "int", "v": "0"},
            "pins_verified": {"t": "int", "v": "8"},
        },
        "src": f"fixture:{fixtures_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "mismatches": {"t": "int", "v": str(len(pin_mismatches))},
            "pins_verified": {"t": "int", "v": str(len(pin_entries))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if pins_ok else "FAIL",
    decision="accepted" if pins_ok else "refused",
    reason=None if pins_ok else "; ".join(pin_mismatches)[:500],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=0.1,
)

# 1. Reconcile the live registry and its approved amendments against the pinned planning totals.
amend_rel = "docs/adr/BUDGET-AMEND-001.md"
amend_digest = tl.blake3_file(fpath(amend_rel))
# Every amendment the live registry names. Each scratch workspace below carries all of them, so a case can fail
# only for its own reason.
with open(fpath("registries/budgets.toml"), "rb") as fh:
    amend_rels = sorted(f"docs/adr/{row['budget_amend']}.md" for row in tomllib.load(fh)["crate"] if "budget_amend" in row)
# In §42.3 order. BUDGET-AMEND-002 to 006 are the owner's raises of 2026-12-26 (BD-008).
expected_amendments = [
    {"crate": "fpline-registry", "adr": "BUDGET-AMEND-002", "canonical_kloc": 6, "governing_kloc": 8},
    {"crate": "fpline-ratebase", "adr": "BUDGET-AMEND-003", "canonical_kloc": 8, "governing_kloc": 12},
    {"crate": "fpline-harvest", "adr": "BUDGET-AMEND-004", "canonical_kloc": 16, "governing_kloc": 24},
    {"crate": "fpline-service", "adr": "BUDGET-AMEND-005", "canonical_kloc": 12, "governing_kloc": 110},
    {"crate": "fpline-coupon", "adr": "BUDGET-AMEND-006", "canonical_kloc": 10, "governing_kloc": 15},
    {"crate": "xtask", "adr": "BUDGET-AMEND-001", "canonical_kloc": 8, "governing_kloc": 32},
]
argv = [
    "check-budgets",
    "--budgets", "registries/budgets.toml",
    "--golden-map", "data/golden/bd-002/crate-map-42.3.md",
    "--golden-totals", "data/golden/bd-002/totals-42.4.json",
    "--digests", "data/golden/bd-002/digests.blake3",
    "--repo-root", ".",
    "--json",
]
proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
obs_active = parsed.get("active", -1)
obs_planned = parsed.get("planned", -1)
obs_active_crates = sorted(parsed.get("active_crates", []))
ok = (
    proc.returncode == 0
    and parsed.get("verdict") == "PASS"
    and parsed.get("crates") == 75
    and obs_active + obs_planned == 75
    and obs_active == len(exp_ws_members)
    and obs_active_crates == exp_ws_members
    and parsed.get("total_kloc_target") == 653.0
    and parsed.get("m0_crates") == 31
    and parsed.get("m0_kloc_target") == 290.0
    and parsed.get("cx_crates") == 8
    and parsed.get("cx_kloc_target") == 75.0
    and parsed.get("amendments") == expected_amendments
)
active_contract_inputs = {
    f"contract:{r['crate']}": tl.blake3_file(fpath(r["contract"]))
    for r in live_active_rows
    if r.get("contract") and os.path.isfile(fpath(r["contract"]))
}
writer.emit(
    step="budgets.load_and_reconcile",
    inputs={
        "budget_amendment": amend_digest,
        **{f"budget_amendment:{os.path.basename(rel)[:-3]}": tl.blake3_file(fpath(rel))
           for rel in amend_rels if rel != amend_rel},
        "budgets": budgets_digest,
        "golden_map": py_map_digest,
        "golden_totals": totals_digest,
        "workspace_cargo": ws_cargo_digest,
        **satellite_inputs,
        **active_contract_inputs,
    },
    expected={
        "t": "map",
        "v": {
            "active_crates": {"t": "str", "v": ",".join(exp_ws_members)},
            "active_plus_planned": {"t": "int", "v": "75"},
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
            "active_crates": {"t": "str", "v": ",".join(obs_active_crates)},
            "active_plus_planned": {"t": "int", "v": str(obs_active + obs_planned if obs_active >= 0 and obs_planned >= 0 else -1)},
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
    reason=None if ok else tl.command_failure(proc),
    refusal=None,
    fault=None,
    exec_rec=exec_rec,
    elapsed_ms=dt,
)

# 2-4. Validate template (headings-only), filled fixture (--filled), and every active crate's CONTRACT.md (--filled)
contract_checks = [
    ("contract.validate_template", "docs/templates/CONTRACT.md", False, True),
    ("contract.validate_filled_fixture", "data/fixtures/bd-002/contract-filled.md", True, True),
]
for row in sorted(live_active_rows, key=lambda r: r["crate"]):
    cname = row["crate"].replace("-", "_")
    expected_path = workspace_contracts.get(row["crate"])
    cpath = expected_path or "Cargo.toml"
    contract_checks.append((f"contract.validate_workspace_member_{cname}", cpath, True,
                            expected_path is not None and row.get("contract") == expected_path))

for step_name, rel_path, use_filled, expected_source in contract_checks:
    argv = ["check-contract", "--filled", "--json", rel_path] if use_filled else ["check-contract", "--json", rel_path]
    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    sec_count = parsed.get("files", [{}])[0].get("sections", 0)
    ok = expected_source and proc.returncode == 0 and parsed.get("verdict") == "PASS" and sec_count == 10
    writer.emit(
        step=step_name,
        inputs={"contract": tl.blake3_file(fpath(rel_path))} if os.path.isfile(fpath(rel_path)) else {},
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
        reason=None if ok else ("active contract path is not the workspace member contract" if not expected_source
                                else tl.command_failure(proc)),
        refusal=None,
        fault=None,
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

# 4b. No-argument check-contract passes on the clean repo (template headings + every active crate's CONTRACT.md filled)
exp_default_files = 1 + len(live_active_rows)
proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, ["check-contract", "--json"], REPO_ROOT)
parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
file_count = len(parsed.get("files", []))
ok = proc.returncode == 0 and parsed.get("verdict") == "PASS" and file_count == exp_default_files
writer.emit(
    step="contract.validate_default_no_args",
    inputs={
        "budgets": budgets_digest,
        "template": tl.blake3_file(fpath("docs/templates/CONTRACT.md")),
        **active_contract_inputs,
    },
    expected={"t": "str", "v": f"PASS:{exp_default_files}", "src": "spec:BD-002"},
    observed={"t": "str", "v": f"{parsed.get('verdict', 'ERR')}:{file_count}"},
    cmp_op="eq",
    verdict="PASS" if ok else "FAIL",
    decision="accepted" if ok else "refused",
    reason=None if ok else tl.command_failure(proc),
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

# 5b. Negative mutation: unfilled template must fail --filled while placeholders remain
proc, exec_rec, dt = tl.run_binary(
    "xtask", XTASK_BIN, bin_digest, ["check-contract", "--filled", "--json", "docs/templates/CONTRACT.md"], REPO_ROOT
)
parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
err_blob = " ".join(parsed.get("files", [{}])[0].get("errors", []))
caught = proc.returncode != 0 and parsed.get("verdict") == "FAIL" and "<crate-name>" in err_blob
writer.emit(
    step="mutation.contract_template_filled_rejected",
    inputs={"template": tl.blake3_file(fpath("docs/templates/CONTRACT.md"))},
    expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-002"},
    observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
    cmp_op="eq",
    verdict="PASS" if caught else "FAIL",
    decision="caught" if caught else "missed",
    reason=None if caught else f"template --filled passed with placeholders: {proc.stdout.strip()[:400]}",
    refusal=None,
    fault={
        "class": "contract_unfilled_placeholder",
        "library": fixtures_digest,
        "trial": 1,
        "control": "xtask.check-contract" if caught else "missed",
    },
    exec_rec=exec_rec,
    elapsed_ms=dt,
)

# 5c-5e. Negative mutations using isolated scratch files:
#   5c: no-arg `xtask check-contract --json` fails closed when registries/budgets.toml is malformed
#   5d: tampered pin in digests.blake3 fails `xtask check-budgets`
#   5e: budgets.toml without `[targets]` fails `xtask check-budgets`
with tempfile.TemporaryDirectory(prefix="fpline-bd002-e2e-") as tmpdir:
    os.makedirs(os.path.join(tmpdir, "docs", "templates"), exist_ok=True)
    os.makedirs(os.path.join(tmpdir, "registries"), exist_ok=True)
    shutil.copyfile(
        fpath("docs/templates/CONTRACT.md"),
        os.path.join(tmpdir, "docs", "templates", "CONTRACT.md"),
    )
    bad_budgets_path = os.path.join(tmpdir, "registries", "budgets.toml")
    with open(bad_budgets_path, "w", encoding="utf-8") as fh:
        fh.write('schema = 1\n[[crate]]\ncrate = "fpline-core"\n')
    bad_budgets_dig = tl.blake3_file(bad_budgets_path)
    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, ["check-contract", "--json"], tmpdir)
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    caught = proc.returncode != 0 and parsed.get("verdict") == "FAIL"
    writer.emit(
        step="mutation.contract_no_args_bad_budgets",
        inputs={"bad_budgets": bad_budgets_dig},
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-002"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"no-arg check-contract swallowed bad budgets.toml: {proc.stdout.strip()[:400]}",
        refusal=None,
        fault={
            "class": "contract_no_args_bad_budgets",
            "library": fixtures_digest,
            "trial": 2,
            "control": "xtask.check-contract" if caught else "missed",
        },
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

    with open(fpath("data/golden/bd-002/digests.blake3"), "r", encoding="utf-8") as fh:
        dig_text = fh.read()
    tampered_dig_path = os.path.join(tmpdir, "digests-tampered.blake3")
    with open(tampered_dig_path, "w", encoding="utf-8") as fh:
        fh.write(dig_text.replace("155a76af", "00000000", 1))
    tampered_dig_hash = tl.blake3_file(tampered_dig_path)
    proc, exec_rec, dt = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest,
        [
            "check-budgets",
            "--budgets", "registries/budgets.toml",
            "--golden-map", "data/golden/bd-002/crate-map-42.3.md",
            "--golden-totals", "data/golden/bd-002/totals-42.4.json",
            "--digests", tampered_dig_path,
            "--repo-root", ".",
            "--json",
        ],
        REPO_ROOT,
    )
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    err_blob = " ".join(parsed.get("errors", []))
    caught = proc.returncode != 0 and parsed.get("verdict") == "FAIL" and "budgets-76th-crate.toml" in err_blob
    writer.emit(
        step="mutation.digests_pin_tampered",
        inputs={"tampered_digests": tampered_dig_hash},
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-002"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"tampered digests.blake3 pin missed: {err_blob[:350]}",
        refusal=None,
        fault={
            "class": "digests_pin_tampered",
            "library": fixtures_digest,
            "trial": 3,
            "control": "xtask.check-budgets" if caught else "missed",
        },
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

    with open(fpath("registries/budgets.toml"), "r", encoding="utf-8") as fh:
        bud_lines = fh.readlines()
    stripped_lines: list[str] = []
    skip_targets = False
    for ln in bud_lines:
        st = ln.strip()
        if st == "[targets]":
            skip_targets = True
            continue
        if skip_targets and st.startswith("["):
            skip_targets = False
        if not skip_targets:
            stripped_lines.append(ln)
    no_targets_path = os.path.join(tmpdir, "budgets-no-targets.toml")
    with open(no_targets_path, "w", encoding="utf-8") as fh:
        fh.writelines(stripped_lines)
    no_targets_dig = tl.blake3_file(no_targets_path)
    proc, exec_rec, dt = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest,
        [
            "check-budgets",
            "--budgets", no_targets_path,
            "--golden-map", "data/golden/bd-002/crate-map-42.3.md",
            "--golden-totals", "data/golden/bd-002/totals-42.4.json",
            "--digests", "data/golden/bd-002/digests.blake3",
            "--repo-root", ".",
            "--json",
        ],
        REPO_ROOT,
    )
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    err_blob = " ".join(parsed.get("errors", []))
    caught = proc.returncode != 0 and parsed.get("verdict") == "FAIL" and "[targets]" in err_blob
    writer.emit(
        step="mutation.budgets_missing_targets",
        inputs={"no_targets_budgets": no_targets_dig},
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-002"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"missing [targets] table missed: {err_blob[:350]}",
        refusal=None,
        fault={
            "class": "budgets_missing_targets",
            "library": fixtures_digest,
            "trial": 4,
            "control": "xtask.check-budgets" if caught else "missed",
        },
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

    # 5f-5h. Three CLI negative mutations for the active-set invariant (msg 40294 item 1):
    #   5f: active + planned != 75
    #   5g: active set differs from the union of workspace members
    #   5h: active crate lacks a filled ten-section CONTRACT.md (L-5)
    with open(fpath("registries/budgets.toml"), "r", encoding="utf-8") as fh:
        raw_budgets_text = fh.read()
    with open(fpath("xtask/CONTRACT.md"), "r", encoding="utf-8") as fh:
        xtask_contract_text = fh.read()
    with open(fpath("data/fixtures/bd-002/contract-omitted-known-gaps.md"), "r", encoding="utf-8") as fh:
        nine_sec_contract_text = fh.read()

    def build_scratch_ws(sub: str, members: list[tuple[str, str, str | None]]) -> str:
        ws_dir = os.path.join(tmpdir, sub)
        os.makedirs(ws_dir, exist_ok=True)
        os.makedirs(os.path.join(ws_dir, os.path.dirname(amend_rel)), exist_ok=True)
        for rel in amend_rels:
            shutil.copyfile(fpath(rel), os.path.join(ws_dir, rel))
        mem_toml = ", ".join(f'"{rel}"' for rel, _, _ in members if not rel.startswith("satellites/"))
        with open(os.path.join(ws_dir, "Cargo.toml"), "w", encoding="utf-8") as fh:
            fh.write(f'[workspace]\nresolver = "3"\nmembers = [{mem_toml}]\n')
        lock = ["version = 4\n"]
        for rel, pkg, contract_body in members:
            mdir = os.path.join(ws_dir, rel)
            satellite = rel.startswith("satellites/")
            os.makedirs(os.path.join(mdir, "src"), exist_ok=True)
            with open(os.path.join(mdir, "Cargo.toml"), "w", encoding="utf-8") as fh:
                fh.write(f'[package]\nname = "{pkg}"\nversion = "0.0.1"\nedition = "2024"\npublish = false\n')
                if satellite:
                    fh.write('\n[workspace]\nresolver = "3"\n')
            with open(os.path.join(mdir, "src", "lib.rs"), "w", encoding="utf-8") as fh:
                fh.write("//! BD-002 workspace fixture.\n")
            entry = f'\n[[package]]\nname = "{pkg}"\nversion = "0.0.1"\n'
            if satellite:
                with open(os.path.join(mdir, "Cargo.lock"), "w", encoding="utf-8") as fh:
                    fh.write("version = 4\n" + entry)
            else:
                lock.append(entry)
            if contract_body is not None:
                with open(os.path.join(mdir, "CONTRACT.md"), "w", encoding="utf-8") as fh:
                    fh.write(contract_body)
        with open(os.path.join(ws_dir, "Cargo.lock"), "w", encoding="utf-8") as fh:
            fh.writelines(lock)
        return ws_dir

    # Pick a guaranteed planned crate from live_budget_rows so tests stay valid as M0..M6 activate crates.
    target_planned = next(r["crate"] for r in live_planned_rows if r["layer"] != "satellite")
    live_member_specs: list[tuple[str, str, str | None]] = []
    for row in live_active_rows:
        cpath = row.get("contract", f"crates/{row['crate']}/CONTRACT.md")
        rel_dir = os.path.dirname(cpath) or row["crate"]
        body = xtask_contract_text
        if os.path.isfile(fpath(cpath)):
            with open(fpath(cpath), encoding="utf-8") as fh:
                body = fh.read()
        live_member_specs.append((rel_dir, row["crate"], body))

    # 5f: active + planned == 74 != 75 (drop target_planned's [[crate]] block)
    blocks = raw_budgets_text.split("\n[[crate]]\n")
    kept_blocks = [blocks[0]] + [b for b in blocks[1:] if f'crate = "{target_planned}"' not in b]
    sum74_path = os.path.join(tmpdir, "budgets-sum74.toml")
    with open(sum74_path, "w", encoding="utf-8") as fh:
        fh.write("\n[[crate]]\n".join(kept_blocks))
    ws_sum74 = build_scratch_ws("ws-sum74", live_member_specs)
    proc, exec_rec, dt = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest,
        [
            "check-budgets",
            "--budgets", sum74_path,
            "--golden-map", "data/golden/bd-002/crate-map-42.3.md",
            "--golden-totals", "data/golden/bd-002/totals-42.4.json",
            "--repo-root", ws_sum74,
            "--no-pin-check",
            "--json",
        ],
        REPO_ROOT,
    )
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    err_blob = " ".join(parsed.get("errors", []))
    caught = proc.returncode != 0 and parsed.get("verdict") == "FAIL" and "expected 75" in err_blob
    writer.emit(
        step="mutation.active_set_sum_not_75",
        inputs={"sum74_budgets": tl.blake3_file(sum74_path)},
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-002"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"active+planned!=75 missed: {err_blob[:350]}",
        refusal=None,
        fault={
            "class": "active_set_sum_not_75",
            "library": fixtures_digest,
            "trial": 5,
            "control": "xtask.check-budgets" if caught else "missed",
        },
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

    # 5g: workspace member in Cargo.toml absent from budgets.toml active set
    ws_extra_mem = build_scratch_ws(
        "ws-extra-member",
        live_member_specs + [(f"crates/{target_planned}", target_planned, xtask_contract_text)],
    )
    proc, exec_rec, dt = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest,
        [
            "check-budgets",
            "--budgets", "registries/budgets.toml",
            "--golden-map", "data/golden/bd-002/crate-map-42.3.md",
            "--golden-totals", "data/golden/bd-002/totals-42.4.json",
            "--repo-root", ws_extra_mem,
            "--no-pin-check",
            "--json",
        ],
        REPO_ROOT,
    )
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    err_blob = " ".join(parsed.get("errors", []))
    caught = (
        proc.returncode != 0
        and parsed.get("verdict") == "FAIL"
        and target_planned in err_blob
        and 'status = "active"' in err_blob
    )
    writer.emit(
        step="mutation.active_set_workspace_member_mismatch",
        inputs={
            "budgets": budgets_digest,
            "ws_cargo": tl.blake3_file(os.path.join(ws_extra_mem, "Cargo.toml")),
        },
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-002"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"workspace member mismatch missed: {err_blob[:350]}",
        refusal=None,
        fault={
            "class": "active_set_workspace_member_mismatch",
            "library": fixtures_digest,
            "trial": 6,
            "control": "xtask.check-budgets" if caught else "missed",
        },
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

    # 5h: active crate in both Cargo.toml and budgets.toml lacks ten-section CONTRACT.md (L-5)
    flipped_blocks = [blocks[0]]
    for b in blocks[1:]:
        if f'crate = "{target_planned}"' in b:
            b = b.replace(
                'status = "planned"',
                f'status = "active"\ncontract = "crates/{target_planned}/CONTRACT.md"',
                1,
            )
        flipped_blocks.append(b)
    bad_l5_budgets = os.path.join(tmpdir, "budgets-bad-l5.toml")
    with open(bad_l5_budgets, "w", encoding="utf-8") as fh:
        fh.write("\n[[crate]]\n".join(flipped_blocks))
    ws_bad_l5 = build_scratch_ws(
        "ws-bad-l5",
        live_member_specs + [(f"crates/{target_planned}", target_planned, nine_sec_contract_text)],
    )
    proc, exec_rec, dt = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest,
        [
            "check-budgets",
            "--budgets", bad_l5_budgets,
            "--golden-map", "data/golden/bd-002/crate-map-42.3.md",
            "--golden-totals", "data/golden/bd-002/totals-42.4.json",
            "--repo-root", ws_bad_l5,
            "--no-pin-check",
            "--json",
        ],
        REPO_ROOT,
    )
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    err_blob = " ".join(parsed.get("errors", []))
    caught = (
        proc.returncode != 0
        and parsed.get("verdict") == "FAIL"
        and target_planned in err_blob
        and "known gaps" in err_blob
    )
    writer.emit(
        step="mutation.active_set_incomplete_contract",
        inputs={
            "bad_l5_budgets": tl.blake3_file(bad_l5_budgets),
            "bad_contract": tl.blake3_file(os.path.join(ws_bad_l5, "crates", target_planned, "CONTRACT.md")),
        },
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-002"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"incomplete active CONTRACT.md missed: {err_blob[:350]}",
        refusal=None,
        fault={
            "class": "active_set_incomplete_contract",
            "library": fixtures_digest,
            "trial": 7,
            "control": "xtask.check-budgets" if caught else "missed",
        },
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

# 6-9. Negative mutations on budgets.toml
budget_mutations = [
    (
        "mutation.budgets_76th_crate",
        "budgets_undeclared_76th_crate",
        8,
        "data/fixtures/bd-002/budgets-76th-crate.toml",
        ["fpline-wording", "BUDGET-AMEND"],
    ),
    (
        "mutation.budgets_swapped_milestone",
        "budgets_swapped_milestone",
        9,
        "data/fixtures/bd-002/budgets-swapped-milestone.toml",
        ["fpline-core", "fpline-crs", "first_ship"],
    ),
    (
        "mutation.budgets_equal_opposite_kloc",
        "budgets_equal_opposite_kloc",
        10,
        "data/fixtures/bd-002/budgets-equal-opposite-kloc.toml",
        ["fpline-core", "fpline-formats", "kloc_target"],
    ),
    (
        "mutation.budgets_dropped_dep_clause",
        "budgets_dropped_dep_clause",
        11,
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

def amendment_receipt(stdout: str) -> dict:
    try:
        receipt = json.loads(stdout)
    except json.JSONDecodeError:
        return {}
    return receipt if isinstance(receipt, dict) else {}


# Exercise amendment reconciliation independently of the live active-contract check above.
proc, exec_rec, dt = tl.run_binary(
    "xtask", XTASK_BIN, bin_digest, ["check-budgets", "--no-contract-files", "--json"], REPO_ROOT,
)
parsed = amendment_receipt(proc.stdout)
expected = {"amendments": expected_amendments, "total_kloc_target": 653, "m0_kloc_target": 290}
observed = {key: parsed.get(key) for key in expected}
ok = proc.returncode == 0 and parsed.get("verdict") == "PASS" and observed == expected
writer.emit(
    step="budgets.approved_canonical_amendment",
    inputs={"budgets": budgets_digest, "adr": amend_digest, "golden_map": py_map_digest, "golden_totals": totals_digest},
    expected={**tl.capture_typed_value(expected), "src": "spec:BD-002"},
    observed=tl.capture_typed_value(observed),
    cmp_op="eq", verdict="PASS" if ok else "FAIL", decision="accepted" if ok else "refused",
    reason=None if ok else f"approved amendment reconciliation failed: {parsed.get('errors', [])}",
    refusal=None, fault=None, exec_rec=exec_rec, elapsed_ms=dt,
)

with tempfile.TemporaryDirectory(prefix="fpline-bd002-amend-") as tmpdir:
    with open(fpath(amend_rel), encoding="utf-8") as fh:
        adr_text = fh.read()

    def replace_once(text: str, before: str, after: str) -> str:
        assert text.count(before) == 1, f"expected one mutation anchor {before!r}"
        return text.replace(before, after, 1)

    xtask_layer = '[[crate]]\ncrate = "xtask"\nlayer = "T"'
    cases = [
        ("missing_reference", replace_once(raw_budgets_text, 'budget_amend = "BUDGET-AMEND-001"\n', ""), adr_text,
         "kloc_target", "valid `budget_amend` reference"),
        ("missing_file", raw_budgets_text, None, "kloc_target", "failed to resolve"),
        ("proposed_status", raw_budgets_text, replace_once(adr_text, "**Status:** `approved`", "**Status:** `proposed`"),
         "kloc_target", "must have Status `approved`"),
        ("wrong_crate", raw_budgets_text, replace_once(adr_text, "**Crate:** `xtask`", "**Crate:** `fpline-core`"),
         "kloc_target", "Crate is `fpline-core`"),
        ("wrong_current", raw_budgets_text, replace_once(adr_text, "**Current kLOC:** `8.0`", "**Current kLOC:** `9.0`"),
         "kloc_target", "Current kLOC must equal canonical 8"),
        ("wrong_proposed", raw_budgets_text, replace_once(adr_text, "**Proposed kLOC:** `32.0`", "**Proposed kLOC:** `33.0`"),
         "kloc_target", "Proposed kLOC must equal registry 32"),
        ("changed_layer", replace_once(raw_budgets_text, xtask_layer, xtask_layer.replace('"T"', '"K"')), adr_text,
         "layer", "expected `T`, observed `K`"),
    ]
    for trial, (name, budgets_text, case_adr, cell, diagnostic) in enumerate(cases, start=12):
        case_root = os.path.join(tmpdir, name)
        case_budget = os.path.join(case_root, "budgets.toml")
        case_adr_path = os.path.join(case_root, amend_rel)
        os.makedirs(os.path.dirname(case_adr_path))
        for rel in amend_rels:
            if rel != amend_rel:
                shutil.copyfile(fpath(rel), os.path.join(case_root, rel))
        with open(case_budget, "w", encoding="utf-8") as fh:
            fh.write(budgets_text)
        inputs = {"budgets": tl.blake3_file(case_budget), "golden_map": py_map_digest, "golden_totals": totals_digest}
        if case_adr is not None:
            with open(case_adr_path, "w", encoding="utf-8") as fh:
                fh.write(case_adr)
            inputs["adr"] = tl.blake3_file(case_adr_path)
        proc, exec_rec, dt = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest,
            ["check-budgets", "--budgets", case_budget, "--repo-root", case_root,
             "--no-contract-files", "--no-pin-check", "--json"], REPO_ROOT,
        )
        parsed = amendment_receipt(proc.stdout)
        errors = parsed.get("errors", [])
        caught = (proc.returncode == 1 and parsed.get("verdict") == "FAIL" and parsed.get("amendments") == []
                  and isinstance(errors, list)
                  and any(isinstance(e, str) and f"row `xtask` cell `{cell}`" in e and diagnostic in e for e in errors))
        writer.emit(
            step=f"mutation.budget_amendment_{name}", inputs=inputs,
            expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-002"},
            observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
            cmp_op="eq", verdict="PASS" if caught else "FAIL", decision="caught" if caught else "missed",
            reason=None if caught else f"missing diagnostic {diagnostic!r}: {errors[:3]}", refusal=None,
            fault={"class": f"budget_amendment_{name}", "library": fixtures_digest, "trial": trial,
                   "control": "xtask.check-budgets" if caught else "missed"},
            exec_rec=exec_rec, elapsed_ms=dt,
        )

with tempfile.TemporaryDirectory(prefix="fpline-bd002-contract-source-") as tmpdir:
    filled_path = fpath("data/fixtures/bd-002/contract-filled.md")
    with open(filled_path, encoding="utf-8") as fh:
        filled = fh.read()
    assert "## Known gaps" in filled
    assert 'contract = "crates/fpline-core/CONTRACT.md"' in raw_budgets_text
    cases = [
        ("hidden_heading", "hidden.md", filled.replace("## Known gaps", "<!--\n## Known gaps\n-->"),
         ["check-contract", "--filled"], "known gaps"),
        ("unterminated_comment", "open.md", filled + "\n<!-- unclosed\n",
         ["check-contract", "--filled"], "unterminated HTML comment"),
        ("fixture_substitution", "budgets.toml", raw_budgets_text.replace(
            'contract = "crates/fpline-core/CONTRACT.md"', 'contract = "data/fixtures/bd-002/contract-filled.md"', 1),
         ["check-budgets", "--budgets"], "workspace member CONTRACT.md"),
    ]
    for trial, (name, filename, content, command, diagnostic) in enumerate(cases, start=19):
        path = os.path.join(tmpdir, filename)
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(content)
        proc, exec_rec, dt = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest, [*command, path, "--json"], REPO_ROOT,
        )
        parsed = amendment_receipt(proc.stdout)
        caught = proc.returncode == 1 and parsed.get("verdict") == "FAIL" and diagnostic in proc.stdout
        writer.emit(
            step=f"mutation.contract_{name}", inputs={"mutant": tl.blake3_file(path)},
            expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-002"},
            observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
            cmp_op="eq", verdict="PASS" if caught else "FAIL", decision="caught" if caught else "missed",
            reason=None if caught else f"missing diagnostic {diagnostic!r}: {proc.stdout[:400]}",
            refusal=None, fault={"class": f"contract_{name}", "library": fixtures_digest, "trial": trial,
                                 "control": f"xtask.{command[0]}" if caught else "missed"},
            exec_rec=exec_rec, elapsed_ms=dt,
        )

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if receipt["verdict"] != "PASS":
    sys.exit(1)
