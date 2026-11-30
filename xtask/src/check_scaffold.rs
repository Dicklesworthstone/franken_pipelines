//! BD-001 workspace scaffold checks (reuses shared `crate::{hash, json, toml_lite}`).
//!
//! Pre-product CI diagnostic check only: never emits `FPLINE-REF-*` product refusal codes.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use crate::hash::{blake3, is_valid_blake3_digest};
use crate::json::escape_str as json_escape;
use crate::toml_lite;

pub(crate) const EXPECTED_TOOLCHAIN: &str = "nightly-2026-08-31";
pub(crate) const EXPECTED_LOCK_SCHEMA: i64 = 1;
pub(crate) const EXPECTED_PROFILES_SCHEMA: i64 = 1;
pub(crate) const REQUIRED_SCAFFOLD_TARGETS: &[&str] = &[
    "x86_64-unknown-linux-gnu",
    "aarch64-apple-darwin",
];
pub(crate) const REQUIRED_M0_FOUNDATION_IDS: &[&str] = &[
    "FD-AS-00",
    "FD-FSQL-00",
    "FD-RUST-00",
];
const RESERVED_BINARIES: &[&str] = &[
    "fpline",
    "fplined",
    "fpline-mcp",
    "fpline-tui",
    "fpline-scored",
    "xtask",
];

// ============================================================================
// Scaffold validation logic (BD-001)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScaffoldReport {
    pub(crate) root: PathBuf,
    pub(crate) toolchain_channel: String,
    pub(crate) lock_schema: i64,
    pub(crate) lock_foundation_rows: usize,
    pub(crate) member_manifests_checked: Vec<String>,
    pub(crate) targets_checked: Vec<String>,
    pub(crate) fixture_digests_verified: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProfileShellInfo {
    pub(crate) schema: i64,
    pub(crate) declared_profiles: usize,
}

pub(crate) fn validate_toolchain_str(content: &str, file_label: &str) -> Result<String, String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_toolchain_invalid ({file_label}): {e}"))?;
    let Some(table) = doc.root.get("toolchain").and_then(toml_lite::Value::as_table) else {
        return Err(format!(
            "scaffold_toolchain_missing_table ({file_label}): expected `[toolchain]` section"
        ));
    };
    let Some(channel) = table.get("channel").and_then(toml_lite::Value::as_str) else {
        return Err(format!(
            "scaffold_toolchain_missing_channel ({file_label}): expected string `toolchain.channel`"
        ));
    };
    if channel != EXPECTED_TOOLCHAIN {
        return Err(format!(
            "scaffold_toolchain_drift ({file_label}): found `{channel}`, expected `{EXPECTED_TOOLCHAIN}`"
        ));
    }
    Ok(channel.to_owned())
}

pub(crate) fn validate_stack_lock_str(
    content: &str,
    file_label: &str,
    require_empty: bool,
) -> Result<(i64, usize), String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_lock_invalid ({file_label}): {e}"))?;
    let Some(schema) = doc.root.get("schema").and_then(toml_lite::Value::as_i64) else {
        return Err(format!(
            "scaffold_lock_missing_schema ({file_label}): expected integer `schema = {EXPECTED_LOCK_SCHEMA}`"
        ));
    };
    if schema != EXPECTED_LOCK_SCHEMA {
        return Err(format!(
            "scaffold_lock_schema_mismatch ({file_label}): found `schema = {schema}`, expected `{EXPECTED_LOCK_SCHEMA}`"
        ));
    }

    let mut row_count = 0usize;
    let mut row_ids: Vec<&str> = Vec::new();
    for (k, v) in &doc.root {
        if k == "schema" {
            continue;
        }
        if k == "foundation" {
            let Some(rows) = v.as_array() else {
                return Err(format!(
                    "scaffold_lock_invalid_foundation ({file_label}): `foundation` must be an array of tables"
                ));
            };
            row_count = rows.len();
            for row in rows {
                if let Some(id) = row
                    .as_table()
                    .and_then(|t| t.get("id"))
                    .and_then(toml_lite::Value::as_str)
                {
                    row_ids.push(id);
                }
            }
        } else {
            return Err(format!(
                "scaffold_lock_unexpected_key ({file_label}): unexpected top-level key `{k}`"
            ));
        }
    }

    if require_empty && row_count != 0 {
        return Err(format!(
            "scaffold_lock_not_empty ({file_label}): expected 0 foundation rows in BD-001 skeleton, found {row_count}"
        ));
    }
    if !require_empty {
        for req_id in REQUIRED_M0_FOUNDATION_IDS {
            if !row_ids.contains(req_id) {
                return Err(format!(
                    "scaffold_lock_missing_required_row ({file_label}): populated stack lock missing required M0 foundation row `{req_id}`"
                ));
            }
        }
    }
    Ok((schema, row_count))
}

