import json
import pathlib
import sys

(
    script_dir_s,
    repo_root_s,
    fixture_dir_s,
    xtask_bin_s,
    work_base_s,
    log_out_s,
    script_path_s,
) = sys.argv[1:8]

sys.path.insert(0, script_dir_s)
import testlog_v1 as tl  # noqa: E402

repo_root = pathlib.Path(repo_root_s)
fixture_dir = pathlib.Path(fixture_dir_s)
work_base = pathlib.Path(work_base_s)
xtask_bin = str(pathlib.Path(xtask_bin_s).resolve())
script_path = str(pathlib.Path(script_path_s).resolve())

bin_digest = tl.blake3_file(xtask_bin)
stack_lock_path = repo_root / "franken-stack.lock"
profiles_path = repo_root / "registries/build_profiles.toml"
toolchain_path = repo_root / "rust-toolchain.toml"
manifest_path = fixture_dir / "manifest.json"

stack_lock_digest = tl.blake3_file(str(stack_lock_path))
profiles_digest = tl.blake3_file(str(profiles_path))
toolchain_digest = tl.blake3_file(str(toolchain_path))
manifest_digest = tl.blake3_file(str(manifest_path))
manifest_doc = json.loads(manifest_path.read_text(encoding="utf-8"))

git_label, commit_dig = tl.commit_digest(
    str(repo_root),
    [stack_lock_digest, profiles_digest, manifest_digest],
)

writer = tl.TestlogWriter(
    bead="BD-005",
    repo_root=str(repo_root),
    script_path=script_path,
    build_profile="m0",
    start_inputs={
        "bin:xtask": bin_digest,
        "commit": commit_dig,
        "fixtures": manifest_digest,
        "mutation_library": manifest_digest,
        "registry": profiles_digest,
        "stack_lock": stack_lock_digest,
        "toolchain": toolchain_digest,
    },
    git_label=git_label,
)

REFUSAL_TITLES = {
    "FPLINE-REF-500": "StackLockMismatch",
    "FPLINE-REF-501": "SecondAsupersyncId",
    "FPLINE-REF-502": "CxOutsideConfined",
    "FPLINE-REF-507": "FoundationStale",
    "FPLINE-REF-509": "ToolchainMismatch",
}


def run_step(
    *,
    step: str,
    argv_tail: list[str],
    inputs: dict[str, str],
    expected_exit: int,
    expected_refusal: str | None = None,
    expected_warning_refusal: str | None = None,
    expected_diag: str | None = None,
    expected_inv_digest: str | None = None,
    extra_check=None,
    fault_class: str | None = None,
    fault_control: str | None = None,
    fixture_seed: str | None = None,
    cwd: pathlib.Path = repo_root,
):
    proc, exec_rec, elapsed_ms = tl.run_binary(
        "xtask", xtask_bin, bin_digest, argv_tail, str(cwd)
    )
    parsed = None
    if proc.stdout.strip():
        try:
            parsed = json.loads(proc.stdout.strip().splitlines()[-1])
        except Exception:
            parsed = None

    obs_refusals = parsed.get("refusal_codes", []) if isinstance(parsed, dict) else []
    obs_warn_refusals = parsed.get("warning_refusal_codes", []) if isinstance(parsed, dict) else []
    obs_diags = (
        [d.get("code", "") for d in parsed.get("diagnostics", []) if isinstance(d, dict)]
        if isinstance(parsed, dict)
        else []
    )
    obs_inv_digest = parsed.get("inventory_digest") if isinstance(parsed, dict) else None

    ok = proc.returncode == expected_exit
    if expected_refusal is not None and expected_refusal not in obs_refusals:
        ok = False
    if expected_warning_refusal is not None and expected_warning_refusal not in obs_warn_refusals:
        ok = False
    if expected_diag is not None and expected_diag not in obs_diags:
        ok = False
    if expected_inv_digest is not None and obs_inv_digest != expected_inv_digest:
        ok = False
    extra_err = None
    if ok and extra_check is not None:
        extra_ok, extra_err = extra_check(parsed, proc)
        if not extra_ok:
            ok = False

    verdict = "PASS" if ok else "FAIL"
    fired_ref = None
    if expected_refusal and expected_refusal in obs_refusals:
        fired_ref = {"code": expected_refusal, "title": REFUSAL_TITLES[expected_refusal]}
    elif obs_refusals:
        rc0 = obs_refusals[0]
        fired_ref = {"code": rc0, "title": REFUSAL_TITLES.get(rc0, "Refusal")}
    elif expected_warning_refusal and expected_warning_refusal in obs_warn_refusals:
        fired_ref = {
            "code": expected_warning_refusal,
            "title": REFUSAL_TITLES[expected_warning_refusal],
        }

    if fault_class is not None:
        if expected_warning_refusal is not None and expected_exit == 0:
            decision = "warned" if ok else "missed"
        elif expected_refusal is not None:
            decision = "refused" if ok else "missed"
        else:
            decision = "caught" if ok else "missed"
        fault_obj = {
            "class": fault_class,
            "control": fault_control if ok else "missed",
            "library": manifest_digest,
            "trial": 0,
        }
    else:
        decision = "accepted" if proc.returncode == 0 else "refused"
        fault_obj = None

    if expected_refusal is not None:
        exp_val = {
            "code": expected_refusal,
            "src": "spec:BD-005",
            "t": "refusal",
            "title": REFUSAL_TITLES[expected_refusal],
        }
    elif expected_warning_refusal is not None:
        exp_val = {
            "code": expected_warning_refusal,
            "src": "spec:BD-005",
            "t": "refusal",
            "title": REFUSAL_TITLES[expected_warning_refusal],
        }
    else:
        exp_val = {
            "of": "check_outcome",
            "src": "spec:BD-005",
            "t": "enum",
            "v": "admitted" if expected_exit == 0 else "rejected",
        }

    obs_map = {
        "diagnostics": {"t": "list", "v": [{"t": "str", "v": c} for c in sorted(set(obs_diags))]},
        "exit": {"t": "int", "v": str(proc.returncode)},
        "outcome": {
            "of": "check_outcome",
            "t": "enum",
            "v": "admitted" if proc.returncode == 0 else "rejected",
        },
    }
    if isinstance(obs_inv_digest, str) and obs_inv_digest:
        obs_map["inventory_digest"] = {"t": "digest", "v": obs_inv_digest}
    if isinstance(parsed, dict) and isinstance(parsed.get("stage_key"), str):
        obs_map["stage_key"] = {"t": "str", "v": parsed["stage_key"]}
    if isinstance(parsed, dict) and isinstance(parsed.get("second_identities"), list) and parsed["second_identities"]:
        obs_map["second_identities"] = {
            "t": "list",
            "v": [{"t": "str", "v": str(x)} for x in parsed["second_identities"]],
        }
    if isinstance(parsed, dict) and isinstance(parsed.get("violations"), list) and parsed["violations"]:
        v0 = parsed["violations"][0]
        obs_map["cx_location"] = {
            "t": "str",
            "v": f"{v0.get('crate')}:{v0.get('file')}:{v0.get('line')}:{v0.get('symbol')}",
        }

    reason = (
        None
        if ok
        else (
            extra_err
            or f"exit={proc.returncode} expected={expected_exit} refusals={obs_refusals} warns={obs_warn_refusals} diags={obs_diags} stderr={proc.stderr.strip()[:200]}"
        )[:512]
    )
    seed = (
        {"kind": "fixture", "value": fixture_seed}
        if fixture_seed is not None
        else {"kind": "none", "value": None}
    )

    writer.emit(
        step=step,
        inputs=inputs,
        expected=exp_val,
        observed={"t": "map", "v": obs_map},
        cmp_op="eq",
        verdict=verdict,
        decision=decision,
        reason=reason,
        refusal=fired_ref,
        fault=fault_obj,
        exec_rec=exec_rec,
        elapsed_ms=elapsed_ms,
        seed=seed,
    )
    return parsed, elapsed_ms


