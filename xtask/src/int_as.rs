#![forbid(unsafe_code)]

//! `xtask int-as` (`BD-238`, `INT-AS-001`, `§40.2–§40.3`, `§52.4`, `A-04`, `A-08`):
//! Per-BuildProfile, per-process isolated admission matrix runner emitting:
//! - typed `INT-AS-001` admission witnesses (coordinator decision D1) for `M0/profile:m0`
//!   and `M0/profile:m0-kill-fsql` (and future M1/M3 profiles);
//! - per-profile native/unsafe/FFI + deployed-parser inventory artifacts for `BD-103`
//!   (`GATE-SEC-01`, coordinator decision D2).
//!
//! Never accepts workspace-unified invocations as profile evidence. Reuses `check_deps`,
//! `check_stack_lock`, `check_cx`, and `profile_activation` directly with zero duplication.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::check_cx::{
    REFUSAL_CX_OUTSIDE_CONFINED, jobj, jnum, jstr, jstr_arr, scan_cx_directory,
};
use crate::check_deps::{
    BuildProfile, CargoMetadata, FD_AS_00_CHECKSUM, L4_UNCONDITIONAL_BANS,
    REFUSAL_SECOND_ASUPERSYNC_ID, l4_foundation_wrapped, l4_foundation_wrappers, load_cargo_lock,
    normalize_git_url, parse_build_profiles_toml, parse_cargo_metadata_json, parse_git_source_rev,
};
use crate::check_stack_lock::{
    FD_FSQL_00_FLOOR_REV, REFUSAL_STACK_LOCK_MISMATCH, REFUSAL_TOOLCHAIN_MISMATCH, StackLock,
    parse_stack_lock_toml, parse_toolchain_channel, verify_live_profile_invocation,
};
use crate::hash::blake3;
use crate::json::Json;
use crate::profile_activation::load_locked_workspace_metadata;
use crate::toml_lite::{self, Value};

pub const NATIVE_INVENTORY_DETECTION_VER: &str = "int-as-native-inv/1";

/// §40.3 / §52.4 INT-AS-001 forbidden runtimes in any production normal or build closure.
pub const INT_AS_FORBIDDEN_RUNTIMES: &[&str] = &[
    "tokio",
    "hyper",
    "reqwest",
    "axum",
    "rusqlite",
    "sqlx",
    "async-std",
    "smol",
];

#[derive(Debug, Clone)]
pub struct EvalContext<'a> {
    pub profile: &'a BuildProfile,
    pub meta: &'a CargoMetadata,
    pub stack_lock: &'a StackLock,
    pub stack_lock_digest: String,
    pub toolchain_channel: &'a str,
    pub cargo_lock_checksums: &'a BTreeMap<(String, String, String), String>,
    pub cargo_lock_digest: String,
    pub invocation_mode: &'a str,
    pub argv_digest: String,
    pub cargo_version: String,
    pub determinism_lane: String,
    pub expected_row_digest: Option<&'a str>,
    pub cx_scan_root: Option<&'a Path>,
    pub fuzz_targets_toml: Option<&'a str>,
    pub log_digest: Option<&'a str>,
}