/// Validates the schema-only `registries/build_profiles.toml` scaffold fixture owned by BD-001.
/// Must have `schema = 1` and zero declared `[[profile]]` rows.
pub(crate) fn validate_profile_shell_scaffold(
    content: &str,
    file_label: &str,
) -> Result<ProfileShellInfo, String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_profile_shell_invalid ({file_label}): {e}"))?;
    let Some(schema) = doc.root.get("schema").and_then(toml_lite::Value::as_i64) else {
        return Err(format!(
            "scaffold_profile_shell_missing_schema ({file_label}): expected `schema = {EXPECTED_PROFILES_SCHEMA}`"
        ));
    };
    if schema != EXPECTED_PROFILES_SCHEMA {
        return Err(format!(
            "scaffold_profile_shell_schema_mismatch ({file_label}): found `schema = {schema}`, expected `{EXPECTED_PROFILES_SCHEMA}`"
        ));
    }

    let mut profile_count = 0usize;
    for (k, v) in &doc.root {
        match k.as_str() {
            "schema" => {}
            "profile" => {
                let Some(arr) = v.as_array() else {
                    return Err(format!(
                        "scaffold_profile_shell_invalid ({file_label}): `profile` must be an array of tables"
                    ));
                };
                profile_count = arr.len();
            }
            other => {
                return Err(format!(
                    "scaffold_profile_shell_unexpected_key ({file_label}): unexpected top-level key `{other}`"
                ));
            }
        }
    }

    if profile_count != 0 {
        return Err(format!(
            "scaffold_profile_shell_not_empty ({file_label}): BD-001 scaffold fixture must declare 0 profiles, found {profile_count}"
        ));
    }
    Ok(ProfileShellInfo {
        schema,
        declared_profiles: profile_count,
    })
}

/// Validates a `build_profiles.toml` manifest when presented as a shipped profile manifest
/// (BD-005 contract: a schema-only shell with zero declared profiles MUST fail with the
/// `missing_profile` diagnostic).
pub(crate) fn validate_shipped_profiles_manifest(
    content: &str,
    file_label: &str,
) -> Result<usize, String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("profile_manifest_invalid ({file_label}): {e}"))?;
    let Some(schema) = doc.root.get("schema").and_then(toml_lite::Value::as_i64) else {
        return Err(format!(
            "profile_manifest_missing_schema ({file_label}): expected `schema = {EXPECTED_PROFILES_SCHEMA}`"
        ));
    };
    if schema != EXPECTED_PROFILES_SCHEMA {
        return Err(format!(
            "profile_manifest_schema_mismatch ({file_label}): found `schema = {schema}`, expected `{EXPECTED_PROFILES_SCHEMA}`"
        ));
    }
    let count = doc
        .root
        .get("profile")
        .and_then(toml_lite::Value::as_array)
        .map_or(0, |a| a.len());
    if count == 0 {
        return Err(format!(
            "missing_profile ({file_label}): shipped build_profiles manifest declares 0 profiles; schema-only scaffold shell supplies no qualifying evidence"
        ));
    }
    Ok(count)
}

/// Validates a root workspace `Cargo.toml` string (including an empty `members = []` skeleton).
/// Returns `(members, workspace_publish_false)`.
pub(crate) fn validate_root_workspace_manifest_str(
    content: &str,
    file_label: &str,
) -> Result<(Vec<String>, bool), String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_manifest_invalid ({file_label}): {e}"))?;
    let Some(ws) = doc.root.get("workspace").and_then(toml_lite::Value::as_table) else {
        return Err(format!(
            "scaffold_manifest_missing_workspace ({file_label}): expected `[workspace]` section"
        ));
    };

    let members = match ws.get("members") {
        None => Vec::new(),
        Some(v) => {
            let Some(arr) = v.as_array() else {
                return Err(format!(
                    "scaffold_manifest_invalid_members ({file_label}): `workspace.members` must be an array of strings"
                ));
            };
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                let Some(s) = item.as_str() else {
                    return Err(format!(
                        "scaffold_manifest_invalid_members ({file_label}): every entry in `workspace.members` must be a string"
                    ));
                };
                out.push(s.to_owned());
            }
            out
        }
    };

    let ws_publish_false = if let Some(ws_pkg) = ws.get("package").and_then(toml_lite::Value::as_table)
    {
        match ws_pkg.get("publish") {
            Some(toml_lite::Value::Bool(false)) => true,
            Some(toml_lite::Value::Bool(true)) => {
                return Err(format!(
                    "scaffold_publish_not_false ({file_label}): `[workspace.package].publish` must be `false`, found `true`"
                ));
            }
            Some(_) => {
                return Err(format!(
                    "scaffold_publish_not_false ({file_label}): `[workspace.package].publish` must be boolean `false`"
                ));
            }
            None => false,
        }
    } else {
        false
    };

    // If root Cargo.toml also has a [package] section, validate it too.
    if doc.root.contains_key("package") {
        validate_package_manifest_doc(&doc, None, file_label, ws_publish_false)?;
    }

    Ok((members, ws_publish_false))
}

/// Validates a member package `Cargo.toml` string:
/// - `publish = false` (or `publish.workspace = true` when `[workspace.package].publish = false`)
/// - D-32 reserved names (rejects `fpipe` / `fpipe-*`; requires `xtask` or `fpline-*` crate names)
#[cfg(test)]
pub(crate) fn validate_package_manifest_str(
    content: &str,
    file_label: &str,
    workspace_publish_false: bool,
) -> Result<String, String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_manifest_invalid ({file_label}): {e}"))?;
    validate_package_manifest_doc(&doc, None, file_label, workspace_publish_false)
}

/// Validates a member package `Cargo.toml` string along with Cargo's on-disk `autobins`
/// binary target discovery under `crate_dir`.
pub(crate) fn validate_package_manifest_in_dir(
    crate_dir: &Path,
    content: &str,
    file_label: &str,
    workspace_publish_false: bool,
) -> Result<String, String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_manifest_invalid ({file_label}): {e}"))?;
    validate_package_manifest_doc(&doc, Some(crate_dir), file_label, workspace_publish_false)
}