# ----------------------------------------------------------------------------
# 1. Generate per-profile inventory for `m0` and `m0-kill-fsql`, check golden parity
# ----------------------------------------------------------------------------
gen_m0_out = work_base / "m0_generated_inventory.json"
gen_kill_out = work_base / "m0_kill_fsql_generated_inventory.json"
three_row_lock = fixture_dir / "locks/stack_m0_three_rows.lock"
three_row_lock_digest = tl.blake3_file(str(three_row_lock))


def opt_blake3_file(path: Path) -> str:
    return tl.blake3_file(str(path)) if path.is_file() else tl.blake3_bytes(b"")
exp_m0_inv = manifest_doc["expected_inventories"]["m0"]["inventory_digest"]
exp_kill_inv = manifest_doc["expected_inventories"]["m0-kill-fsql"]["inventory_digest"]

run_step(
    step="inventory.generate_m0",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--fixture-root", str(fixture_dir),
        "--generate-inventory", str(gen_m0_out),
        "--json",
    ],
    inputs={
        "lock": tl.blake3_file(str(fixture_dir / "locks/m0.lock")),
        "metadata": tl.blake3_file(str(fixture_dir / "metadata/m0_clean.json")),
        "registry": profiles_digest,
        "stack_lock": three_row_lock_digest,
    },
    expected_exit=0,
    expected_inv_digest=exp_m0_inv,
    extra_check=lambda p, _: (
        gen_m0_out.is_file()
        and tl.blake3_file(str(gen_m0_out)) == tl.blake3_file(str(fixture_dir / "inventories/m0_golden.json")),
        "generated m0 inventory bytes differed from pinned golden",
    ),
    fixture_seed="m0_clean_inventory",
)

run_step(
    step="inventory.generate_m0_kill_fsql",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/m0_kill_fsql_clean.json"),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--fixture-root", str(fixture_dir),
        "--generate-inventory", str(gen_kill_out),
        "--json",
    ],
    inputs={
        "lock": tl.blake3_file(str(fixture_dir / "locks/m0-kill-fsql.lock")),
        "metadata": tl.blake3_file(str(fixture_dir / "metadata/m0_kill_fsql_clean.json")),
        "registry": profiles_digest,
        "stack_lock": three_row_lock_digest,
    },
    expected_exit=0,
    expected_inv_digest=exp_kill_inv,
    extra_check=lambda p, _: (
        gen_kill_out.is_file()
        and tl.blake3_file(str(gen_kill_out)) == tl.blake3_file(str(fixture_dir / "inventories/m0_kill_fsql_golden.json")),
        "generated m0-kill-fsql inventory bytes differed from pinned golden",
    ),
    fixture_seed="m0_kill_fsql_inventory",
)

# ----------------------------------------------------------------------------
# 2. Run `check-stack-lock` (show + live verify + fixture verify) and `check-cx`
# ----------------------------------------------------------------------------
root_cargo_text = (repo_root / "Cargo.toml").read_text(encoding="utf-8")
req_live_ids = {"FD-RUST-00", "FD-AS-00", "FD-FSQL-00"}
if "crates/fpline-core" in root_cargo_text:
    req_live_ids.add("FD-CORE-00")

