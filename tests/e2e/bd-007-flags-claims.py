import copy
import json
import os
import pathlib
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

bin_digest = tl.blake3_file(XTASK_BIN)
golden_path = fpath("data/golden/bd-007/flags-6.5.toml")
golden_digest = tl.blake3_file(golden_path)
registries_digest = tl.blake3_file(fpath("planning/draft/REGISTRIES.md"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
profiles_digest = tl.blake3_file(fpath("registries/build_profiles.toml"))
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
manifest_path = fpath("data/fixtures/bd-007/seeded/manifest.toml")
manifest_digest = tl.blake3_file(manifest_path)
git_label, commit_dig = tl.commit_digest(
    REPO_ROOT,
    [stack_lock_digest, budgets_digest, profiles_digest, registries_digest, golden_digest, manifest_digest],
)

with open(manifest_path, "rb") as fh:
    manifest = tomllib.load(fh)

CANONICAL_TEN = [
    "execution_authorized",
    "integrity_signoff",
    "maop_of_record_claim",
    "regulatory_compliance_claim",
    "custody_transfer_certified",
    "filing_claim",
    "return_to_service",
    "tariff_effectiveness_claim",
    "hca_designation",
    "no_leak_claim",
]
STATIC_GATE = {"gate": "GATE-CORE-02", "stage": "GATE-CORE-02/M0/static"}

writer = tl.TestlogWriter(
    bead="BD-007",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="bootstrap-xtask",
    start_inputs={
        "bin:xtask": bin_digest,
        "build_profiles": profiles_digest,
        "commit": commit_dig,
        "fixtures": manifest_digest,
        "golden_flags": golden_digest,
        "mutation_library": manifest_digest,
        "registries_md": registries_digest,
        "registry": budgets_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

def bounded(text: str) -> str:
    """A FAIL reason must be non-empty and at most 512 UTF-8 bytes (FMT-TESTLOG-1)."""
    text = text.strip() or "no diagnostic output"
    return text.encode("utf-8")[:512].decode("utf-8", "ignore")


def parse_json_out(proc) -> dict:
    return json.loads(proc.stdout) if proc.stdout.strip() else {}

def no_refusal_leak(proc) -> bool:
    return "FPLINE-REF-" not in (proc.stdout + proc.stderr)

# ---------------------------------------------------------------------------
# 1. Verify golden & seeded fixture BLAKE3 pins on disk
# ---------------------------------------------------------------------------
pin_errors = []
if golden_digest != manifest["golden_flags_blake3"]:
    pin_errors.append(f"golden pin mismatch: {golden_digest} != {manifest['golden_flags_blake3']}")
for row in manifest["fixture"]:
    fp = fpath(f"data/fixtures/bd-007/seeded/{row['file']}")
    obs = tl.blake3_file(fp)
    if obs != row["blake3"]:
        pin_errors.append(f"{row['file']}: {obs} != {row['blake3']}")

pins_ok = len(pin_errors) == 0
writer.emit(
    step="golden.flags_and_fixtures_pin",
    inputs={"golden_flags": golden_digest, "seeded_manifest": manifest_digest},
    expected={"t": "int", "v": "0", "src": "spec:BD-007"},
    observed={"t": "int", "v": str(len(pin_errors))},
    cmp_op="eq",
    verdict="PASS" if pins_ok else "FAIL",
    decision="accept" if pins_ok else "reject",
    reason=None if pins_ok else "; ".join(pin_errors),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=0.1,
)

# ---------------------------------------------------------------------------
# 2. Clean baseline: xtask check-flags (REGISTRIES.md §5 bootstrap source)
# ---------------------------------------------------------------------------
proc, exec_rec, dt = tl.run_binary(
    "xtask", XTASK_BIN, bin_digest,
    ["check-flags", "--root", ".", "--flags", "planning/draft/REGISTRIES.md", "--anchor", "e2e-bd007", "--json"],
    REPO_ROOT,
)
cf_boot = parse_json_out(proc)
workspace_witness = cf_boot.get("witness") or {}
shipped_ids = sorted(p.get("profile_id", "") for p in workspace_witness.get("shipped_profiles", []))
gf04 = cf_boot.get("gate_file_04_filing_claim") or {}
boot_ok = (
    proc.returncode == 0
    and no_refusal_leak(proc)
    and cf_boot.get("verdict") == "PASS"
    and cf_boot.get("flag_source", {}).get("kind") == "registries_md_bootstrap"
    and cf_boot.get("flag_source", {}).get("ordered_flags_6_5") == CANONICAL_TEN
    and cf_boot.get("parity", {}).get("ok") is True
    and cf_boot.get("scanned_files", 0) > 0
    and cf_boot.get("scan_scope") == "workspace_bootstrap"
    and workspace_witness.get("stage_id") == "GATE-CORE-02/M0/static"
    and workspace_witness.get("eligible") is False
    and workspace_witness.get("reason") == "no_resolved_m0_roots"
    and shipped_ids == ["m0", "m0-kill-fsql"]
    and gf04.get("gate_id") == "GATE-FILE-04"
    and gf04.get("verdict") == "FAIL"
    and gf04.get("eligible") is False
    and gf04.get("forwarded_to") == "BD-091"
)
writer.emit(
    step="clean.check_flags_bootstrap",
    inputs={"build_profiles": profiles_digest, "registries_md": registries_digest},
    expected={"t": "str", "v": "registries_md_bootstrap:PASS:no_resolved_m0_roots", "src": "spec:BD-007"},
    observed={
        "t": "str",
        "v": f"{cf_boot.get('flag_source', {}).get('kind')}:{cf_boot.get('verdict')}:{workspace_witness.get('reason')}",
    },
    cmp_op="eq",
    verdict="PASS" if boot_ok else "FAIL",
    decision="accept" if boot_ok else "reject",
    reason=None if boot_ok else bounded(f"unexpected bootstrap result: {proc.stdout[:400]} {proc.stderr[:200]}"),
    refusal=None,
    fault=None,
    exec_rec=exec_rec,
    elapsed_ms=dt,
)

proc, exec_rec, dt = tl.run_binary(
    "xtask", XTASK_BIN, bin_digest, ["check-flags", "--live", "--json"], REPO_ROOT
)
live_result = parse_json_out(proc)
live_witness = live_result.get("witness") or {}
live_profiles = live_witness.get("shipped_profiles", [])
live_ok = (
    proc.returncode == 0
    and sorted(row.get("profile_id", "") for row in live_profiles) == ["m0", "m0-kill-fsql"]
    and live_result.get("scan_scope") == "live_profiles"
    and all(
        (row.get("verdict") == "PASS" and row.get("invocation_digest"))
        or (row.get("verdict") == "NOT-ACTIVE" and row.get("activation_digest"))
        for row in live_profiles
    )
    and live_witness.get("eligible") is all(row.get("verdict") == "PASS" for row in live_profiles)
)
writer.emit(
    step="live.flags_profile_evidence",
    inputs={"profiles": profiles_digest, "cargo_lock": tl.blake3_file(fpath("Cargo.lock"))},
    expected={"t": "bool", "v": True, "src": "spec:BD-007"},
    observed={"t": "bool", "v": live_ok},
    cmp_op="eq", verdict="PASS" if live_ok else "FAIL",
    decision="accept" if live_ok else "reject",
    reason=None if live_ok else bounded(f"unverified profile result: {proc.stdout[:350]} {proc.stderr[:200]}"),
    refusal=None, fault=None, exec_rec=exec_rec, elapsed_ms=dt, **STATIC_GATE,
)

# ---------------------------------------------------------------------------
# 3. Clean parity: flags-6.5.toml compared against REGISTRIES.md §5
# ---------------------------------------------------------------------------
proc, exec_rec, dt = tl.run_binary(
    "xtask",
    XTASK_BIN,
    bin_digest,
    [
        "check-flags",
        "--root", ".",
        "--flags", "data/golden/bd-007/flags-6.5.toml",
        "--compare-flags", "planning/draft/REGISTRIES.md",
        "--json",
    ],
    REPO_ROOT,
)
cf_toml = parse_json_out(proc)
toml_ok = (
    proc.returncode == 0
    and no_refusal_leak(proc)
    and cf_toml.get("verdict") == "PASS"
    and cf_toml.get("flag_source", {}).get("kind") == "flags_toml"
    and cf_toml.get("flag_source", {}).get("ordered_flags_6_5") == CANONICAL_TEN
    and cf_toml.get("parity", {}).get("ok") is True
)
writer.emit(
    step="clean.check_flags_toml_parity",
    inputs={"golden_flags": golden_digest, "registries_md": registries_digest},
    expected={"t": "str", "v": "flags_toml:PASS:parity=true", "src": "spec:BD-007"},
    observed={
        "t": "str",
        "v": f"{cf_toml.get('flag_source', {}).get('kind')}:{cf_toml.get('verdict')}:parity={str(cf_toml.get('parity', {}).get('ok')).lower()}",
    },
    cmp_op="eq",
    verdict="PASS" if toml_ok else "FAIL",
    decision="accept" if toml_ok else "reject",
    reason=None if toml_ok else bounded(f"flags.toml parity failed: {proc.stdout[:400]}"),
    refusal=None,
    fault=None,
    exec_rec=exec_rec,
    elapsed_ms=dt,
)

# ---------------------------------------------------------------------------
# 4. Clean baseline: xtask check-claims on live repo (44 K/E crates mapped)
# ---------------------------------------------------------------------------
proc, exec_rec, dt = tl.run_binary(
    "xtask", XTASK_BIN, bin_digest, ["check-claims", "--root", ".", "--json"], REPO_ROOT
)
cc_live = parse_json_out(proc)
cc_ok = (
    proc.returncode == 0
    and no_refusal_leak(proc)
    and cc_live.get("verdict") == "PASS"
    and cc_live.get("registered_ke_crate_count") == 44
    and cc_live.get("scanned_files", 0) > 0
    and len(cc_live.get("violations", [])) == 0
)
writer.emit(
    step="clean.check_claims_live",
    inputs={"budgets_toml": budgets_digest},
    expected={"t": "int", "v": "44", "src": "spec:BD-007"},
    observed={"t": "int", "v": str(cc_live.get("registered_ke_crate_count", -1))},
    cmp_op="eq",
    verdict="PASS" if cc_ok else "FAIL",
    decision="accept" if cc_ok else "reject",
    reason=None if cc_ok else bounded(f"check-claims live failed: {proc.stdout[:350]}"),
    refusal=None,
    fault=None,
    exec_rec=exec_rec,
    elapsed_ms=dt,
)

# ---------------------------------------------------------------------------
# 5. Isolated temp workspace for positive + seeded mutation + revert checks
# ---------------------------------------------------------------------------
tmp_root = tempfile.mkdtemp(prefix="fpline-bd007-e2e-", dir=os.path.dirname(os.path.abspath(LOG_PATH)))
try:
    os.makedirs(os.path.join(tmp_root, "registries"), exist_ok=True)
    os.makedirs(os.path.join(tmp_root, "planning/draft"), exist_ok=True)
    shutil.copy2(fpath("registries/budgets.toml"), os.path.join(tmp_root, "registries/budgets.toml"))
    shutil.copy2(fpath("registries/build_profiles.toml"), os.path.join(tmp_root, "registries/build_profiles.toml"))
    shutil.copy2(fpath("planning/draft/REGISTRIES.md"), os.path.join(tmp_root, "planning/draft/REGISTRIES.md"))

    # The absent crates scaffold is valid discovery, but zero scanned files cannot pass.
    for checker, pin in [("check-flags", registries_digest), ("check-claims", budgets_digest)]:
        proc, exec_rec, dt = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest, [checker, "--root", tmp_root, "--json"], REPO_ROOT
        )
        report = parse_json_out(proc)
        ok = proc.returncode != 0 and report.get("verdict") == "FAIL" and report.get("scanned_files") == 0
        writer.emit(
            step=f"negative.{checker.replace('-', '_')}_zero_work",
            inputs={"registry": pin},
            expected={"t": "str", "v": "FAIL:0", "src": "spec:BD-007"},
            observed={"t": "str", "v": f"{report.get('verdict')}:{report.get('scanned_files')}"},
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision="accept" if ok else "reject",
            reason=None if ok else bounded(f"zero-work scan was not refused: {proc.stdout[:350]}"),
            refusal=None, fault=None, exec_rec=exec_rec, elapsed_ms=dt,
        )

    def seed_crate_file(crate_name: str, src_text: str, rel_path: str = "src/lib.rs") -> str:
        crate_dir = os.path.join(tmp_root, "crates", crate_name)
        fp = os.path.join(crate_dir, rel_path)
        os.makedirs(os.path.dirname(fp), exist_ok=True)
        manifest_path = os.path.join(crate_dir, "Cargo.toml")
        if rel_path != "Cargo.toml" and not os.path.exists(manifest_path):
            with open(manifest_path, "w", encoding="utf-8") as out:
                out.write(f'[package]\nname = "{crate_name}"\nversion = "0.0.1"\n')
        with open(fp, "w", encoding="utf-8") as out:
            out.write(src_text)
        return fp

    def clear_crate(crate_name: str) -> None:
        shutil.rmtree(os.path.join(tmp_root, "crates", crate_name), ignore_errors=True)

    # 5a. Positive fixtures: valid HardFalse in fpline-envelope + typed/exempt claims in fpline-ratebase
    with open(fpath("data/fixtures/bd-007/seeded/valid_envelope_hardfalse.rs"), encoding="utf-8") as fh:
        seed_crate_file("fpline-envelope", fh.read())
    with open(fpath("data/fixtures/bd-007/seeded/valid_claim_typed_and_exempt.rs"), encoding="utf-8") as fh:
        seed_crate_file("fpline-ratebase", fh.read())

    p_f, ex_f, dt_f = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest, ["check-flags", "--root", tmp_root, "--json"], REPO_ROOT
    )
    p_c, ex_c, dt_c = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest, ["check-claims", "--root", tmp_root, "--json"], REPO_ROOT
    )
    pf_j, pc_j = parse_json_out(p_f), parse_json_out(p_c)
    exempt_rows = pc_j.get("exemptions", [])
    exempt_items = [e.get("item") for e in exempt_rows]
    load_factor_params_ok = any(
        e.get("item") == "load_factor" and e.get("params") == ["return"]
        for e in exempt_rows
    )
    pos_ok = (
        p_f.returncode == 0
        and p_c.returncode == 0
        and no_refusal_leak(p_f)
        and no_refusal_leak(p_c)
        and pf_j.get("verdict") == "PASS"
        and pc_j.get("verdict") == "PASS"
        and load_factor_params_ok
    )
    writer.emit(
        step="positive.envelope_hardfalse_and_exempt_ratio",
        inputs={
            "valid_claim": tl.blake3_file(fpath("data/fixtures/bd-007/seeded/valid_claim_typed_and_exempt.rs")),
            "valid_envelope": tl.blake3_file(fpath("data/fixtures/bd-007/seeded/valid_envelope_hardfalse.rs")),
        },
        expected={"t": "str", "v": "PASS:PASS:load_factor", "src": "spec:BD-007"},
        observed={"t": "str", "v": f"{pf_j.get('verdict')}:{pc_j.get('verdict')}:{','.join(exempt_items)}"},
        cmp_op="eq",
        verdict="PASS" if pos_ok else "FAIL",
        decision="accept" if pos_ok else "reject",
        reason=None if pos_ok else bounded(f"positive fixtures failed: flags={p_f.stdout[:200]} claims={p_c.stdout[:200]}"),
        refusal=None,
        fault=None,
        exec_rec=ex_c,
        elapsed_ms=dt_f + dt_c,
    )

    # 5b. One-by-one seeded mutations from manifest.toml, each reverted & confirmed clean
    trial = 0
    for row in manifest["fixture"]:
        if row["expect"] != "FAIL":
            continue
        trial += 1
        fname = row["file"]
        crate_name = row["crate"]
        check_cmd = row["check"]
        want_code = row["expected_code"]
        want_sym = row["expected_symbol"]
        want_canon = row.get("expected_canonical")
        fixture_abs = fpath(f"data/fixtures/bd-007/seeded/{fname}")
        with open(fixture_abs, encoding="utf-8") as fh:
            src_text = fh.read()
        seed_crate_file(crate_name, src_text)

        proc_m, ex_m, dt_m = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest, [check_cmd, "--root", tmp_root, "--json"], REPO_ROOT
        )
        jm = parse_json_out(proc_m)
        matched = [
            v for v in jm.get("violations", [])
            if v.get("code") == want_code
            and v.get("crate") == crate_name
            and v.get("symbol") == want_sym
            and int(v.get("line", 0)) > 0
            and (want_canon is None or v.get("canonical") == want_canon)
        ]
        # Revert seeded crate and confirm clean restoration.
        clear_crate(crate_name)
        if crate_name == "fpline-ratebase":
            with open(fpath("data/fixtures/bd-007/seeded/valid_claim_typed_and_exempt.rs"), encoding="utf-8") as fh:
                seed_crate_file("fpline-ratebase", fh.read())
        proc_r, _, dt_r = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest, [check_cmd, "--root", tmp_root, "--json"], REPO_ROOT
        )
        jr = parse_json_out(proc_r)
        gf04_ok = True
        if want_sym == "filing_claim":
            gf04_ok = jm.get("gate_file_04_filing_claim", {}).get("verdict") == "FAIL"
        caught = (
            proc_m.returncode != 0
            and no_refusal_leak(proc_m)
            and jm.get("verdict") == "FAIL"
            and len(matched) >= 1
            and gf04_ok
            and proc_r.returncode == 0
            and jr.get("verdict") == "PASS"
        )
        hit = matched[0] if matched else {}
        writer.emit(
            step=f"mutation.{pathlib.Path(fname).stem}",
            inputs={"seeded_fixture": row["blake3"]},
            expected={
                "t": "map",
                "v": {
                    "code": {"t": "str", "v": want_code},
                    "crate": {"t": "str", "v": crate_name},
                    "outcome": {"t": "enum", "of": "mutation_outcome", "v": "caught"},
                    "reverted_clean": {"t": "bool", "v": True},
                    "symbol": {"t": "str", "v": want_sym},
                },
                "src": "spec:BD-007",
            },
            observed={
                "t": "map",
                "v": {
                    "code": {"t": "str", "v": str(hit.get("code", "missed"))},
                    "crate": {"t": "str", "v": str(hit.get("crate", "none"))},
                    "line": {"t": "int", "v": str(hit.get("line", 0))},
                    "outcome": {"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
                    "reverted_clean": {"t": "bool", "v": jr.get("verdict") == "PASS"},
                    "symbol": {"t": "str", "v": str(hit.get("symbol", "none"))},
                },
            },
            cmp_op="eq",
            verdict="PASS" if caught else "FAIL",
            decision="caught" if caught else "missed",
            reason=None if caught else bounded(f"mutation {fname} missed or revert failed: {proc_m.stdout[:350]}"),
            refusal=None,
            fault={
                "class": f"{check_cmd}.{want_code}.{want_sym}",
                "library": manifest_digest,
                "trial": trial,
                "control": f"xtask.{check_cmd}" if caught else "missed",
            },
            exec_rec=ex_m,
            elapsed_ms=dt_m + dt_r,
        )

    # 5c. Exhaustive all-10-flags `= true` seed & revert verification
    ten_caught = 0
    ten_failures = []
    t_total = 0.0
    last_ex = None
    for idx_flag, flag in enumerate(CANONICAL_TEN):
        seed_crate_file("fpline-claim", f"pub fn bad(env: &mut Envelope) {{ env.{flag} = true; }}\n")
        pm, last_ex, dtm = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest, ["check-flags", "--root", tmp_root, "--json"], REPO_ROOT
        )
        t_total += dtm
        jm = parse_json_out(pm)
        hit = any(v.get("code") == "flag_assignment" and v.get("symbol") == flag for v in jm.get("violations", []))
        clear_crate("fpline-claim")
        pr, _, dtr = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest, ["check-flags", "--root", tmp_root, "--json"], REPO_ROOT
        )
        t_total += dtr
        if pm.returncode != 0 and hit and pr.returncode == 0:
            ten_caught += 1
        else:
            ten_failures.append(flag)
    all_ten_ok = ten_caught == 10
    writer.emit(
        step="mutation.all_ten_flags_true_and_reverted",
        inputs={"registries_md": registries_digest},
        expected={"t": "int", "v": "10", "src": "spec:BD-007"},
        observed={"t": "int", "v": str(ten_caught)},
        cmp_op="eq",
        verdict="PASS" if all_ten_ok else "FAIL",
        decision="caught" if all_ten_ok else "missed",
        reason=None if all_ten_ok else f"missed flags: {ten_failures}",
        refusal=None,
        fault={
            "class": "check-flags.all_ten_flags_true",
            "library": manifest_digest,
            "trial": trial + 1,
            "control": "xtask.check-flags" if all_ten_ok else "missed",
        },
        exec_rec=last_ex,
        elapsed_ms=t_total,
    )

    # 5d. Bootstrap drift negative control: missing + extra flag withholds witness
    drifted_path = os.path.join(tmp_root, "drifted-flags.toml")
    with open(drifted_path, "w", encoding="utf-8") as fh:
        fh.write('schema = 1\n[[flag]]\nname = "execution_authorized"\n[[flag]]\nname = "bogus_extra_flag"\n')
    pd, ex_d, dt_d = tl.run_binary(
        "xtask",
        XTASK_BIN,
        bin_digest,
        ["check-flags", "--root", tmp_root, "--flags", drifted_path, "--compare-flags", "planning/draft/REGISTRIES.md", "--json"],
        REPO_ROOT,
    )
    jd = parse_json_out(pd)
    drift_caught = (
        pd.returncode != 0
        and no_refusal_leak(pd)
        and jd.get("parity", {}).get("ok") is False
        and "tariff_effectiveness_claim" in jd.get("parity", {}).get("missing", [])
        and "bogus_extra_flag" in jd.get("parity", {}).get("extra", [])
        and jd.get("witness") is None
    )
    writer.emit(
        step="negative.bootstrap_drift_withholds_witness",
        inputs={"drifted_flags": tl.blake3_file(drifted_path), "registries_md": registries_digest},
        expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-007"},
        observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if drift_caught else "missed"},
        cmp_op="eq",
        verdict="PASS" if drift_caught else "FAIL",
        decision="caught" if drift_caught else "missed",
        reason=None if drift_caught else bounded(f"bootstrap drift not withheld: {pd.stdout[:350]}"),
        refusal=None,
        fault={
            "class": "check-flags.bootstrap_drift",
            "library": manifest_digest,
            "trial": trial + 2,
            "control": "xtask.check-flags" if drift_caught else "missed",
        },
        exec_rec=ex_d,
        elapsed_ms=dt_d,
    )

    # 5e. F7.1/F7.2 inverted deny-by-default bypasses & config routes
    f71_cases = [
        ("env_var_route", "fpline-claim", "src/lib.rs", "flag_env_cli_route", 'pub fn f() -> bool { std::env::var("FPLINE_EXECUTION_AUTHORIZED").is_ok() }\n'),
        ("config_toml_route", "fpline-claim", "config.toml", "flag_config_route", "execution_authorized = true\n"),
        ("cli_kebab_flag", "fpline-claim", "src/lib.rs", "flag_env_cli_route", 'pub fn cli(a: &str) -> bool { a == "--return-to-service" }\n'),
        ("cfg_attr_serde", "fpline-claim", "src/lib.rs", "flag_serde_attr", 'pub struct S { #[cfg_attr(all(), serde(rename = "hca_designation"))] pub x: bool }\n'),
        ("escaped_serde", "fpline-claim", "src/lib.rs", "flag_serde_attr", r'pub struct S { #[serde(rename = "filing\x5fclaim")] pub x: bool }'),
        ("turbofish_struct_lit", "fpline-claim", "src/lib.rs", "flag_struct_literal", 'pub fn f() -> Envelope { Envelope::<V1> { execution_authorized: true } }\n'),
        ("envelope_spoof_hardfalse", "fpline-envelope", "src/spoof.rs", "hardfalse_not_unit_struct", 'pub struct HardFalse(pub bool);\npub struct S { pub execution_authorized: HardFalse }\n'),
    ]
    f71_caught = 0
    f71_missed = []
    f71_ms = 0.0
    f71_ex = None
    f71_inputs = {"golden_flags": golden_digest}
    for label, cname, relp, code, body in f71_cases:
        planted = seed_crate_file(cname, body, relp)
        f71_inputs[label] = tl.blake3_file(planted)
        pm, f71_ex, dtm = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest, ["check-flags", "--root", tmp_root, "--json"], REPO_ROOT
        )
        f71_ms += dtm
        jm = parse_json_out(pm)
        if cname == "fpline-envelope":
            os.remove(os.path.join(tmp_root, "crates", cname, relp))
        else:
            clear_crate(cname)
        pr, _, dtr = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest, ["check-flags", "--root", tmp_root, "--json"], REPO_ROOT
        )
        f71_ms += dtr
        hit = any(v.get("code") == code and v.get("crate") == cname and v.get("file", "").endswith(relp)
                  for v in jm.get("violations", []))
        if pm.returncode != 0 and no_refusal_leak(pm) and jm.get("verdict") == "FAIL" and hit and pr.returncode == 0:
            f71_caught += 1
        else:
            f71_missed.append(label)
    f71_ok = f71_caught == len(f71_cases)
    writer.emit(
        step="f7_1.inverted_bypasses_and_config_routes",
        inputs=f71_inputs,
        expected={"t": "int", "v": str(len(f71_cases)), "src": "spec:BD-007"},
        observed={"t": "int", "v": str(f71_caught)},
        cmp_op="eq",
        verdict="PASS" if f71_ok else "FAIL",
        decision="caught" if f71_ok else "missed",
        reason=None if f71_ok else f"missed F7.1/F7.2 bypasses: {f71_missed}",
        refusal=None,
        fault={
            "class": "check-flags.f7_1_bypasses",
            "library": manifest_digest,
            "trial": trial + 3,
            "control": "xtask.check-flags" if f71_ok else "missed",
        },
        exec_rec=f71_ex,
        elapsed_ms=f71_ms,
    )

    # 5f. F7.3 per-profile resolved-closure isolation (`--metadata` + `--fixture-root`)
    f73_root = os.path.join(tmp_root, "f73-fixture")
    for cname, src_body in [
        ("fpline-service", "pub fn ok() -> u32 { 1 }\n"),
        ("fpline-cli", "pub fn cli_ok() -> u32 { 2 }\n"),
        ("fpline-fsql-only", 'pub fn leak() -> bool { std::env::var("EXECUTION_AUTHORIZED").is_ok() }\n'),
    ]:
        os.makedirs(os.path.join(f73_root, "crates", cname, "src"), exist_ok=True)
        with open(os.path.join(f73_root, "crates", cname, "Cargo.toml"), "w", encoding="utf-8") as fh:
            fh.write(f'[package]\nname = "{cname}"\nversion = "0.0.1"\nedition = "2024"\n')
        with open(os.path.join(f73_root, "crates", cname, "src", "lib.rs"), "w", encoding="utf-8") as fh:
            fh.write(src_body)

    def mk_meta(with_fsql_edge: bool) -> dict:
        pkgs = [
            {
                "id": f"path+file://${{FIXTURE_ROOT}}/crates/{n}#0.0.1",
                "name": n,
                "version": "0.0.1",
                "source": None,
                "manifest_path": f"${{FIXTURE_ROOT}}/crates/{n}/Cargo.toml",
                "dependencies": [],
                "targets": [{"kind": ["lib"], "name": n}],
                "features": {},
            }
            for n in ("fpline-service", "fpline-cli", "fpline-fsql-only")
        ]
        svc_deps = (
            [{"pkg": "path+file://${FIXTURE_ROOT}/crates/fpline-fsql-only#0.0.1", "name": "fpline_fsql_only", "dep_kinds": [{"kind": None}]}]
            if with_fsql_edge else []
        )
        return {
            "packages": pkgs,
            "workspace_members": [p["id"] for p in pkgs],
            "resolve": {
                "root": None,
                "nodes": [
                    {"id": "path+file://${FIXTURE_ROOT}/crates/fpline-service#0.0.1", "deps": svc_deps, "features": ["m0"]},
                    {"id": "path+file://${FIXTURE_ROOT}/crates/fpline-cli#0.0.1", "deps": [], "features": ["m0"]},
                    {"id": "path+file://${FIXTURE_ROOT}/crates/fpline-fsql-only#0.0.1", "deps": [], "features": []},
                ],
            },
        }

    m0_meta_path = os.path.join(f73_root, "m0.json")
    kf_meta_path = os.path.join(f73_root, "m0-kill-fsql.json")
    with open(m0_meta_path, "w", encoding="utf-8") as fh:
        json.dump(mk_meta(True), fh)
    with open(kf_meta_path, "w", encoding="utf-8") as fh:
        json.dump(mk_meta(False), fh)

    p73, ex73, dt73 = tl.run_binary(
        "xtask",
        XTASK_BIN,
        bin_digest,
        [
            "check-flags",
            "--root", tmp_root,
            "--metadata", f"m0={m0_meta_path}",
            "--metadata", f"m0-kill-fsql={kf_meta_path}",
            "--fixture-root", f73_root,
            "--anchor", "e2e-f73",
            "--json",
        ],
        REPO_ROOT,
    )
    j73 = parse_json_out(p73)
    profs73 = {p.get("profile_id"): p for p in (j73.get("witness") or {}).get("shipped_profiles", [])}
    m0_r = profs73.get("m0") or {}
    kf_r = profs73.get("m0-kill-fsql") or {}
    f73_ok = (
        p73.returncode != 0
        and no_refusal_leak(p73)
        and j73.get("verdict") == "FAIL"
        and m0_r.get("resolution_mode") == "fixture_closure"
        and kf_r.get("resolution_mode") == "fixture_closure"
        and m0_r.get("verdict") == "FAIL"
        and m0_r.get("eligible") is False
        and kf_r.get("verdict") == "PASS"
        and kf_r.get("eligible") is False
        and bool(m0_r.get("closure_digest"))
        and m0_r.get("closure_digest") != kf_r.get("closure_digest")
    )
    writer.emit(
        step="f7_3.per_profile_resolved_closure_isolation",
        inputs={"m0_meta": tl.blake3_file(m0_meta_path), "m0_kill_fsql_meta": tl.blake3_file(kf_meta_path)},
        expected={"t": "str", "v": "m0=FAIL,m0-kill-fsql=PASS", "src": "spec:BD-007"},
        observed={"t": "str", "v": f"m0={m0_r.get('verdict', 'none')},m0-kill-fsql={kf_r.get('verdict', 'none')}"},
        cmp_op="eq",
        verdict="PASS" if f73_ok else "FAIL",
        decision="caught" if f73_ok else "missed",
        reason=None if f73_ok else bounded(f"per-profile closure isolation failed: {p73.stdout[:400]}"),
        refusal=None,
        fault={
            "class": "check-flags.per_profile_closure",
            "library": manifest_digest,
            "trial": trial + 4,
            "control": "xtask.check-flags" if f73_ok else "missed",
        },
        exec_rec=ex73,
        elapsed_ms=dt73,
    )

    # 5g. F7.4 shared cfg(test) stripping in check-claims
    f74_src = (
        "mod tests {\n"
        "    #![cfg(test)]\n"
        "    pub fn test_only(x: f64) -> f64 { x }\n"
        "}\n"
        "#[cfg(any(test, all()))]\n"
        "pub fn live_leak(psi: f64) {}\n"
        "pub struct Meter {\n"
        "    #[cfg(test)]\n"
        "    pub debug_only: f64,\n"
        "    pub real_psi: f64,\n"
        "}\n"
    )
    f74_fp = seed_crate_file("fpline-hydro", f74_src)
    f74_dig = tl.blake3_file(f74_fp)
    p74, ex74, dt74 = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest, ["check-claims", "--root", tmp_root, "--json"], REPO_ROOT
    )
    j74 = parse_json_out(p74)
    syms74 = sorted({v.get("symbol", "") for v in j74.get("violations", [])})
    clear_crate("fpline-hydro")
    f74_ok = (
        p74.returncode != 0
        and no_refusal_leak(p74)
        and syms74 == ["live_leak", "real_psi"]
    )
    writer.emit(
        step="f7_4.cfg_test_shared_stripping",
        inputs={"f74_src": f74_dig},
        expected={"t": "str", "v": "live_leak,real_psi", "src": "spec:BD-007"},
        observed={"t": "str", "v": ",".join(syms74) if syms74 else "none"},
        cmp_op="eq",
        verdict="PASS" if f74_ok else "FAIL",
        decision="caught" if f74_ok else "missed",
        reason=None if f74_ok else bounded(f"F7.4 cfg(test) check failed: {p74.stdout[:400]}"),
        refusal=None,
        fault={
            "class": "check-claims.f7_4_cfg_test",
            "library": manifest_digest,
            "trial": trial + 5,
            "control": "xtask.check-claims" if f74_ok else "missed",
        },
        exec_rec=ex74,
        elapsed_ms=dt74,
    )

    # 5h. F7.5 bare-float shapes + comment-only / param-named / non-degenerate exemptions
    f75_src = (
        "pub fn arr_ret() -> ([u8; 4], f64) { ([0; 4], 1.0) }\n"
        "pub fn gen_b<T: Into<f64>>(x: T) {}\n"
        "pub use f64 as Psi;\n"
        "pub struct Pressure(#[doc = \"psi\"] pub f64);\n"
        "impl From<f64> for Pressure { fn from(v: f64) -> Self { Self(v as f64) } }\n"
        "pub struct Flow<F: Fn(u32)> { pub p: f64, f: F }\n"
        "const SPOOF: &str = \"// fpline-claims-exempt(item = \\\"spoofed\\\", params = [\\\"return\\\"], reason = \\\"dimensionless ratio smuggled inside string literal\\\")\";\n"
        "pub fn spoofed() -> f64 { 1.0 }\n"
        "// fpline-claims-exempt(item = \"degen\", params = [\"return\"], reason = \"aaaaaaaaaaaaaaaaaaaa\")\n"
        "pub fn degen() -> f64 { 1.0 }\n"
        "// fpline-claims-exempt(item = \"partial\", params = [\"ratio\"], reason = \"dimensionless ratio: outlet pressure over inlet pressure\")\n"
        "pub fn partial(ratio: f64, pressure_psi: f64) -> f64 { ratio * pressure_psi }\n"
    )
    f75_fp = seed_crate_file("fpline-hydro", f75_src)
    f75_dig = tl.blake3_file(f75_fp)
    p75, ex75, dt75 = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest, ["check-claims", "--root", tmp_root, "--json"], REPO_ROOT
    )
    j75 = parse_json_out(p75)
    v75 = j75.get("violations", [])
    clear_crate("fpline-hydro")
    want_pairs = [
        ("bare_float_signature", "arr_ret"),
        ("bare_float_signature", "gen_b"),
        ("bare_float_type_alias", "Psi"),
        ("bare_float_field", "Pressure.0"),
        ("bare_float_trait_impl", "impl From for Pressure"),
        ("bare_float_cast", "from"),
        ("bare_float_field", "p"),
        ("bare_float_signature", "spoofed"),
        ("bare_float_signature", "degen"),
        ("bare_float_signature", "partial"),
    ]
    missing75 = [
        f"{c}:{s}" for (c, s) in want_pairs
        if not any(v.get("code") == c and v.get("symbol") == s for v in v75)
    ]
    partial_hits = [v for v in v75 if v.get("symbol") == "partial"]
    f75_ok = (
        p75.returncode != 0
        and no_refusal_leak(p75)
        and len(missing75) == 0
        and len(partial_hits) == 2
    )
    writer.emit(
        step="f7_5.bare_float_shapes_and_strict_exemptions",
        inputs={"f75_src": f75_dig},
        expected={"t": "str", "v": "missing=0,partial_hits=2", "src": "spec:BD-007"},
        observed={"t": "str", "v": f"missing={len(missing75)},partial_hits={len(partial_hits)}"},
        cmp_op="eq",
        verdict="PASS" if f75_ok else "FAIL",
        decision="caught" if f75_ok else "missed",
        reason=None if f75_ok else f"F7.5 missing={missing75}, partial_hits={len(partial_hits)}: {p75.stdout[:400]}",
        refusal=None,
        fault={
            "class": "check-claims.f7_5_shapes_exemptions",
            "library": manifest_digest,
            "trial": trial + 6,
            "control": "xtask.check-claims" if f75_ok else "missed",
        },
        exec_rec=ex75,
        elapsed_ms=dt75,
    )

    # ---------------------------------------------------------------------------
    # 6. PR2 Stage Conjunction: fixture control and stage negative controls
    # ---------------------------------------------------------------------------
    zero_dig = "blake3:" + "0" * 64
    packages = []
    for crate in ("fpline-service", "fpline-cli"):
        seed_crate_file(crate, "pub fn fixture_control() {}\n")
        crate_manifest = seed_crate_file(
            crate, f'[package]\nname = "{crate}"\nversion = "0.0.1"\n', "Cargo.toml"
        )
        packages.append(dict(id=f"{crate} 0.0.1", name=crate, version="0.0.1", manifest_path=crate_manifest))

    def run_fixture_metadata(name, rows, profile="*"):
        ids = [p["id"] for p in rows]
        metadata = dict(
            packages=rows, workspace_members=ids,
            resolve=dict(root=None, nodes=[dict(id=p, deps=[], features=[]) for p in ids]),
        )
        path = os.path.join(tmp_root, f"{name}.json")
        with open(path, "w", encoding="utf-8") as out:
            json.dump(metadata, out)
        proc, exe, dt = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest,
            ["check-flags", "--root", tmp_root, "--metadata", f"{profile}={path}", "--json"], REPO_ROOT,
        )
        return path, proc, exe, dt

    path, proc, exe, dt = run_fixture_metadata("synthetic-resolved-profile", packages)
    witness_static = parse_json_out(proc).get("witness") or {}
    expected_fixture = {"evidence_class": "fixture", "source_path": path, "eligible": False}
    fixture_source = {"evidence_class": "fixture", "source_path": path}
    observed_fixture = {**fixture_source, "eligible": witness_static.get("eligible")}
    fixture_ok = proc.returncode == 0 and observed_fixture == expected_fixture and len(witness_static.get("shipped_profiles", [])) == 2
    writer.emit(
        step="stage.synthetic_resolved_fixture_source",
        inputs={"cargo_metadata": tl.blake3_file(path)},
        expected={**tl.capture_typed_value(expected_fixture), "src": "spec:BD-007"},
        observed=tl.capture_typed_value(observed_fixture),
        cmp_op="eq", verdict="PASS" if fixture_ok else "FAIL",
        decision="accept" if fixture_ok else "reject",
        reason=None if fixture_ok else bounded(f"resolved fixture refused: {proc.stdout[:200]} {proc.stderr[:200]}"),
        refusal=None, fault=None, exec_rec=exe, elapsed_ms=dt, **STATIC_GATE,
    )
    partial_path, proc, exe, dt = run_fixture_metadata("synthetic-missing-process", packages[:1])
    missing_root = "missing resolved process root: profile `m0` process `fpline`: package `fpline-cli`"
    refused = proc.returncode != 0 and missing_root in proc.stderr
    writer.emit(
        step="stage.negative_missing_resolved_process_root",
        inputs={"cargo_metadata": tl.blake3_file(partial_path)},
        expected={"t": "str", "v": missing_root, "src": "spec:BD-007"},
        observed={"t": "str", "v": missing_root if refused else "missing diagnostic"},
        cmp_op="eq", verdict="PASS" if refused else "FAIL",
        decision="accept" if refused else "reject", reason=None if refused else bounded(proc.stderr[:350]),
        refusal=None, fault=None, exec_rec=exe, elapsed_ms=dt, **STATIC_GATE,
    )
    missing_path, proc, exe, dt = run_fixture_metadata("synthetic-missing-profile", packages, "m0")
    missing_report = parse_json_out(proc)
    filing = missing_report.get("gate_file_04_filing_claim", {})
    missing_rows = {row.get("profile_id"): row for row in (missing_report.get("witness") or {}).get("shipped_profiles", [])}
    missing_ok = (
        proc.returncode == 1 and missing_rows.get("m0", {}).get("verdict") == "PASS"
        and missing_rows.get("m0-kill-fsql", {}).get("resolution_mode") == "missing_profile_metadata"
        and filing.get("eligible") is False and filing.get("verdict") == "FAIL"
    )
    writer.emit(
        step="stage.missing_profile_withholds_filing_receipt",
        inputs={"cargo_metadata": tl.blake3_file(missing_path)},
        expected={"t": "bool", "v": True, "src": "spec:BD-007"},
        observed={"t": "bool", "v": missing_ok},
        cmp_op="eq", verdict="PASS" if missing_ok else "FAIL", decision="caught" if missing_ok else "missed",
        reason=None if missing_ok else bounded(f"missing profile mishandled: {proc.stdout[:350]}"),
        refusal=None, fault={"class": "stage.missing_profile", "library": manifest_digest,
                            "trial": 8, "control": "xtask.check-flags" if missing_ok else "missed"},
        exec_rec=exe, elapsed_ms=dt, **STATIC_GATE,
    )

    def witness_cut(witness):
        return {key: witness.get(key, "missing" if key == "anchor" else zero_dig)
                for key in ("anchor", "candidate_digest", "profiles_digest", "registry_digest")}

    cut = witness_cut(witness_static)
    w_golden = {
        **cut,
        "eligible": True,
        "shipped_profiles": [],
        "stage_id": "GATE-CORE-02/M0/golden",
        "stage_kind": "golden",
        "verdict": "PASS",
    }
    w_fuzz = {
        **cut,
        "eligible": True,
        "shipped_profiles": [],
        "stage_id": "GATE-CORE-02/M0/export_fuzz",
        "stage_kind": "export_fuzz",
        "verdict": "PASS",
    }

    def run_conj(name: str, witnesses_list: list, expect_ok: bool, want_code: str | None, trial_idx: int,
                 active_cut=None, required_profiles=None, root=REPO_ROOT) -> None:
        payload = {
            "cut": cut if active_cut is None else active_cut,
            "required_profiles": ["m0", "m0-kill-fsql"] if required_profiles is None else required_profiles,
            "witnesses": witnesses_list,
        }
        cpath = os.path.join(tmp_root, f"conj-{name}.json")
        with open(cpath, "w", encoding="utf-8") as fh:
            json.dump(payload, fh)
        pc, exc, dtc = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest, ["check-flags", "--root", str(root), "--verify-conjunction", cpath, "--json"], REPO_ROOT
        )
        jc = parse_json_out(pc)
        codes = [d.get("code") for d in jc.get("diagnostics", [])]
        if expect_ok:
            ok = pc.returncode == 0 and no_refusal_leak(pc) and jc.get("eligible") is True
            writer.emit(
                step=f"stage.{name}",
                inputs={"conjunction_payload": tl.blake3_file(cpath)},
                expected={"t": "bool", "v": True, "src": "spec:BD-007"},
                observed={"t": "bool", "v": ok},
                cmp_op="eq",
                verdict="PASS" if ok else "FAIL",
                decision="accept" if ok else "reject",
                reason=None if ok else bounded(f"valid conjunction rejected: {pc.stdout[:350]}"),
                refusal=None,
                fault=None,
                exec_rec=exc,
                elapsed_ms=dtc, **STATIC_GATE,
            )
        else:
            caught = pc.returncode != 0 and no_refusal_leak(pc) and jc.get("eligible") is False and want_code in codes
            writer.emit(
                step=f"stage.{name}",
                inputs={"conjunction_payload": tl.blake3_file(cpath)},
                expected={"t": "str", "v": str(want_code), "src": "spec:BD-007"},
                observed={"t": "str", "v": ",".join(codes) if codes else "missed"},
                cmp_op="eq",
                verdict="PASS" if caught else "FAIL",
                decision="caught" if caught else "missed",
                reason=None if caught else bounded(f"stage negative {name} missed: {pc.stdout[:350]}"),
                refusal=None,
                fault={
                    "class": f"stage.{name}",
                    "library": manifest_digest,
                    "trial": trial_idx,
                    "control": "xtask.check-flags" if caught else "missed",
                },
                exec_rec=exc,
                elapsed_ms=dtc, **STATIC_GATE,
            )

    run_conj("neg_fixture_conjunction", [witness_static, w_golden, w_fuzz],
             False, "ineligible_stage_witness", 0)
    witness_static = {
        **witness_static, "verdict": "PASS", "eligible": True,
        "shipped_profiles": [
            {**row, "eligible": True, "resolution_mode": "resolved_closure", "invocation_digest": zero_dig}
            for row in witness_static.get("shipped_profiles", [])
        ],
    }
    run_conj("neg_forged_invocation_receipt", [witness_static, w_golden, w_fuzz],
             False, "unverified_static_witness", 9)
    boot_cut = witness_cut(workspace_witness)
    run_conj("neg_workspace_witness", [workspace_witness, {**w_golden, **boot_cut}, {**w_fuzz, **boot_cut}],
             False, "ineligible_stage_witness", 5, boot_cut)

    w_miss = copy.deepcopy(witness_static)
    w_miss["shipped_profiles"] = [
        p for p in w_miss.get("shipped_profiles", []) if p.get("profile_id") != "m0-kill-fsql"
    ]
    run_conj("neg_missing_shipped_profile", [w_miss, w_golden, w_fuzz], False, "missing_shipped_profile", 1)
    run_conj("neg_empty_required_profiles", [{**witness_static, "shipped_profiles": []}, w_golden, w_fuzz],
             False, "conjunction_required_profiles", 6, required_profiles=[])
    other_digest = tl.blake3_bytes(b"different build profiles")
    run_conj("neg_unbound_profiles_digest", [{**w, "profiles_digest": other_digest}
             for w in (witness_static, w_golden, w_fuzz)], False, "conjunction_profiles_digest", 7,
             active_cut={**cut, "profiles_digest": other_digest})

    w_stale = copy.deepcopy(witness_static)
    w_stale["candidate_digest"] = "blake3:" + "0" * 64
    run_conj("neg_stale_static_witness", [w_stale, w_golden, w_fuzz], False, "stale_static_witness", 2)

    w_subst = copy.deepcopy(witness_static)
    w_subst["stage_kind"] = "golden"
    run_conj("neg_golden_substituted_for_static", [w_subst, w_golden, w_fuzz], False, "substituted_stage_kind", 3)

    w_dup_fail = copy.deepcopy(witness_static)
    w_dup_fail["verdict"] = "FAIL"
    w_dup_fail["eligible"] = False
    run_conj(
        "neg_duplicate_conflicting_static_witness",
        [copy.deepcopy(witness_static), w_dup_fail, w_golden, w_fuzz],
        False,
        "ineligible_stage_witness",
        4,
    )

    # Real locked Cargo input for the dependency alias and active witness controls.
    locked_root = pathlib.Path(tmp_root) / "locked-workspace"
    locked_files = {
        "Cargo.toml": '[workspace]\nmembers = ["crates/fpline-core", "crates/fpline-ratebase", "crates/fpline-unrelated"]\nresolver = "3"\n',
        "Cargo.lock": (
            'version = 4\n\n[[package]]\nname = "fpline-core"\nversion = "0.0.1"\n'
            '\n[[package]]\nname = "fpline-ratebase"\nversion = "0.0.1"\ndependencies = ["fpline-core"]\n'
            '\n[[package]]\nname = "fpline-unrelated"\nversion = "0.0.1"\n'
        ),
        "registries/build_profiles.toml": (
            'schema = 1\n[[profile]]\nid = "m0"\nbinaries = ["fpline-ratebase"]\n'
            'target_triple = "x86_64-unknown-linux-gnu"\nmilestone = "M0"\nfallbacks = []\n'
            'edge_classes_allowed = ["normal", "build"]\n[profile.features]\n[profile.process]\n'
            'fpline-ratebase = { os_user = "fpline", role = "cli", package = "fpline-ratebase", uses_runtime = false }\n'
        ),
        "crates/fpline-core/src/lib.rs": (
            "type Hidden = f64;\npub type PressureScalar = Hidden;\n"
            "mod scalar { pub type PressureScalar = f64; }\n"
            "pub use scalar::{PressureScalar as ExposedScalar};\n"
            "pub mod typed { pub struct ExposedScalar; }\n"
        ),
        "crates/fpline-ratebase/src/main.rs": (
            "pub fn pressure(value: fpline_core::PressureScalar) -> fpline_core::PressureScalar { value }\n"
            "pub fn exposed(value: fpline_core::ExposedScalar) -> fpline_core::ExposedScalar { value }\n"
            "pub struct ExposedScalar;\npub fn local(value: ExposedScalar) -> ExposedScalar { value }\n"
            "pub fn typed(value: fpline_core::typed::ExposedScalar) -> fpline_core::typed::ExposedScalar { value }\n"
            "pub struct OtherScalar;\npub fn unrelated(value: OtherScalar) -> OtherScalar { value }\nfn main() {}\n"
        ),
        "crates/fpline-unrelated/src/lib.rs": "pub type OtherScalar = f64;\n",
    }
    for crate in ("fpline-core", "fpline-ratebase", "fpline-unrelated"):
        dep = '\n[dependencies]\nfpline-core = { path = "../fpline-core" }\n' if crate == "fpline-ratebase" else ""
        locked_files[f"crates/{crate}/Cargo.toml"] = f'[package]\nname = "{crate}"\nversion = "0.0.1"\nedition = "2024"\n{dep}'
    for rel, body in locked_files.items():
        dest = locked_root / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(body, encoding="utf-8")
    for source, rel in [
        ("data/fixtures/bd-005/locks/stack_m0_three_rows.lock", "franken-stack.lock"),
        ("rust-toolchain.toml", "rust-toolchain.toml"),
        ("planning/draft/REGISTRIES.md", "planning/draft/REGISTRIES.md"),
        ("registries/budgets.toml", "registries/budgets.toml"),
    ]:
        dest = locked_root / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(fpath(source), dest)
    locked_inputs = {rel: tl.blake3_file(str(locked_root / rel)) for rel in locked_files}
    proc, exe, dt = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest, ["check-claims", "--root", str(locked_root), "--json"], REPO_ROOT
    )
    hits = [(v.get("code"), v.get("symbol"), v.get("float_ref")) for v in parse_json_out(proc).get("violations", [])]
    expected_hits = [("bare_float_signature", "pressure", "PressureScalar")] * 2 + [
        ("bare_float_signature", "exposed", "ExposedScalar")
    ] * 2
    alias_ok = proc.returncode == 1 and sorted(hits) == sorted(expected_hits)
    writer.emit(
        step="mutation.claim_dependency_alias", inputs=locked_inputs,
        expected={"t": "int", "v": "4", "src": "spec:BD-007"},
        observed={"t": "int", "v": str(len(hits))}, cmp_op="eq", verdict="PASS" if alias_ok else "FAIL",
        decision="caught" if alias_ok else "missed", reason=None if alias_ok else f"unexpected alias findings: {hits}",
        refusal=None, fault={"class": "claim_dependency_alias", "library": manifest_digest, "trial": 0,
                            "control": "xtask.check-claims" if alias_ok else "missed"},
        exec_rec=exe, elapsed_ms=dt,
    )
    proc, exe, dt = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest, ["check-flags", "--root", str(locked_root), "--live", "--json"], REPO_ROOT
    )
    active_report = parse_json_out(proc)
    active_static = active_report.get("witness") or {}
    active_rows = active_static.get("shipped_profiles", [])
    active_ok = (
        proc.returncode == 0 and active_static.get("eligible") is True
        and [row.get("profile_id") for row in active_rows] == ["m0"]
        and tl.BLAKE3_RE.fullmatch(active_rows[0].get("invocation_digest") or "") is not None
        and active_report.get("gate_file_04_filing_claim", {}).get("eligible") is True
    )
    writer.emit(
        step="stage.verified_locked_invocation", inputs=locked_inputs,
        expected={"t": "bool", "v": True, "src": "spec:BD-007"},
        observed={"t": "bool", "v": active_ok}, cmp_op="eq", verdict="PASS" if active_ok else "FAIL",
        decision="accept" if active_ok else "reject", reason=None if active_ok else bounded(f"{proc.stdout[:500]} {proc.stderr[:300]}"),
        refusal=None, fault=None, exec_rec=exe, elapsed_ms=dt, **STATIC_GATE,
    )
    active_cut = witness_cut(active_static)
    run_conj("locked_profile_conjunction", [active_static, {**w_golden, **active_cut}, {**w_fuzz, **active_cut}],
             True, None, 0, active_cut, ["m0"], locked_root)
    changed_invocation = {
        **active_static,
        "shipped_profiles": [{**row, "invocation_digest": zero_dig} for row in active_rows],
    }
    run_conj("neg_drifted_locked_invocation",
             [changed_invocation, {**w_golden, **active_cut}, {**w_fuzz, **active_cut}],
             False, "unverified_static_witness", 10, active_cut, ["m0"], locked_root)

    # A healthy K/E crate stays in the workspace while a second crate's manifest fails discovery.
    broken_crate = "fpline-broken-discovery"
    broken_manifest = os.path.join(tmp_root, "crates", broken_crate, "Cargo.toml")
    for action in ("read", "parse"):
        if action == "read":
            # A directory at the manifest path fails read_to_string even under a privileged runner.
            os.makedirs(broken_manifest)
        else:
            seed_crate_file(broken_crate, '[package]\nname = "unterminated', "Cargo.toml")

        for checker, pin in [("check-flags", registries_digest), ("check-claims", budgets_digest)]:
            proc, exe, dt = tl.run_binary(
                "xtask", XTASK_BIN, bin_digest, [checker, "--root", tmp_root, "--json"], REPO_ROOT
            )
            diagnostic = f"FAIL {checker}: failed to {action} crate manifest {broken_manifest}:"
            caught = proc.returncode == 1 and not proc.stdout.strip() and proc.stderr.startswith(diagnostic)
            writer.emit(
                step=f"negative.{checker.replace('-', '_')}_manifest_{action}",
                inputs={"registry": pin},
                expected={"t": "str", "v": f"manifest {action} error", "src": "spec:BD-007"},
                observed={"t": "str", "v": f"manifest {action} error" if caught else "missed"},
                cmp_op="eq", verdict="PASS" if caught else "FAIL",
                decision="caught" if caught else "missed",
                reason=None if caught else bounded(f"exit={proc.returncode} {proc.stderr[:350]}"),
                refusal=None,
                fault={
                    "class": f"manifest_{action}_{checker}",
                    "library": manifest_digest,
                    "trial": 1,
                    "control": f"{checker}.manifest_{action}" if caught else "missed",
                },
                exec_rec=exe, elapsed_ms=dt,
            )
        clear_crate(broken_crate)

finally:
    shutil.rmtree(tmp_root, ignore_errors=True)

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if receipt["verdict"] != "PASS":
    for rec in writer.records:
        if rec.get("verdict") != "PASS":
            print(
                f"NON-PASS seq={rec.get('seq')} step={rec.get('step')} verdict={rec.get('verdict')} reason={rec.get('reason')}",
                file=sys.stderr,
            )
    sys.exit(1)
