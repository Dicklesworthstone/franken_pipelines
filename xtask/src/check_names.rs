#![forbid(unsafe_code)]

//! BD-006: `xtask check-names` (GATE-NAME-01 pre-verb stage, §42.1, D-32, ADR-LEAD-02/03).
//!
//! Reuses `check_budgets` for the 75-row `registries/budgets.toml` registry and
//! shared `crate::{hash, json, toml_lite}` modules — zero duplicated loaders.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::check_budgets::{load_budgets_from_path, BudgetRegistry, CrateStatus};
use crate::check_deps::parse_cargo_metadata_json;
use crate::check_security::{CARGO_METADATA_OFFLINE_TIMEOUT, ProcessIo, timed_output};
use crate::hash::blake3::hex_digest as blake3_hex;
use crate::json::escape_str as json_escape;
use crate::toml_lite;

/// Pinned BLAKE3 digest of `data/golden/bd-006/crosswalk-42.1.toml`.
pub const PINNED_CROSSWALK_BLAKE3: &str =
    "714db3dc7adcf19eeec3881e85eb509d753bf1446152786cc5e279c0913fd7ff";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D32Policy {
    pub crate_prefix: String,
    pub publish: bool,
    pub binaries: Vec<String>,
    pub env_prefix: String,
    pub format_magic: String,
    pub forbidden_cli_nouns: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubsystemMapping {
    pub name: String,
    pub primary_crate: String,
    pub cli_noun: Option<String>,
    pub crates: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SynonymEntry {
    pub draft: String,
    pub canonical: String,
    pub canonical_crate: String,
    pub part: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotACrateEntry {
    pub name: String,
    pub kind: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameCrosswalk {
    pub schema: i64,
    pub d32: D32Policy,
    pub subsystems: BTreeMap<String, SubsystemMapping>,
    pub crates: BTreeSet<String>,
    pub synonyms: BTreeMap<String, SynonymEntry>,
    pub not_a_crate: BTreeMap<String, NotACrateEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanonicalNameResult {
    Canonical(String),
    RetiredSynonym {
        draft: String,
        canonical: String,
        canonical_crate: String,
        part: String,
    },
    NotACrate {
        name: String,
        kind: String,
        note: String,
    },
    Undeclared(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameDiagnostic {
    pub code: &'static str,
    pub subject: String,
    pub message: String,
}

impl fmt::Display for NameDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.code, self.subject, self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamesReport {
    pub total_budget_rows: usize,
    pub active_rows: usize,
    pub planned_rows: usize,
    pub synonym_count: usize,
    pub active_manifests: Vec<String>,
    pub budgets_digest: String,
    pub crosswalk_digest: String,
    pub candidate_digest: String,
    pub diagnostics: Vec<NameDiagnostic>,
}

impl NamesReport {
    pub fn passed(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

fn req_str(tbl: &BTreeMap<String, toml_lite::Value>, key: &str, ctx: &str) -> Result<String, String> {
    tbl.get(key)
        .and_then(toml_lite::Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("{ctx}: missing or empty string `{key}`"))
}

fn req_str_arr(tbl: &BTreeMap<String, toml_lite::Value>, key: &str, ctx: &str) -> Result<Vec<String>, String> {
    let arr = tbl
        .get(key)
        .and_then(toml_lite::Value::as_array)
        .ok_or_else(|| format!("{ctx}: missing array `{key}`"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item
            .as_str()
            .filter(|v| !v.trim().is_empty())
            .ok_or_else(|| format!("{ctx}: `{key}` must contain non-empty strings"))?;
        out.push(s.to_owned());
    }
    Ok(out)
}

/// Parses `data/golden/bd-006/crosswalk-42.1.toml` into a typed `NameCrosswalk`.
pub fn parse_crosswalk_str(text: &str) -> Result<NameCrosswalk, String> {
    let doc = toml_lite::parse(text).map_err(|e| format!("crosswalk parse error: {e}"))?;
    let schema = doc
        .root
        .get("schema")
        .and_then(toml_lite::Value::as_i64)
        .ok_or_else(|| "crosswalk: missing integer `schema = 1`".to_string())?;
    if schema != 1 {
        return Err(format!("crosswalk: expected `schema = 1`, got {schema}"));
    }

    let d32_tbl = doc
        .root
        .get("d32")
        .and_then(toml_lite::Value::as_table)
        .ok_or_else(|| "crosswalk: missing `[d32]` table".to_string())?;
    let d32 = D32Policy {
        crate_prefix: req_str(d32_tbl, "crate_prefix", "[d32]")?,
        publish: d32_tbl
            .get("publish")
            .and_then(toml_lite::Value::as_bool)
            .ok_or_else(|| "[d32]: missing bool `publish`".to_string())?,
        binaries: req_str_arr(d32_tbl, "binaries", "[d32]")?,
        env_prefix: req_str(d32_tbl, "env_prefix", "[d32]")?,
        format_magic: req_str(d32_tbl, "format_magic", "[d32]")?,
        forbidden_cli_nouns: req_str_arr(d32_tbl, "forbidden_cli_nouns", "[d32]")?,
    };
    if d32.publish {
        return Err("[d32]: publish must be false".to_string());
    }

    let mut subsystems = BTreeMap::new();
    for item in doc
        .root
        .get("subsystem")
        .and_then(toml_lite::Value::as_array)
        .ok_or_else(|| "crosswalk: missing `[[subsystem]]` rows".to_string())?
    {
        let tbl = item
            .as_table()
            .ok_or_else(|| "crosswalk: `[[subsystem]]` entry must be a table".to_string())?;
        let name = req_str(tbl, "name", "[[subsystem]]")?;
        let primary_crate = req_str(tbl, "primary_crate", &format!("[[subsystem]] {name}"))?;
        let cli_noun = tbl
            .get("cli_noun")
            .and_then(toml_lite::Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned);
        let crates = req_str_arr(tbl, "crates", &format!("[[subsystem]] {name}"))?;
        if subsystems
            .insert(
                name.clone(),
                SubsystemMapping {
                    name: name.clone(),
                    primary_crate,
                    cli_noun,
                    crates,
                },
            )
            .is_some()
        {
            return Err(format!("crosswalk: duplicate subsystem `{name}`"));
        }
    }

    let mut crates = BTreeSet::new();
    for item in doc
        .root
        .get("crate")
        .and_then(toml_lite::Value::as_array)
        .ok_or_else(|| "crosswalk: missing `[[crate]]` rows".to_string())?
    {
        let tbl = item
            .as_table()
            .ok_or_else(|| "crosswalk: `[[crate]]` entry must be a table".to_string())?;
        let name = req_str(tbl, "name", "[[crate]]")?;
        if !crates.insert(name.clone()) {
            return Err(format!("crosswalk: duplicate crate `{name}`"));
        }
    }

    let mut synonyms = BTreeMap::new();
    for item in doc
        .root
        .get("synonym")
        .and_then(toml_lite::Value::as_array)
        .ok_or_else(|| "crosswalk: missing `[[synonym]]` rows".to_string())?
    {
        let tbl = item
            .as_table()
            .ok_or_else(|| "crosswalk: `[[synonym]]` entry must be a table".to_string())?;
        let draft = req_str(tbl, "draft", "[[synonym]]")?;
        let canonical = req_str(tbl, "canonical", &format!("[[synonym]] {draft}"))?;
        let canonical_crate = req_str(tbl, "canonical_crate", &format!("[[synonym]] {draft}"))?;
        let part = req_str(tbl, "part", &format!("[[synonym]] {draft}"))?;
        if !crates.contains(&canonical_crate) {
            return Err(format!(
                "crosswalk: synonym `{draft}` maps to unknown canonical_crate `{canonical_crate}`"
            ));
        }
        if crates.contains(&draft) {
            return Err(format!("crosswalk: synonym `{draft}` collides with canonical crate"));
        }
        if synonyms
            .insert(
                draft.clone(),
                SynonymEntry {
                    draft: draft.clone(),
                    canonical,
                    canonical_crate,
                    part,
                },
            )
            .is_some()
        {
            return Err(format!("crosswalk: duplicate synonym `{draft}`"));
        }
    }

    let mut not_a_crate = BTreeMap::new();
    for item in doc
        .root
        .get("not_a_crate")
        .and_then(toml_lite::Value::as_array)
        .ok_or_else(|| "crosswalk: missing `[[not_a_crate]]` rows".to_string())?
    {
        let tbl = item
            .as_table()
            .ok_or_else(|| "crosswalk: `[[not_a_crate]]` entry must be a table".to_string())?;
        let name = req_str(tbl, "name", "[[not_a_crate]]")?;
        let kind = req_str(tbl, "kind", &format!("[[not_a_crate]] {name}"))?;
        let note = req_str(tbl, "note", &format!("[[not_a_crate]] {name}"))?;
        not_a_crate.insert(name.clone(), NotACrateEntry { name, kind, note });
    }

    Ok(NameCrosswalk {
        schema,
        d32,
        subsystems,
        crates,
        synonyms,
        not_a_crate,
    })
}

impl NameCrosswalk {
    /// Resolve an S2 subsystem name (`Ledger` -> `fpline-books`, `Trench` -> `fpline-ledger`, ...).
    pub fn resolve_subsystem(&self, subsystem: &str) -> Option<&SubsystemMapping> {
        self.subsystems.get(subsystem)
    }

    /// Classify a candidate crate name against the 75 canonical crates, 21 retired synonyms,
    /// and non-crate names (§42.1, D-32).
    pub fn canonicalize_crate_name(&self, name: &str) -> CanonicalNameResult {
        if self.crates.contains(name) {
            return CanonicalNameResult::Canonical(name.to_owned());
        }
        if let Some(syn) = self.synonyms.get(name) {
            return CanonicalNameResult::RetiredSynonym {
                draft: syn.draft.clone(),
                canonical: syn.canonical.clone(),
                canonical_crate: syn.canonical_crate.clone(),
                part: syn.part.clone(),
            };
        }
        if let Some(nc) = self.not_a_crate.get(name) {
            return CanonicalNameResult::NotACrate {
                name: nc.name.clone(),
                kind: nc.kind.clone(),
                note: nc.note.clone(),
            };
        }
        CanonicalNameResult::Undeclared(name.to_owned())
    }

    /// Validate a single CLI noun against ADR-LEAD-03 (`ledger` is never a CLI noun;
    /// accounting uses `books`, Trench uses `log`).
    pub fn check_cli_noun(&self, noun: &str) -> Result<(), NameDiagnostic> {
        if self.d32.forbidden_cli_nouns.iter().any(|f| f == noun) {
            return Err(NameDiagnostic {
                code: "forbidden_cli_noun",
                subject: noun.to_owned(),
                message: format!(
                    "`{noun}` is not a valid CLI noun (ADR-LEAD-03: use `books` for Ledger/fpline-books and `log` for Trench/fpline-ledger)"
                ),
            });
        }
        Ok(())
    }

    /// Validate an environment variable name against D-32 (`FPLINE_*`).
    pub fn check_env_var(&self, env_var: &str) -> Result<(), NameDiagnostic> {
        let valid_suffix = env_var
            .strip_prefix(&self.d32.env_prefix)
            .is_some_and(|rest| {
                !rest.is_empty()
                    && rest
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            });
        if !valid_suffix {
            return Err(NameDiagnostic {
                code: "d32_bad_env_var",
                subject: env_var.to_owned(),
                message: format!(
                    "environment variable `{env_var}` must start with `{}` followed by uppercase ASCII/digits/underscores (D-32)",
                    self.d32.env_prefix
                ),
            });
        }
        Ok(())
    }

    /// Validate a binary/wire format magic against D-32 (`FPLN`).
    pub fn check_format_magic(&self, magic: &str) -> Result<(), NameDiagnostic> {
        if magic != self.d32.format_magic {
            return Err(NameDiagnostic {
                code: "d32_bad_format_magic",
                subject: magic.to_owned(),
                message: format!(
                    "format magic `{magic}` must equal `{}` (D-32)",
                    self.d32.format_magic
                ),
            });
        }
        Ok(())
    }
}

fn is_safe_rel_path(s: &str) -> bool {
    let p = Path::new(s);
    !s.is_empty()
        && !p.is_absolute()
        && p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

struct DiscoveredManifest {
    rel_path: String,
    pkg_name: String,
    publish_false: bool,
    bin_names: Vec<String>,
    raw_bytes: Vec<u8>,
}

fn parse_manifest_file(
    root: &Path,
    abs_path: &Path,
    rel_path: String,
    ws_publish_false: bool,
) -> Result<DiscoveredManifest, String> {
    let contained_path = crate::rust_scan::resolve_contained_path(root, abs_path)?;
    let raw_bytes = fs::read(&contained_path)
        .map_err(|e| format!("failed to read `{rel_path}`: {e}"))?;
    let text = String::from_utf8(raw_bytes.clone())
        .map_err(|e| format!("`{rel_path}` is not UTF-8: {e}"))?;
    let doc = toml_lite::parse(&text)
        .map_err(|e| format!("failed to parse `{rel_path}`: {e}"))?;
    let pkg = doc
        .root
        .get("package")
        .and_then(toml_lite::Value::as_table)
        .ok_or_else(|| format!("`{rel_path}` missing `[package]` section"))?;
    let pkg_name = req_str(pkg, "name", &rel_path)?;

    let publish_false = match pkg.get("publish") {
        Some(toml_lite::Value::Bool(false)) => true,
        Some(toml_lite::Value::Table(t))
            if t.get("workspace") == Some(&toml_lite::Value::Bool(true)) && ws_publish_false =>
        {
            true
        }
        _ => false,
    };

    let crate_dir = contained_path.parent().unwrap_or_else(|| Path::new("."));
    let bin_names = crate::rust_scan::discover_cargo_bin_names(crate_dir, &doc)
        .map_err(|e| format!("failed to discover binaries for `{rel_path}`: {e}"))?;

    Ok(DiscoveredManifest {
        rel_path,
        pkg_name,
        publish_false,
        bin_names,
        raw_bytes,
    })
}

fn cargo_workspace_member_manifests(root: &Path) -> Result<BTreeSet<String>, String> {
    crate::rust_scan::resolve_contained_path(root, &root.join("Cargo.toml"))?;
    let root = fs::canonicalize(root).map_err(|error| format!("workspace root: {error}"))?;
    let mut command = Command::new("cargo");
    command.current_dir(&root).args(["metadata", "--format-version", "1", "--no-deps", "--locked", "--offline"]);
    let output = timed_output(&mut command, CARGO_METADATA_OFFLINE_TIMEOUT, ProcessIo::Capture)
        .map_err(|error| format!("cargo metadata: {error}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata exited with {}: {}", output.status,
            String::from_utf8_lossy(&output.stderr).trim()));
    }
    let metadata = parse_cargo_metadata_json(
        std::str::from_utf8(&output.stdout).map_err(|error| error.to_string())?, None,
    )?;
    if !fs::canonicalize(&metadata.workspace_root).is_ok_and(|found| found == root)
        || metadata.workspace_members.is_empty()
    {
        return Err("cargo metadata did not resolve members of the requested workspace".to_owned());
    }
    metadata.workspace_members.iter().map(|id| {
        let package = metadata.packages.get(id)
            .ok_or_else(|| format!("workspace member `{id}` has no package record"))?;
        let manifest = crate::rust_scan::resolve_contained_path(&root, Path::new(&package.manifest_path))?;
        manifest.strip_prefix(&root).ok().and_then(Path::to_str).map(str::to_owned)
            .ok_or_else(|| format!("invalid workspace member manifest `{}`", manifest.display()))
    }).collect()
}

fn discover_workspace_manifests(
    root: &Path,
    cargo_members: &BTreeSet<String>,
    diags: &mut Vec<NameDiagnostic>,
) -> Vec<DiscoveredManifest> {
    let mut manifests = Vec::new();
    let mut seen_rel: BTreeSet<String> = BTreeSet::new();

    let root_cargo = root.join("Cargo.toml");
    let mut ws_publish_false = false;
    let mut members: Vec<String> = Vec::new();

    let root_manifest = crate::rust_scan::resolve_contained_path(root, &root_cargo)
        .and_then(|path| fs::read_to_string(path).map_err(|e| e.to_string()));
    match root_manifest {
        Ok(text) => match toml_lite::parse(&text) {
            Ok(doc) => {
                if let Some(ws) = doc.root.get("workspace").and_then(toml_lite::Value::as_table) {
                    if let Some(ws_pkg) = ws.get("package").and_then(toml_lite::Value::as_table) {
                        ws_publish_false = ws_pkg.get("publish") == Some(&toml_lite::Value::Bool(false));
                    }
                    if let Some(arr) = ws.get("members").and_then(toml_lite::Value::as_array) {
                        for m in arr {
                            if let Some(s) = m.as_str() {
                                members.push(s.to_owned());
                            }
                        }
                    }
                }
            }
            Err(e) => diags.push(NameDiagnostic {
                code: "manifest_parse_error",
                subject: "Cargo.toml".to_owned(),
                message: e,
            }),
        },
        Err(e) => diags.push(NameDiagnostic {
            code: "manifest_read_error",
            subject: "Cargo.toml".to_owned(),
            message: e,
        }),
    }

    for member in members {
        if !is_safe_rel_path(&member) || member.contains('*') {
            diags.push(NameDiagnostic {
                code: "unsafe_member_path",
                subject: member.clone(),
                message: "workspace member path must be a clean relative path without globs".to_owned(),
            });
            continue;
        }
        seen_rel.insert(format!("{member}/Cargo.toml"));
    }
    seen_rel.extend(cargo_members.iter().cloned());
    for rel in &seen_rel {
        match parse_manifest_file(root, &root.join(rel), rel.clone(), ws_publish_false) {
            Ok(m) => manifests.push(m),
            Err(msg) => diags.push(NameDiagnostic {
                code: "manifest_parse_error",
                subject: rel.clone(),
                message: msg,
            }),
        }
    }

    // Also scan `crates/*/Cargo.toml` and `satellites/*/Cargo.toml` so undeclared crates
    // omitted from `workspace.members` cannot hide from GATE-NAME-01.
    for parent in ["crates", "satellites"] {
        let dir = root.join(parent);
        let scan_error = |path: &Path, message| NameDiagnostic {
            code: "manifest_scan_error",
            subject: path.display().to_string(),
            message,
        };
        if matches!(fs::symlink_metadata(&dir), Err(error) if error.kind() == std::io::ErrorKind::NotFound) {
            continue;
        }
        if let Err(error) = crate::rust_scan::resolve_contained_path(root, &dir) {
            diags.push(scan_error(&dir, error));
            continue;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => { diags.push(scan_error(&dir, error.to_string())); continue; }
        };
        let paths = match crate::rust_scan::sort_directory_entries(entries.map(|entry| entry.map(|entry| entry.path()))) {
            Ok(paths) => paths,
            Err(error) => { diags.push(scan_error(&dir, error.to_string())); continue; }
        };
        for path in paths {
            if let Err(error) = crate::rust_scan::resolve_contained_path(root, &path) {
                diags.push(scan_error(&path, error));
                continue;
            }
            match fs::metadata(&path) {
                Ok(metadata) if !metadata.is_dir() => continue,
                Ok(_) => {}
                Err(error) => { diags.push(scan_error(&path, error.to_string())); continue; }
            }
            let Some(sub) = path.file_name().and_then(|name| name.to_str()) else {
                diags.push(scan_error(&path, "directory name is not UTF-8".into()));
                continue;
            };
            let rel = format!("{parent}/{sub}/Cargo.toml");
            if seen_rel.contains(&rel) { continue; }
            let manifest = path.join("Cargo.toml");
            match fs::metadata(&manifest) {
                Ok(metadata) if metadata.is_file() => {
                    seen_rel.insert(rel.clone());
                    match parse_manifest_file(root, &manifest, rel.clone(), ws_publish_false) {
                        Ok(m) => manifests.push(m),
                        Err(message) => diags.push(NameDiagnostic { code: "manifest_parse_error", subject: rel, message }),
                    }
                }
                Ok(_) => diags.push(scan_error(&manifest, "manifest is not a regular file".into())),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => diags.push(scan_error(&manifest, error.to_string())),
            }
        }
    }

    manifests.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    manifests
}

/// Runs GATE-NAME-01 (pre-verb stage) over `root` against `budgets` and `crosswalk`.
pub fn check_workspace_names(
    root: &Path,
    budgets: &BudgetRegistry,
    budgets_digest: String,
    crosswalk: &NameCrosswalk,
    crosswalk_digest: String,
    verbs_path: Option<&Path>,
) -> NamesReport {
    let mut diags = Vec::new();

    // 1. Cross-check 75 canonical rows and 21 retired synonyms
    if budgets.crates.len() != 75 {
        diags.push(NameDiagnostic {
            code: "budget_row_count",
            subject: "registries/budgets.toml".to_owned(),
            message: format!("GATE-NAME-01 requires exactly 75 rows, found {}", budgets.crates.len()),
        });
    }
    if crosswalk.crates.len() != 75 {
        diags.push(NameDiagnostic {
            code: "crosswalk_crate_count",
            subject: "crosswalk-42.1.toml".to_owned(),
            message: format!("crosswalk must declare exactly 75 crates, found {}", crosswalk.crates.len()),
        });
    }
    if crosswalk.synonyms.len() != 21 {
        diags.push(NameDiagnostic {
            code: "crosswalk_synonym_count",
            subject: "crosswalk-42.1.toml".to_owned(),
            message: format!("crosswalk must declare exactly 21 retired synonyms, found {}", crosswalk.synonyms.len()),
        });
    }

    // Verify Ledger -> fpline-books (`books`) and Trench -> fpline-ledger (`log`) + D-32 policy
    match crosswalk.resolve_subsystem("Ledger") {
        Some(s) if s.primary_crate == "fpline-books" && s.cli_noun.as_deref() == Some("books") => {}
        _ => diags.push(NameDiagnostic {
            code: "crosswalk_ledger_mismatch",
            subject: "Ledger".to_owned(),
            message: "Ledger subsystem must map to primary crate `fpline-books` and CLI noun `books` (ADR-LEAD-03)".to_owned(),
        }),
    }
    match crosswalk.resolve_subsystem("Trench") {
        Some(s) if s.primary_crate == "fpline-ledger" && s.cli_noun.as_deref() == Some("log") => {}
        _ => diags.push(NameDiagnostic {
            code: "crosswalk_trench_mismatch",
            subject: "Trench".to_owned(),
            message: "Trench subsystem must map to primary crate `fpline-ledger` and CLI noun `log` (§42.1)".to_owned(),
        }),
    }
    if crosswalk.d32.crate_prefix != "fpline-"
        || crosswalk.d32.env_prefix != "FPLINE_"
        || crosswalk.d32.format_magic != "FPLN"
        || !crosswalk.d32.forbidden_cli_nouns.iter().any(|n| n == "ledger")
        || crosswalk.d32.binaries.as_slice()
            != ["fpline", "fplined", "fpline-mcp", "fpline-tui", "fpline-scored"]
    {
        diags.push(NameDiagnostic {
            code: "d32_policy_mismatch",
            subject: "crosswalk-42.1.toml".to_owned(),
            message: "D-32 table must match fpline- prefix, publish=false, 5 reserved binaries, FPLINE_ env prefix, FPLN magic, and forbidden CLI noun `ledger`".to_owned(),
        });
    }
    if let Err(d) = crosswalk.check_env_var("FPLINE_CAS_ROOT") {
        diags.push(d);
    }
    if let Err(d) = crosswalk.check_format_magic("FPLN") {
        diags.push(d);
    }

    // Reconcile 75 names 1-to-1 between budgets.toml and crosswalk-42.1.toml
    let budget_names: BTreeSet<&str> = budgets.crates.iter().map(|r| r.crate_name.as_str()).collect();
    for name in &crosswalk.crates {
        if !budget_names.contains(name.as_str()) {
            diags.push(NameDiagnostic {
                code: "budget_missing_canonical",
                subject: name.clone(),
                message: "canonical crate in crosswalk is missing from registries/budgets.toml".to_owned(),
            });
        }
    }
    for row in &budgets.crates {
        if !crosswalk.crates.contains(&row.crate_name) {
            diags.push(NameDiagnostic {
                code: "budget_undeclared_crate",
                subject: row.crate_name.clone(),
                message: "crate in registries/budgets.toml is not in canonical §42.1 crosswalk".to_owned(),
            });
        }
    }

    // 2. Discover active workspace manifests and validate every single one
    let cargo_members = cargo_workspace_member_manifests(root).and_then(|mut members| {
        if members.iter().any(|p| p.starts_with("satellites/")) {
            return Err("satellite present in main workspace".to_owned());
        }
        for name in crate::check_budgets::satellite_members(root, budgets)?.keys() {
            members.insert(format!("satellites/{name}/Cargo.toml"));
        }
        Ok(members)
    }).map_err(|message| {
        diags.push(NameDiagnostic {
            code: "cargo_workspace_membership",
            subject: "Cargo.toml".to_owned(),
            message,
        });
    });
    let no_members = BTreeSet::new();
    let manifests = discover_workspace_manifests(root, cargo_members.as_ref().unwrap_or(&no_members), &mut diags);
    let mut candidate_hash_material = Vec::new();
    let mut found_active_pkgs: BTreeSet<String> = BTreeSet::new();
    let mut active_manifest_labels = Vec::new();

    for m in &manifests {
        candidate_hash_material.extend_from_slice(m.rel_path.as_bytes());
        candidate_hash_material.push(0);
        candidate_hash_material.extend_from_slice(&m.raw_bytes);
        candidate_hash_material.push(0);
        let is_member = cargo_members.as_ref().is_ok_and(|paths| paths.contains(&m.rel_path));
        if is_member {
            active_manifest_labels.push(format!("{} ({})", m.rel_path, m.pkg_name));
        }

        // D-32 publish = false check
        if !m.publish_false {
            diags.push(NameDiagnostic {
                code: "d32_publish_not_false",
                subject: m.rel_path.clone(),
                message: format!("crate `{}` must set `publish = false` (D-32)", m.pkg_name),
            });
        }

        // D-32 prefix check (`xtask` or `fpline-*`)
        if m.pkg_name != "xtask" && !m.pkg_name.starts_with(&crosswalk.d32.crate_prefix) {
            diags.push(NameDiagnostic {
                code: "d32_bad_prefix",
                subject: m.pkg_name.clone(),
                message: format!(
                    "crate `{}` in `{}` violates D-32 prefix `{}`",
                    m.pkg_name, m.rel_path, crosswalk.d32.crate_prefix
                ),
            });
        }

        // D-32 binary names check
        for bin in &m.bin_names {
            if bin != "xtask" && !crosswalk.d32.binaries.iter().any(|b| b == bin) {
                diags.push(NameDiagnostic {
                    code: "d32_undeclared_binary",
                    subject: bin.clone(),
                    message: format!(
                        "binary `{bin}` in `{}` is not in D-32 reserved binaries {:?}",
                        m.rel_path, crosswalk.d32.binaries
                    ),
                });
            }
        }

        // Canonical / synonym / not-a-crate / planned-in-active check
        match crosswalk.canonicalize_crate_name(&m.pkg_name) {
            CanonicalNameResult::Canonical(cname) => {
                // Discovery also sees manifests outside Cargo's member list.
                // A copy in satellites/other must not borrow the canonical
                // satellite's registration or hide a main-workspace package.
                let misplaced = budgets.by_name(&cname).is_some_and(|row| {
                    if row.layer == crate::check_budgets::Layer::Satellite {
                        m.rel_path != format!("satellites/{cname}/Cargo.toml")
                    } else {
                        m.rel_path.starts_with("satellites/")
                    }
                });
                if misplaced || (is_member && !found_active_pkgs.insert(cname.clone())) {
                    diags.push(NameDiagnostic {
                        code: "cargo_workspace_membership",
                        subject: cname.clone(),
                        message: format!("duplicate or misplaced Cargo member at {}", m.rel_path),
                    });
                }
                match budgets.by_name(&cname) {
                    Some(row) if row.status == CrateStatus::Planned => {
                        diags.push(NameDiagnostic {
                            code: "active_name_planned_crate",
                            subject: cname.clone(),
                            message: format!(
                                "planned crate `{cname}` appears in active workspace closure (`{}`); activate its registries/budgets.toml row with a valid CONTRACT.md first (§42.4 timing rule)",
                                m.rel_path
                            ),
                        });
                    }
                    Some(_) => {}
                    None => {
                        diags.push(NameDiagnostic {
                            code: "undeclared_crate",
                            subject: cname,
                            message: format!("crate in `{}` has no row in registries/budgets.toml", m.rel_path),
                        });
                    }
                }
            }
            CanonicalNameResult::RetiredSynonym {
                draft,
                canonical,
                canonical_crate,
                part,
            } => {
                diags.push(NameDiagnostic {
                    code: "retired_synonym_crate",
                    subject: draft.clone(),
                    message: format!(
                        "crate `{draft}` in `{}` is a retired {part} draft synonym; canonical target is `{canonical}` (crate `{canonical_crate}`)",
                        m.rel_path
                    ),
                });
            }
            CanonicalNameResult::NotACrate { name, kind, note } => {
                diags.push(NameDiagnostic {
                    code: "not_a_crate",
                    subject: name.clone(),
                    message: format!(
                        "`{name}` in `{}` is a {kind}, not a crate ({note})",
                        m.rel_path
                    ),
                });
            }
            CanonicalNameResult::Undeclared(name) => {
                diags.push(NameDiagnostic {
                    code: "undeclared_crate",
                    subject: name.clone(),
                    message: format!(
                        "undeclared crate `{name}` in `{}` is outside the 75-crate §42.3 map (L-7)",
                        m.rel_path
                    ),
                });
            }
        }
    }

    // 3. Every `status = "active"` row in registries/budgets.toml must resolve in the workspace
    for row in budgets.active_crates() {
        if cargo_members.is_ok() && !found_active_pkgs.contains(&row.crate_name) {
            diags.push(NameDiagnostic {
                code: "active_budget_missing_manifest",
                subject: row.crate_name.clone(),
                message: "row has `status = \"active\"` in registries/budgets.toml but no matching Cargo workspace member".to_owned(),
            });
        }
    }

    // 4. Optional generated-verb crosswalk check (BD-044 / BD-102 extension point)
    if let Some(vp) = verbs_path {
        match fs::read_to_string(vp) {
            Ok(vtext) => match toml_lite::parse(&vtext) {
                Ok(vdoc) => match vdoc.root.get("verb") {
                    Some(toml_lite::Value::Array(verbs)) => {
                        for (idx, item) in verbs.iter().enumerate() {
                            let Some(vt) = item.as_table() else {
                                diags.push(NameDiagnostic {
                                    code: "verbs_schema_error",
                                    subject: format!("{}#verb[{idx}]", vp.display()),
                                    message: "`[[verb]]` entry must be a table".to_owned(),
                                });
                                continue;
                            };
                            if let Some(noun) = vt.get("noun").and_then(toml_lite::Value::as_str)
                                && let Err(d) = crosswalk.check_cli_noun(noun)
                            {
                                diags.push(d);
                            }
                            if let Some(env_vars) = vt.get("env_vars").and_then(toml_lite::Value::as_array) {
                                for ev in env_vars {
                                    if let Some(ev_name) = ev.as_str()
                                        && let Err(d) = crosswalk.check_env_var(ev_name)
                                    {
                                        diags.push(d);
                                    }
                                }
                            }
                            if let Some(magic) = vt.get("format_magic").and_then(toml_lite::Value::as_str)
                                && let Err(d) = crosswalk.check_format_magic(magic)
                            {
                                diags.push(d);
                            }
                            if let Some(owner) = vt.get("crate").and_then(toml_lite::Value::as_str)
                                && !matches!(crosswalk.canonicalize_crate_name(owner), CanonicalNameResult::Canonical(_))
                            {
                                diags.push(NameDiagnostic {
                                    code: "verb_non_canonical_crate",
                                    subject: owner.to_owned(),
                                    message: format!("verb owner `{owner}` in `{}` does not resolve to a canonical crate", vp.display()),
                                });
                            }
                        }
                    }
                    Some(_) => diags.push(NameDiagnostic {
                        code: "verbs_schema_error",
                        subject: vp.display().to_string(),
                        message: "`verb` in verbs manifest must be an array of tables (`[[verb]]`)".to_owned(),
                    }),
                    None => {}
                },
                Err(e) => diags.push(NameDiagnostic {
                    code: "verbs_parse_error",
                    subject: vp.display().to_string(),
                    message: e,
                }),
            },
            Err(e) => diags.push(NameDiagnostic {
                code: "verbs_read_error",
                subject: vp.display().to_string(),
                message: e.to_string(),
            }),
        }
    }

    diags.sort_by(|a, b| (a.code, &a.subject, &a.message).cmp(&(b.code, &b.subject, &b.message)));

    NamesReport {
        total_budget_rows: budgets.crates.len(),
        active_rows: budgets.active_crates().count(),
        planned_rows: budgets.planned_crates().count(),
        synonym_count: crosswalk.synonyms.len(),
        active_manifests: active_manifest_labels,
        budgets_digest,
        crosswalk_digest,
        candidate_digest: format!("blake3:{}", blake3_hex(&candidate_hash_material)),
        diagnostics: diags,
    }
}

fn next_arg(args: &[String], i: &mut usize, flag: &str) -> Result<PathBuf, ExitCode> {
    *i += 1;
    args.get(*i).map(PathBuf::from).ok_or_else(|| {
        eprintln!("check-names: {flag} requires a path");
        ExitCode::from(2)
    })
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut budgets_path = PathBuf::from("registries/budgets.toml");
    let mut crosswalk_path = PathBuf::from("data/golden/bd-006/crosswalk-42.1.toml");
    let mut verbs_path: Option<PathBuf> = None;
    let mut verify_pin = true;
    let mut check_contract_files = true;
    let mut json_out = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => match next_arg(args, &mut i, "--root") { Ok(p) => root = p, Err(c) => return c },
            "--budgets" => match next_arg(args, &mut i, "--budgets") { Ok(p) => budgets_path = p, Err(c) => return c },
            "--crosswalk" => match next_arg(args, &mut i, "--crosswalk") { Ok(p) => crosswalk_path = p, Err(c) => return c },
            "--verbs" => match next_arg(args, &mut i, "--verbs") { Ok(p) => verbs_path = Some(p), Err(c) => return c },
            "--no-pin-check" => verify_pin = false,
            "--no-contract-files" => check_contract_files = false,
            "--json" => json_out = true,
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-names [--root <dir>] [--budgets <p>] [--crosswalk <p>] [--verbs <p>] [--no-pin-check] [--no-contract-files] [--json]");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("check-names: unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let budgets_bytes = match fs::read(&budgets_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("FAIL check-names: failed to read `{}`: {e}", budgets_path.display());
            return ExitCode::from(1);
        }
    };
    let budgets_digest = format!("blake3:{}", blake3_hex(&budgets_bytes));
    let budgets = match load_budgets_from_path(&budgets_path, check_contract_files.then_some(root.as_path())) {
        Ok(r) => r,
        Err(errs) => {
            if json_out {
                let es: Vec<String> = errs.iter().map(|e| json_escape(&e.to_string())).collect();
                println!("{{\"check\":\"check-names\",\"gate\":\"GATE-NAME-01\",\"verdict\":\"FAIL\",\"errors\":[{}]}}", es.join(","));
            } else {
                eprintln!("FAIL check-names: budgets validation failed:");
                for e in errs { eprintln!("  - {e}"); }
            }
            return ExitCode::from(1);
        }
    };

    let cw_bytes = match fs::read(&crosswalk_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("FAIL check-names: failed to read `{}`: {e}", crosswalk_path.display());
            return ExitCode::from(1);
        }
    };
    let cw_hex = blake3_hex(&cw_bytes);
    let cw_digest = format!("blake3:{cw_hex}");
    if verify_pin && cw_hex != PINNED_CROSSWALK_BLAKE3 {
        let msg = format!(
            "crosswalk BLAKE3 pin mismatch: expected blake3:{PINNED_CROSSWALK_BLAKE3}, observed {cw_digest}"
        );
        if json_out {
            println!("{{\"check\":\"check-names\",\"gate\":\"GATE-NAME-01\",\"verdict\":\"FAIL\",\"errors\":[{}]}}", json_escape(&msg));
        } else {
            eprintln!("FAIL check-names: {msg}");
        }
        return ExitCode::from(1);
    }
    let cw_text = match String::from_utf8(cw_bytes) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("FAIL check-names: crosswalk not UTF-8: {e}");
            return ExitCode::from(1);
        }
    };
    let crosswalk = match parse_crosswalk_str(&cw_text) {
        Ok(c) => c,
        Err(e) => {
            if json_out {
                println!("{{\"check\":\"check-names\",\"gate\":\"GATE-NAME-01\",\"verdict\":\"FAIL\",\"errors\":[{}]}}", json_escape(&e));
            } else {
                eprintln!("FAIL check-names: {e}");
            }
            return ExitCode::from(1);
        }
    };

    let report = check_workspace_names(
        &root,
        &budgets,
        budgets_digest,
        &crosswalk,
        cw_digest,
        verbs_path.as_deref(),
    );
    let passed = report.passed();

    if json_out {
        let es: Vec<String> = report.diagnostics.iter().map(|d| json_escape(&d.to_string())).collect();
        let ms: Vec<String> = report.active_manifests.iter().map(|m| json_escape(m)).collect();
        println!(
            "{{\"check\":\"check-names\",\"gate\":\"GATE-NAME-01\",\"stage\":\"pre-verb\",\"verdict\":\"{}\",\"total_rows\":{},\"active_rows\":{},\"planned_rows\":{},\"synonyms\":{},\"budgets_digest\":{},\"crosswalk_digest\":{},\"candidate_digest\":{},\"active_manifests\":[{}],\"errors\":[{}]}}",
            if passed { "PASS" } else { "FAIL" },
            report.total_budget_rows,
            report.active_rows,
            report.planned_rows,
            report.synonym_count,
            json_escape(&report.budgets_digest),
            json_escape(&report.crosswalk_digest),
            json_escape(&report.candidate_digest),
            ms.join(","),
            es.join(",")
        );
    } else if passed {
        println!(
            "PASS check-names (GATE-NAME-01 pre-verb): {} rows ({} active, {} planned), {} retired synonyms, budgets={} crosswalk={} candidate={}",
            report.total_budget_rows,
            report.active_rows,
            report.planned_rows,
            report.synonym_count,
            report.budgets_digest,
            report.crosswalk_digest,
            report.candidate_digest
        );
    } else {
        eprintln!("FAIL check-names (GATE-NAME-01 pre-verb):");
        for d in &report.diagnostics {
            eprintln!("  - {d}");
        }
    }

    if passed { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

// ---------------------------------------------------------------------------
// Tests: Unit, Property/Metamorphic, Golden, and Negative (BD-006 check-names)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn name_discovery_does_not_read_a_manifest_outside_its_root() {
        use std::os::unix::fs::symlink;
        let tmp = std::env::temp_dir().join(format!("fpline-name-root-{}", std::process::id()));
        let root = tmp.join("root");
        fs::create_dir_all(root.join("crates/member")).unwrap();
        fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/member\"]\n").unwrap();
        let contents = "[package]\nname = \"fpline-example\"\nversion = \"0.1.0\"\npublish = false\n";
        let manifest = root.join("crates/member/Cargo.toml");
        fs::write(&manifest, contents).unwrap();
        let mut diagnostics = Vec::new();
        let no_members = BTreeSet::new();
        assert_eq!(discover_workspace_manifests(&root, &no_members, &mut diagnostics).len(), 1);
        assert!(diagnostics.is_empty());

        let other = tmp.join("other.toml");
        fs::write(&other, contents).unwrap();
        fs::create_dir_all(root.join("satellites/other")).unwrap();
        symlink(other, root.join("satellites/other/Cargo.toml")).unwrap();
        assert_eq!(discover_workspace_manifests(&root, &no_members, &mut diagnostics).len(), 1);
        assert!(diagnostics.iter().any(|d| d.message.contains("outside")));
    }

    #[test]
    fn optional_discovery_root_is_skipped_only_when_absent() {
        let root = std::env::temp_dir().join(format!("fpline-bd006-discovery-io-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
        let mut diagnostics = Vec::new();
        let no_members = BTreeSet::new();
        discover_workspace_manifests(&root, &no_members, &mut diagnostics);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        fs::write(root.join("satellites"), "not a directory").unwrap();
        discover_workspace_manifests(&root, &no_members, &mut diagnostics);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "manifest_scan_error");
        assert!(diagnostics[0].subject.ends_with("satellites"));
    }

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits directly under repository root")
            .to_path_buf()
    }

    fn load_golden_crosswalk() -> (NameCrosswalk, String) {
        let path = repo_root().join("data/golden/bd-006/crosswalk-42.1.toml");
        let bytes = fs::read(&path).expect("read crosswalk-42.1.toml");
        let hex = blake3_hex(&bytes);
        let text = String::from_utf8(bytes).expect("UTF-8 crosswalk");
        let cw = parse_crosswalk_str(&text).expect("parse crosswalk-42.1.toml");
        (cw, hex)
    }

    #[test]
    fn subsystem_crosswalk_ledger() {
        let (cw, _) = load_golden_crosswalk();
        let m = cw.resolve_subsystem("Ledger").expect("Ledger subsystem must exist");
        assert_eq!(m.primary_crate, "fpline-books");
        assert_eq!(m.cli_noun.as_deref(), Some("books"));
        assert!(!m.crates.contains(&"fpline-ledger".to_owned()));
    }

    #[test]
    fn subsystem_crosswalk_trench() {
        let (cw, _) = load_golden_crosswalk();
        let m = cw.resolve_subsystem("Trench").expect("Trench subsystem must exist");
        assert_eq!(m.primary_crate, "fpline-ledger");
        assert_eq!(m.cli_noun.as_deref(), Some("log"));
        assert!(!m.crates.contains(&"fpline-books".to_owned()));
    }

    #[test]
    fn undeclared_name() {
        let root = repo_root();
        let (cw, cw_hex) = load_golden_crosswalk();
        let budgets = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("budgets");
        let ws = root.join("data/fixtures/bd-006/ws-synonym-survey-calib");
        let report = check_workspace_names(
            &ws,
            &budgets,
            "blake3:0".to_owned(),
            &cw,
            format!("blake3:{cw_hex}"),
            None,
        );
        assert!(!report.passed(), "fpline-survey-calib manifest must be rejected");
        assert!(
            report.diagnostics.iter().any(|d| d.code == "retired_synonym_crate"
                && d.subject == "fpline-survey-calib"
                && d.message.contains("fpline-harvest::calib")),
            "expected diagnostic naming fpline-harvest::calib, got: {:?}",
            report.diagnostics
        );
    }

    #[test]
    fn synonym_all_21() {
        let (cw, _) = load_golden_crosswalk();
        let expected: &[(&str, &str, &str)] = &[
            ("fpline-claim::envelope", "fpline-envelope", "fpline-envelope"),
            ("fpline-effect", "fpline-automata", "fpline-automata"),
            ("fpline-calib", "fpline-forecast", "fpline-forecast"),
            ("fpline-linepack", "fpline-hydro", "fpline-hydro"),
            ("fpline-verify", "fpline-gym-verify", "fpline-gym-verify"),
            ("fpline-lrs", "fpline-alignment", "fpline-alignment"),
            ("fpline-net", "fpline-alignment", "fpline-alignment"),
            ("fpline-meter", "fpline-prover", "fpline-prover"),
            ("fpline-parcel", "fpline-hydro", "fpline-hydro"),
            ("fpline-station", "fpline-hydro", "fpline-hydro"),
            ("fpline-fidelity", "fpline-numerics", "fpline-numerics"),
            ("fpline-acct-pack", "fpline-books", "fpline-books"),
            ("fpline-metrics", "fpline-books", "fpline-books"),
            ("fpline-acct-outbox", "fpline-fa-bridge", "fpline-fa-bridge"),
            ("fpline-acct-shadow", "fpline-fa-bridge", "fpline-fa-bridge"),
            ("fpline-capital", "fpline-openseason", "fpline-openseason"),
            ("fpline-survey-core", "fpline-harvest", "fpline-harvest"),
            ("fpline-survey-harvest", "fpline-harvest", "fpline-harvest"),
            ("fpline-survey-xwalk", "fpline-crosswalk", "fpline-crosswalk"),
            ("fpline-survey-synth", "fpline-synth", "fpline-synth"),
            ("fpline-survey-calib", "fpline-harvest::calib", "fpline-harvest"),
        ];
        assert_eq!(expected.len(), 21);
        assert_eq!(cw.synonyms.len(), 21);
        for &(draft, canon, canon_crate) in expected {
            match cw.canonicalize_crate_name(draft) {
                CanonicalNameResult::RetiredSynonym {
                    draft: d,
                    canonical: c,
                    canonical_crate: cc,
                    ..
                } => {
                    assert_eq!(d, draft);
                    assert_eq!(c, canon);
                    assert_eq!(cc, canon_crate);
                }
                other => panic!("expected RetiredSynonym for `{draft}`, got {other:?}"),
            }
        }
    }

    #[test]
    fn not_a_crate() {
        let (cw, _) = load_golden_crosswalk();
        for bad in ["fpline-gym", "fpline-v1", "fpline-scored", "fpline-survey", "fpline-registry::wording"] {
            assert!(
                matches!(cw.canonicalize_crate_name(bad), CanonicalNameResult::NotACrate { .. }),
                "`{bad}` must be classified as NotACrate"
            );
        }

        // Also test workspace fixture carrying a crate named `fpline-scored`
        let root = repo_root();
        let budgets = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("budgets");
        let ws = root.join("data/fixtures/bd-006/ws-not-a-crate-scored");
        let report = check_workspace_names(&ws, &budgets, "blake3:0".to_owned(), &cw, "blake3:0".to_owned(), None);
        assert!(!report.passed());
        assert!(report.diagnostics.iter().any(|d| d.code == "not_a_crate" && d.subject == "fpline-scored"));
    }

    #[test]
    fn planned_crate_in_active_closure_rejected() {
        let root = repo_root();
        let (cw, cw_hex) = load_golden_crosswalk();
        let budgets = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("budgets");
        let ws = root.join("data/fixtures/bd-006/ws-planned-in-active");
        let report = check_workspace_names(
            &ws,
            &budgets,
            "blake3:0".to_owned(),
            &cw,
            format!("blake3:{cw_hex}"),
            None,
        );
        assert!(!report.passed());
        assert!(
            report.diagnostics.iter().any(|d| d.code == "active_name_planned_crate" && d.subject == "fpline-cryo"),
            "expected active_name_planned_crate for fpline-cryo, got: {:?}",
            report.diagnostics
        );
    }

    #[test]
    fn forbidden_cli_noun_ledger_rejected() {
        let (cw, _) = load_golden_crosswalk();
        assert!(cw.check_cli_noun("ledger").is_err());
        assert!(cw.check_cli_noun("books").is_ok());
        assert!(cw.check_cli_noun("log").is_ok());
    }

    #[test]
    fn d32_naming_conventions_enforced() {
        let (cw, _) = load_golden_crosswalk();
        assert!(cw.check_env_var("FPLINE_CAS_ROOT").is_ok());
        assert!(cw.check_env_var("FPLINE_").is_err());
        assert!(cw.check_env_var("FMINE_CAS_ROOT").is_err());
        assert!(cw.check_format_magic("FPLN").is_ok());
        assert!(cw.check_format_magic("FMNE").is_err());

        // Also test undeclared crate fixture (`fpline-mystery`)
        let root = repo_root();
        let budgets = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("budgets");
        let ws = root.join("data/fixtures/bd-006/ws-undeclared-crate");
        let report = check_workspace_names(&ws, &budgets, "blake3:0".to_owned(), &cw, "blake3:0".to_owned(), None);
        assert!(!report.passed());
        assert!(
            report.diagnostics.iter().any(|d| d.code == "undeclared_crate" && d.subject == "fpline-mystery"),
            "expected undeclared_crate for fpline-mystery, got: {:?}",
            report.diagnostics
        );
    }

    #[test]
    fn prop_canonicalize_canonical_is_idempotent() {
        let (cw, _) = load_golden_crosswalk();
        assert_eq!(cw.crates.len(), 75);
        for name in &cw.crates {
            let first = cw.canonicalize_crate_name(name);
            assert_eq!(first, CanonicalNameResult::Canonical(name.clone()));
            if let CanonicalNameResult::Canonical(c) = first {
                assert_eq!(cw.canonicalize_crate_name(&c), CanonicalNameResult::Canonical(name.clone()));
            }
        }
    }

    #[test]
    fn prop_alias_never_materializes_second_crate() {
        let (cw, _) = load_golden_crosswalk();
        let mut materialized: BTreeSet<String> = cw.crates.clone();
        for syn in cw.synonyms.values() {
            materialized.insert(syn.canonical_crate.clone());
        }
        assert_eq!(materialized.len(), 75, "synonyms must never materialize a 76th crate");
    }

    #[test]
    fn prop_synonym_double_map_yields_same_crate() {
        let (cw, _) = load_golden_crosswalk();
        for draft in cw.synonyms.keys() {
            match cw.canonicalize_crate_name(draft) {
                CanonicalNameResult::RetiredSynonym { canonical_crate, .. } => {
                    assert_eq!(
                        cw.canonicalize_crate_name(&canonical_crate),
                        CanonicalNameResult::Canonical(canonical_crate)
                    );
                }
                other => panic!("expected synonym for {draft}, got {other:?}"),
            }
        }
    }

    #[test]
    fn golden_crosswalk_42_1_pin_and_clean_workspace() {
        let root = repo_root();
        let (cw, cw_hex) = load_golden_crosswalk();
        assert_eq!(cw_hex, PINNED_CROSSWALK_BLAKE3, "crosswalk-42.1.toml BLAKE3 pin mismatch");
        assert_eq!(cw.crates.len(), 75);
        assert_eq!(cw.synonyms.len(), 21);

        let budgets = load_budgets_from_path(&root.join("registries/budgets.toml"), Some(&root))
            .expect("registries/budgets.toml must load");
        let b_bytes = fs::read(root.join("registries/budgets.toml")).expect("read budgets");
        let report = check_workspace_names(
            &root,
            &budgets,
            format!("blake3:{}", blake3_hex(&b_bytes)),
            &cw,
            format!("blake3:{cw_hex}"),
            None,
        );
        assert!(
            report.passed(),
            "clean workspace must pass GATE-NAME-01 pre-verb stage; diagnostics: {:?}",
            report.diagnostics
        );
        assert_eq!(report.total_budget_rows, 75);
        assert!(report.active_rows >= 1, "at least xtask must be active");
        assert_eq!(report.active_rows + report.planned_rows, 75);
        assert_eq!(report.active_manifests.len(), report.active_rows);
        assert!(report.active_manifests.iter().any(|m| {
            m == "satellites/fpline-fa-conformance/Cargo.toml (fpline-fa-conformance)"
        }));
    }

    fn write_minimal_ws(dir: &Path, root_cargo: &str, xtask_cargo: &str) {
        fs::create_dir_all(dir.join("xtask/src")).expect("mkdir xtask/src");
        fs::write(dir.join("Cargo.toml"), root_cargo).expect("write root Cargo.toml");
        fs::write(dir.join("xtask/Cargo.toml"), xtask_cargo).expect("write xtask/Cargo.toml");
        fs::write(dir.join("xtask/src/main.rs"), "fn main() {}\n").expect("write xtask/src/main.rs");
    }

    /// Freeze active rows to the packages in a hermetic test workspace.
    fn write_active_budgets_fixture(root: &Path, dir: &Path, active_names: &[&str]) -> PathBuf {
        fs::create_dir_all(dir).expect("mkdir budgets fixture dir");
        let live = fs::read_to_string(root.join("registries/budgets.toml")).expect("read live budgets.toml");
        let mut out = String::with_capacity(live.len());
        let mut parts = live.split("[[crate]]");
        if let Some(header) = parts.next() {
            out.push_str(header);
        }
        for block in parts {
            out.push_str("[[crate]]");
            let is_active = block.lines().any(|line| {
                line.trim().strip_prefix("crate = \"").and_then(|name| name.strip_suffix('"'))
                    .is_some_and(|name| active_names.contains(&name))
            });
            if is_active {
                out.push_str(block);
            } else {
                for line in block.split_inclusive('\n') {
                    let trimmed = line.trim();
                    if trimmed == "status = \"active\"" {
                        out.push_str("status = \"planned\"\n");
                    } else if trimmed.starts_with("contract = ") {
                        continue;
                    } else {
                        out.push_str(line);
                    }
                }
            }
        }
        let path = dir.join("fixture-budgets.toml");
        fs::write(&path, out).expect("write hermetic budgets fixture");
        path
    }

    #[test]
    fn isolated_example_is_legal_but_a_shadow_manifest_or_binary_is_not() {
        let root = repo_root();
        let (cw, digest) = load_golden_crosswalk();
        let name = "fpline-fa-conformance";
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let ws =
            std::env::temp_dir().join(format!("fpline-bd196-names-{}-{stamp}", std::process::id()));
        write_minimal_ws(
            &ws,
            "[workspace]\nmembers = [\"xtask\"]\nresolver = \"3\"\n",
            "[package]\nname = \"xtask\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n",
        );
        let fixture = write_active_budgets_fixture(&root, &ws, &["xtask", name]);
        let budgets = load_budgets_from_path(&fixture, None).unwrap();
        let dir = ws.join("satellites").join(name);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("examples")).unwrap();
        fs::write(
            dir.join("src/main.rs"),
            "pub const NAME: &str = env!(\"CARGO_PKG_NAME\");\n",
        )
        .unwrap();
        fs::write(
            dir.join("examples/compiler.rs"),
            "fn main() { println!(\"{}\", fpline_fa_conformance::NAME); }\n",
        )
        .unwrap();
        let manifest = format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\nautobins = false\n\
             [workspace]\nresolver = \"3\"\n[lib]\npath = \"src/main.rs\"\n\
             [[example]]\nname = \"{name}\"\npath = \"examples/compiler.rs\"\n"
        );
        fs::write(dir.join("Cargo.toml"), &manifest).unwrap();
        fs::write(
            dir.join("Cargo.lock"),
            format!("version = 4\n[[package]]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
        )
        .unwrap();
        let check = || {
            check_workspace_names(
                &ws,
                &budgets,
                "blake3:0".into(),
                &cw,
                format!("blake3:{digest}"),
                None,
            )
        };
        let clean = check();
        assert!(clean.passed(), "{:?}", clean.diagnostics);
        assert_eq!(clean.active_manifests.len(), 2);

        let shadow = ws.join("satellites/other");
        fs::create_dir_all(&shadow).unwrap();
        fs::write(shadow.join("Cargo.toml"), &manifest).unwrap();
        let duplicate = check();
        assert_eq!(
            duplicate.diagnostics.len(),
            1,
            "{:?}",
            duplicate.diagnostics
        );
        let error = &duplicate.diagnostics[0];
        assert_eq!(error.code, "cargo_workspace_membership");
        assert_eq!(error.subject, name);
        assert!(error.message.contains("satellites/other/Cargo.toml"));

        fs::write(
            dir.join("Cargo.toml"),
            format!("{manifest}\n[[bin]]\nname = \"{name}\"\npath = \"src/bin.rs\"\n"),
        )
        .unwrap();
        fs::copy(dir.join("examples/compiler.rs"), dir.join("src/bin.rs")).unwrap();
        let binary = check();
        assert!(
            binary
                .diagnostics
                .iter()
                .any(|e| e.code == "d32_undeclared_binary" && e.subject == name)
        );
    }

    #[test]
    fn active_row_requires_cargo_membership_even_if_manifest_exists() {
        let root = repo_root();
        let (crosswalk, crosswalk_hex) = load_golden_crosswalk();
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let workspace = std::env::temp_dir().join(format!("fpline-bd006-members-{}-{stamp}", std::process::id()));
        let with_core = "[workspace]\nresolver = \"3\"\nmembers = [\"xtask\", \"crates/fpline-core\"]\n";
        write_minimal_ws(
            &workspace, with_core,
            "[package]\nname = \"xtask\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n",
        );
        let core = workspace.join("crates/fpline-core");
        fs::create_dir_all(core.join("src")).unwrap();
        fs::write(core.join("Cargo.toml"),
            "[package]\nname = \"fpline-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n").unwrap();
        fs::write(core.join("src/lib.rs"), "").unwrap();
        let budgets_path = write_active_budgets_fixture(&root, &workspace, &["xtask", "fpline-core"]);
        let budgets = load_budgets_from_path(&budgets_path, None).unwrap();
        let check = || check_workspace_names(&workspace, &budgets, "blake3:0".to_owned(),
            &crosswalk, format!("blake3:{crosswalk_hex}"), None);

        let member = check();
        assert!(member.passed(), "{:?}", member.diagnostics);
        assert_eq!(member.active_manifests.len(), 2);

        fs::write(workspace.join("Cargo.toml"),
            "[workspace]\nresolver = \"3\"\nmembers = [\"xtask\"]\nexclude = [\"crates/fpline-core\"]\n").unwrap();
        let excluded = check();
        assert_eq!(excluded.active_manifests, ["xtask/Cargo.toml (xtask)"]);
        assert_eq!(excluded.diagnostics.len(), 1, "{:?}", excluded.diagnostics);
        assert_eq!(excluded.diagnostics[0].code, "active_budget_missing_manifest");
        assert_eq!(excluded.diagnostics[0].subject, "fpline-core");

        fs::write(workspace.join("Cargo.toml"), with_core).unwrap();
        let rogue = workspace.join("crates/fpline-mystery");
        fs::create_dir_all(&rogue).unwrap();
        fs::write(rogue.join("Cargo.toml"),
            "[package]\nname = \"fpline-mystery\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n").unwrap();
        let undisclosed = check();
        assert_eq!(undisclosed.diagnostics.len(), 1, "{:?}", undisclosed.diagnostics);
        assert_eq!(undisclosed.diagnostics[0].code, "undeclared_crate");
        assert_eq!(undisclosed.diagnostics[0].subject, "fpline-mystery");
    }

    #[test]
    fn neg_d32_manifest_checks_through_check_workspace_names_and_cli() {
        let root = repo_root();
        let (cw, cw_hex) = load_golden_crosswalk();
        let cw_path = root.join("data/golden/bd-006/crosswalk-42.1.toml");
        let base = std::env::temp_dir().join(format!("fpline-bd006-d32-{}", std::process::id()));
        let budgets_path = write_active_budgets_fixture(&root, &base, &["xtask"]);
        let budgets = load_budgets_from_path(&budgets_path, None).expect("hermetic budgets");

        // Positive control: clean xtask-only workspace passes both check_workspace_names and CLI.
        let ws_clean = base.join("ws-clean");
        write_minimal_ws(
            &ws_clean,
            "[workspace]\nmembers = [\"xtask\"]\nresolver = \"2\"\n[workspace.package]\npublish = false\n",
            "[package]\nname = \"xtask\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish.workspace = true\n",
        );
        let rep_clean = check_workspace_names(&ws_clean, &budgets, "blake3:0".to_owned(), &cw, format!("blake3:{cw_hex}"), None);
        assert!(rep_clean.passed(), "clean xtask-only fixture must pass hermetic budgets: {:?}", rep_clean.diagnostics);
        let cli_clean = run(&[
            "--root".into(), ws_clean.display().to_string(),
            "--budgets".into(), budgets_path.display().to_string(),
            "--crosswalk".into(), cw_path.display().to_string(),
            "--no-contract-files".into(), "--json".into(),
        ]);
        assert_eq!(cli_clean, ExitCode::SUCCESS, "CLI check-names must pass on clean xtask-only fixture");

        // Case 1: publish = true violates D-32 (`d32_publish_not_false`)
        let ws_pub = base.join("ws-publish-true");
        write_minimal_ws(
            &ws_pub,
            "[workspace]\nmembers = [\"xtask\"]\nresolver = \"2\"\n",
            "[package]\nname = \"xtask\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = true\n",
        );
        let rep_pub = check_workspace_names(&ws_pub, &budgets, "blake3:0".to_owned(), &cw, format!("blake3:{cw_hex}"), None);
        assert!(!rep_pub.passed());
        assert!(
            rep_pub.diagnostics.iter().any(|d| d.code == "d32_publish_not_false"),
            "expected d32_publish_not_false, got: {:?}", rep_pub.diagnostics
        );
        assert_eq!(rep_pub.diagnostics.len(), 1, "publish=true fixture should trigger only d32_publish_not_false: {:?}", rep_pub.diagnostics);
        let cli_pub = run(&[
            "--root".into(), ws_pub.display().to_string(),
            "--budgets".into(), budgets_path.display().to_string(),
            "--crosswalk".into(), cw_path.display().to_string(),
            "--no-contract-files".into(), "--json".into(),
        ]);
        assert_ne!(cli_pub, ExitCode::SUCCESS, "CLI check-names must fail on d32_publish_not_false");

        // Case 2: non-`fpline-` crate prefix (`fmine-core`) violates D-32 (`d32_bad_prefix`)
        let ws_pre = base.join("ws-bad-prefix");
        write_minimal_ws(
            &ws_pre,
            "[workspace]\nmembers = [\"xtask\", \"crates/fmine-core\"]\nresolver = \"2\"\n[workspace.package]\npublish = false\n",
            "[package]\nname = \"xtask\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish.workspace = true\n",
        );
        fs::create_dir_all(ws_pre.join("crates/fmine-core/src")).expect("mkdir fmine-core");
        fs::write(
            ws_pre.join("crates/fmine-core/Cargo.toml"),
            "[package]\nname = \"fmine-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish.workspace = true\n",
        ).expect("write fmine-core Cargo.toml");
        fs::write(ws_pre.join("crates/fmine-core/src/lib.rs"), "").expect("write fmine-core target");
        let rep_pre = check_workspace_names(&ws_pre, &budgets, "blake3:0".to_owned(), &cw, format!("blake3:{cw_hex}"), None);
        assert!(!rep_pre.passed());
        assert!(
            rep_pre.diagnostics.iter().any(|d| d.code == "d32_bad_prefix" && d.subject == "fmine-core"),
            "expected d32_bad_prefix for fmine-core, got: {:?}", rep_pre.diagnostics
        );
        assert!(
            !rep_pre.diagnostics.iter().any(|d| d.code == "active_budget_missing_manifest"),
            "hermetic budgets fixture must not trigger active_budget_missing_manifest: {:?}", rep_pre.diagnostics
        );
        let cli_pre = run(&[
            "--root".into(), ws_pre.display().to_string(),
            "--budgets".into(), budgets_path.display().to_string(),
            "--crosswalk".into(), cw_path.display().to_string(),
            "--no-contract-files".into(), "--json".into(),
        ]);
        assert_ne!(cli_pre, ExitCode::SUCCESS, "CLI check-names must fail on d32_bad_prefix");

        // Case 3: undeclared `[[bin]]` violates D-32 (`d32_undeclared_binary`)
        let ws_bin = base.join("ws-bad-bin");
        write_minimal_ws(
            &ws_bin,
            "[workspace]\nmembers = [\"xtask\"]\nresolver = \"2\"\n[workspace.package]\npublish = false\n",
            "[package]\nname = \"xtask\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish.workspace = true\n\n[[bin]]\nname = \"fpline-rogue\"\npath = \"src/main.rs\"\n",
        );
        let rep_bin = check_workspace_names(&ws_bin, &budgets, "blake3:0".to_owned(), &cw, format!("blake3:{cw_hex}"), None);
        assert!(!rep_bin.passed());
        assert!(
            rep_bin.diagnostics.iter().any(|d| d.code == "d32_undeclared_binary" && d.subject == "fpline-rogue"),
            "expected d32_undeclared_binary for fpline-rogue, got: {:?}", rep_bin.diagnostics
        );
        assert_eq!(rep_bin.diagnostics.len(), 1, "bad bin fixture should trigger only d32_undeclared_binary: {:?}", rep_bin.diagnostics);
        let cli_bin = run(&[
            "--root".into(), ws_bin.display().to_string(),
            "--budgets".into(), budgets_path.display().to_string(),
            "--crosswalk".into(), cw_path.display().to_string(),
            "--no-contract-files".into(), "--json".into(),
        ]);
        assert_ne!(cli_bin, ExitCode::SUCCESS, "CLI check-names must fail on d32_undeclared_binary");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn neg_verbs_checks_through_check_workspace_names_and_cli() {
        let root = repo_root();
        let (cw, cw_hex) = load_golden_crosswalk();
        let budgets_path = root.join("registries/budgets.toml");
        let cw_path = root.join("data/golden/bd-006/crosswalk-42.1.toml");
        let budgets = load_budgets_from_path(&budgets_path, None).expect("budgets");
        let base = std::env::temp_dir().join(format!("fpline-bd006-verbs-{}", std::process::id()));
        fs::create_dir_all(&base).expect("mkdir verbs tmp");

        // Positive control: valid verbs.toml passes both check_workspace_names and CLI
        let ok_verbs = base.join("verbs-ok.toml");
        fs::write(
            &ok_verbs,
            "[[verb]]\nnoun = \"books\"\nenv_vars = [\"FPLINE_CAS_ROOT\"]\nformat_magic = \"FPLN\"\ncrate = \"fpline-books\"\n",
        ).expect("write ok verbs");
        let rep_ok = check_workspace_names(&root, &budgets, "blake3:0".to_owned(), &cw, format!("blake3:{cw_hex}"), Some(&ok_verbs));
        assert!(rep_ok.passed(), "valid verbs.toml must pass: {:?}", rep_ok.diagnostics);
        let cli_ok = run(&[
            "--root".into(), root.display().to_string(),
            "--budgets".into(), budgets_path.display().to_string(),
            "--crosswalk".into(), cw_path.display().to_string(),
            "--verbs".into(), ok_verbs.display().to_string(),
            "--json".into(),
        ]);
        assert_eq!(cli_ok, ExitCode::SUCCESS, "CLI check-names --verbs must pass on valid verbs.toml");

        // Four isolated negative verb checks: forbidden_cli_noun, d32_bad_env_var, d32_bad_format_magic, verb_non_canonical_crate
        let cases: &[(&str, &str, &str)] = &[
            (
                "forbidden-noun",
                "[[verb]]\nnoun = \"ledger\"\nenv_vars = [\"FPLINE_CAS_ROOT\"]\nformat_magic = \"FPLN\"\ncrate = \"fpline-books\"\n",
                "forbidden_cli_noun",
            ),
            (
                "bad-env",
                "[[verb]]\nnoun = \"books\"\nenv_vars = [\"FMINE_CAS_ROOT\"]\nformat_magic = \"FPLN\"\ncrate = \"fpline-books\"\n",
                "d32_bad_env_var",
            ),
            (
                "bad-magic",
                "[[verb]]\nnoun = \"books\"\nenv_vars = [\"FPLINE_CAS_ROOT\"]\nformat_magic = \"FMNE\"\ncrate = \"fpline-books\"\n",
                "d32_bad_format_magic",
            ),
            (
                "non-canonical-crate",
                "[[verb]]\nnoun = \"books\"\nenv_vars = [\"FPLINE_CAS_ROOT\"]\nformat_magic = \"FPLN\"\ncrate = \"fpline-survey-calib\"\n",
                "verb_non_canonical_crate",
            ),
        ];
        for (label, body, exp_code) in cases {
            let p = base.join(format!("verbs-{label}.toml"));
            fs::write(&p, body).expect("write bad verbs");
            let rep = check_workspace_names(&root, &budgets, "blake3:0".to_owned(), &cw, format!("blake3:{cw_hex}"), Some(&p));
            assert!(!rep.passed(), "case `{label}` must fail check_workspace_names");
            assert!(
                rep.diagnostics.iter().any(|d| d.code == *exp_code),
                "case `{label}` expected `{exp_code}`, got: {:?}", rep.diagnostics
            );
            assert_eq!(rep.diagnostics.len(), 1, "case `{label}` should trigger only `{exp_code}`: {:?}", rep.diagnostics);
            let cli = run(&[
                "--root".into(), root.display().to_string(),
                "--budgets".into(), budgets_path.display().to_string(),
                "--crosswalk".into(), cw_path.display().to_string(),
                "--verbs".into(), p.display().to_string(),
                "--json".into(),
            ]);
            assert_ne!(cli, ExitCode::SUCCESS, "CLI check-names --verbs must fail on `{label}`");
        }

        // Missing verbs file must also fail closed (`verbs_read_error`)
        let missing = base.join("verbs-does-not-exist.toml");
        let rep_missing = check_workspace_names(&root, &budgets, "blake3:0".to_owned(), &cw, format!("blake3:{cw_hex}"), Some(&missing));
        assert!(rep_missing.diagnostics.iter().any(|d| d.code == "verbs_read_error"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn autobins_false_produces_no_binary_and_default_autobins_catches_src_bin() {
        let root = repo_root();
        let (cw, cw_hex) = load_golden_crosswalk();
        let base = std::env::temp_dir().join(format!("fpline-bd006-autobins-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);

        // Activate `xtask` and `fpline-registry` in a hermetic budgets copy.
        fs::create_dir_all(&base).expect("mkdir base");
        let live = fs::read_to_string(root.join("registries/budgets.toml")).expect("read live budgets");
        let mut out = String::with_capacity(live.len());
        let mut parts = live.split("[[crate]]");
        if let Some(header) = parts.next() {
            out.push_str(header);
        }
        for block in parts {
            out.push_str("[[crate]]");
            let keep_active = block
                .lines()
                .any(|l| matches!(l.trim(), "crate = \"xtask\"" | "crate = \"fpline-registry\""));
            if keep_active {
                out.push_str(block);
            } else {
                for line in block.split_inclusive('\n') {
                    let trimmed = line.trim();
                    if trimmed == "status = \"active\"" {
                        out.push_str("status = \"planned\"\n");
                    } else if trimmed.starts_with("contract = ") {
                        continue;
                    } else {
                        out.push_str(line);
                    }
                }
            }
        }
        let budgets_path = base.join("budgets-reg.toml");
        fs::write(&budgets_path, out).expect("write hermetic budgets");
        let budgets = load_budgets_from_path(&budgets_path, None).expect("load hermetic budgets");

        let ws_root_toml = "[workspace]\nmembers = [\"xtask\", \"crates/fpline-registry\"]\nresolver = \"3\"\n[workspace.package]\npublish = false\n";
        let xtask_toml = "[package]\nname = \"xtask\"\nversion = \"0.0.1\"\nedition = \"2024\"\npublish.workspace = true\n";

        // Negative: `autobins = false` + `src/bin/registry-check.rs` produces NO binary target.
        let ws_disabled = base.join("ws-autobins-false");
        write_minimal_ws(&ws_disabled, ws_root_toml, xtask_toml);
        fs::create_dir_all(ws_disabled.join("crates/fpline-registry/src/bin")).expect("mkdir reg src/bin");
        fs::write(
            ws_disabled.join("crates/fpline-registry/Cargo.toml"),
            "[package]\nname = \"fpline-registry\"\nversion = \"0.0.1\"\nedition = \"2024\"\npublish.workspace = true\nautobins = false\n",
        )
        .expect("write reg Cargo.toml");
        fs::write(ws_disabled.join("crates/fpline-registry/src/lib.rs"), "").expect("write registry library target");
        fs::write(
            ws_disabled.join("crates/fpline-registry/src/bin/registry-check.rs"),
            "pub fn run_cli() -> i32 { 0 }\n",
        )
        .expect("write registry-check.rs");
        let rep_disabled = check_workspace_names(
            &ws_disabled,
            &budgets,
            "blake3:0".to_owned(),
            &cw,
            format!("blake3:{cw_hex}"),
            None,
        );
        assert!(
            rep_disabled.passed(),
            "autobins = false with src/bin/registry-check.rs must pass check-names: {:?}",
            rep_disabled.diagnostics
        );

        // Positive: default autobins (omitted) discovers `src/bin/registry-check.rs` and flags `d32_undeclared_binary`.
        let ws_default = base.join("ws-autobins-default");
        write_minimal_ws(&ws_default, ws_root_toml, xtask_toml);
        fs::create_dir_all(ws_default.join("crates/fpline-registry/src/bin")).expect("mkdir reg src/bin");
        fs::write(
            ws_default.join("crates/fpline-registry/Cargo.toml"),
            "[package]\nname = \"fpline-registry\"\nversion = \"0.0.1\"\nedition = \"2024\"\npublish.workspace = true\n",
        )
        .expect("write default reg Cargo.toml");
        fs::write(
            ws_default.join("crates/fpline-registry/src/bin/registry-check.rs"),
            "pub fn run_cli() -> i32 { 0 }\n",
        )
        .expect("write default registry-check.rs");
        let rep_default = check_workspace_names(
            &ws_default,
            &budgets,
            "blake3:0".to_owned(),
            &cw,
            format!("blake3:{cw_hex}"),
            None,
        );
        assert!(!rep_default.passed(), "default autobins must reject src/bin/registry-check.rs");
        assert!(
            rep_default
                .diagnostics
                .iter()
                .any(|d| d.code == "d32_undeclared_binary" && d.subject == "registry-check"),
            "expected d32_undeclared_binary for registry-check, got: {:?}",
            rep_default.diagnostics
        );
        assert_eq!(
            rep_default.diagnostics.len(),
            1,
            "expected isolated single d32_undeclared_binary diagnostic: {:?}",
            rep_default.diagnostics
        );

        // Negative: `autobins = false` alongside an explicit `[[bin]]` MUST still fail `check-names`
        // with `d32_undeclared_binary` (fails if `discover_cargo_bin_names` returns empty when `!autobins`).
        let ws_explicit_disabled = base.join("ws-autobins-false-explicit-bin");
        write_minimal_ws(&ws_explicit_disabled, ws_root_toml, xtask_toml);
        fs::create_dir_all(ws_explicit_disabled.join("crates/fpline-registry/src/bin"))
            .expect("mkdir explicit reg src/bin");
        fs::write(
            ws_explicit_disabled.join("crates/fpline-registry/Cargo.toml"),
            "[package]\nname = \"fpline-registry\"\nversion = \"0.0.1\"\nedition = \"2024\"\npublish.workspace = true\nautobins = false\n\n[[bin]]\nname = \"registry-check\"\npath = \"src/bin/registry-check.rs\"\n",
        )
        .expect("write explicit reg Cargo.toml");
        fs::write(
            ws_explicit_disabled.join("crates/fpline-registry/src/bin/registry-check.rs"),
            "pub fn run_cli() -> i32 { 0 }\n",
        )
        .expect("write explicit registry-check.rs");
        let rep_explicit = check_workspace_names(
            &ws_explicit_disabled,
            &budgets,
            "blake3:0".to_owned(),
            &cw,
            format!("blake3:{cw_hex}"),
            None,
        );
        assert!(
            !rep_explicit.passed(),
            "autobins = false with explicit [[bin]] registry-check must still fail check-names"
        );
        assert!(
            rep_explicit
                .diagnostics
                .iter()
                .any(|d| d.code == "d32_undeclared_binary" && d.subject == "registry-check"),
            "expected d32_undeclared_binary for explicit [[bin]] with autobins=false, got: {:?}",
            rep_explicit.diagnostics
        );
        assert_eq!(
            rep_explicit.diagnostics.len(),
            1,
            "expected isolated single d32_undeclared_binary diagnostic: {:?}",
            rep_explicit.diagnostics
        );

        let _ = fs::remove_dir_all(&base);
    }
}