run_step(
    step="stack.show_read_surface",
    argv_tail=["check-stack-lock", "--show", "--as-of", "2026-11-30", "--json"],
    inputs={"stack_lock": stack_lock_digest},
    expected_exit=0,
    extra_check=lambda p, _: (
        isinstance(p, dict)
        and p.get("schema") == 1
        and req_live_ids.issubset({r.get("id") for r in p.get("rows", []) if isinstance(r, dict)}),
        f"stack show must list schema=1 and required rows {sorted(req_live_ids)}",
    ),
)

run_step(
    step="live.stack_lock_verify",
    argv_tail=["check-stack-lock", "--verify", "--as-of", "2026-11-30", "--require-fresh", "--json"],
    inputs={"registry": profiles_digest, "stack_lock": stack_lock_digest, "toolchain": toolchain_digest},
    expected_exit=0,
)

_, t_stack_ms = run_step(
    step="profile.m0.verify",
    argv_tail=[
        "check-stack-lock",
        "--verify",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--inventory", str(gen_m0_out),
        "--receipt", str(fixture_dir / "receipts/m0_valid.json"),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--require-fresh",
        "--require-resolved-invocation",
        "--json",
    ],
    inputs={
        "inventory": opt_blake3_file(gen_m0_out),
        "lock": tl.blake3_file(str(fixture_dir / "locks/m0.lock")),
        "metadata": tl.blake3_file(str(fixture_dir / "metadata/m0_clean.json")),
        "receipt": tl.blake3_file(str(fixture_dir / "receipts/m0_valid.json")),
        "registry": profiles_digest,
        "stack_lock": three_row_lock_digest,
        "toolchain": toolchain_digest,
    },
    expected_exit=0,
    expected_inv_digest=exp_m0_inv,
    extra_check=lambda p, _: (
        isinstance(p, dict)
        and p.get("stage_key") == "M0/profile:m0"
        and "fplined" in (p.get("invoking_process") or {})
        and "fpline" in (p.get("invoking_process") or {})
        and "package-name heuristics" in (p.get("native_unsafe_evidence") or ""),
        "missing stage, process, or native evidence scope on profile receipt",
    ),
    fixture_seed="m0_clean_golden",
)

_, t_cx_ms = run_step(
    step="check_cx.clean_workspace",
    argv_tail=[
        "check-cx",
        "--source-root", str(fixture_dir / "sources/clean_workspace/crates"),
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--profiles", str(profiles_path),
        "--profile", "m0",
        "--fixture-root", str(fixture_dir),
        "--json",
    ],
    inputs={
        "metadata": tl.blake3_file(str(fixture_dir / "metadata/m0_clean.json")),
        "registry": profiles_digest,
        "source_runtime": tl.blake3_file(str(fixture_dir / "sources/clean_workspace/crates/fpline-runtime/src/lib.rs")),
        "source_simbridge": tl.blake3_file(str(fixture_dir / "sources/clean_workspace/crates/fpline-simbridge/src/lib.rs")),
        "source_tariff": tl.blake3_file(str(fixture_dir / "sources/clean_workspace/crates/fpline-tariff/src/lib.rs")),
    },
    expected_exit=0,
    fixture_seed="cx_clean_workspace",
)

combined_slo_ms = round(t_stack_ms + t_cx_ms, 3)
slo_ok = combined_slo_ms <= 10_000.0
writer.emit(
    step="slo.sub_05_combined_budget",
    inputs={"bin:xtask": bin_digest, "stack_lock": stack_lock_digest},
    expected={"src": "spec:SLO-SUB-05", "t": "int", "v": "10000"},
    observed={"t": "int", "v": str(int(round(combined_slo_ms)))},
    cmp_op="le",
    verdict="PASS" if slo_ok else "FAIL",
    decision="measured",
    reason=None if slo_ok else f"SLO-SUB-05 exceeded: {combined_slo_ms} ms > 10000 ms",
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=combined_slo_ms,
)

# ----------------------------------------------------------------------------
# 3. Seed every refusal and negative case in turn
# ----------------------------------------------------------------------------
run_step(
    step="mutation.pin_checksum_bitflip_500",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--lock", str(fixture_dir / "locks/bitflip_asupersync.lock"),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"lock": tl.blake3_file(str(fixture_dir / "locks/bitflip_asupersync.lock")), "stack_lock": three_row_lock_digest},
    expected_exit=8,
    expected_refusal="FPLINE-REF-500",
    expected_diag="pin_checksum_mismatch",
    fault_class="bd005.pin.checksum_bitflip",
    fault_control="xtask.check_stack_lock.checksum_pin",
    fixture_seed="pin_checksum_bitflip_500",
)

run_step(
    step="mutation.pin_wrong_source_500",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/wrong_source_git_asupersync.json"),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"metadata": tl.blake3_file(str(fixture_dir / "metadata/wrong_source_git_asupersync.json")), "stack_lock": three_row_lock_digest},
    expected_exit=8,
    expected_refusal="FPLINE-REF-500",
    expected_diag="pin_wrong_source",
    fault_class="bd005.pin.wrong_source",
    fault_control="xtask.check_stack_lock.posture_source",
    fixture_seed="pin_wrong_source_500",
)