#[derive(Debug, Clone)]
pub struct IntAsOutcome {
    pub profile_id: String,
    pub stage: String,
    pub passed: bool,
    pub refusal_codes: BTreeSet<String>,
    pub failures: Vec<String>,
    pub witness: Json,
    pub native_inventory: Json,
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut profile_id: Option<String> = None;
    let mut all_profiles = false;
    let mut lane = detect_lane();
    let mut out_dir: Option<PathBuf> = None;
    let mut fixture_meta: Option<PathBuf> = None;
    let mut profiles_path: Option<PathBuf> = None;
    let mut stack_lock_path: Option<PathBuf> = None;
    let mut toolchain_path: Option<PathBuf> = None;
    let mut cargo_lock_path: Option<PathBuf> = None;
    let mut fuzz_targets_path: Option<PathBuf> = None;
    let mut cx_root_override: Option<PathBuf> = None;
    let mut invocation_mode = "isolated".to_owned();
    let mut expected_row_digest: Option<String> = None;
    let mut log_digest: Option<String> = None;
    let mut json_mode = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" if i + 1 < args.len() => {
                root = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--profile" if i + 1 < args.len() => {
                profile_id = Some(args[i + 1].clone());
                i += 2;
            }
            "--all" => {
                all_profiles = true;
                i += 1;
            }
            "--lane" if i + 1 < args.len() => {
                lane = args[i + 1].clone();
                i += 2;
            }
            "--out-dir" if i + 1 < args.len() => {
                out_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--fixture" if i + 1 < args.len() => {
                fixture_meta = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--profiles" if i + 1 < args.len() => {
                profiles_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--stack-lock" if i + 1 < args.len() => {
                stack_lock_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--toolchain" if i + 1 < args.len() => {
                toolchain_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--cargo-lock" if i + 1 < args.len() => {
                cargo_lock_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--fuzz-targets" if i + 1 < args.len() => {
                fuzz_targets_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--check-cx-root" if i + 1 < args.len() => {
                cx_root_override = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--invocation-mode" if i + 1 < args.len() => {
                invocation_mode = args[i + 1].clone();
                i += 2;
            }
            "--expected-row-digest" if i + 1 < args.len() => {
                expected_row_digest = Some(args[i + 1].clone());
                i += 2;
            }
            "--log-digest" if i + 1 < args.len() => {
                log_digest = Some(args[i + 1].clone());
                i += 2;
            }
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "-h" | "--help" => {
                eprintln!(
                    "Usage: xtask int-as [--root <dir>] [--profile <id> | --all] [--lane <x86_64-linux|aarch64-darwin>]\n  \
                     [--out-dir <dir>] [--fixture <metadata.json>] [--profiles <toml>] [--stack-lock <lock>]\n  \
                     [--toolchain <toml>] [--cargo-lock <lock>] [--fuzz-targets <toml>] [--check-cx-root <dir>]\n  \
                     [--invocation-mode <isolated|workspace-union>] [--expected-row-digest <blake3:...>] [--log-digest <blake3:...>] [--json]"
                );
                return ExitCode::SUCCESS;
            }
            bad => {
                eprintln!("int-as: unexpected argument `{bad}`");
                return ExitCode::from(2);
            }
        }
    }

    let p_path = profiles_path.unwrap_or_else(|| root.join("registries/build_profiles.toml"));
    let sl_path = stack_lock_path.unwrap_or_else(|| root.join("franken-stack.lock"));
    let tc_path = toolchain_path.unwrap_or_else(|| root.join("rust-toolchain.toml"));
    let cl_path = cargo_lock_path.unwrap_or_else(|| root.join("Cargo.lock"));
    let explicit_fuzz_targets = fuzz_targets_path.is_some();
    let ft_path = fuzz_targets_path.unwrap_or_else(|| root.join("registries/fuzz_targets.toml"));

    let profiles_src = match fs::read_to_string(&p_path) {
        Ok(s) => s,
        Err(e) => return emit_err(json_mode, format!("read {}: {e}", p_path.display())),
    };
    let manifest = match parse_build_profiles_toml(&profiles_src) {
        Ok(m) => m,
        Err(e) => return emit_err(json_mode, format!("parse build_profiles.toml: {e}")),
    };
    let sl_src = match fs::read_to_string(&sl_path) {
        Ok(s) => s,
        Err(e) => return emit_err(json_mode, format!("read {}: {e}", sl_path.display())),
    };
    let stack_lock = match parse_stack_lock_toml(&sl_src) {
        Ok(s) => s,
        Err(e) => return emit_err(json_mode, format!("parse franken-stack.lock: {e}")),
    };
    let tc_src = match fs::read_to_string(&tc_path) {
        Ok(s) => s,
        Err(e) => return emit_err(json_mode, format!("read {}: {e}", tc_path.display())),
    };
    let tc_channel = match parse_toolchain_channel(&tc_src) {
        Ok(c) => c,
        Err(e) => return emit_err(json_mode, format!("parse rust-toolchain.toml: {e}")),
    };
    let (cl_checksums, cargo_lock_digest) = match load_cargo_lock(&cl_path) {
        Ok(pair) => pair,
        Err(e) => return emit_err(json_mode, format!("parse Cargo.lock: {e}")),
    };
    let fuzz_toml = if explicit_fuzz_targets || ft_path.exists() {
        let src = match fs::read_to_string(&ft_path) {
            Ok(s) => s,
            Err(e) => return emit_err(json_mode, format!("read {}: {e}", ft_path.display())),
        };
        if let Err(e) = toml_lite::parse(&src) {
            return emit_err(json_mode, format!("parse {}: {e}", ft_path.display()));
        }
        Some(src)
    } else {
        None
    };
    let stack_lock_digest = blake3::prefixed_digest(sl_src.as_bytes());
    let cx_root = cx_root_override.unwrap_or_else(|| root.join("crates"));

    if fixture_meta.is_some() && all_profiles {
        return emit_err(
            json_mode,
            "int-as --fixture cannot be combined with --all; specify --profile <id>".into(),
        );
    }
    if fixture_meta.is_some() && profile_id.is_none() {
        return emit_err(
            json_mode,
            "int-as --fixture requires --profile <id>".into(),
        );
    }

    let selected: Vec<&BuildProfile> = if let Some(ref pid) = profile_id {
        let Some(p) = manifest.profiles.get(pid) else {
            return emit_err(
                json_mode,
                format!("unregistered profile `{pid}` (not declared in build_profiles.toml)"),
            );
        };
        vec![p]
    } else {
        let _ = all_profiles;
        manifest.profiles.values().collect()
    };

    let cargo_version = detect_cargo_version();
    let mut outcomes = Vec::new();
    let mut all_ok = true;

    if let Some(fix_path) = fixture_meta {
        let fix_src = match fs::read_to_string(&fix_path) {
            Ok(s) => s,
            Err(e) => return emit_err(json_mode, format!("read fixture {}: {e}", fix_path.display())),
        };
        let meta = match parse_cargo_metadata_json(&fix_src, fix_path.parent()) {
            Ok(m) => m,
            Err(e) => return emit_err(json_mode, format!("parse fixture metadata: {e}")),
        };
        let prof = selected[0];
        let argv_digest = blake3::prefixed_digest(
            format!("fixture:{}:{}", invocation_mode, fix_path.display()).as_bytes(),
        );
        let outcome = evaluate_profile_witness(&EvalContext {
            profile: prof,
            meta: &meta,
            stack_lock: &stack_lock,
            stack_lock_digest: stack_lock_digest.clone(),
            toolchain_channel: &tc_channel,
            cargo_lock_checksums: &cl_checksums,
            cargo_lock_digest: cargo_lock_digest.clone(),
            invocation_mode: &invocation_mode,
            argv_digest,
            cargo_version: cargo_version.clone(),
            determinism_lane: lane.clone(),
            expected_row_digest: expected_row_digest.as_deref(),
            cx_scan_root: cx_root.is_dir().then_some(cx_root.as_path()),
            fuzz_targets_toml: fuzz_toml.as_deref(),
            log_digest: log_digest.as_deref(),
        });
        if !outcome.passed {
            all_ok = false;
        }
        outcomes.push(outcome);
    } else {
        let catalog = match load_locked_workspace_metadata(&root) {
            Ok(c) => c,
            Err(e) => return emit_err(json_mode, format!("load workspace metadata: {e}")),
        };
        for prof in selected {
            let (meta, inv_digest) = match verify_live_profile_invocation(
                &root,
                &profiles_src,
                &manifest,
                prof,
                &catalog,
            ) {
                Ok(pair) => pair,
                Err(e) => {
                    return emit_err(
                        json_mode,
                        format!("isolated invocation for profile `{}` failed: {e}", prof.id),
                    );
                }
            };
            let outcome = evaluate_profile_witness(&EvalContext {
                profile: prof,
                meta: &meta,
                stack_lock: &stack_lock,
                stack_lock_digest: stack_lock_digest.clone(),
                toolchain_channel: &tc_channel,
                cargo_lock_checksums: &cl_checksums,
                cargo_lock_digest: cargo_lock_digest.clone(),
                invocation_mode: &invocation_mode,
                argv_digest: inv_digest,
                cargo_version: cargo_version.clone(),
                determinism_lane: lane.clone(),
                expected_row_digest: expected_row_digest.as_deref(),
                cx_scan_root: cx_root.is_dir().then_some(cx_root.as_path()),
                fuzz_targets_toml: fuzz_toml.as_deref(),
                log_digest: log_digest.as_deref(),
            });
            if !outcome.passed {
                all_ok = false;
            }
            outcomes.push(outcome);
        }
    }

    if let Some(dir) = out_dir {
        if let Err(e) = fs::create_dir_all(&dir) {
            return emit_err(json_mode, format!("create {}: {e}", dir.display()));
        }
        for o in &outcomes {
            let wp = dir.join(format!("witness_{}.json", o.profile_id));
            let ip = dir.join(format!("native_inventory_{}.json", o.profile_id));
            if let Err(e) = fs::write(&wp, format!("{}\n", o.witness.to_canonical_json())) {
                return emit_err(json_mode, format!("write {}: {e}", wp.display()));
            }
            if let Err(e) = fs::write(&ip, format!("{}\n", o.native_inventory.to_canonical_json())) {
                return emit_err(json_mode, format!("write {}: {e}", ip.display()));
            }
        }
    }

    let summary = jobj(vec![
        ("gate", jstr("INT-AS-001")),
        ("lane", jstr(&lane)),
        ("passed", Json::Bool(all_ok)),
        (
            "profiles_checked",
            jnum(outcomes.len()),
        ),
        (
            "witnesses",
            Json::Array(outcomes.iter().map(|o| o.witness.clone()).collect()),
        ),
        (
            "native_inventories",
            Json::Array(outcomes.iter().map(|o| o.native_inventory.clone()).collect()),
        ),
    ]);

    if json_mode {
        println!("{}", summary.to_canonical_json());
    } else {
        for o in &outcomes {
            let refs = if o.refusal_codes.is_empty() {
                String::new()
            } else {
                format!(
                    " refusals={}",
                    o.refusal_codes.iter().cloned().collect::<Vec<_>>().join(",")
                )
            };
            println!(
                "int-as {} ({}): {}{refs}",
                o.profile_id,
                o.stage,
                if o.passed { "PASS" } else { "FAIL" }
            );
            for f in &o.failures {
                eprintln!("  - {f}");
            }
        }
    }

    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(8)
    }
}

fn emit_err(json_mode: bool, msg: String) -> ExitCode {
    if json_mode {
        let obj = jobj(vec![
            ("gate", jstr("INT-AS-001")),
            ("passed", Json::Bool(false)),
            ("error", jstr(msg)),
        ]);
        println!("{}", obj.to_canonical_json());
    } else {
        eprintln!("int-as FAIL: {msg}");
    }
    ExitCode::from(1)
}

fn detect_lane() -> String {
    if cfg!(target_os = "macos") && cfg!(target_arch = "aarch64") {
        "aarch64-darwin".into()
    } else {
        "x86_64-linux".into()
    }
}

fn detect_cargo_version() -> String {
    Command::new("cargo")
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_else(|| "cargo-unknown".into())
}