fn validate_package_manifest_doc(
    doc: &toml_lite::Document,
    crate_dir: Option<&Path>,
    file_label: &str,
    workspace_publish_false: bool,
) -> Result<String, String> {
    let Some(pkg) = doc.root.get("package").and_then(toml_lite::Value::as_table) else {
        return Err(format!(
            "scaffold_manifest_missing_package ({file_label}): expected `[package]` section"
        ));
    };

    let Some(name) = pkg.get("name").and_then(toml_lite::Value::as_str) else {
        return Err(format!(
            "scaffold_manifest_missing_name ({file_label}): expected `[package].name`"
        ));
    };

    validate_reserved_crate_name(name, file_label)?;

    match pkg.get("publish") {
        Some(toml_lite::Value::Bool(false)) => {}
        Some(toml_lite::Value::Table(t))
            if t.get("workspace") == Some(&toml_lite::Value::Bool(true))
                && workspace_publish_false => {}
        Some(toml_lite::Value::Bool(true)) => {
            return Err(format!(
                "scaffold_publish_true_rejected ({file_label}): `[package].publish = true` is forbidden by D-32; set `publish = false`"
            ));
        }
        Some(_) => {
            return Err(format!(
                "scaffold_publish_not_false ({file_label}): `[package].publish` must be `false` (D-32)"
            ));
        }
        None => {
            return Err(format!(
                "scaffold_publish_missing ({file_label}): `[package].publish = false` must be set explicitly (D-32)"
            ));
        }
    }

    // Check explicit [[bin]] and (when crate_dir is known) Cargo autobins targets against D-32.
    if let Some(dir) = crate_dir {
        let bin_names = crate::rust_scan::discover_cargo_bin_names(dir, doc)
            .map_err(|e| format!("scaffold_manifest_bin_discovery ({file_label}): {e}"))?;
        for bin_name in bin_names {
            validate_reserved_binary_name(&bin_name, file_label)?;
        }
    } else if let Some(bins) = doc.root.get("bin").and_then(toml_lite::Value::as_array) {
        for bin in bins {
            if let Some(bin_name) = bin
                .as_table()
                .and_then(|t| t.get("name"))
                .and_then(toml_lite::Value::as_str)
            {
                validate_reserved_binary_name(bin_name, file_label)?;
            }
        }
    }

    Ok(name.to_owned())
}

fn validate_reserved_crate_name(name: &str, file_label: &str) -> Result<(), String> {
    if name == "fpipe" || name.starts_with("fpipe-") || name.starts_with("fpipe_") {
        return Err(format!(
            "scaffold_reserved_name_rejected ({file_label}): crate name `{name}` collides with unrelated crates.io `fpipe`; D-32 reserves prefix `fpline-`"
        ));
    }
    if name != "xtask" && !name.starts_with("fpline-") {
        return Err(format!(
            "scaffold_reserved_name_rejected ({file_label}): crate name `{name}` violates D-32 (expected `xtask` or `fpline-*`)"
        ));
    }
    Ok(())
}

fn validate_reserved_binary_name(name: &str, file_label: &str) -> Result<(), String> {
    if name == "fpipe" || name.starts_with("fpipe-") || name.starts_with("fpipe_") {
        return Err(format!(
            "scaffold_reserved_name_rejected ({file_label}): binary name `{name}` collides with unrelated crates.io `fpipe`; D-32 reserves `fpline` binaries"
        ));
    }
    if !RESERVED_BINARIES.contains(&name) && !name.starts_with("fpline-") {
        return Err(format!(
            "scaffold_reserved_name_rejected ({file_label}): binary name `{name}` is not in D-32 reserved binary set"
        ));
    }
    Ok(())
}

/// Validates target scaffold fixture TOML for a target triple (`x86_64-unknown-linux-gnu`
/// or `aarch64-apple-darwin`).
pub(crate) fn validate_target_fixture_str(
    content: &str,
    expected_target: &str,
    file_label: &str,
) -> Result<(), String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_target_fixture_invalid ({file_label}): {e}"))?;
    let schema = doc.root.get("schema").and_then(toml_lite::Value::as_i64);
    if schema != Some(1) {
        return Err(format!(
            "scaffold_target_fixture_schema ({file_label}): expected `schema = 1`"
        ));
    }
    let target = doc.root.get("target").and_then(toml_lite::Value::as_str);
    if target != Some(expected_target) {
        return Err(format!(
            "scaffold_target_fixture_mismatch ({file_label}): expected target `{expected_target}`, found `{target:?}`"
        ));
    }
    let toolchain = doc.root.get("toolchain").and_then(toml_lite::Value::as_str);
    if toolchain != Some(EXPECTED_TOOLCHAIN) {
        return Err(format!(
            "scaffold_target_fixture_toolchain ({file_label}): expected toolchain `{EXPECTED_TOOLCHAIN}`"
        ));
    }
    let lock_schema = doc.root.get("lock_schema").and_then(toml_lite::Value::as_i64);
    if lock_schema != Some(EXPECTED_LOCK_SCHEMA) {
        return Err(format!(
            "scaffold_target_fixture_lock ({file_label}): expected `lock_schema = {EXPECTED_LOCK_SCHEMA}`"
        ));
    }
    let profile_shell = doc
        .root
        .get("profile_shell")
        .and_then(toml_lite::Value::as_str);
    if profile_shell != Some("build_profiles.toml") {
        return Err(format!(
            "scaffold_target_fixture_profile_shell ({file_label}): expected `profile_shell = \"build_profiles.toml\"`"
        ));
    }
    Ok(())
}