run_step(
    step="mutation.pin_rev_mismatch_500",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/ancestor_fsqlite.json"),
        "--lock", str(fixture_dir / "locks/ancestor_fsqlite.lock"),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"lock": tl.blake3_file(str(fixture_dir / "locks/ancestor_fsqlite.lock")), "metadata": tl.blake3_file(str(fixture_dir / "metadata/ancestor_fsqlite.json"))},
    expected_exit=8,
    expected_refusal="FPLINE-REF-500",
    expected_diag="pin_rev_mismatch",
    fault_class="bd005.pin.ancestor_rev",
    fault_control="xtask.check_stack_lock.git_rev_pin",
    fixture_seed="pin_rev_mismatch_ancestor_500",
)

run_step(
    step="mutation.inventory_stale_500",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--lock", str(fixture_dir / "locks/m0_edited_stale.lock"),
        "--inventory", str(gen_m0_out),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"inventory": opt_blake3_file(gen_m0_out), "lock": tl.blake3_file(str(fixture_dir / "locks/m0_edited_stale.lock"))},
    expected_exit=8,
    expected_refusal="FPLINE-REF-500",
    expected_diag="inventory_stale",
    fault_class="bd005.inventory.stale_lock_edit",
    fault_control="xtask.check_stack_lock.inventory_freshness",
    fixture_seed="inventory_stale_500",
)

run_step(
    step="mutation.confined_to_breach_500",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/confined_to_breach.json"),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"metadata": tl.blake3_file(str(fixture_dir / "metadata/confined_to_breach.json")), "stack_lock": three_row_lock_digest},
    expected_exit=8,
    expected_refusal="FPLINE-REF-500",
    expected_diag="confined_to_breach",
    fault_class="bd005.confinement.fpline_claim_fsqlite",
    fault_control="xtask.check_stack_lock.confined_to",
    fixture_seed="confined_to_breach_500",
)

run_step(
    step="mutation.no_admission_route_500",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/no_admission_route.json"),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"metadata": tl.blake3_file(str(fixture_dir / "metadata/no_admission_route.json")), "stack_lock": three_row_lock_digest},
    expected_exit=8,
    expected_refusal="FPLINE-REF-500",
    expected_diag="no_admission_route",
    fault_class="bd005.inv_sub_15.unadmitted_crate",
    fault_control="xtask.check_stack_lock.admission_route",
    fixture_seed="no_admission_route_500",
)

run_step(
    step="mutation.second_identity_501",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/second_asupersync_id.json"),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"metadata": tl.blake3_file(str(fixture_dir / "metadata/second_asupersync_id.json")), "stack_lock": three_row_lock_digest},
    expected_exit=8,
    expected_refusal="FPLINE-REF-501",
    extra_check=lambda p, _: (
        isinstance(p, dict) and len(p.get("second_identities", [])) >= 2,
        "FPLINE-REF-501 must retain both resolved asupersync identities",
    ),
    fault_class="bd005.inv_sub_16.second_asupersync_id",
    fault_control="xtask.check_stack_lock.one_cx_identity",
    fixture_seed="second_identity_501",
)

run_step(
    step="mutation.cx_outside_confined_502",
    argv_tail=[
        "check-cx",
        "--source-root", str(fixture_dir / "sources/cx_outside_confined/crates"),
        "--json",
    ],
    inputs={"source": tl.blake3_file(str(fixture_dir / "sources/cx_outside_confined/crates/fpline-tariff/src/lib.rs"))},
    expected_exit=8,
    expected_refusal="FPLINE-REF-502",
    extra_check=lambda p, _: (
        isinstance(p, dict)
        and any(v.get("crate") == "fpline-tariff" and v.get("line") == 1 for v in p.get("violations", [])),
        "FPLINE-REF-502 must retain exact crate/file/line location",
    ),
    fault_class="bd005.d27.cx_in_k_crate",
    fault_control="xtask.check_cx.d27_confinement",
    fixture_seed="cx_outside_confined_502",
)

run_step(
    step="mutation.cx_alias_rename_502",
    argv_tail=[
        "check-cx",
        "--source-root", str(fixture_dir / "sources/cx_alias_rename/crates"),
        "--json",
    ],
    inputs={"source": tl.blake3_file(str(fixture_dir / "sources/cx_alias_rename/crates/fpline-tariff/src/lib.rs"))},
    expected_exit=8,
    expected_refusal="FPLINE-REF-502",
    fault_class="bd005.d27.cx_alias_rename",
    fault_control="xtask.check_cx.alias_invariance",
    fixture_seed="cx_alias_rename_invariance_502",
)

run_step(
    step="mutation.cx_fs_exec_outside_simbridge_502",
    argv_tail=[
        "check-cx",
        "--source-root", str(fixture_dir / "sources/fs_exec_outside_simbridge/crates"),
        "--json",
    ],
    inputs={"source": tl.blake3_file(str(fixture_dir / "sources/fs_exec_outside_simbridge/crates/fpline-runtime/src/lib.rs"))},
    expected_exit=8,
    expected_refusal="FPLINE-REF-502",
    fault_class="bd005.d27.fs_exec_outside_simbridge",
    fault_control="xtask.check_cx.d27_clause_4",
    fixture_seed="cx_fs_exec_outside_simbridge_502",
)