/// Core pure admission evaluator for one BuildProfile (used by BOTH live and fixture modes).
pub fn evaluate_profile_witness(ctx: &EvalContext<'_>) -> IntAsOutcome {
    let profile = ctx.profile;
    let stage = format!("{}/profile:{}", profile.milestone, profile.id);
    let row_digest = profile.row_digest();
    let mut failures = Vec::new();
    let mut refusals = BTreeSet::new();

    // 1. Reject workspace-unified invocation (A-04 / C-36)
    if ctx.invocation_mode != "isolated" {
        failures.push(format!(
            "workspace-unified or non-isolated invocation `{}` is inadmissible as INT-AS-001 profile evidence",
            ctx.invocation_mode
        ));
    }

    // 2. Declared BuildProfile row digest binding (rejects swapped normal/fallback digest)
    if let Some(exp_dig) = ctx.expected_row_digest
        && exp_dig != row_digest
    {
        refusals.insert(REFUSAL_STACK_LOCK_MISMATCH.into());
        failures.push(format!(
            "declared build_profiles_row_digest mismatch for `{}`: expected `{exp_dig}`, actual `{row_digest}`",
            profile.id
        ));
    }

    // 3. Toolchain check (FPLINE-REF-509 ToolchainMismatch) against FD-RUST-00 and FD-AS-00
    for row_id in ["FD-RUST-00", "FD-AS-00"] {
        if let Some(row) = ctx.stack_lock.rows.get(row_id)
            && !row.toolchain.is_empty()
            && row.toolchain != ctx.toolchain_channel
        {
            refusals.insert(REFUSAL_TOOLCHAIN_MISMATCH.into());
            failures.push(format!(
                "{REFUSAL_TOOLCHAIN_MISMATCH}: rust-toolchain.toml `{}` != franken-stack.lock {row_id} `{}`",
                ctx.toolchain_channel, row.toolchain
            ));
        }
    }

    // 4. Pin expectations from franken-stack.lock
    let fd_as = ctx.stack_lock.rows.get("FD-AS-00");
    let expected_as_checksum = fd_as
        .map(|r| r.checksum.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(FD_AS_00_CHECKSUM);
    // BD-950 (owner decision 2026-12-25): a `consume-git` FD-AS-00 row pins the exact repository and 40-hex rev,
    // and a git source carries no crates.io checksum. Any other posture keeps the crates.io checksum rule.
    let expected_as_git = fd_as
        .filter(|r| r.posture == "consume-git")
        .map(|r| (normalize_git_url(&r.source), r.git_rev.as_str()));
    let expected_as_ver = fd_as
        .map(|r| r.pin.trim_start_matches('='))
        .filter(|s| !s.is_empty())
        .unwrap_or("0.7.0");
    let expected_fsql_rev = ctx
        .stack_lock
        .rows
        .get("FD-FSQL-00")
        .map(|r| r.git_rev.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(FD_FSQL_00_FLOOR_REV);

    let kill_fsql = profile.fallbacks.iter().any(|f| f == "KILL-FSQL");
    let fsqlite_feature_requested = profile.features.values().any(|fs| {
        fs.iter()
            .any(|f| f.contains("fsqlite") && !f.contains("segments"))
    });
    let allow_fsqlite = !kill_fsql && fsqlite_feature_requested;
    let allow_fnx = matches!(profile.milestone.as_str(), "M3" | "M4" | "M5" | "M6");

    let forbidden_runtimes: BTreeSet<&str> = INT_AS_FORBIDDEN_RUNTIMES.iter().copied().collect();
    let l4_only_bans: BTreeSet<&str> = L4_UNCONDITIONAL_BANS
        .iter()
        .copied()
        .filter(|b| !forbidden_runtimes.contains(b))
        .collect();

    // 5. Per-process transitive normal+build graph walk & Checks (a), (b), (c), accidental features
    let mut process_reports = Vec::new();
    let mut all_closure_edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut all_resolved_features: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut any_fsqlite_linked = false;

    for (binary, spec) in &profile.process {
        let root_id = match ctx.meta.profile_package_id(&spec.package) {
            Ok(id) => id.to_owned(),
            Err(e) => {
                failures.push(format!("process `{binary}` ({}): {e}", spec.package));
                continue;
            }
        };
        let (proc_edges, proc_paths) = collect_process_production_closure(ctx.meta, &root_id);

        let mut asupersync_ids = BTreeSet::new();
        let mut fsqlite_ids = BTreeSet::new();
        let mut fnx_ids = BTreeSet::new();
        let mut forbidden_hits = BTreeSet::new();
        let mut forbidden_runtime_hits = BTreeSet::new();
        let mut l4_ban_hits = BTreeSet::new();
        let mut feature_violations = BTreeSet::new();

        for (pkg_id, classes) in &proc_edges {
            all_closure_edges
                .entry(pkg_id.clone())
                .or_default()
                .extend(classes.iter().cloned());

            let Some(pkg) = ctx.meta.packages.get(pkg_id) else {
                continue;
            };
            let mut feats = ctx
                .meta
                .resolve_nodes
                .get(pkg_id)
                .map(|n| n.features.clone())
                .unwrap_or_default();
            feats.sort();
            feats.dedup();
            all_resolved_features.insert(pkg_id.clone(), feats.clone());

            // Check (a): asupersync identity & checksum pin
            if pkg.name == "asupersync" {
                asupersync_ids.insert(pkg.id.clone());
                let from_crates_io = pkg
                    .source
                    .as_deref()
                    .is_some_and(|s| s.starts_with("registry+"));
                let obs_checksum = pkg.checksum.as_deref().or_else(|| {
                    pkg.source.as_ref().and_then(|src| {
                        ctx.cargo_lock_checksums
                            .get(&(pkg.name.clone(), pkg.version.clone(), src.clone()))
                            .map(String::as_str)
                    })
                });
                let identity_ok = match &expected_as_git {
                    Some((repo, rev)) => {
                        pkg.source
                            .as_deref()
                            .and_then(|s| parse_git_source_rev(s).ok())
                            .is_some_and(|(r, v)| r == *repo && v == *rev)
                            && obs_checksum.is_none()
                    }
                    None => from_crates_io && obs_checksum == Some(expected_as_checksum),
                };
                if !identity_ok || pkg.version != expected_as_ver {
                    let expected = match &expected_as_git {
                        Some((repo, rev)) => format!("git {repo} rev {rev}, no checksum"),
                        None => format!("crates.io {expected_as_ver} {expected_as_checksum}"),
                    };
                    refusals.insert(REFUSAL_STACK_LOCK_MISMATCH.into());
                    failures.push(format!(
                        "{REFUSAL_STACK_LOCK_MISMATCH}: process `{binary}` resolved asupersync `{}` version `{}` source `{:?}` checksum `{:?}` (expected {expected}, version {expected_as_ver})",
                        pkg.id, pkg.version, pkg.source, obs_checksum
                    ));
                }
                if feats.iter().any(|f| f == "nightly-outcome-try") {
                    feature_violations.insert("asupersync/nightly-outcome-try".to_owned());
                    failures.push(format!(
                        "process `{binary}` activated unadmitted `asupersync/nightly-outcome-try`"
                    ));
                }
            }

            // Check (b): fsqlite & fnx admission (including companion fsqlite-* crates)
            if pkg.name == "fsqlite" || pkg.name.starts_with("fsqlite-") {
                if pkg.name == "fsqlite" {
                    fsqlite_ids.insert(pkg.id.clone());
                    any_fsqlite_linked = true;
                }
                if !allow_fsqlite {
                    failures.push(format!(
                        "process `{binary}` in profile `{}` links fsqlite crate `{}` where KILL-FSQL or profile policy requires fsqlite absent",
                        profile.id, pkg.id
                    ));
                } else {
                    let rev_ok = pkg
                        .source
                        .as_deref()
                        .and_then(|s| parse_git_source_rev(s).ok())
                        .is_some_and(|(_, rev)| rev == expected_fsql_rev);
                    if !rev_ok {
                        refusals.insert(REFUSAL_STACK_LOCK_MISMATCH.into());
                        failures.push(format!(
                            "{REFUSAL_STACK_LOCK_MISMATCH}: process `{binary}` fsqlite `{}` source `{:?}` does not match FD-FSQL-00 rev `{expected_fsql_rev}`",
                            pkg.id, pkg.source
                        ));
                    }
                }
            }
            if pkg.name == "fnx" || pkg.name.starts_with("fnx-") || pkg.name == "franken_networkx" {
                fnx_ids.insert(pkg.id.clone());
                if !allow_fnx {
                    failures.push(format!(
                        "process `{binary}` in pre-M3 profile `{}` links fnx crate `{}` before admission",
                        profile.id, pkg.name
                    ));
                }
            }

            // Check (c): forbidden runtimes (INT-AS-001(c)) & wider L-4 bans across normal AND build closure
            let lower_name = pkg.name.to_ascii_lowercase();
            let path_str = proc_paths
                .get(pkg_id)
                .map(String::as_str)
                .unwrap_or(pkg.name.as_str());
            if forbidden_runtimes.contains(lower_name.as_str()) {
                let cls_list: Vec<String> = classes.iter().cloned().collect();
                let hit = format!("{}({}) via {path_str}", pkg.name, cls_list.join("+"));
                forbidden_hits.insert(hit.clone());
                forbidden_runtime_hits.insert(hit.clone());
                failures.push(format!(
                    "process `{binary}` in profile `{}` reached forbidden runtime `{hit}`",
                    profile.id
                ));
            } else if (l4_only_bans.contains(lower_name.as_str())
                || l4_foundation_wrappers(&lower_name).is_some())
                && !l4_foundation_wrapped(
                    ctx.meta,
                    &|id: &str| proc_edges.contains_key(id),
                    pkg_id,
                    false,
                )
            {
                // BD-950: a wrapped ban (rand, nkeys) passes only where every dependent is a foundation wrapper.
                let cls_list: Vec<String> = classes.iter().cloned().collect();
                let hit = format!("{}({}) via {path_str}", pkg.name, cls_list.join("+"));
                forbidden_hits.insert(hit.clone());
                l4_ban_hits.insert(hit.clone());
                failures.push(format!(
                    "process `{binary}` in profile `{}` reached L-4 banned crate `{hit}`",
                    profile.id
                ));
            }

            // Accidental ftui asupersync-executor activation (A-08 / §40.3)
            if (pkg.name.starts_with("ftui") || pkg.name.starts_with("franken-tui"))
                && feats.iter().any(|f| f == "asupersync-executor")
            {
                let v = format!("{}/asupersync-executor", pkg.name);
                feature_violations.insert(v.clone());
                failures.push(format!(
                    "process `{binary}` accidentally activated `{v}` (OPEN-SUB-5 violation)"
                ));
            }
        }

        // Enforce Check (a) count rules
        if spec.uses_runtime && asupersync_ids.is_empty() {
            failures.push(format!(
                "runtime process `{binary}` in profile `{}` resolved 0 asupersync identities (expected 1)",
                profile.id
            ));
        }
        if asupersync_ids.len() > 1 {
            refusals.insert(REFUSAL_SECOND_ASUPERSYNC_ID.into());
            failures.push(format!(
                "{REFUSAL_SECOND_ASUPERSYNC_ID}: process `{binary}` resolved {} asupersync identities: {:?}",
                asupersync_ids.len(),
                asupersync_ids
            ));
        }
        if fsqlite_ids.len() > 1 {
            refusals.insert(REFUSAL_SECOND_ASUPERSYNC_ID.into());
            failures.push(format!(
                "process `{binary}` resolved {} fsqlite identities (at most 1 allowed)",
                fsqlite_ids.len()
            ));
        }
        if fnx_ids.len() > 1 {
            failures.push(format!(
                "process `{binary}` resolved {} fnx identities (at most 1 allowed)",
                fnx_ids.len()
            ));
        }

        process_reports.push(jobj(vec![
            ("asupersync_ids", jstr_arr(&asupersync_ids.into_iter().collect::<Vec<_>>())),
            ("binary", jstr(binary)),
            ("feature_violations", jstr_arr(&feature_violations.into_iter().collect::<Vec<_>>())),
            ("fnx_ids", jstr_arr(&fnx_ids.into_iter().collect::<Vec<_>>())),
            ("forbidden_hits", jstr_arr(&forbidden_hits.into_iter().collect::<Vec<_>>())),
            ("forbidden_runtime_hits", jstr_arr(&forbidden_runtime_hits.into_iter().collect::<Vec<_>>())),
            ("fsqlite_ids", jstr_arr(&fsqlite_ids.into_iter().collect::<Vec<_>>())),
            ("l4_ban_hits", jstr_arr(&l4_ban_hits.into_iter().collect::<Vec<_>>())),
            ("package", jstr(&spec.package)),
            ("uses_runtime", Json::Bool(spec.uses_runtime)),
        ]));
    }

    if allow_fsqlite && !any_fsqlite_linked {
        failures.push(format!(
            "profile `{}` requests fsqlite projection features but no process resolved `fsqlite`",
            profile.id
        ));
    }

    // 6. Check (d): D-27 Cx confinement scan
    let check_cx_digest = if let Some(cx_root) = ctx.cx_scan_root {
        match scan_cx_directory(cx_root, false) {
            Ok(cx_rep) => {
                if !cx_rep.violations.is_empty() {
                    refusals.insert(REFUSAL_CX_OUTSIDE_CONFINED.into());
                    for v in &cx_rep.violations {
                        failures.push(format!(
                            "{REFUSAL_CX_OUTSIDE_CONFINED}: {} ({}:{}) {}",
                            v.crate_name, v.file, v.line, v.detail
                        ));
                    }
                }
                blake3::prefixed_digest(cx_rep.to_json_value().to_canonical_json().as_bytes())
            }
            Err(e) => {
                failures.push(format!("check-cx scan failed: {e}"));
                blake3::prefixed_digest(e.as_bytes())
            }
        }
    } else {
        blake3::prefixed_digest(b"check-cx:skipped-no-source-root")
    };

    // 7. Build per-profile native/unsafe/FFI + deployed-parser inventory (D2, for BD-103)
    let (native_inventory, native_inv_digest, deployed_parsers_digest, parser_failures) =
        build_native_and_parser_inventory(
            profile,
            &row_digest,
            ctx.meta,
            &all_closure_edges,
            ctx.cargo_lock_checksums,
            ctx.fuzz_targets_toml,
        );
    failures.extend(parser_failures);

    // 8. Canonical digests for witness (D1)
    let resolved_features_json = Json::Object(
        all_resolved_features
            .iter()
            .map(|(k, v)| (k.clone(), jstr_arr(v)))
            .collect(),
    );
    let resolved_features_digest =
        blake3::prefixed_digest(resolved_features_json.to_canonical_json().as_bytes());

    let edge_class_json = Json::Object(
        all_closure_edges
            .iter()
            .map(|(k, v)| (k.clone(), jstr_arr(&v.iter().cloned().collect::<Vec<_>>())))
            .collect(),
    );
    let edge_class_inventory_digest =
        blake3::prefixed_digest(edge_class_json.to_canonical_json().as_bytes());

    let resolved_graph_digest = blake3::prefixed_digest(
        jobj(vec![
            ("edges", edge_class_json),
            ("features", resolved_features_json),
        ])
        .to_canonical_json()
        .as_bytes(),
    );

    let passed = failures.is_empty();
    let refusal_vec: Vec<String> = refusals.iter().cloned().collect();

    let mut witness_pairs = vec![
        ("build_profiles_row_digest", jstr(&row_digest)),
        (
            "cargo_invocation",
            jobj(vec![
                ("argv_digest", jstr(&ctx.argv_digest)),
                ("cargo_version", jstr(&ctx.cargo_version)),
                ("toolchain", jstr(ctx.toolchain_channel)),
            ]),
        ),
        ("cargo_lock_digest", jstr(&ctx.cargo_lock_digest)),
        ("check_cx_digest", jstr(&check_cx_digest)),
        ("deployed_parsers_digest", jstr(&deployed_parsers_digest)),
        ("determinism_lane", jstr(&ctx.determinism_lane)),
        ("edge_class_inventory_digest", jstr(&edge_class_inventory_digest)),
        ("failures", jstr_arr(&failures)),
        ("gate", jstr("INT-AS-001")),
        ("invocation_mode", jstr(ctx.invocation_mode)),
        (
            "log_digest",
            ctx.log_digest.map_or(Json::Null, jstr),
        ),
        ("native_inventory_digest", jstr(&native_inv_digest)),
        ("processes", Json::Array(process_reports)),
        ("profile_id", jstr(&profile.id)),
        ("refusal_codes", jstr_arr(&refusal_vec)),
        ("resolved_features_digest", jstr(&resolved_features_digest)),
        ("resolved_graph_digest", jstr(&resolved_graph_digest)),
        ("stack_lock_digest", jstr(&ctx.stack_lock_digest)),
        ("stage", jstr(&stage)),
        ("target_triple", jstr(&profile.target_triple)),
        ("verdict", jstr(if passed { "PASS" } else { "FAIL" })),
    ];
    let body_dig = blake3::prefixed_digest(jobj(witness_pairs.clone()).to_canonical_json().as_bytes());
    witness_pairs.push(("witness_digest", jstr(&body_dig)));

    IntAsOutcome {
        profile_id: profile.id.clone(),
        stage,
        passed,
        refusal_codes: refusals,
        failures,
        witness: jobj(witness_pairs),
        native_inventory,
    }
}

fn collect_process_production_closure(
    meta: &CargoMetadata,
    root_id: &str,
) -> (BTreeMap<String, BTreeSet<String>>, BTreeMap<String, String>) {
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut paths: BTreeMap<String, String> = BTreeMap::new();
    let mut queue = VecDeque::new();
    let root_name = meta
        .packages
        .get(root_id)
        .map(|p| p.name.clone())
        .unwrap_or_else(|| root_id.to_owned());
    edges
        .entry(root_id.to_owned())
        .or_default()
        .insert("normal".into());
    paths.insert(root_id.to_owned(), root_name);
    queue.push_back(root_id.to_owned());

    while let Some(cur) = queue.pop_front() {
        let cur_path = paths.get(&cur).cloned().unwrap_or_default();
        let Some(node) = meta.resolve_nodes.get(&cur) else {
            continue;
        };
        for dep in &node.deps {
            if dep.pkg_id.is_empty() {
                continue;
            }
            let mut active_kinds = Vec::new();
            if dep.kinds.is_empty() {
                active_kinds.push("normal".to_owned());
            } else {
                for k in &dep.kinds {
                    match k.as_deref() {
                        None => active_kinds.push("normal".to_owned()),
                        Some("build") => active_kinds.push("build".to_owned()),
                        Some("dev") => {} // dev edges excluded from production closure
                        Some(other) => active_kinds.push(other.to_owned()),
                    }
                }
            }
            if active_kinds.is_empty() {
                continue;
            }
            let entry = edges.entry(dep.pkg_id.clone()).or_default();
            let before_empty = entry.is_empty();
            entry.extend(active_kinds);
            if before_empty {
                let dep_label = meta
                    .packages
                    .get(&dep.pkg_id)
                    .map(|p| format!("{}@{}", p.name, p.version))
                    .unwrap_or_else(|| dep.name.clone());
                paths.insert(dep.pkg_id.clone(), format!("{cur_path}->{dep_label}"));
                queue.push_back(dep.pkg_id.clone());
            }
        }
    }
    (edges, paths)
}

fn build_native_and_parser_inventory(
    profile: &BuildProfile,
    row_digest: &str,
    meta: &CargoMetadata,
    closure_edges: &BTreeMap<String, BTreeSet<String>>,
    lock_checksums: &BTreeMap<(String, String, String), String>,
    fuzz_targets_toml: Option<&str>,
) -> (Json, String, String, Vec<String>) {
    let mut packages_json = Vec::new();
    let mut linked_fpline_crates = BTreeSet::new();

    for (pkg_id, classes) in closure_edges {
        let Some(pkg) = meta.packages.get(pkg_id) else {
            continue;
        };
        if pkg.source.is_none() && pkg.name.starts_with("fpline-") {
            linked_fpline_crates.insert(pkg.name.clone());
            continue;
        }
        if pkg.source.is_none() && pkg.name == "xtask" {
            continue;
        }
        let is_sys = pkg.name.ends_with("-sys") || pkg.links.is_some();
        let is_ring = pkg.name == "ring";
        let mut native_components = Vec::new();
        if is_ring {
            native_components.push("boringssl-c-asm".to_owned());
        }
        if is_sys {
            native_components.push(format!(
                "native-sys-links:{}",
                pkg.links.as_deref().unwrap_or(&pkg.name)
            ));
        }
        if pkg.has_build_script {
            native_components.push("build-script".to_owned());
        }
        let unsafe_ffi_boundary = is_ring
            || is_sys
            || pkg.links.is_some()
            || matches!(
                pkg.name.as_str(),
                "libc" | "rustix" | "nix" | "memmap2" | "parking_lot_core" | "signal-hook-registry"
            );
        let checksum_or_rev = pkg
            .checksum
            .clone()
            .or_else(|| {
                pkg.source.as_ref().and_then(|src| {
                    lock_checksums
                        .get(&(pkg.name.clone(), pkg.version.clone(), src.clone()))
                        .cloned()
                })
            })
            .or_else(|| {
                pkg.source
                    .as_deref()
                    .and_then(|s| parse_git_source_rev(s).ok().map(|(_, r)| r))
            })
            .unwrap_or_default();

        packages_json.push(jobj(vec![
            ("build_script_compiles", Json::Bool(pkg.has_build_script)),
            ("checksum_or_rev", jstr(checksum_or_rev)),
            ("edge_classes", jstr_arr(&classes.iter().cloned().collect::<Vec<_>>())),
            ("id", jstr(&pkg.id)),
            ("is_sys_crate", Json::Bool(is_sys)),
            ("links", pkg.links.as_deref().map_or(Json::Null, jstr)),
            ("name", jstr(&pkg.name)),
            ("native_components", jstr_arr(&native_components)),
            ("open_sub_15_admitted", Json::Bool(is_ring)),
            ("source", pkg.source.as_deref().map_or(Json::Null, jstr)),
            ("unsafe_ffi_boundary", Json::Bool(unsafe_ffi_boundary)),
            ("version", jstr(&pkg.version)),
        ]));
    }

    // Cross-check linked parser crates against registries/fuzz_targets.toml for BD-103
    let mut deployed_parsers = Vec::new();
    let mut parser_failures = Vec::new();
    if let Some(ft_src) = fuzz_targets_toml
        && let Ok(doc) = toml_lite::parse(ft_src)
        && let Some(targets) = doc.root.get("target").and_then(Value::as_array)
    {
        for item in targets {
            let Some(t) = item.as_table() else { continue };
            let tid = t.get("target_id").and_then(Value::as_str).unwrap_or("");
            let krate = t.get("crate").and_then(Value::as_str).unwrap_or("");
            let status = t.get("status").and_then(Value::as_str).unwrap_or("");
            let optional_outside_m0 = t
                .get("optional_outside_m0")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let prof_applies = t
                .get("profiles")
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(profile.id.as_str())));
            let linked = linked_fpline_crates.contains(krate);
            let disposition = if linked && prof_applies {
                if status == "implemented" {
                    "deployed_linked"
                } else {
                    "deployed_unimplemented"
                }
            } else if optional_outside_m0 {
                "optional_outside_m0"
            } else {
                "conditional_unused"
            };
            if linked && prof_applies && status == "missing" {
                parser_failures.push(format!(
                    "deployed parser target `{tid}` (crate `{krate}`) in profile `{}` is missing fuzz harness",
                    profile.id
                ));
            }
            deployed_parsers.push(jobj(vec![
                ("crate", jstr(krate)),
                ("disposition", jstr(disposition)),
                ("linked", Json::Bool(linked)),
                ("status", jstr(status)),
                ("target_id", jstr(tid)),
            ]));
        }
    }

    let parsers_arr = Json::Array(deployed_parsers);
    let parsers_digest = blake3::prefixed_digest(parsers_arr.to_canonical_json().as_bytes());
    let mut inv_pairs = vec![
        ("build_profiles_row_digest", jstr(row_digest)),
        ("deployed_parsers", parsers_arr),
        ("deployed_parsers_digest", jstr(&parsers_digest)),
        ("detection_version", jstr(NATIVE_INVENTORY_DETECTION_VER)),
        ("packages", Json::Array(packages_json)),
        ("profile_id", jstr(&profile.id)),
    ];
    let inv_digest = blake3::prefixed_digest(jobj(inv_pairs.clone()).to_canonical_json().as_bytes());
    inv_pairs.push(("inventory_digest", jstr(&inv_digest)));

    (jobj(inv_pairs), inv_digest, parsers_digest, parser_failures)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check_deps::{ResolveEdge, parse_cargo_lock_checksums};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let n = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!(
            "fpline_bd238_{tag}_{}_{nanos}_{n}",
            std::process::id()
        ));
        fs::create_dir_all(&p).expect("create temp dir");
        p
    }

    fn sample_profiles_toml() -> &'static str {
        r#"