/// Verifies `data/fixtures/bd-001/manifest.toml` BLAKE3 digests against every pinned fixture file.
pub(crate) fn validate_fixture_manifest(fixture_dir: &Path) -> Result<usize, String> {
    let manifest_path = fixture_dir.join("manifest.toml");
    let manifest_label = manifest_path.display().to_string();
    let content = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("scaffold_fixture_manifest_read ({manifest_label}): {e}"))?;
    let doc = toml_lite::parse(&content)
        .map_err(|e| format!("scaffold_fixture_manifest_parse ({manifest_label}): {e}"))?;

    if doc.root.get("schema").and_then(toml_lite::Value::as_i64) != Some(1) {
        return Err(format!(
            "scaffold_fixture_manifest_schema ({manifest_label}): expected `schema = 1`"
        ));
    }

    let Some(entries) = doc.root.get("fixture").and_then(toml_lite::Value::as_array) else {
        return Err(format!(
            "scaffold_fixture_manifest_empty ({manifest_label}): expected `[[fixture]]` entries"
        ));
    };
    if entries.is_empty() {
        return Err(format!(
            "scaffold_fixture_manifest_empty ({manifest_label}): `[[fixture]]` must be non-empty"
        ));
    }

    let mut verified = 0usize;
    for entry in entries {
        let Some(tbl) = entry.as_table() else {
            return Err(format!(
                "scaffold_fixture_manifest_entry ({manifest_label}): `[[fixture]]` row must be a table"
            ));
        };
        let Some(rel_path) = tbl.get("path").and_then(toml_lite::Value::as_str) else {
            return Err(format!(
                "scaffold_fixture_manifest_entry ({manifest_label}): missing `path`"
            ));
        };
        let Some(expected_digest) = tbl.get("blake3").and_then(toml_lite::Value::as_str) else {
            return Err(format!(
                "scaffold_fixture_manifest_entry ({manifest_label}): missing `blake3` for `{rel_path}`"
            ));
        };
        if !is_valid_blake3_digest(expected_digest) {
            return Err(format!(
                "scaffold_fixture_manifest_digest_format ({manifest_label}): invalid BLAKE3 digest format for `{rel_path}`"
            ));
        }
        if !is_safe_relative_path(rel_path) {
            return Err(format!(
                "scaffold_fixture_manifest_path ({manifest_label}): unsafe fixture path `{rel_path}`"
            ));
        }
        let full_path = fixture_dir.join(rel_path);
        let bytes = fs::read(&full_path).map_err(|e| {
            format!(
                "scaffold_fixture_missing ({}): {e}",
                full_path.display()
            )
        })?;
        let actual_digest = blake3::prefixed_digest(&bytes);
        if actual_digest != expected_digest {
            return Err(format!(
                "scaffold_fixture_digest_mismatch ({}): expected `{expected_digest}`, observed `{actual_digest}`",
                full_path.display()
            ));
        }
        verified += 1;
    }

    Ok(verified)
}

fn is_safe_relative_path(rel: &str) -> bool {
    if rel.is_empty() {
        return false;
    }
    let path = Path::new(rel);
    if path.is_absolute() {
        return false;
    }
    path.components().all(|c| matches!(c, Component::Normal(_)))
}