run_step(
    step="mutation.cx_franken_kernel_502",
    argv_tail=[
        "check-cx",
        "--source-root", str(fixture_dir / "sources/franken_kernel_cx/crates"),
        "--json",
    ],
    inputs={"source": tl.blake3_file(str(fixture_dir / "sources/franken_kernel_cx/crates/fpline-runtime/src/lib.rs"))},
    expected_exit=8,
    expected_refusal="FPLINE-REF-502",
    fault_class="bd005.d27.franken_kernel_cx",
    fault_control="xtask.check_cx.d27_clause_5",
    fixture_seed="cx_franken_kernel_forbidden_502",
)

run_step(
    step="mutation.cx_metadata_second_identity_501",
    argv_tail=[
        "check-cx",
        "--source-root", str(fixture_dir / "sources/clean_workspace/crates"),
        "--metadata", str(fixture_dir / "metadata/second_asupersync_id.json"),
        "--profiles", str(repo_root / "registries/build_profiles.toml"),
        "--profile", "m0",
        "--fixture-root", str(fixture_dir),
        "--json",
    ],
    inputs={
        "metadata": tl.blake3_file(str(fixture_dir / "metadata/second_asupersync_id.json")),
        "registry": profiles_digest,
    },
    expected_exit=8,
    expected_refusal="FPLINE-REF-501",
    extra_check=lambda p, _: (
        isinstance(p, dict) and len(p.get("identity_violations", [])) >= 1,
        "check-cx --metadata must populate identity_violations on second asupersync id",
    ),
    fault_class="bd005.inv_sub_16.check_cx_second_asupersync_id",
    fault_control="xtask.check_cx.single_identity",
    fixture_seed="cx_metadata_second_identity_501",
)

run_step(
    step="mutation.toolchain_drift_509",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--toolchain", str(fixture_dir / "toolchain/drifted_2026_09_15.toml"),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"stack_lock": three_row_lock_digest, "toolchain": tl.blake3_file(str(fixture_dir / "toolchain/drifted_2026_09_15.toml"))},
    expected_exit=8,
    expected_refusal="FPLINE-REF-509",
    expected_diag="toolchain_drift",
    fault_class="bd005.toolchain.fd_rust_00_drift",
    fault_control="xtask.check_stack_lock.toolchain_pin",
    fixture_seed="toolchain_drift_509",
)

run_step(
    step="mutation.stale_foundation_warn_507",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--as-of", "2026-12-15",
        "--json",
    ],
    inputs={"stack_lock": three_row_lock_digest, "toolchain": toolchain_digest},
    expected_exit=0,
    expected_warning_refusal="FPLINE-REF-507",
    fault_class="bd005.ob_pin.stale_cadence_warn",
    fault_control="xtask.check_stack_lock.ob_pin_cadence",
    fixture_seed="stale_foundation_warn_507",
)

run_step(
    step="mutation.stale_foundation_strict_507",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--as-of", "2026-12-15",
        "--require-fresh",
        "--json",
    ],
    inputs={"stack_lock": three_row_lock_digest, "toolchain": toolchain_digest},
    expected_exit=8,
    expected_refusal="FPLINE-REF-507",
    fault_class="bd005.ob_pin.stale_cadence_strict",
    fault_control="xtask.check_stack_lock.ob_pin_require_fresh",
    fixture_seed="stale_foundation_strict_507",
)

run_step(
    step="mutation.missing_required_row_500",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(fixture_dir / "locks/stack_missing_required_row.lock"),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"stack_lock": tl.blake3_file(str(fixture_dir / "locks/stack_missing_required_row.lock"))},
    expected_exit=8,
    expected_refusal="FPLINE-REF-500",
    expected_diag="missing_foundation_row",
    fault_class="bd005.lock.missing_required_row",
    fault_control="xtask.check_stack_lock.required_rows",
    fixture_seed="missing_required_row_500",
)

run_step(
    step="mutation.fd_core_00_crates_checksum_mismatch_500",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(fixture_dir / "locks/stack_with_fd_core_00.lock"),
        "--lock", str(fixture_dir / "locks/cargo_fd_core_00_bad_checksum.lock"),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={
        "lock": tl.blake3_file(str(fixture_dir / "locks/cargo_fd_core_00_bad_checksum.lock")),
        "stack_lock": tl.blake3_file(str(fixture_dir / "locks/stack_with_fd_core_00.lock")),
    },
    expected_exit=8,
    expected_refusal="FPLINE-REF-500",
    expected_diag="crate_pin_checksum_mismatch",
    fault_class="bd005.fd_core_00.cargo_lock_checksum_mismatch",
    fault_control="xtask.check_stack_lock.crates_cargo_lock_crosscheck",
    fixture_seed="fd_core_00_crates_checksum_mismatch_500",
)

run_step(
    step="mutation.ftui_executor_activation",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(fixture_dir / "locks/stack_with_ftui_row_allows_exec.lock"),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/ftui_asupersync_executor.json"),
        "--lock", str(fixture_dir / "locks/m0_with_ftui.lock"),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={
        "metadata": tl.blake3_file(str(fixture_dir / "metadata/ftui_asupersync_executor.json")),
        "stack_lock": tl.blake3_file(str(fixture_dir / "locks/stack_with_ftui_row_allows_exec.lock")),
    },
    expected_exit=1,
    expected_diag="accidental_ftui_executor_activation",
    fault_class="bd005.features.ftui_asupersync_executor",
    fault_control="xtask.check_stack_lock.check_features",
    fixture_seed="accidental_ftui_executor_isolated",
)