schema = 1

[[profile]]
id = "m0"
binaries = ["fplined", "fpline"]
target_triple = "x86_64-unknown-linux-gnu"
milestone = "M0"
fallbacks = []
edge_classes_allowed = ["normal", "build"]
[profile.features]
fpline-service = ["m0", "projection-fsqlite"]
fpline-projection = ["fsqlite"]
fpline-runtime = ["m0"]
fpline-cli = ["m0"]
[profile.process]
fplined = { os_user = "fplined", role = "daemon", package = "fpline-service", uses_runtime = true }
fpline = { os_user = "fpline-operator", role = "cli", package = "fpline-cli", uses_runtime = true }

[[profile]]
id = "m0-kill-fsql"
binaries = ["fplined", "fpline"]
target_triple = "x86_64-unknown-linux-gnu"
milestone = "M0"
fallbacks = ["KILL-FSQL"]
edge_classes_allowed = ["normal", "build"]
[profile.features]
fpline-service = ["m0", "projection-segments"]
fpline-projection = ["segments-only"]
fpline-runtime = ["m0"]
fpline-cli = ["m0"]
[profile.process]
fplined = { os_user = "fplined", role = "daemon", package = "fpline-service", uses_runtime = true }
fpline = { os_user = "fpline-operator", role = "cli", package = "fpline-cli", uses_runtime = true }