pub(crate) fn check_workspace_scaffold(
    root: &Path,
    fixture_dir: Option<&Path>,
    target_filter: Option<&str>,
    require_empty_lock: bool,
) -> Result<ScaffoldReport, String> {
    // 1. Root Cargo.toml
    let root_cargo_path = root.join("Cargo.toml");
    let root_cargo_label = root_cargo_path.display().to_string();
    let root_cargo_str = fs::read_to_string(&root_cargo_path)
        .map_err(|e| format!("scaffold_root_manifest_read ({root_cargo_label}): {e}"))?;
    let (members, ws_publish_false) =
        validate_root_workspace_manifest_str(&root_cargo_str, &root_cargo_label)?;

    // 2. Every workspace member Cargo.toml
    let mut checked_members = Vec::new();
    for member in &members {
        if member.contains('*') {
            return Err(format!(
                "scaffold_member_glob_unsupported ({root_cargo_label}): explicit member paths required in BD-001 scaffold, found `{member}`"
            ));
        }
        if !is_safe_relative_path(member) {
            return Err(format!(
                "scaffold_member_path_unsafe ({root_cargo_label}): workspace member path `{member}` must be a clean relative path"
            ));
        }
        let member_dir = root.join(member);
        let member_manifest = member_dir.join("Cargo.toml");
        let label = member_manifest.display().to_string();
        let content = fs::read_to_string(&member_manifest)
            .map_err(|e| format!("scaffold_member_manifest_read ({label}): {e}"))?;
        let pkg_name = validate_package_manifest_in_dir(&member_dir, &content, &label, ws_publish_false)?;
        checked_members.push(format!("{member} ({pkg_name})"));
    }

    // Also inspect any crates/*/Cargo.toml directories if present (even if forgotten from members).
    let crates_dir = root.join("crates");
    if crates_dir.is_dir() {
        let entries = fs::read_dir(&crates_dir)
            .map_err(|e| format!("scaffold_crates_dir_read ({}): {e}", crates_dir.display()))?;
        let mut crate_paths: Vec<PathBuf> = entries
            .filter_map(|res| res.ok().map(|e| e.path()))
            .collect();
        crate_paths.sort();
        for dir in crate_paths {
            let manifest = dir.join("Cargo.toml");
            if manifest.is_file() {
                let label = manifest.display().to_string();
                let content = fs::read_to_string(&manifest)
                    .map_err(|e| format!("scaffold_crate_manifest_read ({label}): {e}"))?;
                let pkg_name = validate_package_manifest_in_dir(&dir, &content, &label, ws_publish_false)?;
                let entry_desc = format!("{} ({pkg_name})", dir.display());
                if !checked_members.contains(&entry_desc) {
                    checked_members.push(entry_desc);
                }
            }
        }
    }

    // 3. rust-toolchain.toml
    let tc_path = root.join("rust-toolchain.toml");
    let tc_label = tc_path.display().to_string();
    let tc_str = fs::read_to_string(&tc_path)
        .map_err(|e| format!("scaffold_toolchain_read ({tc_label}): {e}"))?;
    let toolchain_channel = validate_toolchain_str(&tc_str, &tc_label)?;

    // 4. franken-stack.lock
    let lock_path = root.join("franken-stack.lock");
    let lock_label = lock_path.display().to_string();
    let lock_str = fs::read_to_string(&lock_path)
        .map_err(|e| format!("scaffold_lock_read ({lock_label}): {e}"))?;
    let (lock_schema, lock_foundation_rows) =
        validate_stack_lock_str(&lock_str, &lock_label, require_empty_lock)?;

    // 5. Optional scaffold fixture verification (schema-only build_profiles.toml, target fixtures, BLAKE3 manifest)
    let mut targets_checked = Vec::new();
    let mut fixture_digests_verified = 0usize;
    if let Some(fdir) = fixture_dir {
        let shell_path = fdir.join("build_profiles.toml");
        let shell_label = shell_path.display().to_string();
        let shell_str = fs::read_to_string(&shell_path)
            .map_err(|e| format!("scaffold_profile_shell_read ({shell_label}): {e}"))?;
        validate_profile_shell_scaffold(&shell_str, &shell_label)?;

        let targets_to_check: Vec<&str> = match target_filter {
            Some(t) => {
                if !REQUIRED_SCAFFOLD_TARGETS.contains(&t) {
                    return Err(format!(
                        "scaffold_target_unknown: target `{t}` is not in required BD-001 targets {REQUIRED_SCAFFOLD_TARGETS:?}"
                    ));
                }
                vec![t]
            }
            None => REQUIRED_SCAFFOLD_TARGETS.to_vec(),
        };

        for target in targets_to_check {
            let tpath = fdir.join("targets").join(format!("{target}.toml"));
            let tlabel = tpath.display().to_string();
            let tstr = fs::read_to_string(&tpath)
                .map_err(|e| format!("scaffold_target_fixture_read ({tlabel}): {e}"))?;
            validate_target_fixture_str(&tstr, target, &tlabel)?;
            targets_checked.push(target.to_owned());
        }

        fixture_digests_verified = validate_fixture_manifest(fdir)?;
    }

    Ok(ScaffoldReport {
        root: root.to_path_buf(),
        toolchain_channel,
        lock_schema,
        lock_foundation_rows,
        member_manifests_checked: checked_members,
        targets_checked,
        fixture_digests_verified,
    })
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut fixture_dir: Option<PathBuf> = None;
    let mut skip_fixtures = false;
    let mut target_filter: Option<String> = None;
    let mut require_empty_lock = true;
    let mut json_out = false;
    let mut blake3_file: Option<PathBuf> = None;
    let mut check_shipped_profiles: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-scaffold [options]");
                eprintln!();
                eprintln!("Options:");
                eprintln!("  --root <dir>                   Workspace root (default: .)");
                eprintln!("  --fixture-dir <dir>            BD-001 fixture dir (default: <root>/data/fixtures/bd-001)");
                eprintln!("  --skip-fixtures                Skip fixture manifest & target checks (for synthetic workspaces)");
                eprintln!("  --target <triple>              Validate a specific target scaffold fixture");
                eprintln!("  --allow-populated-lock         Allow non-empty [[foundation]] rows in franken-stack.lock");
                eprintln!("  --check-shipped-profiles <f>   Validate <f> as a shipped build_profiles manifest (rejects empty shell)");
                eprintln!("  --blake3 <file>                Print `blake3:<64 hex>` digest of <file> (or `-` for stdin)");
                eprintln!("  --json                         Emit machine-readable JSON report");
                return ExitCode::SUCCESS;
            }
            "--root" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("check-scaffold: --root requires a path");
                    return ExitCode::from(2);
                };
                root = PathBuf::from(v);
            }
            "--fixture-dir" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("check-scaffold: --fixture-dir requires a path");
                    return ExitCode::from(2);
                };
                fixture_dir = Some(PathBuf::from(v));
            }
            "--skip-fixtures" => {
                skip_fixtures = true;
            }
            "--target" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("check-scaffold: --target requires a target triple");
                    return ExitCode::from(2);
                };
                target_filter = Some(v.clone());
            }
            "--allow-populated-lock" => {
                require_empty_lock = false;
            }
            "--check-shipped-profiles" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("check-scaffold: --check-shipped-profiles requires a path");
                    return ExitCode::from(2);
                };
                check_shipped_profiles = Some(PathBuf::from(v));
            }
            "--blake3" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("check-scaffold: --blake3 requires a file path or `-`");
                    return ExitCode::from(2);
                };
                blake3_file = Some(PathBuf::from(v));
            }
            "--json" => {
                json_out = true;
            }
            other => {
                eprintln!("check-scaffold: unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    if let Some(path) = blake3_file {
        let data = if path.as_os_str() == "-" {
            use std::io::Read;
            let mut buf = Vec::new();
            if let Err(e) = std::io::stdin().read_to_end(&mut buf) {
                eprintln!("check-scaffold: failed reading stdin: {e}");
                return ExitCode::FAILURE;
            }
            buf
        } else {
            match fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("check-scaffold: failed reading {}: {e}", path.display());
                    return ExitCode::FAILURE;
                }
            }
        };
        println!("{}", blake3::prefixed_digest(&data));
        return ExitCode::SUCCESS;
    }

    if let Some(profile_path) = check_shipped_profiles {
        let label = profile_path.display().to_string();
        let content = match fs::read_to_string(&profile_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("check-scaffold: failed reading {label}: {e}");
                return ExitCode::FAILURE;
            }
        };
        return match validate_shipped_profiles_manifest(&content, &label) {
            Ok(count) => {
                if json_out {
                    println!("{{\"status\":\"ok\",\"declared_profiles\":{count}}}");
                } else {
                    println!("check-scaffold: OK ({label}, {count} declared profiles)");
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("check-scaffold: FAIL: {err}");
                ExitCode::FAILURE
            }
        };
    }

    let resolved_fixture_dir = if skip_fixtures {
        None
    } else {
        Some(fixture_dir.unwrap_or_else(|| root.join("data/fixtures/bd-001")))
    };

    match check_workspace_scaffold(
        &root,
        resolved_fixture_dir.as_deref(),
        target_filter.as_deref(),
        require_empty_lock,
    ) {
        Ok(report) => {
            if json_out {
                let members_json: Vec<String> = report
                    .member_manifests_checked
                    .iter()
                    .map(|m| json_escape(m))
                    .collect();
                let targets_json: Vec<String> = report
                    .targets_checked
                    .iter()
                    .map(|t| json_escape(t))
                    .collect();
                println!(
                    "{{\"status\":\"ok\",\"toolchain\":{},\"lock_schema\":{},\"lock_foundation_rows\":{},\"members\":[{}],\"targets\":[{}],\"fixtures_verified\":{}}}",
                    json_escape(&report.toolchain_channel),
                    report.lock_schema,
                    report.lock_foundation_rows,
                    members_json.join(","),
                    targets_json.join(","),
                    report.fixture_digests_verified
                );
            } else {
                println!(
                    "check-scaffold: OK (toolchain={}, lock_schema={}, lock_rows={}, members={}, targets={:?}, fixtures_verified={})",
                    report.toolchain_channel,
                    report.lock_schema,
                    report.lock_foundation_rows,
                    report.member_manifests_checked.len(),
                    report.targets_checked,
                    report.fixture_digests_verified
                );
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            if json_out {
                println!(
                    "{{\"status\":\"rejected\",\"diagnostic\":{}}}",
                    json_escape(&err)
                );
            }
            eprintln!("check-scaffold: FAIL: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_manifest_ok() {
        let skeleton = r#"
[workspace]
resolver = "3"
members = []

[workspace.package]
edition = "2024"
publish = false
"#;
        let (members, ws_pub_false) =
            validate_root_workspace_manifest_str(skeleton, "Cargo.toml").expect("empty workspace accepted");
        assert!(members.is_empty());
        assert!(ws_pub_false);
    }

    #[test]
    fn publish_true_rejected() {
        let member = r#"
[package]
name = "fpline-core"
version = "0.0.1"
edition = "2024"
publish = true
"#;
        let err = validate_package_manifest_str(
            member,
            "crates/fpline-core/Cargo.toml",
            true,
        )
        .expect_err("publish = true must be rejected");
        assert!(
            err.contains("scaffold_publish_true_rejected"),
            "error must emit scaffold_publish_true_rejected diagnostic: {err}"
        );
        assert!(
            err.contains("crates/fpline-core/Cargo.toml"),
            "error must name offending manifest: {err}"
        );
        assert!(
            !err.contains("FPLINE-REF-"),
            "BD-001 is pre-product CI diagnostic, no FPLINE-REF code: {err}"
        );
    }

    #[test]
    fn toolchain_exact() {
        let good = r#"
[toolchain]
channel = "nightly-2026-08-31"
"#;
        assert_eq!(
            validate_toolchain_str(good, "rust-toolchain.toml").unwrap(),
            "nightly-2026-08-31"
        );

        let drifted = r#"
[toolchain]
channel = "nightly-2026-09-01"
"#;
        let err = validate_toolchain_str(drifted, "rust-toolchain.toml")
            .expect_err("drifted toolchain must be rejected");
        assert!(
            err.contains("nightly-2026-08-31"),
            "error must name expected toolchain: {err}"
        );
        assert!(
            err.contains("nightly-2026-09-01"),
            "error must name observed toolchain: {err}"
        );
        assert!(!err.contains("FPLINE-REF-"));
    }

    #[test]
    fn lock_schema_1_empty() {
        let ok_lock = "schema = 1\n";
        let (schema, rows) =
            validate_stack_lock_str(ok_lock, "franken-stack.lock", true).expect("schema 1 empty accepted");
        assert_eq!(schema, 1);
        assert_eq!(rows, 0);

        let wrong_schema = "schema = 2\n";
        let err = validate_stack_lock_str(wrong_schema, "franken-stack.lock", true)
            .expect_err("schema = 2 must be rejected");
        assert!(err.contains("schema = 2"));
        assert!(!err.contains("FPLINE-REF-"));

        let populated = "schema = 1\n\n[[foundation]]\nid = \"FD-RUST-00\"\n";
        let err_non_empty = validate_stack_lock_str(populated, "franken-stack.lock", true)
            .expect_err("non-empty lock must fail empty skeleton check");
        assert!(err_non_empty.contains("not_empty"));
    }

    #[test]
    fn profile_shell_scaffold_only() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits under workspace root");
        let shell_path = repo_root.join("data/fixtures/bd-001/build_profiles.toml");
        let shell = fs::read_to_string(&shell_path)
            .expect("BD-001 build_profiles.toml scaffold fixture must exist");
        let label = shell_path.display().to_string();

        // Pinned shell passes the BD-001 scaffold parse with 0 declared profiles.
        let info = validate_profile_shell_scaffold(&shell, &label)
            .expect("pinned schema-only build_profiles.toml must pass scaffold parse");
        assert_eq!(info.schema, 1);
        assert_eq!(info.declared_profiles, 0);

        // Presenting the exact same shell as a shipped profile manifest (BD-005 contract)
        // produces the `missing_profile` diagnostic.
        let err = validate_shipped_profiles_manifest(&shell, &label)
            .expect_err("schema-only shell must fail when presented as a shipped profile manifest");
        assert!(
            err.contains("missing_profile"),
            "expected missing_profile diagnostic, got: {err}"
        );
        assert!(!err.contains("FPLINE-REF-"));
    }

    #[test]
    fn fpipe_name_rejected() {
        let crate_manifest = r#"
[package]
name = "fpipe"
version = "0.0.1"
edition = "2024"
publish = false
"#;
        let err = validate_package_manifest_str(crate_manifest, "crates/member_a/Cargo.toml", true)
            .expect_err("crate named fpipe must be rejected");
        assert!(
            err.contains("scaffold_reserved_name_rejected"),
            "expected scaffold_reserved_name_rejected diagnostic: {err}"
        );
        assert!(err.contains("crate name `fpipe`"), "expected crate name `fpipe`: {err}");
        assert!(!err.contains("FPLINE-REF-"));

        let bin_manifest = r#"
[package]
name = "fpline-cli"
version = "0.0.1"
edition = "2024"
publish = false

[[bin]]
name = "fpipe"
path = "src/main.rs"
"#;
        let err_bin =
            validate_package_manifest_str(bin_manifest, "crates/fpline-cli/Cargo.toml", true)
                .expect_err("binary named fpipe must be rejected");
        assert!(
            err_bin.contains("scaffold_reserved_name_rejected"),
            "expected scaffold_reserved_name_rejected diagnostic: {err_bin}"
        );
        assert!(err_bin.contains("binary name `fpipe`"), "expected binary name `fpipe`: {err_bin}");
        assert!(!err_bin.contains("FPLINE-REF-"));
    }

    #[test]
    fn live_repo_scaffold_and_fixtures_clean() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits under workspace root");
        let fixture_dir = repo_root.join("data/fixtures/bd-001");
        let report = check_workspace_scaffold(repo_root, Some(&fixture_dir), None, false)
            .expect("live BD-001 workspace and fixtures must pass check-scaffold");
        assert_eq!(report.toolchain_channel, "nightly-2026-08-31");
        assert_eq!(report.lock_schema, 1);
        assert!(
            report.lock_foundation_rows >= 3,
            "live franken-stack.lock must contain at least the 3 M0 foundation rows, got {}",
            report.lock_foundation_rows
        );
        let lock_src = fs::read_to_string(repo_root.join("franken-stack.lock"))
            .expect("live franken-stack.lock must be readable");
        let stack_lock = crate::check_stack_lock::parse_stack_lock_toml(&lock_src)
            .expect("live franken-stack.lock must parse under FMT-LOCK-1");
        assert_eq!(stack_lock.schema, 1);
        for req_id in REQUIRED_M0_FOUNDATION_IDS {
            assert!(
                stack_lock.rows.contains_key(*req_id),
                "live franken-stack.lock missing required M0 foundation row `{req_id}`"
            );
        }
        let root_cargo = fs::read_to_string(repo_root.join("Cargo.toml"))
            .expect("live Cargo.toml must be readable");
        if root_cargo.contains("crates/fpline-core") {
            assert!(
                stack_lock.rows.contains_key("FD-CORE-00"),
                "live franken-stack.lock missing FD-CORE-00 while crates/fpline-core is active"
            );
        }
        let tc_src = fs::read_to_string(repo_root.join("rust-toolchain.toml"))
            .expect("live rust-toolchain.toml must be readable");
        let profiles_src = fs::read_to_string(repo_root.join("registries/build_profiles.toml"))
            .expect("live registries/build_profiles.toml must be readable");
        let cargo_lock_bytes = fs::read(repo_root.join("Cargo.lock")).ok();
        let stack_rep = crate::check_stack_lock::evaluate_stack_lock(
            &crate::check_stack_lock::StackCheckInput {
                stack_lock_src: &lock_src,
                toolchain_src: &tc_src,
                profiles_src: &profiles_src,
                profile_id: None,
                metadata_src: None,
                lock_bytes: cargo_lock_bytes.as_deref(),
                inventory_src: None,
                receipt_src: None,
                fixture_root: None,
                as_of_date: Some("2026-11-30"),
                require_fresh: true,
                require_resolved_invocation: false,
            },
        );
        assert_eq!(
            stack_rep.exit_code(),
            0,
            "every live franken-stack.lock row must pass check-stack-lock: {:?}",
            stack_rep.diagnostics
        );
        assert_eq!(
            report.targets_checked,
            vec![
                "x86_64-unknown-linux-gnu".to_owned(),
                "aarch64-apple-darwin".to_owned(),
            ]
        );
        assert!(report.fixture_digests_verified >= 11);
    }

    #[test]
    fn neg_populated_lock_missing_required_m0_row() {
        // Subset rule: populated lock with the 3 required M0 rows plus extra rows passes.
        let superset = "schema = 1\n\
            [[foundation]]\nid = \"FD-RUST-00\"\n\
            [[foundation]]\nid = \"FD-AS-00\"\n\
            [[foundation]]\nid = \"FD-FSQL-00\"\n\
            [[foundation]]\nid = \"FD-CORE-00\"\n\
            [[foundation]]\nid = \"FD-EXTRA-99\"\n";
        let (schema, count) = validate_stack_lock_str(superset, "franken-stack.lock", false)
            .expect("superset containing required M0 rows must pass");
        assert_eq!(schema, 1);
        assert_eq!(count, 5);

        // Removing any required M0 row MUST fail with `scaffold_lock_missing_required_row`.
        for missing in REQUIRED_M0_FOUNDATION_IDS {
            let mut body = String::from("schema = 1\n");
            for id in REQUIRED_M0_FOUNDATION_IDS {
                if id != missing {
                    body.push_str(&format!("[[foundation]]\nid = \"{id}\"\n"));
                }
            }
            body.push_str("[[foundation]]\nid = \"FD-CORE-00\"\n");
            let err = validate_stack_lock_str(&body, "franken-stack.lock", false)
                .expect_err("populated lock missing a required M0 row must fail");
            assert!(
                err.contains("scaffold_lock_missing_required_row") && err.contains(missing),
                "expected missing-row diagnostic naming `{missing}`, got: {err}"
            );
            assert!(!err.contains("FPLINE-REF-"));
        }
    }

    #[test]
    fn autobins_false_hides_src_bin_and_default_autobins_rejects_it() {
        let base = std::env::temp_dir().join(format!(
            "fpline-bd001-autobins-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let crate_dir = base.join("crates/fpline-registry");
        fs::create_dir_all(crate_dir.join("src/bin")).expect("mkdir src/bin");
        fs::write(
            crate_dir.join("src/bin/registry-check.rs"),
            "pub fn run_cli() -> i32 { 0 }\n",
        )
        .expect("write src/bin/registry-check.rs");

        // Negative: `autobins = false` + `src/bin/registry-check.rs` produces NO binary target.
        let disabled = "[package]\nname = \"fpline-registry\"\nversion = \"0.0.1\"\nedition = \"2024\"\npublish = false\nautobins = false\n";
        let pkg = validate_package_manifest_in_dir(
            &crate_dir,
            disabled,
            "crates/fpline-registry/Cargo.toml",
            true,
        )
        .expect("autobins = false must produce no binary and pass D-32 scaffold check");
        assert_eq!(pkg, "fpline-registry");

        // Positive: default autobins (omitted) discovers `src/bin/registry-check.rs` and rejects it.
        let default_manifest = "[package]\nname = \"fpline-registry\"\nversion = \"0.0.1\"\nedition = \"2024\"\npublish = false\n";
        let err = validate_package_manifest_in_dir(
            &crate_dir,
            default_manifest,
            "crates/fpline-registry/Cargo.toml",
            true,
        )
        .expect_err("default autobins must discover and reject src/bin/registry-check.rs");
        assert!(
            err.contains("scaffold_reserved_name_rejected") && err.contains("registry-check"),
            "expected scaffold_reserved_name_rejected for registry-check, got: {err}"
        );
        assert!(!err.contains("FPLINE-REF-"));

        // Negative: `autobins = false` alongside an explicit `[[bin]]` MUST still be rejected
        // (fails if `discover_cargo_bin_names` early-returns empty when `!autobins`).
        let explicit_disabled = "[package]\nname = \"fpline-registry\"\nversion = \"0.0.1\"\nedition = \"2024\"\npublish = false\nautobins = false\n\n[[bin]]\nname = \"registry-check\"\npath = \"src/bin/registry-check.rs\"\n";
        let err_explicit = validate_package_manifest_in_dir(
            &crate_dir,
            explicit_disabled,
            "crates/fpline-registry/Cargo.toml",
            true,
        )
        .expect_err("autobins = false with explicit [[bin]] registry-check must still fail D-32 scaffold check");
        assert!(
            err_explicit.contains("scaffold_reserved_name_rejected")
                && err_explicit.contains("registry-check"),
            "expected scaffold_reserved_name_rejected for explicit [[bin]] with autobins=false, got: {err_explicit}"
        );
        assert!(!err_explicit.contains("FPLINE-REF-"));

        let _ = fs::remove_dir_all(&base);
    }
}