run_step(
    step="mutation.profile_unknown_fallback",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profiles", str(fixture_dir / "profiles/unknown_fallback.toml"),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"profiles": tl.blake3_file(str(fixture_dir / "profiles/unknown_fallback.toml"))},
    expected_exit=1,
    expected_diag="profile_schema_invalid",
    fault_class="bd005.schema.unknown_fallback",
    fault_control="xtask.check_stack_lock.profile_schema",
    fixture_seed="profile_schema_unknown_fallback",
)

run_step(
    step="mutation.profile_empty_scaffold",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profiles", str(repo_root / "data/fixtures/bd-001/build_profiles.toml"),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"profiles": tl.blake3_file(str(repo_root / "data/fixtures/bd-001/build_profiles.toml"))},
    expected_exit=1,
    expected_diag="missing_profile",
    fault_class="bd005.schema.empty_profile_scaffold",
    fault_control="xtask.check_stack_lock.profile_schema",
    fixture_seed="profile_empty_scaffold_rejected",
)

run_step(
    step="mutation.receipt_wrong_manifest",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--receipt", str(fixture_dir / "receipts/m0_wrong_manifest.json"),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"receipt": tl.blake3_file(str(fixture_dir / "receipts/m0_wrong_manifest.json"))},
    expected_exit=1,
    expected_diag="receipt_manifest_mismatch",
    fault_class="bd005.binding.wrong_manifest_digest",
    fault_control="xtask.check_stack_lock.receipt_binding",
    fixture_seed="receipt_wrong_manifest_rejected",
)

run_step(
    step="mutation.receipt_wrong_lock",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--receipt", str(fixture_dir / "receipts/m0_wrong_lock.json"),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"receipt": tl.blake3_file(str(fixture_dir / "receipts/m0_wrong_lock.json"))},
    expected_exit=1,
    expected_diag="receipt_lock_mismatch",
    fault_class="bd005.binding.wrong_lock_digest",
    fault_control="xtask.check_stack_lock.receipt_binding",
    fixture_seed="receipt_wrong_lock_rejected",
)

run_step(
    step="mutation.profile_lacks_invocation",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--require-resolved-invocation",
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"registry": profiles_digest, "stack_lock": three_row_lock_digest},
    expected_exit=1,
    expected_diag="profile_lacks_resolved_invocation",
    fault_class="bd005.binding.missing_resolved_invocation",
    fault_control="xtask.check_stack_lock.invocation_binding",
    fixture_seed="profile_lacks_resolved_invocation",
)

# Keep the approved profile, metadata, lock and graph fixed for each argv fault.
m0_receipt_path = fixture_dir / "receipts/m0_valid.json"
m0_receipt = json.loads(m0_receipt_path.read_bytes())
m0_argv = m0_receipt["cargo_argv"]
darwin_argv = m0_argv.copy()
darwin_argv[m0_argv.index("--target") + 1] = "aarch64-apple-darwin"
m0_profile_args = [
    "check-stack-lock",
    "--stack-lock", str(three_row_lock),
    "--profile", "m0",
    "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
    "--lock", str(fixture_dir / "locks/m0.lock"),
    "--fixture-root", str(fixture_dir),
    "--as-of", "2026-11-30",
    "--require-resolved-invocation",
    "--json",
]
m0_profile_inputs = {
    "registry": profiles_digest,
    "stack_lock": three_row_lock_digest,
    "metadata": tl.blake3_file(str(fixture_dir / "metadata/m0_clean.json")),
    "lock": tl.blake3_file(str(fixture_dir / "locks/m0.lock")),
}
for case, argv in [("wrong_invocation_target", darwin_argv), ("wrong_invocation_command", ["cargo", "--version"])]:
    path = work_base / f"{case}.json"
    path.write_text(tl.canonical_json({**m0_receipt, "cargo_argv": argv}) + "\n", encoding="utf-8")
    run_step(
        step=f"mutation.{case}",
        argv_tail=[*m0_profile_args, "--receipt", str(path)],
        inputs={**m0_profile_inputs, "receipt": tl.blake3_file(str(path))},
        expected_exit=1,
        expected_diag="profile_lacks_resolved_invocation",
        fault_class=f"bd005.binding.{case}",
        fault_control="xtask.check_stack_lock.invocation_binding",
        fixture_seed=case,
    )

run_step(
    step="mutation.profile_has_metadata_and_lock_but_no_receipt",
    argv_tail=m0_profile_args,
    inputs=m0_profile_inputs,
    expected_exit=1,
    expected_diag="profile_lacks_resolved_invocation",
    extra_check=lambda report, _: (
        isinstance(report, dict) and any(
            "--receipt" in diagnostic.get("detail", "") for diagnostic in report.get("diagnostics", [])
        ),
        "expected a refusal for the missing receipt",
    ),
    fault_class="bd005.binding.missing_receipt",
    fault_control="xtask.check_stack_lock.invocation_binding",
)

# With the valid Linux receipt unchanged, attach a macOS-only selector to its normal fsqlite edge.
m0_metadata = json.loads((fixture_dir / "metadata/m0_clean.json").read_bytes())
[projection] = [
    node for node in m0_metadata["resolve"]["nodes"] if "/fpline-projection#" in node["id"]
]
[fsqlite_edge] = [edge for edge in projection["deps"] if edge["name"] == "fsqlite"]
[normal_kind] = [kind for kind in fsqlite_edge["dep_kinds"] if kind["kind"] is None]
normal_kind["target"] = 'cfg(target_os = "macos")'
selector_metadata = work_base / "metadata_macos_selector.json"
selector_metadata.write_text(tl.canonical_json(m0_metadata) + "\n", encoding="utf-8")
selector_args = m0_profile_args.copy()
selector_args[selector_args.index("--metadata") + 1] = str(selector_metadata)