[[profile]]
id = "m0-tool"
binaries = ["fpline-tool"]
target_triple = "x86_64-unknown-linux-gnu"
milestone = "M0"
fallbacks = []
edge_classes_allowed = ["normal", "build"]
[profile.features]
fpline-tool = []
[profile.process]
fpline-tool = { os_user = "fpline-tool", role = "tool", package = "fpline-tool", uses_runtime = false }
"#
    }

    fn live_stack_lock() -> StackLock {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let src = fs::read_to_string(root.join("franken-stack.lock")).unwrap();
        parse_stack_lock_toml(&src).unwrap()
    }

    /// The live franken-stack.lock with FD-AS-00 set to the crates.io `=0.7.0` identity that `make_metadata` and
    /// `base_lock_checksums` model. BD-950 moved the live row to a git revision; `live_stack_lock` and the
    /// `int_as_git_*` tests cover that posture against the real row.
    fn sample_stack_lock() -> StackLock {
        let mut sl = live_stack_lock();
        let row = sl.rows.get_mut("FD-AS-00").expect("FD-AS-00 row");
        row.posture = "consume-registry".into();
        row.source = "registry+https://github.com/rust-lang/crates.io-index".into();
        row.checksum = FD_AS_00_CHECKSUM.into();
        row.git_rev = String::new();
        sl
    }

    fn base_lock_checksums() -> BTreeMap<(String, String, String), String> {
        let lock = format!(
            "version = 4\n[[package]]\nname = \"asupersync\"\nversion = \"0.7.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"{FD_AS_00_CHECKSUM}\"\n"
        );
        parse_cargo_lock_checksums(&lock).unwrap()
    }

    fn make_metadata(extra_pkgs: &str, extra_svc_deps: &str, extra_nodes: &str, as_feat: &str) -> CargoMetadata {
        parse_cargo_metadata_json(&metadata_json(extra_pkgs, extra_svc_deps, extra_nodes, as_feat), None).unwrap()
    }

    /// `make_metadata`'s graph with asupersync from git `rev` instead of crates.io.
    fn make_git_metadata(rev: &str, extra_pkgs: &str, extra_svc_deps: &str, extra_nodes: &str) -> CargoMetadata {
        let reg_id = "registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0";
        let src = format!("git+https://github.com/Dicklesworthstone/asupersync?rev={rev}#{rev}");
        let reg_src = r#""name":"asupersync","version":"0.7.0","source":"registry+https://github.com/rust-lang/crates.io-index""#;
        let json = metadata_json(extra_pkgs, extra_svc_deps, extra_nodes, "")
            .replace(reg_src, &format!(r#""name":"asupersync","version":"0.7.0","source":"{src}""#))
            .replace(reg_id, &format!("git+https://github.com/Dicklesworthstone/asupersync?rev={rev}#0.7.0"));
        assert!(!json.contains("crates.io-index#asupersync"));
        parse_cargo_metadata_json(&json, None).unwrap()
    }

    fn metadata_json(extra_pkgs: &str, extra_svc_deps: &str, extra_nodes: &str, as_feat: &str) -> String {
        format!(
            r#"{{
  "workspace_root": "/tmp/ws",
  "workspace_members": ["ws#fpline-service@0.0.1", "ws#fpline-cli@0.0.1", "ws#fpline-tool@0.0.1"],
  "packages": [
    {{"id":"ws#fpline-service@0.0.1","name":"fpline-service","version":"0.0.1","source":null,"manifest_path":"/tmp/ws/svc/Cargo.toml","targets":[{{"kind":["bin"],"name":"fplined"}}],"dependencies":[],"features":{{"m0":[],"projection-fsqlite":[],"projection-segments":[]}}}},
    {{"id":"ws#fpline-cli@0.0.1","name":"fpline-cli","version":"0.0.1","source":null,"manifest_path":"/tmp/ws/cli/Cargo.toml","targets":[{{"kind":["bin"],"name":"fpline"}}],"dependencies":[],"features":{{"m0":[]}}}},
    {{"id":"ws#fpline-tool@0.0.1","name":"fpline-tool","version":"0.0.1","source":null,"manifest_path":"/tmp/ws/tool/Cargo.toml","targets":[{{"kind":["bin"],"name":"fpline-tool"}}],"dependencies":[],"features":{{}}}},
    {{"id":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0","name":"asupersync","version":"0.7.0","source":"registry+https://github.com/rust-lang/crates.io-index","manifest_path":"/tmp/c/as/Cargo.toml","targets":[],"dependencies":[],"features":{{}}}},
    {{"id":"registry+https://github.com/rust-lang/crates.io-index#ring@0.17.14","name":"ring","version":"0.17.14","source":"registry+https://github.com/rust-lang/crates.io-index","manifest_path":"/tmp/c/ring/Cargo.toml","links":"ring_core_0_17_14","targets":[{{"kind":["custom-build"],"name":"build-script-build"}}],"dependencies":[],"features":{{}}}}
    {extra_pkgs}
  ],
  "resolve": {{
    "root": null,
    "nodes": [
      {{"id":"ws#fpline-service@0.0.1","features":["m0"],"deps":[{{"pkg":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0","name":"asupersync","dep_kinds":[{{"kind":null}}]}},{{"pkg":"registry+https://github.com/rust-lang/crates.io-index#ring@0.17.14","name":"ring","dep_kinds":[{{"kind":null}}]}}{extra_svc_deps}]}},
      {{"id":"ws#fpline-cli@0.0.1","features":["m0"],"deps":[{{"pkg":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0","name":"asupersync","dep_kinds":[{{"kind":null}}]}}]}},
      {{"id":"ws#fpline-tool@0.0.1","features":[],"deps":[]}},
      {{"id":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0","features":[{as_feat}],"deps":[]}},
      {{"id":"registry+https://github.com/rust-lang/crates.io-index#ring@0.17.14","features":[],"deps":[]}}
      {extra_nodes}
    ]
  }}
}}"#
        )
    }

    fn eval_helper(
        prof_id: &str,
        meta: &CargoMetadata,
        checksums: &BTreeMap<(String, String, String), String>,
        toolchain: &str,
        invocation_mode: &str,
        expected_row: Option<&str>,
        cx_root: Option<&Path>,
    ) -> IntAsOutcome {
        let mf = parse_build_profiles_toml(sample_profiles_toml()).unwrap();
        let prof = mf.profiles.get(prof_id).unwrap();
        let sl = sample_stack_lock();
        evaluate_profile_witness(&EvalContext {
            profile: prof,
            meta,
            stack_lock: &sl,
            stack_lock_digest: blake3::prefixed_digest(b"sl"),
            toolchain_channel: toolchain,
            cargo_lock_checksums: checksums,
            cargo_lock_digest: blake3::prefixed_digest(b"cl"),
            invocation_mode,
            argv_digest: blake3::prefixed_digest(b"argv"),
            cargo_version: "cargo 1.90.0-nightly".into(),
            determinism_lane: "x86_64-linux".into(),
            expected_row_digest: expected_row,
            cx_scan_root: cx_root,
            fuzz_targets_toml: None,
            log_digest: None,
        })
    }

    /// `eval_helper` against the live franken-stack.lock (FD-AS-00 as committed).
    fn eval_live(
        prof_id: &str,
        meta: &CargoMetadata,
        checksums: &BTreeMap<(String, String, String), String>,
    ) -> IntAsOutcome {
        let mf = parse_build_profiles_toml(sample_profiles_toml()).unwrap();
        let sl = live_stack_lock();
        evaluate_profile_witness(&EvalContext {
            profile: mf.profiles.get(prof_id).unwrap(),
            meta,
            stack_lock: &sl,
            stack_lock_digest: blake3::prefixed_digest(b"sl"),
            toolchain_channel: "nightly-2026-08-31",
            cargo_lock_checksums: checksums,
            cargo_lock_digest: blake3::prefixed_digest(b"cl"),
            invocation_mode: "isolated",
            argv_digest: blake3::prefixed_digest(b"argv"),
            cargo_version: "cargo 1.90.0-nightly".into(),
            determinism_lane: "x86_64-linux".into(),
            expected_row_digest: None,
            cx_scan_root: None,
            fuzz_targets_toml: None,
            log_digest: None,
        })
    }

    fn live_as_rev() -> String {
        let sl = live_stack_lock();
        let row = &sl.rows["FD-AS-00"];
        assert_eq!(row.posture, "consume-git", "BD-950 pins FD-AS-00 to a git revision");
        row.git_rev.clone()
    }

    #[test]
    fn int_as_git_pin_matches_the_live_row() {
        let rev = live_as_rev();
        let none = BTreeMap::new();
        // BD-950: the row's repository at its exact rev, with no checksum, is the one admitted identity.
        let ok = eval_live("m0-kill-fsql", &make_git_metadata(&rev, "", "", ""), &none);
        assert!(ok.passed, "git FD-AS-00 identity must pass: {:?}", ok.failures);
        // Any other rev is refused.
        let other = if rev.starts_with('1') { "2".repeat(40) } else { "1".repeat(40) };
        let wrong = eval_live("m0-kill-fsql", &make_git_metadata(&other, "", "", ""), &none);
        assert!(!wrong.passed);
        assert!(wrong.refusal_codes.contains("FPLINE-REF-500"), "{:?}", wrong.failures);
        // A checksum beside the git source is not the pinned identity either.
        let src = format!("git+https://github.com/Dicklesworthstone/asupersync?rev={rev}#{rev}");
        let mut stray = BTreeMap::new();
        stray.insert(("asupersync".into(), "0.7.0".into(), src), FD_AS_00_CHECKSUM.to_string());
        let with_cs = eval_live("m0-kill-fsql", &make_git_metadata(&rev, "", "", ""), &stray);
        assert!(!with_cs.passed);
        assert!(with_cs.refusal_codes.contains("FPLINE-REF-500"), "{:?}", with_cs.failures);
        // The crates.io identity is refused against the git row.
        let reg = eval_live("m0-kill-fsql", &make_metadata("", "", "", ""), &base_lock_checksums());
        assert!(!reg.passed);
        assert!(reg.refusal_codes.contains("FPLINE-REF-500"), "{:?}", reg.failures);
    }

    #[test]
    fn int_as_rand_only_under_its_foundation_wrappers() {
        let rev = live_as_rev();
        let as_id = format!("git+https://github.com/Dicklesworthstone/asupersync?rev={rev}#0.7.0");
        let reg = "registry+https://github.com/rust-lang/crates.io-index";
        let (nk, rd) = (format!("{reg}#nkeys@0.5.0"), format!("{reg}#rand@0.10.4"));
        let pkgs = format!(
            r#",{{"id":"{nk}","name":"nkeys","version":"0.5.0","source":"{reg}","manifest_path":"/tmp/nk/Cargo.toml","targets":[],"dependencies":[],"features":{{}}}},{{"id":"{rd}","name":"rand","version":"0.10.4","source":"{reg}","manifest_path":"/tmp/rd/Cargo.toml","targets":[],"dependencies":[],"features":{{}}}}"#
        );
        let nodes = format!(
            r#",{{"id":"{nk}","features":[],"deps":[{{"pkg":"{rd}","name":"rand","dep_kinds":[{{"kind":null}}]}}]}},{{"id":"{rd}","features":[],"deps":[]}}"#
        );
        let build = |svc_deps: &str| {
            let mut meta = make_git_metadata(&rev, &pkgs, svc_deps, &nodes);
            meta.resolve_nodes.get_mut(&as_id).expect("asupersync node").deps.push(ResolveEdge {
                pkg_id: nk.clone(),
                name: "nkeys".into(),
                kinds: vec![None],
            });
            meta
        };
        let none = BTreeMap::new();
        // rand inside asupersync, through nkeys, is admitted (owner decision 2026-12-25).
        let wrapped = eval_live("m0-kill-fsql", &build(""), &none);
        assert!(wrapped.passed, "rand under asupersync -> nkeys must pass: {:?}", wrapped.failures);
        // The same graph with fpline-service depending on rand directly is refused.
        let direct = format!(r#",{{"pkg":"{rd}","name":"rand","dep_kinds":[{{"kind":null}}]}}"#);
        let out = eval_live("m0-kill-fsql", &build(&direct), &none);
        assert!(!out.passed);
        assert!(out.failures.iter().any(|f| f.contains("L-4 banned crate `rand(")), "{:?}", out.failures);
        // nkeys from anywhere but asupersync is refused, so it cannot carry rand in.
        let via_nkeys = format!(r#",{{"pkg":"{nk}","name":"nkeys","dep_kinds":[{{"kind":null}}]}}"#);
        let out = eval_live("m0-kill-fsql", &build(&via_nkeys), &none);
        assert!(!out.passed);
        assert!(out.failures.iter().any(|f| f.contains("L-4 banned crate `nkeys(")), "{:?}", out.failures);
        assert!(!out.failures.iter().any(|f| f.contains("L-4 banned crate `rand(")), "{:?}", out.failures);
    }

    #[test]
    fn int_as_duplicate_identity() {
        let extra_p = r#",{"id":"git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef#asupersync@0.7.0","name":"asupersync","version":"0.7.0","source":"git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef","manifest_path":"/tmp/as2/Cargo.toml","targets":[],"dependencies":[],"features":{}}"#;
        let extra_d = r#",{"pkg":"git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef#asupersync@0.7.0","name":"asupersync","dep_kinds":[{"kind":null}]}"#;
        let extra_n = r#",{"id":"git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef#asupersync@0.7.0","features":[],"deps":[]}"#;
        let meta = make_metadata(extra_p, extra_d, extra_n, "");
        let out = eval_helper("m0-kill-fsql", &meta, &base_lock_checksums(), "nightly-2026-08-31", "isolated", None, None);
        assert!(!out.passed);
        assert!(out.refusal_codes.contains("FPLINE-REF-501"));
    }

    #[test]
    fn int_as_checksum_mismatch() {
        let mut bad_cs = BTreeMap::new();
        bad_cs.insert(
            (
                "asupersync".into(),
                "0.7.0".into(),
                "registry+https://github.com/rust-lang/crates.io-index".into(),
            ),
            "0".repeat(64),
        );
        let meta = make_metadata("", "", "", "");
        let out = eval_helper("m0-kill-fsql", &meta, &bad_cs, "nightly-2026-08-31", "isolated", None, None);
        assert!(!out.passed);
        assert!(out.refusal_codes.contains("FPLINE-REF-500"));
    }

    #[test]
    fn int_as_cx_in_kernel() {
        let td = temp_dir("cx_kernel");
        let kdir = td.join("fpline-units").join("src");
        fs::create_dir_all(&kdir).unwrap();
        fs::write(kdir.join("lib.rs"), "use asupersync::Cx;\npub fn bad(_cx: &Cx) {}\n").unwrap();
        let meta = make_metadata("", "", "", "");
        let out = eval_helper("m0-kill-fsql", &meta, &base_lock_checksums(), "nightly-2026-08-31", "isolated", None, Some(&td));
        assert!(!out.passed);
        assert!(out.refusal_codes.contains("FPLINE-REF-502"));
    }

    #[test]
    fn int_as_toolchain_mismatch() {
        let meta = make_metadata("", "", "", "");
        let out = eval_helper("m0-kill-fsql", &meta, &base_lock_checksums(), "1.88.0-wrong", "isolated", None, None);
        assert!(!out.passed);
        assert!(out.refusal_codes.contains("FPLINE-REF-509"));
    }

    #[test]
    fn int_as_runtime_free_process() {
        let meta = make_metadata("", "", "", "");
        let out = eval_helper("m0-tool", &meta, &base_lock_checksums(), "nightly-2026-08-31", "isolated", None, None);
        assert!(out.passed, "runtime-free process must pass Check (a): {:?}", out.failures);
    }

    #[test]
    fn int_as_smol_in_build_closure() {
        let extra_p = r#",{"id":"registry+https://github.com/rust-lang/crates.io-index#smol@2.0.0","name":"smol","version":"2.0.0","source":"registry+https://github.com/rust-lang/crates.io-index","manifest_path":"/tmp/smol/Cargo.toml","targets":[],"dependencies":[],"features":{}}"#;
        let extra_d = r#",{"pkg":"registry+https://github.com/rust-lang/crates.io-index#smol@2.0.0","name":"smol","dep_kinds":[{"kind":"build"}]}"#;
        let extra_n = r#",{"id":"registry+https://github.com/rust-lang/crates.io-index#smol@2.0.0","features":[],"deps":[]}"#;
        let meta = make_metadata(extra_p, extra_d, extra_n, "");
        let out = eval_helper("m0-kill-fsql", &meta, &base_lock_checksums(), "nightly-2026-08-31", "isolated", None, None);
        assert!(!out.passed);
        assert!(out.failures.iter().any(|f| f.contains("smol(build)")));
    }

    #[test]
    fn int_as_seeded_faults_and_deterministic_witness_invariance() {
        // 1. Clean m0-kill-fsql passes & carries ring admitted under OPEN-SUB-15; rerun gives identical witness_digest!
        let clean = make_metadata("", "", "", "");
        let o1 = eval_helper("m0-kill-fsql", &clean, &base_lock_checksums(), "nightly-2026-08-31", "isolated", None, None);
        let o2 = eval_helper("m0-kill-fsql", &clean, &base_lock_checksums(), "nightly-2026-08-31", "isolated", None, None);
        assert!(o1.passed, "clean kill-fsql failed: {:?}", o1.failures);
        assert_eq!(o1.witness.get("witness_digest"), o2.witness.get("witness_digest"));
        assert!(o1.native_inventory.to_canonical_json().contains("\"open_sub_15_admitted\":true"));

        // 2. Workspace-unified invocation rejected!
        let union = eval_helper("m0-kill-fsql", &clean, &base_lock_checksums(), "nightly-2026-08-31", "workspace-union", None, None);
        assert!(!union.passed);
        assert!(union.failures.iter().any(|f| f.contains("inadmissible")));

        // 3. Swapped normal/fallback row digest rejected!
        let mf = parse_build_profiles_toml(sample_profiles_toml()).unwrap();
        let m0_row = mf.profiles["m0"].row_digest();
        let swapped = eval_helper("m0-kill-fsql", &clean, &base_lock_checksums(), "nightly-2026-08-31", "isolated", Some(&m0_row), None);
        assert!(!swapped.passed);
        assert!(swapped.refusal_codes.contains("FPLINE-REF-500"));

        // 4. fsqlite linked on m0-kill-fsql fallback fails!
        let fsql_p = format!(
            r#",{{"id":"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_FLOOR_REV}#fsqlite@0.5.1","name":"fsqlite","version":"0.5.1","source":"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_FLOOR_REV}","manifest_path":"/tmp/fsql/Cargo.toml","targets":[],"dependencies":[],"features":{{}}}}"#
        );
        let fsql_d = format!(
            r#",{{"pkg":"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_FLOOR_REV}#fsqlite@0.5.1","name":"fsqlite","dep_kinds":[{{"kind":null}}]}}"#
        );
        let fsql_n = format!(
            r#",{{"id":"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_FLOOR_REV}#fsqlite@0.5.1","features":[],"deps":[]}}"#
        );
        let with_fsql = make_metadata(&fsql_p, &fsql_d, &fsql_n, "");
        let fb_fail = eval_helper("m0-kill-fsql", &with_fsql, &base_lock_checksums(), "nightly-2026-08-31", "isolated", None, None);
        assert!(!fb_fail.passed);
        // Same graph on `m0` (where fsqlite IS admitted) PASSES!
        let m0_ok = eval_helper("m0", &with_fsql, &base_lock_checksums(), "nightly-2026-08-31", "isolated", None, None);
        assert!(m0_ok.passed, "m0 with pinned fsqlite must pass: {:?}", m0_ok.failures);

        // 5. Accidental ftui asupersync-executor activation fails!
        let ftui_p = r#",{"id":"registry+https://github.com/rust-lang/crates.io-index#ftui-runtime@0.11.1","name":"ftui-runtime","version":"0.11.1","source":"registry+https://github.com/rust-lang/crates.io-index","manifest_path":"/tmp/ftui/Cargo.toml","targets":[],"dependencies":[],"features":{}}"#;
        let ftui_d = r#",{"pkg":"registry+https://github.com/rust-lang/crates.io-index#ftui-runtime@0.11.1","name":"ftui-runtime","dep_kinds":[{"kind":null}]}"#;
        let ftui_n = r#",{"id":"registry+https://github.com/rust-lang/crates.io-index#ftui-runtime@0.11.1","features":["asupersync-executor"],"deps":[]}"#;
        let with_ftui = make_metadata(ftui_p, ftui_d, ftui_n, "");
        let ftui_fail = eval_helper("m0-kill-fsql", &with_ftui, &base_lock_checksums(), "nightly-2026-08-31", "isolated", None, None);
        assert!(!ftui_fail.passed);
        assert!(ftui_fail.failures.iter().any(|f| f.contains("asupersync-executor")));

        // 6. Pre-admission fnx on M0 fails!
        let fnx_p = r#",{"id":"registry+https://github.com/rust-lang/crates.io-index#fnx-runtime@0.4.1","name":"fnx-runtime","version":"0.4.1","source":"registry+https://github.com/rust-lang/crates.io-index","manifest_path":"/tmp/fnx/Cargo.toml","targets":[],"dependencies":[],"features":{}}"#;
        let fnx_d = r#",{"pkg":"registry+https://github.com/rust-lang/crates.io-index#fnx-runtime@0.4.1","name":"fnx-runtime","dep_kinds":[{"kind":null}]}"#;
        let fnx_n = r#",{"id":"registry+https://github.com/rust-lang/crates.io-index#fnx-runtime@0.4.1","features":[],"deps":[]}"#;
        let with_fnx = make_metadata(fnx_p, fnx_d, fnx_n, "");
        let fnx_fail = eval_helper("m0-kill-fsql", &with_fnx, &base_lock_checksums(), "nightly-2026-08-31", "isolated", None, None);
        assert!(!fnx_fail.passed);
        assert!(fnx_fail.failures.iter().any(|f| f.contains("fnx")));
    }

    #[test]
    fn int_as_runtime_free_duplicate_asupersync_and_parser_census() {
        // Runtime-free process must still catch duplicate asupersync identities (FPLINE-REF-501).
        let dup_json = r#"{
  "workspace_root": "/tmp/ws",
  "workspace_members": ["ws#fpline-tool@0.0.1"],
  "packages": [
    {"id":"ws#fpline-tool@0.0.1","name":"fpline-tool","version":"0.0.1","source":null,"manifest_path":"/tmp/ws/tool/Cargo.toml","targets":[{"kind":["bin"],"name":"fpline-tool"}],"dependencies":[],"features":{}},
    {"id":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0","name":"asupersync","version":"0.7.0","source":"registry+https://github.com/rust-lang/crates.io-index","manifest_path":"/tmp/c/as/Cargo.toml","targets":[],"dependencies":[],"features":{}},
    {"id":"git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef#asupersync@0.7.0","name":"asupersync","version":"0.7.0","source":"git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef","manifest_path":"/tmp/as2/Cargo.toml","targets":[],"dependencies":[],"features":{}}
  ],
  "resolve": {
    "root": null,
    "nodes": [
      {"id":"ws#fpline-tool@0.0.1","features":[],"deps":[
        {"pkg":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0","name":"asupersync","dep_kinds":[{"kind":null}]},
        {"pkg":"git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef#asupersync@0.7.0","name":"asupersync","dep_kinds":[{"kind":null}]}
      ]},
      {"id":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0","features":[],"deps":[]},
      {"id":"git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef#asupersync@0.7.0","features":[],"deps":[]}
    ]
  }
}"#;
        let dup_meta = parse_cargo_metadata_json(dup_json, None).unwrap();
        let dup_out = eval_helper("m0-tool", &dup_meta, &base_lock_checksums(), "nightly-2026-08-31", "isolated", None, None);
        assert!(!dup_out.passed);
        assert!(dup_out.refusal_codes.contains("FPLINE-REF-501"));

        // Deployed-parser census distinguishes deployed_linked, deployed_unimplemented,
        // conditional_unused, optional_outside_m0, and fails closed on linked status="missing".
        let mf = parse_build_profiles_toml(sample_profiles_toml()).unwrap();
        let sl = sample_stack_lock();
        let clean = make_metadata("", "", "", "");
        let fuzz_toml = r#"
[[target]]
target_id = "fuzz_impl"
crate = "fpline-cli"
profiles = ["m0-kill-fsql"]
status = "implemented"
optional_outside_m0 = false

[[target]]
target_id = "fuzz_planned"
crate = "fpline-cli"
profiles = ["m0-kill-fsql"]
status = "planned"
optional_outside_m0 = false

[[target]]
target_id = "fuzz_unused"
crate = "fpline-unlinked"
profiles = ["m0-kill-fsql"]
status = "planned"
optional_outside_m0 = false

[[target]]
target_id = "fuzz_m1_only"
crate = "fpline-m1"
profiles = ["m1"]
status = "planned"
optional_outside_m0 = true
"#;
        let out = evaluate_profile_witness(&EvalContext {
            profile: &mf.profiles["m0-kill-fsql"],
            meta: &clean,
            stack_lock: &sl,
            stack_lock_digest: "blake3:sl".into(),
            toolchain_channel: "nightly-2026-08-31",
            cargo_lock_checksums: &base_lock_checksums(),
            cargo_lock_digest: "blake3:cl".into(),
            invocation_mode: "isolated",
            argv_digest: "blake3:argv".into(),
            cargo_version: "cargo 1.88.0".into(),
            determinism_lane: "x86_64-linux".into(),
            expected_row_digest: None,
            cx_scan_root: None,
            fuzz_targets_toml: Some(fuzz_toml),
            log_digest: None,
        });
        assert!(out.passed, "expected pass with implemented/planned/unused census: {:?}", out.failures);
        let inv_str = out.native_inventory.to_canonical_json();
        assert!(inv_str.contains("\"disposition\":\"deployed_linked\""));
        assert!(inv_str.contains("\"disposition\":\"deployed_unimplemented\""));
        assert!(inv_str.contains("\"disposition\":\"conditional_unused\""));
        assert!(inv_str.contains("\"disposition\":\"optional_outside_m0\""));

        let missing_toml = r#"
[[target]]
target_id = "fuzz_missing"
crate = "fpline-cli"
profiles = ["m0-kill-fsql"]
status = "missing"
optional_outside_m0 = false
"#;
        let out_fail = evaluate_profile_witness(&EvalContext {
            profile: &mf.profiles["m0-kill-fsql"],
            meta: &clean,
            stack_lock: &sl,
            stack_lock_digest: "blake3:sl".into(),
            toolchain_channel: "nightly-2026-08-31",
            cargo_lock_checksums: &base_lock_checksums(),
            cargo_lock_digest: "blake3:cl".into(),
            invocation_mode: "isolated",
            argv_digest: "blake3:argv".into(),
            cargo_version: "cargo 1.88.0".into(),
            determinism_lane: "x86_64-linux".into(),
            expected_row_digest: None,
            cx_scan_root: None,
            fuzz_targets_toml: Some(missing_toml),
            log_digest: None,
        });
        assert!(!out_fail.passed);
        assert!(out_fail.failures.iter().any(|f| f.contains("fuzz_missing")));
    }
}