run_step(
    step="mutation.metadata_macos_edge_selector",
    argv_tail=[*selector_args, "--receipt", str(m0_receipt_path)],
    inputs={
        **m0_profile_inputs,
        "metadata": tl.blake3_file(str(selector_metadata)),
        "receipt": tl.blake3_file(str(m0_receipt_path)),
    },
    expected_exit=1,
    expected_diag="metadata_parse_error",
    extra_check=lambda report, _: (
        report.get("resolved_graph_digest") is None
        and report.get("inventory_digest") is None
        and any(
            diagnostic.get("code") == "metadata_parse_error"
            and all(
                token in diagnostic.get("detail", "")
                for token in ("unresolved_dep_target_selector", "fpline-projection", "fsqlite")
            )
            for diagnostic in report.get("diagnostics", [])
        ),
        "expected the unresolved target selector to reject the projection-to-fsqlite edge before hashing",
    ),
    fault_class="bd005.binding.unresolved_dep_target_selector",
    fault_control="xtask.check_stack_lock.target_closure",
)

m0_inventory = json.loads((fixture_dir / "inventories/m0_golden.json").read_bytes())
drifted_inventory = work_base / "inventory_wrong_target.json"
drifted_inventory.write_text(
    tl.canonical_json({**m0_inventory, "target_triple": "aarch64-apple-darwin"}) + "\n",
    encoding="utf-8",
)
run_step(
    step="mutation.inventory_target_drift",
    argv_tail=[*m0_profile_args, "--receipt", str(m0_receipt_path), "--inventory", str(drifted_inventory)],
    inputs={
        **m0_profile_inputs,
        "inventory": tl.blake3_file(str(drifted_inventory)),
        "receipt": tl.blake3_file(str(m0_receipt_path)),
    },
    expected_exit=8,
    expected_refusal="FPLINE-REF-500",
    expected_diag="inventory_profile_mismatch",
    extra_check=lambda report, _: (
        isinstance(report, dict) and any(
            "target_triple" in diagnostic.get("detail", "") for diagnostic in report.get("diagnostics", [])
        ),
        "expected the inventory refusal to name target_triple",
    ),
    fault_class="bd005.inventory.target_drift",
    fault_control="xtask.check_stack_lock.inventory_profile_binding",
)

# ----------------------------------------------------------------------------
# 4. Run KILL-FSQL fallback profile (lawful fsqlite absence -> PASS exit 0)
# ----------------------------------------------------------------------------
run_step(
    step="profile.m0_kill_fsql.verify",
    argv_tail=[
        "check-stack-lock",
        "--verify",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/m0_kill_fsql_clean.json"),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--inventory", str(gen_kill_out),
        "--receipt", str(fixture_dir / "receipts/m0_kill_fsql_valid.json"),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--require-fresh",
        "--require-resolved-invocation",
        "--json",
    ],
    inputs={
        "inventory": opt_blake3_file(gen_kill_out),
        "lock": tl.blake3_file(str(fixture_dir / "locks/m0-kill-fsql.lock")),
        "metadata": tl.blake3_file(str(fixture_dir / "metadata/m0_kill_fsql_clean.json")),
        "receipt": tl.blake3_file(str(fixture_dir / "receipts/m0_kill_fsql_valid.json")),
        "registry": profiles_digest,
        "stack_lock": three_row_lock_digest,
    },
    expected_exit=0,
    expected_inv_digest=exp_kill_inv,
    extra_check=lambda p, _: (
        isinstance(p, dict) and p.get("stage_key") == "M0/profile:m0-kill-fsql",
        "expected stage_key M0/profile:m0-kill-fsql",
    ),
    fixture_seed="m0_kill_fsql_lawful_absence",
)

# ----------------------------------------------------------------------------
# 5. Metamorphic invariance steps (package reordering + dev-only edge)
# ----------------------------------------------------------------------------
run_step(
    step="metamorphic.reordered_packages",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/m0_reordered.json"),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--inventory", str(gen_m0_out),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"inventory": opt_blake3_file(gen_m0_out), "metadata": tl.blake3_file(str(fixture_dir / "metadata/m0_reordered.json"))},
    expected_exit=0,
    expected_inv_digest=exp_m0_inv,
    fixture_seed="m0_reordered_metamorphic",
)

run_step(
    step="metamorphic.dev_only_edge",
    argv_tail=[
        "check-stack-lock",
        "--stack-lock", str(three_row_lock),
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/m0_with_dev_edge.json"),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--inventory", str(gen_m0_out),
        "--fixture-root", str(fixture_dir),
        "--as-of", "2026-11-30",
        "--json",
    ],
    inputs={"inventory": opt_blake3_file(gen_m0_out), "metadata": tl.blake3_file(str(fixture_dir / "metadata/m0_with_dev_edge.json"))},
    expected_exit=0,
    expected_inv_digest=exp_m0_inv,
    fixture_seed="m0_dev_edge_metamorphic",
)

# ----------------------------------------------------------------------------
# 6. Complete pinned BD-005 fixture suite check
# ----------------------------------------------------------------------------
run_step(
    step="fixtures.verify_suite",
    argv_tail=["check-stack-lock", "--verify-fixtures", str(fixture_dir), "--json"],
    inputs={"fixtures": manifest_digest, "stack_lock": stack_lock_digest},
    expected_exit=0,
    fixture_seed="bd005_manifest_v1",
)

# Resolve a real path-dependency graph in a scratch workspace. Only the selected
# profile roots may supply features to the shared dependency.
isolation = work_base / "isolated-workspace"
member_manifests = {}
for member in ["app", "shared", "extra", "unrelated"]:
    member_root = isolation / member
    (member_root / "src").mkdir(parents=True)
    target = "main.rs" if member in {"app", "unrelated"} else "lib.rs"
    source = "fn main() {}\n" if target == "main.rs" else "pub const VALUE: u8 = 1;\n"
    (member_root / "src" / target).write_text(source, encoding="utf-8")
    member_manifests[member] = member_root / "Cargo.toml"

(isolation / "Cargo.toml").write_text(
    '[workspace]\nresolver = "3"\nmembers = ["app", "shared", "extra", "unrelated"]\n', encoding="utf-8",
)
for name, path in member_manifests.items():
    text = f'[package]\nname = "fpline-probe-{name}"\nversion = "0.1.0"\nedition = "2024"\n'
    if name in {"app", "unrelated"}:
        text += '\n[dependencies]\nfpline-probe-shared = { path = "../shared" }\n'
    elif name == "shared":
        text += ('\n[dependencies]\nfpline-probe-extra = { path = "../extra", optional = true }\n'
                 '\n[features]\nextra = ["dep:fpline-probe-extra"]\n')
    path.write_text(text, encoding="utf-8")
lock = "version = 4\n"
for name, dependency in [("app", "shared"), ("extra", None), ("shared", "extra"), ("unrelated", "shared")]:
    lock += f'\n[[package]]\nname = "fpline-probe-{name}"\nversion = "0.1.0"\n'
    if dependency:
        lock += f'dependencies = ["fpline-probe-{dependency}"]\n'
(isolation / "Cargo.lock").write_text(lock, encoding="utf-8")
probe_profiles = isolation / "profiles.toml"
probe_profiles.write_text(
    'schema = 1\n[[profile]]\nid = "isolation-probe"\nbinaries = ["fpline-probe-app"]\n'
    'target_triple = "x86_64-unknown-linux-gnu"\nmilestone = "M0"\nfallbacks = []\n'
    'edge_classes_allowed = ["normal", "build"]\n[profile.features]\n[profile.process]\n'
    'fpline-probe-app = { package = "fpline-probe-app", os_user = "tester", role = "cli", uses_runtime = false }\n',
    encoding="utf-8",
)
probe_args = [
    "check-stack-lock", "--live", "--stack-lock", str(three_row_lock), "--toolchain", str(toolchain_path),
    "--profiles", str(probe_profiles), "--as-of", "2026-11-30", "--json",
]


def only_profile(result):
    profiles = (result or {}).get("profiles", [])
    return profiles[0] if len(profiles) == 1 else {}


def activates_extra(path):
    text = path.read_text(encoding="utf-8")
    path.write_text(
        text.replace('path = "../shared" }', 'path = "../shared", features = ["extra"] }'), encoding="utf-8",
    )


def isolated_pass(parsed, _proc, clean_digest=None):
    row = only_profile(parsed)
    inventory = row.get("inventory") or {}
    names = {p["name"] for p in inventory.get("packages", [])}
    ok = (
        row.get("verdict") == "PASS"
        and names == {"fpline-probe-app", "fpline-probe-shared"}
        and "--unit-graph" in row.get("unit_graph_invocation", "")
        and (clean_digest is None or row.get("inventory_digest") == clean_digest)
    )
    return ok, f"profile inventory leaked a feature or package: {row.get('diagnostics', [])}, {sorted(names)}"


for case in ["clean", "unrelated_feature", "selected_feature"]:
    if case == "unrelated_feature":
        activates_extra(member_manifests["unrelated"])
    elif case == "selected_feature":
        activates_extra(member_manifests["app"])
    if case == "selected_feature":
        def accept_expected_failure(parsed, _proc):
            row = only_profile(parsed)
            ok = row.get("verdict") == "FAIL" and any(
                diag.get("code") == "unadmitted_feature_activation" and diag.get("package") == "fpline-probe-shared"
                for diag in row.get("diagnostics", [])
            )
            return ok, f"selected root's unadmitted feature was not refused: {row.get('diagnostics', [])}"

        extra_check = accept_expected_failure
    elif case == "clean":
        extra_check = isolated_pass
    else:
        extra_check = lambda parsed, proc: isolated_pass(parsed, proc, baseline_digest)
    output, _ = run_step(
        step=f"isolated_live_graph.{case}", argv_tail=probe_args, cwd=isolation,
        inputs={"lock": tl.blake3_file(str(isolation / "Cargo.lock")),
                "profiles": tl.blake3_file(str(probe_profiles)),
                **{name: tl.blake3_file(str(path)) for name, path in member_manifests.items()}},
        expected_exit=1 if case == "selected_feature" else 0, extra_check=extra_check,
        fixture_seed=case,
    )
    if case == "clean":
        baseline_digest = only_profile(output).get("inventory_digest")

summary = writer.finish_and_write(log_out_s)
print(
    f"bd-005-stack-lock-cx.sh: {summary['verdict']} "
    f"(steps={summary['steps_total']}, pass={summary['steps_pass']}, fail={summary['steps_fail']}, "
    f"not_run={summary['steps_not_run']}, slo_sub_05_ms={combined_slo_ms}, "
    f"log={log_out_s}, log_digest={summary['log_digest']}, trace_digest={summary['trace_digest']})"
)
sys.exit(0 if summary["verdict"] == "PASS" else 1)
