#![forbid(unsafe_code)]

//! `xtask check-scope` — BD-003 GATE-SCOPE-01 non-test Rust LOC budgeting (warn at 80%,
//! BUDGET-AMEND ADR at 100%, hard block at >= 115% including exact equality even with an
//! ADR per PR2), low-LOC variance classes (§42.4 1–5), eligible first-consumer evidence,
//! and §45.7 licence/frankensim closure inspection recorded with §51.10 `GateRecord` fields.
//!
//! Std-only; reuses `check_budgets`, `check_deps`, and `check_layers` helpers.
//! Counts every crate honestly (including `xtask` itself, zero exemptions).
//! Emits CI diagnostics only (exit 0 pass, 1 fail, 2 CLI usage; never `FPLINE-REF-*`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::check_budgets::{BudgetRegistry, BudgetRow, Milestone, checked_governing_loc, load_budgets_from_path, validate_contract_filled};
use crate::check_deps::{
    BuildProfile, CargoMetadata, MetaPackage, RiderCheckResult, parse_cargo_metadata_json,
    verify_rider_license_text,
};
use crate::check_layers::{
    CommonProfileArgs, ParsedBudgetAmendAdr, extract_bullet_field, is_approved_status_value, is_bead_id,
    is_first_party_pkg, jnum, jobj, jopt, jstr, load_budget_amend_adrs, load_build_profiles,
    inactive_profile_row, live_activation_metadata, load_metadata_for_profile, profile_rows_verdict,
    reachable_resolved_ids, read_adr_markdown, read_contained_adr,
    select_profile_root_ids, visible_markdown_lines,
};
use crate::hash::blake3::prefixed_digest as blake3_digest;
use crate::json::Json as JsonValue;
use crate::rust_scan::{collect_rs_files_sorted, data_include_targets};
#[cfg(test)]
use crate::rust_scan::count_non_test_rust_loc_str;
pub use crate::rust_scan::count_crate_non_test_loc;
use crate::toml_lite::{self, Value as TomlValue};

const FRANKENSIM_CRATE_NAMES: &[&str] = &[
    "frankensim", "fs-matdb", "fs-thermochem", "fs-evidence", "fs-eproc", "fs-voi",
    "fs-robust", "fs-sparse", "fs-surrogate", "fs-ladder", "fs-exec", "fs-gasnet",
    "fs-core", "fs-sim", "fs-blake3", "fs-math",
];

const FRANKENSIM_RUST_IMPORTS: &[&str] = &[
    "frankensim", "fs_matdb", "fs_thermochem", "fs_evidence", "fs_eproc", "fs_voi",
    "fs_robust", "fs_sparse", "fs_surrogate", "fs_ladder", "fs_exec", "fs_gasnet",
    "fs_blake3", "fs_math",
];


// ============================================================================
// Variance classes (§42.4) and Budget Threshold Evaluation (PR2)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VarianceClass {
    Fulfilled = 1,
    ChangedEstimate = 2,
    DeferredIntegration = 3,
    RemovedScope = 4,
    Unexplained = 5,
}

impl VarianceClass {
    pub fn parse_code(code: i64) -> Option<Self> {
        match code {
            1 => Some(Self::Fulfilled), 2 => Some(Self::ChangedEstimate),
            3 => Some(Self::DeferredIntegration), 4 => Some(Self::RemovedScope),
            5 => Some(Self::Unexplained), _ => None,
        }
    }
    pub fn parse_label(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "fulfilled" => Some(Self::Fulfilled),
            "2" | "changed_estimate" | "changed-estimate" => Some(Self::ChangedEstimate),
            "3" | "deferred_integration" | "deferred-integration" => Some(Self::DeferredIntegration),
            "4" | "removed_scope" | "removed-scope" | "genuinely_removed_scope" => Some(Self::RemovedScope),
            "5" | "unexplained" => Some(Self::Unexplained),
            _ => None,
        }
    }
    pub fn code(self) -> u8 { self as u8 }
    pub fn label(self) -> &'static str {
        match self {
            Self::Fulfilled => "fulfilled",
            Self::ChangedEstimate => "changed_estimate",
            Self::DeferredIntegration => "deferred_integration",
            Self::RemovedScope => "removed_scope",
            Self::Unexplained => "unexplained",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarianceRecord {
    pub crate_name: String,
    pub class: VarianceClass,
    pub evidence: String,
    pub deferred_slice: Option<String>,
    pub scope_change_adr: Option<String>,
    pub open: bool,
}

impl VarianceRecord {
    pub fn unexplained(crate_name: &str) -> Self {
        Self {
            crate_name: crate_name.to_string(),
            class: VarianceClass::Unexplained,
            evidence: "unclassified under-budget variance; stays open until classified (§42.4)".into(),
            deferred_slice: None,
            scope_change_adr: None,
            open: true,
        }
    }
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("class", jnum(self.class.code())),
            ("deferred_slice", jopt(&self.deferred_slice)),
            ("evidence", jstr(&self.evidence)),
            ("label", jstr(self.class.label())),
            ("open", JsonValue::Bool(self.open)),
            ("scope_change_adr", jopt(&self.scope_change_adr)),
        ])
    }
}

pub fn load_variances_toml(path: &Path) -> Result<BTreeMap<String, VarianceRecord>, String> {
    parse_variances_toml(&fs::read_to_string(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?)
}

pub fn parse_variances_toml(src: &str) -> Result<BTreeMap<String, VarianceRecord>, String> {
    let root = toml_lite::parse(src)?.root;
    let mut map = BTreeMap::new();
    for (idx, item) in root.get("variance").and_then(TomlValue::as_array).unwrap_or(&[]).iter().enumerate() {
        let t = item.as_table().ok_or_else(|| format!("variance[{idx}] must be a table"))?;
        let crate_name = t.get("crate").and_then(TomlValue::as_str).ok_or_else(|| format!("variance[{idx}] missing `crate`"))?.to_string();
        let class = match t.get("class") {
            Some(v) => match (v.as_int(), v.as_str()) {
                (Some(code), _) => VarianceClass::parse_code(code).ok_or_else(|| format!("variance[{idx}] invalid class"))?,
                (_, Some(label)) => VarianceClass::parse_label(label).ok_or_else(|| format!("variance[{idx}] invalid class"))?,
                _ => return Err(format!("variance[{idx}] invalid class type")),
            },
            None => return Err(format!("variance[{idx}] missing `class`")),
        };
        let opt_str = |k: &str| t.get(k).and_then(TomlValue::as_str).map(str::trim).filter(|s| !s.is_empty()).map(ToOwned::to_owned);
        map.insert(crate_name.clone(), VarianceRecord {
            crate_name,
            class,
            evidence: opt_str("evidence").unwrap_or_default(),
            deferred_slice: opt_str("deferred_slice"),
            scope_change_adr: opt_str("scope_change_adr"),
            open: class == VarianceClass::Unexplained,
        });
    }
    Ok(map)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThresholdVerdict { Pass, Warn, PassAmended, FailNoAdr, BlockCeiling }

impl ThresholdVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass", Self::Warn => "warn", Self::PassAmended => "pass_amended",
            Self::FailNoAdr => "fail_no_adr", Self::BlockCeiling => "block_ceiling",
        }
    }
}

/// Exact integer threshold check (§42.4, §57.7 rule 4, PR2):
/// `>= 115%` (equality included) ALWAYS blocks, even with a `BUDGET-AMEND` ADR.
pub fn evaluate_threshold(measured_loc: u64, governing_loc: u64, has_valid_adr: bool) -> ThresholdVerdict {
    if governing_loc == 0 { return ThresholdVerdict::BlockCeiling; }
    let (lhs, gov) = (u128::from(measured_loc) * 100, u128::from(governing_loc));
    if lhs >= gov * 115 { ThresholdVerdict::BlockCeiling }
    else if lhs >= gov * 100 { if has_valid_adr { ThresholdVerdict::PassAmended } else { ThresholdVerdict::FailNoAdr } }
    else if lhs >= gov * 80 { ThresholdVerdict::Warn }
    else { ThresholdVerdict::Pass }
}

// ============================================================================
// Diagnostic & Report structures
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScopeDiagnostic {
    pub severity: String,
    pub profile: String,
    pub invocation: String,
    pub check: String,
    pub crate_name: String,
    pub clause: String,
    pub message: String,
}

impl ScopeDiagnostic {
    fn new(sev: &str, pid: &str, inv: &str, check: &str, krate: impl Into<String>, clause: &str, msg: impl Into<String>) -> Self {
        Self {
            severity: sev.into(), profile: pid.into(), invocation: inv.into(),
            check: check.into(), crate_name: krate.into(), clause: clause.into(), message: msg.into(),
        }
    }
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("check", jstr(&self.check)), ("clause", jstr(&self.clause)), ("crate", jstr(&self.crate_name)),
            ("invocation", jstr(&self.invocation)), ("message", jstr(&self.message)),
            ("profile", jstr(&self.profile)), ("severity", jstr(&self.severity)),
        ])
    }
    pub fn format_human(&self) -> String {
        format!("[{}] check={} profile={} invocation=\"{}\" crate={} clause=\"{}\": {}",
            self.severity, self.check, self.profile, self.invocation, self.crate_name, self.clause, self.message)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrateScopeUsage {
    pub crate_name: String,
    pub layer: String,
    pub first_ship: String,
    pub earliest_consuming_bead: Option<String>,
    pub profile_id: String,
    pub non_test_loc: u64,
    pub governing_budget_loc: u64,
    pub kloc_target: f64,
    pub ratio_pct: f64,
    pub threshold: ThresholdVerdict,
    pub budget_amend_adr: Option<String>,
    pub variance: Option<VarianceRecord>,
}

impl CrateScopeUsage {
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("budget_amend_adr", jopt(&self.budget_amend_adr)),
            ("crate", jstr(&self.crate_name)),
            ("earliest_consuming_bead", jopt(&self.earliest_consuming_bead)),
            ("first_ship", jstr(&self.first_ship)),
            ("governing_budget_loc", jnum(self.governing_budget_loc)),
            ("kloc_target", jnum(format!("{:.3}", self.kloc_target))),
            ("layer", jstr(&self.layer)),
            ("milestone_consumer", jstr(self.earliest_consuming_bead.as_deref().unwrap_or(&self.first_ship))),
            ("non_test_loc", jnum(self.non_test_loc)),
            ("ratio_pct", jnum(format!("{:.2}", self.ratio_pct))),
            ("resolved_profile", jstr(&self.profile_id)),
            ("threshold", jstr(self.threshold.as_str())),
            ("variance", self.variance.as_ref().map_or(JsonValue::Null, VarianceRecord::to_json_value)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoveredDependency {
    pub name: String,
    pub version: String,
    pub source: String,
    pub reason: String,
    pub closure_kind: String,
}

impl CoveredDependency {
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("closure_kind", jstr(&self.closure_kind)), ("name", jstr(&self.name)),
            ("reason", jstr(&self.reason)), ("source", jstr(&self.source)), ("version", jstr(&self.version)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureInspectionReport {
    pub profile_id: String,
    pub milestone: String,
    pub certifies_rider_free: bool,
    pub rider_note: String,
    pub dev_only_edges: &'static str,
    pub excluded_edge_kinds: &'static [&'static str],
    pub covered_dependencies: Vec<CoveredDependency>,
    pub lifts_inspected: usize,
    pub source_files_inspected: usize,
    pub frankensim_violations: usize,
}

impl ClosureInspectionReport {
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("certifies_rider_free", JsonValue::Bool(self.certifies_rider_free)),
            ("covered_dependencies", JsonValue::Array(self.covered_dependencies.iter().map(CoveredDependency::to_json_value).collect())),
            ("dev_only_edges", jstr(self.dev_only_edges)),
            ("excluded_edge_kinds", JsonValue::Array(self.excluded_edge_kinds.iter().copied().map(jstr).collect())),
            ("frankensim_violations", jnum(self.frankensim_violations)),
            ("lifts_inspected", jnum(self.lifts_inspected)),
            ("milestone", jstr(&self.milestone)),
            ("profile", jstr(&self.profile_id)),
            ("rider_note", jstr(&self.rider_note)),
            ("source_files_inspected", jnum(self.source_files_inspected)),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct ProfileScopeReport {
    pub profile_id: String,
    pub milestone: String,
    pub invocation: String,
    pub verdict: String,
    pub crates: Vec<CrateScopeUsage>,
    pub closure_inspection: ClosureInspectionReport,
    pub diagnostics: Vec<ScopeDiagnostic>,
    pub gate_record: JsonValue,
}

impl ProfileScopeReport {
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("closure_inspection", self.closure_inspection.to_json_value()),
            ("crates", JsonValue::Array(self.crates.iter().map(CrateScopeUsage::to_json_value).collect())),
            ("diagnostics", JsonValue::Array(self.diagnostics.iter().map(ScopeDiagnostic::to_json_value).collect())),
            ("gate_record", self.gate_record.clone()),
            ("invocation", jstr(&self.invocation)),
            ("milestone", jstr(&self.milestone)),
            ("profile", jstr(&self.profile_id)),
            ("verdict", jstr(&self.verdict)),
        ])
    }
}

// ============================================================================
// §45.7 Closure Inspection & Copied-frankensim Scanner
// ============================================================================

fn is_frankensim_pkg(pkg: &MetaPackage) -> bool {
    let n = pkg.name.to_ascii_lowercase();
    FRANKENSIM_CRATE_NAMES.iter().any(|f| n == *f || n.starts_with(&format!("{f}-")))
        || pkg.source.as_deref().is_some_and(|s| s.to_ascii_lowercase().contains("frankensim"))
}

fn is_covered_d12_pkg(pkg: &MetaPackage, repo_root: &Path) -> Option<String> {
    let n = pkg.name.to_ascii_lowercase();
    if n == "asupersync" || n.starts_with("asupersync-") {
        return Some("D-12 covered substrate dependency (asupersync; carries sibling rider)".into());
    }
    if n == "fsqlite" || n.starts_with("fsqlite-") || n == "frankensqlite"
        || pkg.source.as_deref().is_some_and(|s| s.to_ascii_lowercase().contains("frankensqlite"))
    {
        return Some("D-12 covered substrate dependency (fsqlite; carries sibling rider)".into());
    }
    if is_frankensim_pkg(pkg) {
        return Some("D-12 covered sibling dependency (frankensim; prohibited in M0-M2)".into());
    }
    if let Some(lic) = &pkg.license && (lic.contains("OpenAI-Anthropic-Rider") || lic.contains("OpenAI/Anthropic")) {
        return Some(format!("D-12 covered licence identifier `{lic}`"));
    }
    if let Some(lf) = &pkg.license_file {
        let p = if !pkg.manifest_path.is_empty() {
            Path::new(&pkg.manifest_path).parent().map(|d| d.join(lf)).unwrap_or_else(|| repo_root.join(lf))
        } else { repo_root.join(lf) };
        if fs::read_to_string(&p).ok().is_some_and(|t| verify_rider_license_text(&t) != RiderCheckResult::Absent) {
            return Some(format!("D-12 covered licence_file `{lf}` matches sibling rider text"));
        }
    }
    None
}

pub fn scan_text_for_copied_frankensim(text: &str, is_cargo_toml: bool) -> Vec<(usize, String)> {
    let mut hits = Vec::new();
    let mut block_depth = 0usize;
    for (idx, line) in text.lines().enumerate() {
        let (ln, trimmed) = (idx + 1, line.trim());
        let lower = trimmed.to_ascii_lowercase();
        if is_cargo_toml {
            if !trimmed.starts_with('#')
                && (lower.contains("frankensim") || FRANKENSIM_CRATE_NAMES.iter().any(|c| contains_ident_token(&lower, c)))
            {
                hits.push((ln, format!("Cargo.toml references frankensim (`{trimmed}`)")));
            }
            continue;
        }
        let starts_in_comment = block_depth > 0 || trimmed.starts_with("//") || trimmed.starts_with("/*");
        let is_doc_template_example = trimmed.starts_with("///")
            && trimmed.contains("`//! Provenance:")
            && trimmed.contains("<source>");
        if starts_in_comment && !is_doc_template_example {
            if lower.contains("provenance:")
                && (lower.contains("frankensim") || FRANKENSIM_CRATE_NAMES.iter().any(|c| lower.contains(c)))
            {
                hits.push((ln, format!("§41.7 provenance header cites frankensim (`{trimmed}`)")));
            } else if lower.contains("copied from frankensim")
                || lower.contains("lifted from frankensim")
                || lower.contains("origin: frankensim")
                || lower.contains("source: frankensim")
                || (lower.contains("copyright") && lower.contains("frankensim"))
                || lower.contains("frankensim/crates/")
            {
                hits.push((ln, format!("copied frankensim origin marker (`{trimmed}`)")));
            }
        } else if !starts_in_comment {
            for imp in FRANKENSIM_RUST_IMPORTS {
                if lower.starts_with(&format!("use {imp}")) || lower.contains(&format!(" use {imp}::"))
                    || lower.contains(&format!(" use {imp};")) || lower.starts_with(&format!("extern crate {imp}"))
                {
                    hits.push((ln, format!("Rust import references frankensim `{imp}` (`{trimmed}`)")));
                    break;
                }
            }
        }
        // Update nested /* ... */ block-comment depth (ignoring line comments, char & string literals).
        let bytes = trimmed.as_bytes();
        let mut i = 0usize;
        let mut in_str = false;
        while i < bytes.len() {
            if block_depth == 0 {
                if in_str {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'"' {
                        in_str = false;
                    }
                    i += 1;
                    continue;
                }
                if bytes[i] == b'\'' {
                    if i + 3 < bytes.len() && bytes[i + 1] == b'\\' && bytes[i + 3] == b'\'' {
                        i += 4;
                        continue;
                    }
                    if i + 2 < bytes.len() && bytes[i + 2] == b'\'' {
                        i += 3;
                        continue;
                    }
                }
                if bytes[i] == b'"' {
                    in_str = true;
                    i += 1;
                    continue;
                }
                if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
                    break;
                }
            }
            if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                block_depth += 1;
                i += 2;
            } else if block_depth > 0 && i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                block_depth -= 1;
                i += 2;
            } else {
                i += 1;
            }
        }
    }
    hits
}

fn contains_ident_token(haystack: &str, needle: &str) -> bool {
    let (bytes, mut start) = (haystack.as_bytes(), 0usize);
    let is_id = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let end = abs + needle.len();
        if (abs == 0 || !is_id(bytes[abs - 1])) && (end == bytes.len() || !is_id(bytes[end])) {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn load_lifts_rows(path: &Path) -> Result<Vec<(String, String, String)>, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("failed to read lifts registry {}: {e}", path.display()))?;
    let doc = toml_lite::parse(&text)
        .map_err(|e| format!("failed to parse lifts registry {}: {e}", path.display()))?;
    let root = doc.root;
    let Some(arr_val) = root.get("lift") else {
        return Ok(Vec::new());
    };
    let arr = arr_val
        .as_array()
        .ok_or_else(|| format!("lifts registry {}: `lift` must be an array of tables", path.display()))?;
    let mut rows = Vec::new();
    for (idx, item) in arr.iter().enumerate() {
        let t = item
            .as_table()
            .ok_or_else(|| format!("lifts registry {}: lift[{idx}] must be a table", path.display()))?;
        let s = t.get("source").and_then(TomlValue::as_str).unwrap_or("").to_string();
        let tgt = t.get("target").and_then(TomlValue::as_str).unwrap_or("").to_string();
        let lic = t.get("licence").and_then(TomlValue::as_str).unwrap_or("").to_string();
        if !s.is_empty() || !tgt.is_empty() {
            rows.push((s, tgt, lic));
        }
    }
    Ok(rows)
}

// ============================================================================
// Core evaluation engine
// ============================================================================

pub struct ScopeEvalOptions<'a> {
    pub profile: &'a BuildProfile,
    pub invocation: &'a str,
    pub registry: &'a BudgetRegistry,
    pub variances: &'a BTreeMap<String, VarianceRecord>,
    pub budget_adrs: &'a [ParsedBudgetAmendAdr],
    pub adr_dir: &'a Path,
    pub repo_root: &'a Path,
    pub lifts_path: &'a Path,
    pub budgets_digest: &'a str,
    pub profiles_digest: &'a str,
    pub stack_lock_digest: Option<&'a str>,
    pub loc_overrides: Option<&'a BTreeMap<String, u64>>,
    pub extra_closures: &'a [(&'a str, &'a CargoMetadata)],
}

fn bead_ids_in_line(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| c.is_whitespace() || matches!(c, '`' | '(' | ')' | ',' | ':' | ';' | '.'))
        .filter(|t| is_bead_id(t))
}

struct ConsumerDeclaration<'a> {
    plan_id: &'a str,
    tracker_id: Option<&'a str>,
    authors: BTreeSet<&'a str>,
}

fn extract_consumer_declaration(text: &str) -> Result<ConsumerDeclaration<'_>, String> {
    let mut declaration = None;
    let mut authoring_beads = BTreeSet::new();
    let mut preamble = true;
    for line in crate::check_layers::visible_markdown_lines(text) {
        if line.starts_with("## ") {
            preamble = false;
        }
        if preamble && line.starts_with("# ") {
            authoring_beads.extend(bead_ids_in_line(line));
        }
        let Some((label, value)) = line.strip_prefix("- ").and_then(|field| field.split_once(':')) else { continue };
        let label = label.trim_end().trim_matches('*').trim();
        if preamble && matches!(label, "Bead" | "Beads" | "Bead ID" | "Authoring bead" | "Authoring beads") {
            authoring_beads.extend(bead_ids_in_line(value));
        }
        if matches!(label, "Earliest consuming bead" | "Earliest consuming bead (§42.4 timing rule)")
            && declaration.replace(value.trim_start_matches("**").trim()).is_some()
        {
            return Err("expected exactly one visible Earliest consuming bead declaration".into());
        }
    }
    let Some(declaration) = declaration else {
        return Err("expected exactly one visible Earliest consuming bead declaration".into());
    };
    let (id, suffix) = if let Some(quoted) = declaration.strip_prefix('`') {
        quoted.split_once('`').ok_or("consumer bead code span is not closed")?
    } else {
        declaration.split_once(char::is_whitespace).unwrap_or((declaration, ""))
    };
    if !is_bead_id(id) || authoring_beads.contains(id) {
        return Err("Earliest consuming bead must name a BD-nnn distinct from the authoring bead".into());
    }
    let suffix = suffix.trim();
    let bead_key = if suffix.is_empty() { None } else {
        Some(suffix.strip_prefix("(`").and_then(|suffix| suffix.strip_suffix("`)"))
            .filter(|key| !key.is_empty())
            .ok_or("invalid tracker ID beside Earliest consuming bead")?)
    };
    if authoring_beads.is_empty() {
        return Err("CONTRACT.md needs a visible authoring bead declaration".into());
    }
    Ok(ConsumerDeclaration { plan_id: id, tracker_id: bead_key, authors: authoring_beads })
}

#[derive(Debug)]
struct ConsumerBead {
    tracker_id: String,
    milestone: Milestone,
    text: String,
}

/// Label of the beads for the project's website. The website belongs to no milestone.
const WEBSITE_LABEL: &str = "website";

#[derive(Debug, Default)]
struct ConsumerCatalog {
    beads: BTreeMap<String, ConsumerBead>,
    /// Plan IDs of the website beads, which cannot be a crate's author or consumer.
    website: BTreeSet<String>,
    dependencies: BTreeMap<String, Vec<String>>,
}

impl ConsumerCatalog {
    fn bead(&self, role: &str, id: &str) -> Result<&ConsumerBead, String> {
        self.beads.get(id).ok_or_else(|| if self.website.contains(id) {
            format!("{role} {id} is a website bead, which belongs to no milestone")
        } else {
            format!("{role} {id} is absent from the checked-in bead export")
        })
    }

    fn ancestors<'a>(&'a self, consumer: &'a str) -> BTreeSet<&'a str> {
        let mut visited = BTreeSet::new();
        let mut pending = vec![consumer];
        while let Some(id) = pending.pop() {
            for next in self.dependencies.get(id).into_iter().flatten().map(String::as_str) {
                if next != consumer && visited.insert(next) {
                    pending.push(next);
                }
            }
        }
        visited
    }
}

fn parse_consumer_catalog(text: &str) -> Result<ConsumerCatalog, String> {
    let mut catalog = ConsumerCatalog::default();
    for (line_no, line) in text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty()) {
        let row = crate::json::parse(line).map_err(|e| format!("bead export row {}: {e}", line_no + 1))?;
        let tracker_id = row.get("id").and_then(JsonValue::as_str).filter(|id| !id.is_empty())
            .ok_or_else(|| format!("bead export row {} has no tracker ID", line_no + 1))?;
        let mut dependencies = Vec::new();
        if let Some(raw) = row.get("dependencies") {
            let edges = raw.as_array().ok_or_else(|| format!("invalid dependencies for {tracker_id}"))?;
            for edge in edges {
                let kind = edge.get("type").and_then(JsonValue::as_str);
                let source = edge.get("issue_id").and_then(JsonValue::as_str);
                let target = edge.get("depends_on_id").and_then(JsonValue::as_str).filter(|id| !id.is_empty());
                let (Some(kind), Some(target)) = (kind, target) else {
                    return Err(format!("invalid dependency edge for {tracker_id}"));
                };
                if source != Some(tracker_id) {
                    return Err(format!("dependency edge source differs from {tracker_id}"));
                }
                if kind == "blocks" {
                    dependencies.push(target.to_owned());
                }
            }
        }
        if catalog.dependencies.insert(tracker_id.to_owned(), dependencies).is_some() {
            return Err(format!("duplicate tracker ID {tracker_id}"));
        }

        let Some(plan_id) = row.get("external_ref").and_then(JsonValue::as_str).filter(|id| is_bead_id(id)) else { continue };
        let labels = row.get("labels").and_then(JsonValue::as_array).into_iter().flatten()
            .filter_map(JsonValue::as_str).collect::<Vec<_>>();
        let ambiguous = || format!("checked-in bead {plan_id} has ambiguous identity or milestone");
        let mut milestones = labels.iter().filter_map(|label| Milestone::parse(&label.to_ascii_uppercase()));
        let Some(milestone) = milestones.next() else {
            if !labels.contains(&WEBSITE_LABEL) {
                return Err(format!("checked-in bead {plan_id} lacks its milestone"));
            }
            if catalog.beads.contains_key(plan_id) || !catalog.website.insert(plan_id.to_owned()) {
                return Err(ambiguous());
            }
            continue;
        };
        let text = ["title", "description", "acceptance_criteria", "acceptance", "design", "notes"]
            .into_iter().filter_map(|field| row.get(field).and_then(JsonValue::as_str))
            .collect::<Vec<_>>().join("\n").to_ascii_lowercase();
        let bead = ConsumerBead { tracker_id: tracker_id.to_owned(), milestone, text };
        if milestones.next().is_some() || catalog.website.contains(plan_id)
            || catalog.beads.insert(plan_id.to_owned(), bead).is_some()
        {
            return Err(ambiguous());
        }
    }
    if catalog.beads.is_empty() {
        return Err("checked-in bead export has no BD-nnn records".into());
    }
    for (source, edges) in &catalog.dependencies {
        if let Some(missing) = edges.iter().find(|id| !catalog.dependencies.contains_key(*id)) {
            return Err(format!("dependency {source} points to missing tracker ID {missing}"));
        }
    }
    Ok(catalog)
}

fn load_consumer_catalog(root: &Path) -> Result<ConsumerCatalog, String> {
    let export = root.join(".beads/issues.jsonl");
    if matches!(fs::symlink_metadata(&export), Err(e) if e.kind() == std::io::ErrorKind::NotFound) {
        return Err(format!(
            "{} absent. rch excludes .beads/ unless overlaid. Use a clean overlay with an rch client that has the namespace fix, or ask the owner to narrow the exclusion to the Beads database, WAL and lock files.",
            export.display(),
        ));
    }
    let path = crate::rust_scan::resolve_contained_path(root, &export)?;
    let text = fs::read_to_string(path)
        .map_err(|e| format!("failed to read {}: {e}", export.display()))?;
    parse_consumer_catalog(&text).map_err(|e| format!("invalid {}: {e}", export.display()))
}

fn eligible_consumer(
    contract: &str, catalog: &ConsumerCatalog, crate_name: &str, first_ship: Milestone,
) -> Result<String, String> {
    let ConsumerDeclaration { plan_id: id, tracker_id, authors } = extract_consumer_declaration(contract)?;
    let bead = catalog.bead("consumer", id)?;
    if tracker_id.is_some_and(|key| key != bead.tracker_id) {
        return Err(format!("consumer {id} does not match tracker ID {}", bead.tracker_id));
    }
    if bead.milestone != first_ship {
        return Err(format!("consumer {id} is {}, but the crate first ships at {first_ship}", bead.milestone));
    }
    let author_trackers = authors.iter()
        .map(|author| catalog.bead("authoring bead", author).map(|bead| bead.tracker_id.as_str()))
        .collect::<Result<BTreeSet<_>, _>>()?;
    let ancestors = catalog.ancestors(&bead.tracker_id);
    if ancestors.is_disjoint(&author_trackers) {
        return Err(format!("consumer {id} has no dependency path to an authoring bead of {crate_name}"));
    }
    let short = crate_name.strip_prefix("fpline-").unwrap_or(crate_name);
    let mentions_crate = |bead: &ConsumerBead| {
        contains_ident_token(&bead.text, crate_name)
            || bead.text.split(|ch: char| !ch.is_alphanumeric() && ch != '_').any(|word| word == short)
    };
    if !mentions_crate(bead) {
        return Err(format!("consumer {id} does not mention {crate_name} in the checked-in bead export"));
    }
    if let Some((earlier_id, _)) = catalog.beads.iter().find(|(plan_id, candidate)| {
        ancestors.contains(candidate.tracker_id.as_str())
            && candidate.milestone == first_ship
            && !authors.contains(plan_id.as_str())
            && mentions_crate(candidate)
            && !catalog.ancestors(&candidate.tracker_id).is_disjoint(&author_trackers)
    }) {
        return Err(format!("consumer {id} depends on earlier eligible consumer {earlier_id} of {crate_name}"));
    }
    Ok(id.to_owned())
}

/// Apply `eligible_consumer` for a workspace budget row, allowing the earliest `M1` consumer only
/// when `first_ship == M0`, every `M0` entry in `first_ship_slices` is explicitly optional (e.g.,
/// D-12 firewall `fpline-fa-bridge`), and zero non-author `M0` descendants mention the crate.
fn eligible_consumer_for_row(
    contract: &str, catalog: &ConsumerCatalog, row: &BudgetRow,
) -> Result<String, String> {
    let m0_optional_only = row.first_ship == Milestone::M0
        && row.first_ship_slices.iter().any(|s| s.starts_with("M0"))
        && row
            .first_ship_slices
            .iter()
            .filter(|s| s.starts_with("M0"))
            .all(|s| s.to_ascii_lowercase().contains("optional"));
    if m0_optional_only && let Ok(decl) = extract_consumer_declaration(contract) {
        let author_trackers: BTreeSet<&str> = decl
            .authors
            .iter()
            .filter_map(|a| catalog.beads.get(*a).map(|b| b.tracker_id.as_str()))
            .collect();
        let short = row.crate_name.strip_prefix("fpline-").unwrap_or(&row.crate_name);
        let has_m0_consumer = !author_trackers.is_empty()
            && catalog.beads.iter().any(|(pid, cand)| {
                cand.milestone == Milestone::M0
                    && !decl.authors.contains(pid.as_str())
                    && (contains_ident_token(&cand.text, &row.crate_name)
                        || cand
                            .text
                            .split(|ch: char| !ch.is_alphanumeric() && ch != '_')
                            .any(|w| w == short))
                    && !catalog.ancestors(&cand.tracker_id).is_disjoint(&author_trackers)
            });
        if !has_m0_consumer {
            return eligible_consumer(contract, catalog, &row.crate_name, Milestone::M1);
        }
    }
    eligible_consumer(contract, catalog, &row.crate_name, row.first_ship)
}

fn adr_file_identifies_ref(path: &Path, body: &str, adr_ref: &str) -> bool {
    let fname = path.file_name().and_then(|x| x.to_str()).unwrap_or("");
    let stem = path.file_stem().and_then(|x| x.to_str()).unwrap_or("");
    let ref_stem = adr_ref.strip_suffix(".md").unwrap_or(adr_ref);
    if fname == adr_ref
        || stem == ref_stem
        || stem.starts_with(&format!("{ref_stem}-"))
        || stem.starts_with(&format!("{ref_stem}_"))
    {
        return true;
    }
    // Check explicit top heading or Record ID field in preamble (never arbitrary prose substring).
    for line in visible_markdown_lines(body).take(25) {
        if line.starts_with("## ") {
            break;
        }
        if line.starts_with("# ")
            && line
                .split(|ch: char| ch.is_whitespace() || matches!(ch, '`' | ':' | '(' | ')' | ','))
                .any(|tok| tok == ref_stem)
        {
            return true;
        }
        let lower = line.to_ascii_lowercase();
        if (lower.contains("record id") || lower.contains("adr id"))
            && line
                .split(|ch: char| ch.is_whitespace() || matches!(ch, '`' | ':' | '(' | ')' | ',' | '*'))
                .any(|tok| tok == ref_stem)
        {
            return true;
        }
    }
    false
}

fn approves_scope_removal(body: &str, crate_name: &str) -> bool {
    let mut fields = BTreeMap::new();
    for line in visible_markdown_lines(body).take_while(|line| !line.starts_with("## ")) {
        let field = extract_bullet_field(line)
            .or_else(|| line.strip_prefix("- ").unwrap_or(line).split_once(':'));
        let Some((label, value)) = field else { continue };
        let label = label.trim().to_ascii_lowercase();
        if matches!(label.as_str(), "status" | "crate" | "decision")
            && fields.insert(label, value.trim().trim_matches('`')).is_some()
        {
            return false;
        }
    }
    fields.get("status").is_some_and(|value| is_approved_status_value(value))
        && fields.get("crate") == Some(&crate_name)
        && fields.get("decision").is_some_and(|value| value.eq_ignore_ascii_case("remove scope"))
}

fn approved_scope_change_adr_exists(adr_dir: &Path, adr_ref: &str, crate_name: &str) -> Result<bool, String> {
    let c = adr_ref.trim();
    if Path::new(c).file_name().and_then(|name| name.to_str()) != Some(c)
        || c.contains('<') || c.contains("..")
    {
        return Ok(false);
    }
    let direct_candidates = [adr_dir.join(c), adr_dir.join(format!("{c}.md"))];
    for p in direct_candidates {
        if p.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.eq_ignore_ascii_case("BUDGET-AMEND-template.md")) {
            continue;
        }
        match fs::symlink_metadata(&p) {
            Ok(_) => {
                if let Some(body) = read_contained_adr(adr_dir, &p)? {
                    return Ok(approves_scope_removal(&body, crate_name));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("failed to inspect ADR {}: {error}", p.display())),
        }
    }
    Ok(read_adr_markdown(adr_dir)?.iter().any(|(path, body)| {
        adr_file_identifies_ref(path, body, c) && approves_scope_removal(body, crate_name)
    }))
}

/// Exact Gregorian UTC date `YYYY-MM-DD` (Howard Hinnant's civil-from-days algorithm).
pub fn current_utc_date() -> String {
    let days = (SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{d:02}", if m <= 2 { y + 1 } else { y })
}

fn crate_dir_for_package(pkg: &MetaPackage, repo_root: &Path) -> PathBuf {
    if !pkg.manifest_path.is_empty() && let Some(parent) = Path::new(&pkg.manifest_path).parent() {
        return parent.to_path_buf();
    }
    if pkg.name == "xtask" { repo_root.join("xtask") } else { repo_root.join("crates").join(&pkg.name) }
}

fn reachable_ids_for_extra_closure(cm: &CargoMetadata, profile: &BuildProfile) -> BTreeSet<String> {
    if cm.resolve_nodes.is_empty() {
        return cm.packages.keys().cloned().collect();
    }
    let mut roots = BTreeSet::new();
    if let Some(rr) = &cm.resolve_root {
        roots.insert(rr.clone());
    } else if !cm.workspace_members.is_empty() {
        roots.extend(cm.workspace_members.iter().cloned());
    } else {
        roots.extend(
            cm.packages
                .iter()
                .filter(|(_, p)| is_first_party_pkg(p, cm))
                .map(|(id, _)| id.clone()),
        );
    }
    reachable_resolved_ids(cm, &roots, profile)
}

fn evaluate_profile_scope_with_catalog(
    meta: &CargoMetadata, opts: &ScopeEvalOptions<'_>, consumers: &ConsumerCatalog,
) -> ProfileScopeReport {
    let mut diags = Vec::new();
    let (profile, pid, inv) = (opts.profile, opts.profile.id.as_str(), opts.invocation);
    let profile_ms = Milestone::parse(&profile.milestone).unwrap_or(Milestone::M0);
    let is_m0_m2 = profile_ms <= Milestone::M2;
    let row_by_name: BTreeMap<String, &BudgetRow> = opts.registry.crates.iter().map(|r| (r.crate_name.clone(), r)).collect();

    if meta.resolve_nodes.is_empty() {
        diags.push(ScopeDiagnostic::new(
            "FAIL", pid, inv, "check-scope::missing_resolved_invocation", pid,
            "§40.2 / BD-004 (resolved BuildProfile invocation required)",
            "cargo metadata contains no resolved graph; missing resolved invocation cannot pass check-scope",
        ));
    }

    // REVIEW-falsepass-4 3.2: filter primary metadata to the profile's reachable closure
    // (same reachability graph as `check_layers`) and also budget first-party crates from
    // `--tool-metadata` (`opts.extra_closures`) so tool crates like `xtask` cannot escape LOC budgeting.
    let primary_roots = select_profile_root_ids(meta, profile);
    let primary_reachable = if meta.resolve_nodes.is_empty() {
        meta.packages.keys().cloned().collect()
    } else {
        reachable_resolved_ids(meta, &primary_roots, profile)
    };
    let mut fp_pkgs: BTreeMap<String, (&MetaPackage, bool)> = primary_reachable
        .iter()
        .filter_map(|id| meta.packages.get(id))
        .filter(|p| is_first_party_pkg(p, meta))
        .map(|p| (p.name.clone(), (p, false)))
        .collect();

    let mut extra_closures_reachable: Vec<(&str, &CargoMetadata, BTreeSet<String>)> = Vec::new();
    for &(ck, cm) in opts.extra_closures {
        let reach = reachable_ids_for_extra_closure(cm, profile);
        for id in &reach {
            if let Some(p) = cm.packages.get(id)
                && is_first_party_pkg(p, cm)
            {
                fp_pkgs.entry(p.name.clone()).or_insert((p, true));
            }
        }
        extra_closures_reachable.push((ck, cm, reach));
    }

    let (mut usages, mut total_loc, mut total_gov, mut files_inspected, mut fsim_hits) = (Vec::new(), 0u64, 0u64, 0usize, 0usize);

    for (cn, (pkg, is_extra_closure)) in &fp_pkgs {
        let Some(row) = row_by_name.get(cn) else {
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::crate_not_in_budgets", cn, "§42.2 L-5 / L-7",
                format!("crate `{cn}` in profile `{pid}` has no row in registries/budgets.toml"),
            ));
            continue;
        };
        if !*is_extra_closure && !profile.is_lab_only() && row.first_ship > profile_ms {
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::ineligible_milestone_consumer", cn,
                "§42.4 timing rule (eligible first-consumer evidence required)",
                format!("crate `{cn}` first_ship={} exceeds profile `{pid}` milestone {profile_ms}", row.first_ship),
            ));
        }

        let cdir = crate_dir_for_package(pkg, opts.repo_root);
        let cdir = match crate::rust_scan::resolve_contained_path(opts.repo_root, &cdir) {
            Ok(path) => path,
            Err(error) => {
                diags.push(ScopeDiagnostic::new(
                    "FAIL", pid, inv, "check-scope::crate_dir_missing", cn, "§42.4 / §45.7", error,
                ));
                continue;
            }
        };
        let cdir_exists = cdir.is_dir();
        if !cdir_exists {
            // REVIEW-falsepass-4 3.4: nonexistent crate directory must FAIL, never silently measure 0 LOC.
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::crate_dir_missing", cn,
                "§42.4 / §45.7 (crate directory must exist for LOC budgeting and source closure scan)",
                format!("crate directory for `{cn}` does not exist at {}", cdir.display()),
            ));
        }

        let cpath = cdir.join("CONTRACT.md");
        let contract = crate::rust_scan::resolve_contained_path(opts.repo_root, &cpath)
            .and_then(|path| fs::read_to_string(path).map_err(|e| e.to_string()));
        let earliest_bead = match contract {
            Ok(text) => {
                if let Err(errs) = validate_contract_filled(&text) {
                    let detail = errs.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ");
                    diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::contract_invalid", cn, "§0.2 / L-5 / §42.4", format!("CONTRACT.md invalid: {detail}")));
                }
                match eligible_consumer_for_row(&text, consumers, row) {
                    Ok(bead) => Some(bead),
                    Err(error) => {
                        diags.push(ScopeDiagnostic::new(
                            "FAIL", pid, inv, "check-scope::missing_first_consumer_bead", cn,
                            "§42.4 timing rule", format!("CONTRACT.md: {error}"),
                        ));
                        None
                    }
                }
            }
            Err(error) => {
                diags.push(ScopeDiagnostic::new(
                    "FAIL", pid, inv, "check-scope::contract_missing", cn,
                    "§0.2 / L-5 / §42.4 (every active crate requires a ten-section CONTRACT.md)",
                    format!("CONTRACT.md at {}: {error}", cpath.display()),
                ));
                None
            }
        };

        let (measured_loc, scanned) = if let Some(ov) = opts.loc_overrides.and_then(|m| m.get(cn)) {
            (*ov, Vec::new())
        } else if cdir_exists {
            match count_crate_non_test_loc(&cdir) {
                Ok(res) => res,
                Err(e) => { diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::loc_scan_error", cn, "§42.4", e)); (0, Vec::new()) }
            }
        } else { (0, Vec::new()) };

        // §45.7 copied-frankensim scan covers Rust sources, manifests and static data includes.
        if cdir_exists {
            let mut to_scan = scanned;
            let scan_error = |detail| ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::source_scan_error", cn, "§45.7", detail,
            );
            let manifest = cdir.join("Cargo.toml");
            match manifest.try_exists() {
                Ok(true) => to_scan.push(manifest),
                Ok(false) => {}
                Err(error) => diags.push(scan_error(format!("failed to inspect {}: {error}", manifest.display()))),
            }
            let tests = cdir.join("tests");
            match tests.try_exists() {
                Ok(true) => {
                    if let Err(error) = crate::rust_scan::resolve_contained_path(opts.repo_root, &tests)
                        .and_then(|path| collect_rs_files_sorted(&path, &mut to_scan))
                    {
                        diags.push(scan_error(error));
                    }
                }
                Ok(false) => {}
                Err(error) => diags.push(scan_error(format!("failed to inspect {}: {error}", tests.display()))),
            }
            to_scan.sort();
            let mut pending: VecDeque<_> = to_scan.into_iter().map(|path| (path, false)).collect();
            let mut visited = BTreeSet::new();
            while let Some((fp, is_data)) = pending.pop_front() {
                let checked = match crate::rust_scan::resolve_contained_path(opts.repo_root, &fp) {
                    Ok(path) => path,
                    Err(error) => {
                        diags.push(scan_error(error));
                        continue;
                    }
                };
                if !visited.insert(checked.clone()) {
                    continue;
                }
                let content = if is_data {
                    // Binary assets can contain readable provenance. Invalid UTF-8 in the
                    // rest of the asset must neither hide that marker nor fail the read.
                    fs::read(&checked).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                } else {
                    fs::read_to_string(&checked)
                };
                let text = match content {
                    Ok(text) => text,
                    Err(error) => {
                        diags.push(scan_error(format!("failed to read {}: {error}", fp.display())));
                        continue;
                    }
                };
                files_inspected += 1;
                if !is_data && fp.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                    for include in data_include_targets(&text, &fp, &cdir) {
                        match include {
                            Ok(path) => pending.push_back((path, true)),
                            Err(detail) => diags.push(ScopeDiagnostic::new(
                                "FAIL", pid, inv, "check-scope::unresolved_data_include", cn, "§45.7", detail,
                            )),
                        }
                    }
                }
                if !is_m0_m2 { continue; }
                let is_toml = fp.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("Cargo.toml"));
                for (ln, reason) in scan_text_for_copied_frankensim(&text, is_toml) {
                    fsim_hits += 1;
                    diags.push(ScopeDiagnostic::new(
                        "FAIL", pid, inv, "check-scope::frankensim_copied_in_m0_m2", cn,
                        "§45.7 / B7 D-12 / L2-01 (no frankensim code, linked or copied, in M0-M2 closures)",
                        format!("{}:{ln}: {reason}", fp.display()),
                    ));
                }
            }
        }

        let Some(gov_loc) = checked_governing_loc(row.kloc_target) else {
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::invalid_governing_loc", cn, "§42.4",
                "governing budget does not map to representable positive LOC",
            ));
            continue;
        };
        match total_loc.checked_add(measured_loc).zip(total_gov.checked_add(gov_loc)) {
            Some((loc, gov)) => { total_loc = loc; total_gov = gov; }
            None => diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::loc_total_overflow", cn, "§42.4",
                "LOC totals exceed the representable range",
            )),
        }
        // REVIEW-falsepass-4 3.5: BUDGET-AMEND ADR must be approved AND propose enough kLOC to cover measured_loc.
        let covering_adr = opts
            .budget_adrs
            .iter()
            .find(|a| a.crate_name == *cn && a.covers_measured_loc(measured_loc, row.kloc_target));
        let thr = evaluate_threshold(measured_loc, gov_loc, covering_adr.is_some());
        let ratio = if gov_loc > 0 { (measured_loc as f64 / gov_loc as f64) * 100.0 } else { 100.0 };

        match thr {
            ThresholdVerdict::BlockCeiling => diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::ceiling_exceeded", cn,
                "§42.4 / §57.7 rule 4 / PR2 (hard block at >= 115% of governing budget, even with BUDGET-AMEND ADR)",
                format!("crate `{cn}` has {measured_loc} non-test LOC ({ratio:.2}% of governing {gov_loc} LOC), hitting or exceeding 1.15x ceiling"),
            )),
            ThresholdVerdict::FailNoAdr => {
                let extra_reason = if let Some(cand) = opts.budget_adrs.iter().find(|a| a.crate_name == *cn) {
                    format!(
                        " (found {} with status=`{}` and proposed_kloc={:?}, which is not an approved covering amendment)",
                        cand.record_id, cand.status, cand.proposed_kloc
                    )
                } else {
                    String::new()
                };
                diags.push(ScopeDiagnostic::new(
                    "FAIL", pid, inv, "check-scope::over_budget_no_adr", cn,
                    "§0.7 rule 3 / §42.4 (100% requires an approved covering BUDGET-AMEND ADR)",
                    format!("crate `{cn}` has {measured_loc} non-test LOC ({ratio:.2}% of {gov_loc} LOC) with no approved covering BUDGET-AMEND ADR{extra_reason}"),
                ));
            }
            ThresholdVerdict::Warn => diags.push(ScopeDiagnostic::new(
                "WARN", pid, inv, "check-scope::warning_threshold_80pct", cn,
                "§42.4 (complexity warning at >= 80% of target)",
                format!("crate `{cn}` reached {measured_loc} non-test LOC ({ratio:.2}% of {gov_loc} LOC)"),
            )),
            ThresholdVerdict::PassAmended | ThresholdVerdict::Pass => {}
        }

        let variance = (measured_loc < gov_loc || opts.variances.contains_key(cn)).then(|| {
            let rec = opts.variances.get(cn).cloned().unwrap_or_else(|| VarianceRecord::unexplained(cn));
            match rec.class {
                VarianceClass::Fulfilled | VarianceClass::ChangedEstimate if rec.evidence.trim().is_empty() => {
                    diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::variance_missing_evidence", cn, "§42.4", format!("variance class {} ({}) missing evidence", rec.class.code(), rec.class.label())));
                }
                VarianceClass::DeferredIntegration if rec.deferred_slice.is_none() || rec.evidence.trim().is_empty() => {
                    diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::variance_missing_deferred_slice", cn, "§42.4 class 3", "class 3 (deferred_integration) requires non-empty `deferred_slice` and `evidence`"));
                }
                VarianceClass::RemovedScope => match rec.scope_change_adr.as_deref()
                    .map(|reference| approved_scope_change_adr_exists(opts.adr_dir, reference, cn)).transpose()
                {
                    Ok(Some(true)) => {}
                    Ok(_) => diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::removed_scope_requires_adr", cn, "§42.4 class 4 (only low-LOC class requiring approved scope-change ADR)", format!("crate `{cn}` class 4 (removed_scope) requires an approved ADR naming that Crate and Decision: remove scope in {}", opts.adr_dir.display()))),
                    Err(error) => diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::scope_change_adr_scan_failed", cn, "§42.4 class 4", error)),
                },
                _ => {}
            }
            rec
        });

        usages.push(CrateScopeUsage {
            crate_name: cn.clone(), layer: row.layer.as_str().into(), first_ship: row.first_ship.as_str().into(),
            earliest_consuming_bead: earliest_bead, profile_id: profile.id.clone(), non_test_loc: measured_loc,
            governing_budget_loc: gov_loc, kloc_target: row.kloc_target, ratio_pct: ratio, threshold: thr,
            budget_amend_adr: covering_adr.map(|a| a.record_id.clone()), variance,
        });
    }

    // §45.7 Closure inspection (profile reachable build closure + extra tool/test closures + lifts.toml)
    let mut covered_set = BTreeSet::new();
    let mut closure_views: Vec<(&str, &CargoMetadata, &BTreeSet<String>)> =
        vec![("build", meta, &primary_reachable)];
    for (ck, cm, reach) in &extra_closures_reachable {
        closure_views.push((ck, cm, reach));
    }
    for (ck, cm, reach) in closure_views {
        for id in reach {
            let Some(pkg) = cm.packages.get(id) else { continue };
            if let Some(reason) = is_covered_d12_pkg(pkg, opts.repo_root) {
                covered_set.insert(CoveredDependency {
                    name: pkg.name.clone(), version: pkg.version.clone(),
                    source: pkg.source.clone().unwrap_or_else(|| "workspace".into()),
                    reason, closure_kind: ck.into(),
                });
            }
            if is_m0_m2 && is_frankensim_pkg(pkg) {
                fsim_hits += 1;
                diags.push(ScopeDiagnostic::new(
                    "FAIL", pid, inv, "check-scope::frankensim_linked_in_m0_m2", &pkg.name,
                    "§45.7 / B7 D-12 / L2-01 (no frankensim code enters M0-M2 closures)",
                    format!("frankensim package `{}@{}` entered {ck} closure of {profile_ms} profile `{pid}`", pkg.name, pkg.version),
                ));
            }
        }
    }

    // REVIEW-falsepass-4 3.4: missing or corrupt lifts.toml MUST fail, never silently return 0 lifts.
    let lifts = match load_lifts_rows(opts.lifts_path) {
        Ok(rows) => rows,
        Err(err) => {
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::lifts_load_error", pid,
                "§45.7 / §41.7 / B7 D-12 (registries/lifts.toml must exist and parse cleanly)",
                err,
            ));
            Vec::new()
        }
    };
    for (src, tgt, lic) in &lifts {
        let lower = src.to_ascii_lowercase();
        let cites_fsim = lower.contains("frankensim") || FRANKENSIM_CRATE_NAMES.iter().any(|c| lower.contains(c));
        covered_set.insert(CoveredDependency {
            name: tgt.clone(), version: "lift".into(), source: src.clone(),
            reason: format!("§41.7 lift row (licence: {lic})"), closure_kind: "source-lift".into(),
        });
        if is_m0_m2 && cites_fsim {
            fsim_hits += 1;
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::frankensim_lift_in_m0_m2", tgt,
                "§45.7 / §41.7 / B7 D-12 / L2-01 (frankensim lifts prohibited in M0-M2)",
                format!("lifts.toml declares frankensim lift `{src}` -> `{tgt}` in {profile_ms} profile `{pid}`"),
            ));
        }
    }

    diags.sort();
    diags.dedup();
    let fails = diags.iter().filter(|d| d.severity == "FAIL").count();
    let warns = diags.iter().filter(|d| d.severity == "WARN").count();
    let verdict = if fails == 0 { "PASS" } else { "FAIL" }.to_string();

    let includes_dev = profile.allows_edge_class("dev") || profile.is_lab_only();
    let closure = ClosureInspectionReport {
        profile_id: profile.id.clone(),
        milestone: profile.milestone.clone(),
        certifies_rider_free: false,
        rider_note: "Does not certify closure free of the sibling rider: asupersync and fsqlite carry the same rider text (OPEN-001 (b) gates covered work).".into(),
        dev_only_edges: if includes_dev {
            "inspected in the supplied resolved profile metadata"
        } else {
            "out of scope for this normal/build profile; no separate test closure resolved"
        },
        excluded_edge_kinds: if includes_dev { &[] } else { &["dev"] },
        covered_dependencies: covered_set.into_iter().collect(),
        lifts_inspected: lifts.len(),
        source_files_inspected: files_inspected,
        frankensim_violations: fsim_hits,
    };
    let lifts_dig = fs::read(opts.lifts_path).ok().map(|b| blake3_digest(&b));
    let gate_record = build_gate_record_json(
        profile, &verdict, usages.len(), total_loc, total_gov, warns, fails, &closure,
        opts.budgets_digest, opts.profiles_digest, opts.stack_lock_digest, lifts_dig.as_deref(),
    );

    ProfileScopeReport {
        profile_id: profile.id.clone(), milestone: profile.milestone.clone(), invocation: inv.into(),
        verdict, crates: usages, closure_inspection: closure, diagnostics: diags, gate_record,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_gate_record_json(
    profile: &BuildProfile, verdict: &str, crates_checked: usize, total_loc: u64, total_gov: u64,
    warns: usize, fails: usize, closure: &ClosureInspectionReport, budgets_dig: &str,
    profiles_dig: &str, stack_lock_dig: Option<&str>, lifts_dig: Option<&str>,
) -> JsonValue {
    jobj([
        ("acceptance_class", jstr("pass")),
        ("anchor", JsonValue::Null),
        ("budgets_digest", jstr(budgets_dig)),
        ("claim_kind", jstr("ci_diagnostic")),
        ("date", jstr(current_utc_date())),
        ("determinism_class", jstr("Exact")),
        ("dev_only_edges", jstr(closure.dev_only_edges)),
        ("excluded_edge_kinds", JsonValue::Array(closure.excluded_edge_kinds.iter().copied().map(jstr).collect())),
        ("gate_id", jstr("GATE-SCOPE-01")),
        ("lifts_digest", lifts_dig.map_or(JsonValue::Null, jstr)),
        ("measured", jobj([
            ("covered_dependency_count", jnum(closure.covered_dependencies.len())),
            ("crates_checked", jnum(crates_checked)),
            ("failures", jnum(fails)),
            ("frankensim_violations", jnum(closure.frankensim_violations)),
            ("total_governing_loc", jnum(total_gov)),
            ("total_non_test_loc", jnum(total_loc)),
            ("warnings", jnum(warns)),
        ])),
        ("owner_decision_ref", JsonValue::Null),
        ("prerequisite_witnesses", JsonValue::Array(vec![
            jstr(format!("budgets:{budgets_dig}")), jstr(format!("build_profiles:{profiles_dig}")),
        ])),
        ("profiles_digest", jstr(profiles_dig)),
        ("selected_branch", jstr(&profile.id)),
        ("stack_lock_digest", stack_lock_dig.map_or(JsonValue::Null, jstr)),
        ("stage", jstr(format!("GATE-SCOPE-01/{}/{}", profile.milestone, profile.id))),
        ("subject", jobj([
            ("binaries", JsonValue::Array(profile.binaries.iter().map(jstr).collect())),
            ("milestone", jstr(&profile.milestone)),
            ("profile_id", jstr(&profile.id)),
            ("target_triple", jstr(&profile.target_triple)),
        ])),
        ("threshold_digest", jstr(budgets_dig)),
        ("verdict", jstr(verdict)),
        ("witness_anchor", JsonValue::Null),
    ])
}

// ============================================================================
// CLI entrypoint
// ============================================================================

fn print_help() {
    eprintln!(
        "Usage: xtask check-scope [--budgets <p>] [--profiles <p>] [--profile <id>] \
         [--metadata [<id>=]<p>] [--metadata-dir <d>] [--tool-metadata <p>] [--fixture-root <d>] \
         [--repo-root <d>] [--consumer-catalog-root <d>] [--adr-dir <d>] [--variances <p>] [--lifts <p>] \
         [--live] [--json]"
    );
}

pub fn run(args: &[String]) -> ExitCode {
    let mut common = CommonProfileArgs::default();
    let (mut tool_meta_paths, mut variances_path, mut lifts_path) = (Vec::new(), None, None);
    let mut consumer_catalog_root = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let next_val = |idx: &mut usize| -> Result<&str, String> {
            *idx += 1;
            args.get(*idx).map(String::as_str).ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag {
            "-h" | "--help" => { print_help(); return ExitCode::SUCCESS; }
            "--tool-metadata" => match next_val(&mut i) {
                Ok(v) => tool_meta_paths.push(PathBuf::from(v)),
                Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(2); }
            },
            "--variances" => match next_val(&mut i) {
                Ok(v) => variances_path = Some(PathBuf::from(v)),
                Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(2); }
            },
            "--lifts" => match next_val(&mut i) {
                Ok(v) => lifts_path = Some(PathBuf::from(v)),
                Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(2); }
            },
            "--consumer-catalog-root" => match next_val(&mut i) {
                Ok(v) => consumer_catalog_root = Some(PathBuf::from(v)),
                Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(2); }
            },
            _ => match common.parse_one(args, &mut i) {
                Ok(true) => {}
                Ok(false) => { eprintln!("check-scope: unknown argument `{flag}`"); print_help(); return ExitCode::from(2); }
                Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(2); }
            },
        }
        i += 1;
    }
    if common.allow_live && consumer_catalog_root.is_some() {
        eprintln!("check-scope: --consumer-catalog-root is mutually exclusive with --live");
        return ExitCode::from(2);
    }

    let budgets_dig = match fs::read(&common.budgets_path) {
        Ok(b) => blake3_digest(&b),
        Err(e) => { eprintln!("check-scope: failed to read {}: {e}", common.budgets_path.display()); return ExitCode::from(1); }
    };
    let registry = match load_budgets_from_path(&common.budgets_path, None) {
        Ok(r) => r,
        Err(errs) => {
            for e in errs { eprintln!("check-scope: budgets error ({}): {}", e.context, e.message); }
            return ExitCode::from(1);
        }
    };
    let manifest = match load_build_profiles(&common.profiles_path) {
        Ok(m) => m,
        Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(1); }
    };
    let target_ids = match common.resolve_target_profiles(&manifest) {
        Ok(ids) => ids,
        Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(1); }
    };
    let variances = match variances_path.or_else(|| {
        let p = common.repo_root.join("registries/scope_variances.toml");
        p.is_file().then_some(p)
    }) {
        Some(vp) => match load_variances_toml(&vp) {
            Ok(v) => v,
            Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(1); }
        },
        None => BTreeMap::new(),
    };

    let adr_dir = match common.checked_adr_dir() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("check-scope::adr_scan_failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let lifts_resolved = lifts_path.unwrap_or_else(|| common.repo_root.join("registries/lifts.toml"));
    let budget_adrs = match load_budget_amend_adrs(&adr_dir) {
        Ok(adrs) => adrs,
        Err(error) => {
            eprintln!("check-scope::adr_scan_failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let stack_dig = fs::read(common.repo_root.join("franken-stack.lock")).ok().map(|b| blake3_digest(&b));
    // Fixture callers can explicitly name a separate checked-in catalog.
    let catalog_root = consumer_catalog_root.as_deref().unwrap_or(&common.repo_root);
    let consumers = match load_consumer_catalog(catalog_root) {
        Ok(consumers) => consumers,
        Err(error) => {
            eprintln!("check-scope: first-consumer evidence unavailable: {error}");
            return ExitCode::from(1);
        }
    };

    let mut extra_metas = Vec::new();
    for tp in &tool_meta_paths {
        let raw = match fs::read_to_string(tp) {
            Ok(s) => s,
            Err(e) => { eprintln!("check-scope: failed to read {}: {e}", tp.display()); return ExitCode::from(1); }
        };
        match parse_cargo_metadata_json(&raw, common.fixture_root.as_deref()) {
            Ok(m) => extra_metas.push(m),
            Err(e) => { eprintln!("check-scope: invalid tool metadata {}: {e}", tp.display()); return ExitCode::from(1); }
        }
    }
    let extra_refs: Vec<(&str, &CargoMetadata)> = extra_metas.iter().map(|m| ("tool", m)).collect();

    let activation = match live_activation_metadata(common.allow_live, &common.repo_root) {
        Ok(catalog) => catalog,
        Err(error) => { eprintln!("check-scope: locked workspace metadata: {error}"); return ExitCode::FAILURE; }
    };
    let mut reports = Vec::new();
    for pid in &target_ids {
        let profile = &manifest.profiles[pid];
        if let Some(row) = inactive_profile_row(activation.as_ref(), profile, "profile") {
            if !common.json_mode { println!("[NOT-ACTIVE] check-scope {}", row.to_canonical_json()); }
            reports.push(row);
            continue;
        }
        let crate_root = match common.fixture_root.as_deref() {
            Some(fr) if crate::rust_scan::resolve_contained_path(&common.repo_root, fr).is_err() => fr,
            _ => &common.repo_root,
        };
        let report = match load_metadata_for_profile(
            profile, &common.metadata_map, common.metadata_dir.as_deref(),
            common.fixture_root.as_deref(), common.allow_live, &common.repo_root,
        ) {
            Ok((meta, inv)) => evaluate_profile_scope_with_catalog(&meta, &ScopeEvalOptions {
                profile, invocation: &inv, registry: &registry, variances: &variances,
                budget_adrs: &budget_adrs, adr_dir: &adr_dir, repo_root: crate_root,
                lifts_path: &lifts_resolved, budgets_digest: &budgets_dig,
                profiles_digest: &manifest.canonical_digest, stack_lock_digest: stack_dig.as_deref(),
                loc_overrides: None, extra_closures: &extra_refs,
            }, &consumers),
            Err(err) => {
                let empty_ci = ClosureInspectionReport {
                    profile_id: profile.id.clone(), milestone: profile.milestone.clone(),
                    certifies_rider_free: false, rider_note: "unresolved invocation".into(),
                    dev_only_edges: "unresolved; no closure inspected",
                    excluded_edge_kinds: &[],
                    covered_dependencies: vec![], lifts_inspected: 0, source_files_inspected: 0, frankensim_violations: 0,
                };
                let gr = build_gate_record_json(
                    profile, "FAIL", 0, 0, 0, 0, 1, &empty_ci, &budgets_dig,
                    &manifest.canonical_digest, stack_dig.as_deref(), None,
                );
                ProfileScopeReport {
                    profile_id: profile.id.clone(), milestone: profile.milestone.clone(),
                    invocation: "unresolved".into(), verdict: "FAIL".into(), crates: vec![],
                    closure_inspection: empty_ci,
                    diagnostics: vec![ScopeDiagnostic::new(
                        "FAIL", pid, "unresolved", "check-scope::missing_resolved_invocation",
                        pid, "§40.2 / BD-004 (resolved BuildProfile invocation required)", err,
                    )],
                    gate_record: gr,
                }
            }
        };
        if !common.json_mode {
            if report.verdict == "PASS" {
                println!("[PASS] check-scope profile={} milestone={} crates={} covered_deps={} invocation=\"{}\"",
                    report.profile_id, report.milestone, report.crates.len(), report.closure_inspection.covered_dependencies.len(), report.invocation);
            }
            for diagnostic in &report.diagnostics {
                if diagnostic.severity == "FAIL" { eprintln!("{}", diagnostic.format_human()); }
                else { println!("{}", diagnostic.format_human()); }
            }
        }
        reports.push(report.to_json_value());
    }

    let verdict = profile_rows_verdict(&reports);
    if common.json_mode {
        let evidence = match (common.allow_live, extra_metas.is_empty()) {
            (true, true) => "live",
            (true, false) => "live_with_tool_metadata",
            (false, _) => "fixture",
        };
        let root = jobj([
            ("activation_history", if common.allow_live { jstr("current_workspace_snapshot_only") } else { JsonValue::Null }),
            ("budgets_digest", jstr(&budgets_dig)),
            ("check", jstr("check-scope")),
            ("evidence_class", jstr(evidence)),
            ("profiles", JsonValue::Array(reports)),
            ("profiles_digest", jstr(&manifest.canonical_digest)),
            ("verdict", jstr(verdict)),
        ]);
        println!("{}", root.to_canonical_json());
    }
    if verdict == "FAIL" { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

// ============================================================================
// Unit, Property, Metamorphic, and Negative Tests (BD-003)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check_deps::{ProcessSpec, ResolveEdge, ResolveNode};
    use crate::check_layers::parse_budget_amend_adr;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_test_dir(tag: &str) -> PathBuf {
        let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("fpline-bd003-scope-{tag}-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn load_repo_budgets() -> BudgetRegistry {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("registries/budgets.toml");
        load_budgets_from_path(&path, None).expect("load repo registries/budgets.toml")
    }

    #[test]
    fn live_scope_rejects_an_explicit_consumer_catalog_root() {
        let root = temp_test_dir("live-catalog-root");
        let missing_budget = root.join("missing.toml");
        let args = ["--live", "--consumer-catalog-root", root.to_str().unwrap(),
            "--budgets", missing_budget.to_str().unwrap()].map(str::to_owned);
        assert_eq!(run(&args), ExitCode::from(2));
    }

    fn sample_contract_md() -> String {
        let template = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("CONTRACT.md"))
            .expect("read xtask/CONTRACT.md template for unit test");
        let (_, sections) = template.split_once("\n## Purpose\n").unwrap();
        format!("# Scope unit fixture\n\n- **Authoring bead:** `BD-012`\n- **Earliest consuming bead:** `BD-013`\n\n## Purpose\n{sections}")
    }

    const SAMPLE_CONSUMERS: &str = concat!(
        r#"{"id":"fpl-bd-001-gvy","external_ref":"BD-001","labels":["m0"]}"#, "\n",
        r#"{"id":"fpl-bd-002-demo","external_ref":"BD-002","labels":["m0"],"title":"xtask","dependencies":[{"issue_id":"fpl-bd-002-demo","depends_on_id":"fpl-bd-001-gvy","type":"blocks"}]}"#, "\n",
        r#"{"id":"fpl-bd-012-odd","external_ref":"BD-012","labels":["m0"]}"#, "\n",
        r#"{"id":"fpl-bd-013-u8u","external_ref":"BD-013","labels":["m0"],"description":"fpline-core fpline-units fpline-service fpline-hydro fpline-runtime xtask","dependencies":[{"issue_id":"fpl-bd-013-u8u","depends_on_id":"fpl-bd-012-odd","type":"blocks"}]}"#, "\n",
        r#"{"id":"fpl-bd-014-demo","external_ref":"BD-014","labels":["m0"],"acceptance_criteria":"use core types","dependencies":[{"issue_id":"fpl-bd-014-demo","depends_on_id":"fpl-bd-013-u8u","type":"blocks"}]}"#, "\n",
        r#"{"id":"fpl-bd-015-demo","external_ref":"BD-015","labels":["m0"],"notes":"use fpline-core"}"#, "\n",
        r#"{"id":"fpl-bd-016-demo","external_ref":"BD-016","labels":["m0"],"design":"calculate a score","dependencies":[{"issue_id":"fpl-bd-016-demo","depends_on_id":"fpl-bd-012-odd","type":"blocks"}]}"#, "\n",
        r#"{"id":"fpl-bd-100-demo","external_ref":"BD-100","labels":["m1"]}"#, "\n",
    );

    fn evaluate_profile_scope(meta: &CargoMetadata, opts: &ScopeEvalOptions<'_>) -> ProfileScopeReport {
        let catalog = parse_consumer_catalog(SAMPLE_CONSUMERS).unwrap();
        evaluate_profile_scope_with_catalog(meta, opts, &catalog)
    }

    #[test]
    fn first_consumer_requires_one_visible_declaration_distinct_from_authorship() {
        let catalog = parse_consumer_catalog(SAMPLE_CONSUMERS).unwrap();
        let author = "- **Authoring bead:** `BD-012`";
        let short = "- **Earliest consuming bead:** `BD-013` (`fpl-bd-013-u8u`)";
        let long = "- **Earliest consuming bead (§42.4 timing rule):** `BD-013`";
        let visible = |body: &str| eligible_consumer(body, &catalog, "fpline-core", Milestone::M0);
        assert_eq!(visible(&format!("{author}\n{short}")).unwrap(), "BD-013");
        assert_eq!(visible(&format!("{author}\n{long}")).unwrap(), "BD-013");
        assert!(visible(short).unwrap_err().contains("visible authoring bead"));
        let invented = short.replace("BD-013", "BD-999");
        for hidden in [
            format!("<!--\n{short}\n-->\n"),
            format!("<!-- one --> <!--\n{short}\n-->\n"),
            format!("```md\n{short}\n```\n"),
            format!("~~~\n    ~~~\n{short}\n~~~\n"),
            format!("    {short}\n"),
            format!("Free prose: {short}\n"),
            "- **Example Earliest consuming bead:** `BD-013`\n".to_owned(),
            "# A contract (BD-013)\n".to_owned(),
            "- Bead: BD-013\n".to_owned(),
            format!("{short}\n{long}\n"),
            format!("{short}\n- Earliest consuming bead: BD-001\n"),
        ] {
            assert!(visible(&format!("{author}\n{hidden}")).is_err(), "{hidden:?}");
        }
        for declared_author in ["# A contract (BD-013)", "- **Beads:** BD-012, BD-013"] {
            assert!(visible(&format!("{declared_author}\n{short}")).unwrap_err().contains("distinct from the authoring bead"));
        }
        let accompanying_docs = format!(
            "# A contract (BD-012)\n<!--\n{invented}\n-->\n~~~markdown\n{invented}\n~~~\n{short}\n"
        );
        assert_eq!(visible(&accompanying_docs).unwrap(), "BD-013");
    }

    #[test]
    fn first_consumer_binds_to_a_known_bead_in_the_first_ship_milestone() {
        let catalog = parse_consumer_catalog(SAMPLE_CONSUMERS).unwrap();
        let check = |id| eligible_consumer(
            &format!("- Authoring bead: BD-012\n- Earliest consuming bead: {id}"),
            &catalog, "fpline-core", Milestone::M0,
        );
        assert_eq!(check("BD-013").unwrap(), "BD-013");
        assert!(check("BD-999").unwrap_err().contains("absent from the checked-in bead export"));
        assert!(check("BD-100").unwrap_err().contains("crate first ships at M0"));
        assert!(check("`BD-013` (`fpl-bd-001-gvy`)").unwrap_err().contains("does not match tracker ID"));

        assert!(parse_consumer_catalog(&SAMPLE_CONSUMERS.replace("[\"m0\"]", "[]"))
            .unwrap_err().contains("lacks its milestone"));
        assert!(parse_consumer_catalog(&SAMPLE_CONSUMERS.replace("[\"m0\"]", "[\"m0\",\"m1\"]"))
            .unwrap_err().contains("ambiguous identity or milestone"));
        assert!(parse_consumer_catalog(&SAMPLE_CONSUMERS.replace("\"BD-012\"", "\"BD-001\""))
            .unwrap_err().contains("ambiguous identity or milestone"));
    }

    #[test]
    fn website_beads_need_no_milestone_and_cannot_be_consumers() {
        // It mentions the crate and depends on its author, so only being a website bead rules it out.
        let site = concat!(
            r#"{"id":"fpl-bd-1047-site","external_ref":"BD-1047","labels":["national-twin","website"],"description":"fpline-core","dependencies":[{"issue_id":"fpl-bd-1047-site","depends_on_id":"fpl-bd-012-odd","type":"blocks"}]}"#, "\n",
        );
        let catalog = parse_consumer_catalog(&format!("{SAMPLE_CONSUMERS}{site}")).unwrap();
        let check = |author, id| eligible_consumer(
            &format!("- Authoring bead: {author}\n- Earliest consuming bead: {id}"),
            &catalog, "fpline-core", Milestone::M0,
        );
        assert_eq!(check("BD-012", "BD-013").unwrap(), "BD-013");
        assert!(check("BD-012", "BD-1047").unwrap_err().contains("consumer BD-1047 is a website bead"));
        assert!(check("BD-1047", "BD-013").unwrap_err().contains("authoring bead BD-1047 is a website bead"));

        let refusal = |rows: &str| parse_consumer_catalog(rows).unwrap_err();
        // Only the website label excuses a missing milestone.
        for labels in ["[]", "[\"national-twin\"]", "[\"websites\"]"] {
            let row = site.replace("[\"national-twin\",\"website\"]", labels);
            assert!(refusal(&format!("{SAMPLE_CONSUMERS}{row}")).contains("BD-1047 lacks its milestone"), "{labels}");
        }
        // A website bead that also claims a milestone is an ordinary bead of that milestone.
        let both = site.replace("\"website\"]", "\"website\",\"m1\"]");
        let catalog_of_both = parse_consumer_catalog(&format!("{SAMPLE_CONSUMERS}{both}")).unwrap();
        assert_eq!(catalog_of_both.beads["BD-1047"].milestone, Milestone::M1);
        // One plan ID still names one bead, whichever row comes first.
        let taken = site.replace("BD-1047", "BD-013");
        let twice = format!("{site}{}", site.replace("fpl-bd-1047-site", "fpl-bd-1047-again"));
        for rows in [format!("{SAMPLE_CONSUMERS}{taken}"), format!("{taken}{SAMPLE_CONSUMERS}"), format!("{SAMPLE_CONSUMERS}{twice}")] {
            assert!(refusal(&rows).contains("ambiguous identity or milestone"));
        }
    }

    #[test]
    fn first_consumer_requires_both_a_dependency_path_and_a_crate_mention() {
        let catalog = parse_consumer_catalog(SAMPLE_CONSUMERS).unwrap();
        let check = |id| eligible_consumer(
            &format!("- Authors ignored as prose\n- Authoring bead: BD-012\n- Earliest consuming bead: {id}"),
            &catalog, "fpline-core", Milestone::M0,
        );
        assert_eq!(check("BD-013").unwrap(), "BD-013");
        assert!(check("BD-014").unwrap_err().contains("earlier eligible consumer BD-013"));
        // An intermediate bead with no crate mention is still a dependency,
        // but it does not outrank a real consumer later on that path.
        let without_mention = SAMPLE_CONSUMERS.replace(
            "fpline-core fpline-units fpline-service", "fpline-units fpline-service",
        );
        let transitive_catalog = parse_consumer_catalog(&without_mention).unwrap();
        let contract = "- Authoring bead: BD-012\n- Earliest consuming bead: BD-014";
        assert_eq!(eligible_consumer(contract, &transitive_catalog, "fpline-core", Milestone::M0).unwrap(), "BD-014");
        assert!(check("BD-015").unwrap_err().contains("has no dependency path"));
        assert!(check("BD-016").unwrap_err().contains("does not mention fpline-core"));
        let missing_dep = SAMPLE_CONSUMERS.replace(
            "\"depends_on_id\":\"fpl-bd-012-odd\"", "\"depends_on_id\":\"absent\"",
        );
        assert!(parse_consumer_catalog(&missing_dep).unwrap_err().contains("points to missing tracker ID"));
    }

    #[test]
    fn missing_first_consumer_evidence_requires_the_export() {
        let root = temp_test_dir("missing-consumer-export");
        let export = root.join(".beads/issues.jsonl");
        let error = load_consumer_catalog(&root).unwrap_err();
        assert!(error.contains(&format!("{} absent", export.display())), "{error}");
        assert!(error.contains("rch excludes .beads/ unless overlaid"), "{error}");
        assert!(error.contains("clean overlay with an rch client that has the namespace fix"), "{error}");
        assert!(error.contains("narrow the exclusion to the Beads database, WAL and lock files"), "{error}");
    }

    #[test]
    fn first_consumer_accepts_checked_in_evidence_and_rejects_unrelated_m0_bead() -> Result<(), String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let catalog = load_consumer_catalog(root)?;
        let fixture = root.join("data/fixtures/bd-003/workspace_clean/crates/fpline-core/CONTRACT.md");
        let core = fs::read_to_string(&fixture)
            .map_err(|e| format!("failed to read {}: {e}", fixture.display()))?;
        let check = |text| eligible_consumer(text, &catalog, "fpline-core", Milestone::M0);
        assert_eq!(check(&core)?, "BD-013");
        let unrelated = core.replace("`BD-013`", "`BD-232` (`fpl-bd-232-ze8`)");
        assert!(check(&unrelated).unwrap_err().contains("has no dependency path"));
        Ok(())
    }

    #[test]
    fn workspace_consumers_cannot_be_replaced_by_a_later_eligible_bead() -> Result<(), String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let catalog = load_consumer_catalog(root)?;
        let registry = load_repo_budgets();
        for row in registry.crates.iter().filter(|row| row.status == crate::check_budgets::CrateStatus::Active) {
            let path = root.join(row.contract.as_ref().expect("active budget contract path"));
            let body = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            eligible_consumer_for_row(&body, &catalog, row)
                .map_err(|error| format!("{}: {error}", path.display()))?;
        }
        for (name, first, later) in [
            ("fpline-core", "BD-013", "BD-014"),
            ("fpline-formats", "BD-014", "BD-015"),
        ] {
            let path = root.join("crates").join(name).join("CONTRACT.md");
            let original = fs::read_to_string(path).map_err(|error| error.to_string())?;
            assert_eq!(eligible_consumer(&original, &catalog, name, Milestone::M0)?, first);
            let declared = format!("`{first}` (`{}`)", catalog.beads[first].tracker_id);
            let replacement = format!("`{later}` (`{}`)", catalog.beads[later].tracker_id);
            let mutated = original.replacen(&declared, &replacement, 1);
            assert_ne!(mutated, original);
            let refusal = eligible_consumer(&mutated, &catalog, name, Milestone::M0).unwrap_err();
            assert!(refusal.contains(&format!("earlier eligible consumer {first}")), "{refusal}");
        }
        Ok(())
    }

    fn make_valid_test_crate(tmp: &Path, crate_name: &str) -> PathBuf {
        let cdir = tmp.join("crates").join(crate_name);
        fs::create_dir_all(cdir.join("src")).unwrap();
        fs::write(
            cdir.join("Cargo.toml"),
            format!("[package]\nname = \"{crate_name}\"\nversion = \"0.0.1\"\nedition = \"2024\"\n"),
        )
        .unwrap();
        fs::write(cdir.join("src/lib.rs"), "pub fn ok() -> u64 { 1 }\n").unwrap();
        fs::write(cdir.join("CONTRACT.md"), sample_contract_md()).unwrap();
        cdir
    }

    fn write_empty_lifts(tmp: &Path) -> PathBuf {
        let p = tmp.join("lifts.toml");
        fs::write(&p, "schema_version = 2\n").unwrap();
        p
    }

    fn sample_m0_profile() -> BuildProfile {
        let mut procs = BTreeMap::new();
        procs.insert("fplined".into(), ProcessSpec { os_user: "fplined".into(), role: "daemon".into(), package: "fpline-service".into(), uses_runtime: true, satellite: false });
        BuildProfile {
            id: "m0".into(), binaries: vec!["fplined".into()], features: BTreeMap::new(),
            target_triple: "x86_64-unknown-linux-gnu".into(), milestone: "M0".into(),
            fallbacks: vec![], process: procs, edge_classes_allowed: vec!["normal".into(), "build".into()],
        }
    }

    fn valid_adr_for(crate_name: &str, current: f64, proposed: f64) -> ParsedBudgetAmendAdr {
        let md = format!(
            "# `BUDGET-AMEND-001`\n- **Record ID:** `BUDGET-AMEND-001`\n- **Status:** `approved`\n\
             - **Crate:** `{crate_name}`\n- **Current kLOC:** `{current:.1}`\n- **Proposed kLOC:** `{proposed:.1}`\n\
             - **Raise-or-Split:** `raise`\n- **Consuming beads affected:** `BD-012, BD-014`\n\n## Reason\n\
             Required by canonical XBRL and DBF parser coverage.\n"
        );
        let parsed = parse_budget_amend_adr(&md, Path::new("docs/adr/BUDGET-AMEND-001.md")).unwrap();
        assert!(parsed.is_valid_amendment());
        parsed
    }

    fn single_crate_meta(crate_name: &str, crate_dir: &Path) -> CargoMetadata {
        let id = format!("path+file://{}#{crate_name}@0.0.1", crate_dir.display());
        let mut packages = BTreeMap::new();
        packages.insert(id.clone(), MetaPackage {
            id: id.clone(), name: crate_name.into(), version: "0.0.1".into(), source: None, checksum: None,
            license: None, license_file: None, manifest_path: crate_dir.join("Cargo.toml").to_string_lossy().into(),
            links: None, has_build_script: false, bin_targets: vec![], dependencies: vec![], declared_features: BTreeMap::new(),
        });
        let mut resolve_nodes = BTreeMap::new();
        resolve_nodes.insert(id.clone(), ResolveNode { id: id.clone(), features: vec![], deps: vec![] });
        CargoMetadata {
            workspace_root: crate_dir.parent().unwrap_or(crate_dir).to_string_lossy().into(),
            workspace_members: BTreeSet::from([id.clone()]),
            packages, resolve_root: Some(id), resolve_nodes,
        }
    }

    #[test]
    fn scope_rejects_overflow_of_measured_loc_total() {
        let registry = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("loc-total");
        let lifts = write_empty_lifts(&tmp);
        let core = make_valid_test_crate(&tmp, "fpline-core");
        let units = make_valid_test_crate(&tmp, "fpline-units");
        let mut meta = single_crate_meta("fpline-core", &core);
        let more = single_crate_meta("fpline-units", &units);
        meta.workspace_members.extend(more.workspace_members);
        meta.packages.extend(more.packages);
        meta.resolve_nodes.extend(more.resolve_nodes);
        meta.resolve_root = None;
        let scan = |core_loc| {
            let overrides = BTreeMap::from([("fpline-core".into(), core_loc), ("fpline-units".into(), 1)]);
            evaluate_profile_scope(&meta, &ScopeEvalOptions {
                profile: &profile, invocation: "unit-loc-total", registry: &registry, variances: &BTreeMap::new(),
                budget_adrs: &[], adr_dir: &tmp, repo_root: &tmp, lifts_path: &lifts,
                budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
                loc_overrides: Some(&overrides), extra_closures: &[],
            })
        };
        let baseline = scan(1);
        assert_eq!(baseline.verdict, "PASS", "{:?}", baseline.diagnostics);
        assert_eq!(baseline.crates.len(), 2);
        let overflow = scan(u64::MAX);
        assert_eq!(overflow.verdict, "FAIL");
        assert!(overflow.diagnostics.iter().any(|d| d.check == "check-scope::loc_total_overflow"));
    }

    #[test]
    fn bd966_both_production_profiles_reach_the_extracted_functions() {
        use crate::check_flags::{TokKind, lex_rust};
        use crate::rust_scan::{TargetCfg, UnitCfg, collect_rust_sources};

        fn functions(sources: Vec<(PathBuf, String)>) -> BTreeSet<(PathBuf, usize, String)> {
            let mut result = BTreeSet::new();
            for (path, code) in sources {
                for pair in lex_rust(&code).windows(2) {
                    if let (TokKind::Ident(keyword), TokKind::Ident(name)) = (&pair[0].kind, &pair[1].kind)
                        && keyword == "fn"
                    {
                        result.insert((path.clone(), pair[0].line, name.clone()));
                    }
                }
            }
            result
        }

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let profiles = load_build_profiles(&root.join("registries/build_profiles.toml")).unwrap();
        let linux = TargetCfg::parse("unix\ntarget_os=\"linux\"\ntarget_family=\"unix\"\ntarget_arch=\"x86_64\"\ntarget_pointer_width=\"64\"\n").unwrap();
        for (owner, moved) in [
            ("fpline-service", &["verify_log_receipt_at", "forecast_population", "source_at_cut", "map_screen"][..]),
            ("fpline-forecast", &["prospective", "eligibility", "target_timing", "within_t1_period"][..]),
            ("fpline-units", &["inspect_conversion", "inspect_registered_conversion"][..]),
            ("fpline-cos", &["matches_cut", "validate_input_sets"][..]),
            ("fpline-envelope", &["into_spec"][..]),
            ("fpline-claim", &["join"][..]),
        ] {
            let dir = root.join("crates").join(owner);
            let (loc, paths) = count_crate_non_test_loc(&dir).unwrap();
            let mut cutoffs = BTreeMap::new();
            for path in paths {
                let code = fs::read_to_string(&path).unwrap();
                let cutoff = code.lines().position(|line| line.trim() == "#[cfg(test)]").unwrap_or(usize::MAX);
                cutoffs.insert(path, cutoff);
            }
            let inventory = functions(collect_rust_sources(&dir, None).unwrap());
            let mut union = BTreeSet::new();
            for id in ["m0", "m0-kill-fsql"] {
                let profile = &profiles.profiles[id];
                assert_eq!(profile.target_triple, "x86_64-unknown-linux-gnu");
                let features = profile.features.get(owner).map_or(&[][..], Vec::as_slice);
                let cfg = UnitCfg { features, target: &linux };
                let mut active = functions(collect_rust_sources(&dir, Some((&dir.join("src/lib.rs"), cfg))).unwrap());
                if owner == "fpline-service" {
                    active.extend(functions(collect_rust_sources(&dir, Some((&dir.join("src/main.rs"), cfg))).unwrap()));
                }
                let missing: Vec<_> = active.difference(&inventory).collect();
                assert!(missing.is_empty(), "{owner}/{id} omitted production functions {missing:?}");
                for name in moved {
                    assert!(active.iter().any(|(p, line, symbol)| symbol == name
                        && (owner != "fpline-claim" || p.ends_with("record.rs"))
                        && *line <= cutoffs[p]),
                        "{owner}/{id} lost {name} or placed it beyond the bridge cutoff");
                }
                union.extend(active);
            }
            // The bridge truncates two production files at their first test
            // module. Charge all such functions to scope, including inactive
            // ones. Allow this d794e88f population to shrink but never grow.
            let mut existing = Vec::new();
            if owner == "fpline-service" {
                for (file, names) in [
                    ("filing_query.rs", &["extracted_query_refusal", "extracted_cursor_refusal",
                        "extracted_page", "handle_extracted_filing_query", "extracted_query_error",
                        "extracted_rows"][..]),
                    ("harvest_transport.rs", &["fingerprint", "validate", "fmt", "new", "profile",
                        "pending_request", "verify_executable", "command", "request_command", "with_current",
                        "fmt", "from", "run_harvest_attempt", "drive_owned_harvest", "replay_harvest",
                        "transport_context", "admitted_keyless", "text_field", "valid_origin",
                        "endpoint_origin"][..]),
                ] {
                    existing.extend(names.iter().map(|name| (dir.join("src").join(file), *name)));
                }
            }
            let hidden: Vec<_> = inventory.iter().filter(|(p, line, _)| *line > cutoffs[p]).collect();
            for (path, line, name) in &hidden {
                let Some(index) = existing.iter().position(|(file, symbol)| file == path && *symbol == name.as_str()) else {
                    panic!("{owner} added {name} past the bridge cutoff at {}:{line}", path.display());
                };
                existing.swap_remove(index);
            }
            let inactive: Vec<_> = inventory.difference(&union).collect();
            eprintln!("{owner} scope={loc} files={} outside profiles={inactive:?} after marker={hidden:?}", cutoffs.len());
        }
    }

    #[test]
    fn bd966_a_test_module_cannot_hide_an_over_budget_receiver() {
        let registry = load_repo_budgets();
        let row = registry.crates.iter().find(|r| r.crate_name == "fpline-units").unwrap();
        let limit = checked_governing_loc(row.kloc_target).unwrap();
        let root = temp_test_dir("bd966-receiver");
        let dir = make_valid_test_crate(&root, "fpline-units");
        let path = dir.join("src/lib.rs");
        let mut source = String::from("pub struct Units;\n#[cfg(test)]\nmod tests { fn helper() {} }\n");
        fs::write(&path, &source).unwrap();
        assert_eq!(count_crate_non_test_loc(&dir).unwrap().0, 1);
        source.push_str("impl Units {\n    pub fn exact() -> u64 {\n        1\n    }\n}\n");
        fs::write(&path, &source).unwrap();
        let (live, paths) = count_crate_non_test_loc(&dir).unwrap();
        assert_eq!(live, 6);
        assert_eq!(paths.len(), 1);
        assert_eq!(source.lines().take_while(|s| s.trim() != "#[cfg(test)]").count(), 1);
        for n in live..=limit {
            source.push_str(&format!("pub const V{n}: u64 = {n};\n"));
        }
        fs::write(&path, source).unwrap();
        let measured = count_crate_non_test_loc(&dir).unwrap().0;
        assert_eq!(measured, limit + 1);
        assert_eq!(evaluate_threshold(measured, limit, false), ThresholdVerdict::FailNoAdr);
    }

    #[test]
    fn source_scope_counts_only_successful_reads() {
        let registry = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("source-scan-io");
        let crate_dir = make_valid_test_crate(&tmp, "fpline-units");
        let meta = single_crate_meta("fpline-units", &crate_dir);
        let lifts = write_empty_lifts(&tmp);
        let scan = || evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "unit-source-io", registry: &registry, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &tmp, repo_root: &tmp, lifts_path: &lifts,
            budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        let baseline = scan();
        assert_eq!(baseline.verdict, "PASS", "{:?}", baseline.diagnostics);
        let test_dir = crate_dir.join("tests");
        fs::create_dir_all(&test_dir).unwrap();
        let extra = test_dir.join("extra.rs");
        fs::write(&extra, "pub fn test_helper() {}\n").unwrap();
        let clean = scan();
        assert_eq!(clean.verdict, "PASS", "{:?}", clean.diagnostics);
        assert_eq!(clean.closure_inspection.source_files_inspected, baseline.closure_inspection.source_files_inspected + 1);
        fs::write(extra, [0xff]).unwrap();
        let failed = scan();
        assert!(failed.diagnostics.iter().any(|d| d.check == "check-scope::source_scan_error"));
        assert_eq!(failed.verdict, "FAIL");
        assert_eq!(failed.closure_inspection.source_files_inspected, baseline.closure_inspection.source_files_inspected);
    }

    #[test]
    fn scope_thresholds() {
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("thr");
        let cdir = make_valid_test_crate(&tmp, "fpline-units");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = single_crate_meta("fpline-units", &cdir);
        let variances = BTreeMap::new();
        let adr = valid_adr_for("fpline-units", 10.0, 12.0);

        let run_case = |loc: u64, adrs: &[ParsedBudgetAmendAdr]| -> ProfileScopeReport {
            let ov = BTreeMap::from([("fpline-units".to_string(), loc)]);
            let report = evaluate_profile_scope(&meta, &ScopeEvalOptions {
                profile: &profile, invocation: "unit-thresholds", registry: &reg, variances: &variances,
                budget_adrs: adrs, adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
                budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
                loc_overrides: Some(&ov), extra_closures: &[],
            });
            for d in &report.diagnostics {
                assert!(!d.message.contains("FPLINE-REF-") && !d.clause.contains("FPLINE-REF-"));
            }
            report
        };

        assert_eq!(run_case(7_900, &[]).crates[0].threshold, ThresholdVerdict::Pass);
        let r80 = run_case(8_000, &[]);
        assert_eq!(r80.verdict, "PASS", "unexpected: {:?}", r80.diagnostics);
        assert_eq!(r80.crates[0].threshold, ThresholdVerdict::Warn);
        assert_eq!(run_case(10_000, &[]).verdict, "FAIL");
        let r100_adr = run_case(10_000, std::slice::from_ref(&adr));
        assert_eq!(r100_adr.verdict, "PASS", "unexpected: {:?}", r100_adr.diagnostics);
        assert_eq!(r100_adr.crates[0].threshold, ThresholdVerdict::PassAmended);
        for current_kloc in [None, Some(1.0), Some(10.0004)] {
            let mutant = ParsedBudgetAmendAdr { current_kloc, ..adr.clone() };
            let report = run_case(10_000, &[mutant]);
            assert_eq!(report.verdict, "FAIL", "amendment starting at {current_kloc:?}");
            assert_eq!(report.crates[0].threshold, ThresholdVerdict::FailNoAdr);
            assert!(report.diagnostics.iter().any(|d| d.check == "check-scope::over_budget_no_adr"));
        }
        // PR2: exact 115% and 116% BLOCK even with a valid covering BUDGET-AMEND ADR.
        let r115 = run_case(11_500, std::slice::from_ref(&adr));
        assert_eq!(r115.verdict, "FAIL");
        assert_eq!(r115.crates[0].threshold, ThresholdVerdict::BlockCeiling);
        assert_eq!(r115.crates[0].budget_amend_adr.as_deref(), Some("BUDGET-AMEND-001"));
        let r116 = run_case(11_600, std::slice::from_ref(&adr));
        assert_eq!(r116.verdict, "FAIL");
        assert_eq!(r116.crates[0].threshold, ThresholdVerdict::BlockCeiling);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn under_budget_unclassified() {
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("under");
        let cdir = make_valid_test_crate(&tmp, "fpline-units");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = single_crate_meta("fpline-units", &cdir);
        let ov = BTreeMap::from([("fpline-units".to_string(), 4_000)]);
        let report = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "unit-under-budget", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
            budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
            loc_overrides: Some(&ov), extra_closures: &[],
        });
        assert_eq!(report.verdict, "PASS", "unexpected: {:?}", report.diagnostics);
        let v = report.crates[0].variance.as_ref().unwrap();
        assert_eq!(v.class, VarianceClass::Unexplained);
        assert!(v.open);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn variance_classes_only_class_4_requires_adr() {
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("var");
        let cdir = make_valid_test_crate(&tmp, "fpline-units");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = single_crate_meta("fpline-units", &cdir);
        let eval_at = |toml_s: &str, loc| {
            let v = parse_variances_toml(toml_s).unwrap();
            let ov = BTreeMap::from([("fpline-units".to_string(), loc)]);
            evaluate_profile_scope(&meta, &ScopeEvalOptions {
                profile: &profile, invocation: "var", registry: &reg, variances: &v, budget_adrs: &[],
                adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
                budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
                loc_overrides: Some(&ov), extra_closures: &[],
            })
        };
        let eval_var = |toml_s| eval_at(toml_s, 3_500);

        assert_eq!(eval_var("[[variance]]\ncrate = \"fpline-units\"\nclass = 1\nevidence = \"reused leaf\"\n").verdict, "PASS");
        assert_eq!(eval_var("[[variance]]\ncrate = \"fpline-units\"\nclass = 3\nevidence = \"deferred\"\n").verdict, "FAIL");
        assert_eq!(eval_var("[[variance]]\ncrate = \"fpline-units\"\nclass = 3\nevidence = \"deferred\"\ndeferred_slice = \"M3/BD-180\"\n").verdict, "PASS");

        let v4 = "[[variance]]\ncrate = \"fpline-units\"\nclass = 4\nevidence = \"removed\"\nscope_change_adr = \"ADR-SCOPE-001\"\n";
        assert_eq!(eval_var(v4).verdict, "FAIL");
        for measured in [8_000, 9_000, 10_000, 11_500] {
            let report = eval_at(v4, measured);
            assert!(report.diagnostics.iter().any(|d| d.check == "check-scope::removed_scope_requires_adr"));
        }
        let warn = eval_at("", 8_000);
        assert_eq!(warn.verdict, "PASS");
        assert_eq!(warn.crates[0].threshold, ThresholdVerdict::Warn);
        assert_eq!(warn.crates[0].variance.as_ref().unwrap().class, VarianceClass::Unexplained);

        // Missing Status, proposed, rejected, or prose-only substring MUST fail (REVIEW-falsepass-4 3.5).
        let matches_units = "- **Crate:** `fpline-units`\n- **Decision:** `remove scope`\n";
        let adr = adr_dir.join("ADR-SCOPE-001.md");
        for status in ["", "- **Status:** rejected\n", "- **Status:** proposed\n"] {
            fs::write(&adr, format!("# ADR-SCOPE-001\n{status}{matches_units}")).unwrap();
            assert_eq!(eval_var(v4).verdict, "FAIL", "{status:?}");
        }
        for fields in [
            "- **Crate:** `xtask`\n- **Decision:** `remove scope`\n",
            "- **Crate:** `fpline-units`\n- **Decision:** `raise budget`\n",
            "- **Crate:** `fpline-units`\n<!--\n- **Decision:** `remove scope`\n-->\n",
        ] {
            fs::write(&adr, format!("# ADR-SCOPE-001\n- **Status:** approved\n{fields}")).unwrap();
            assert_eq!(eval_var(v4).verdict, "FAIL", "{fields:?}");
        }
        let budget_amend = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/adr/BUDGET-AMEND-001.md");
        fs::copy(budget_amend, adr_dir.join("BUDGET-AMEND-001.md")).unwrap();
        let wrong_ref = v4.replace("ADR-SCOPE-001", "BUDGET-AMEND-001");
        assert!(eval_var(&wrong_ref).diagnostics.iter().any(|d| d.check == "check-scope::removed_scope_requires_adr"));
        fs::write(&adr, format!("# ADR-SCOPE-001\n- **Status:** approved\n{matches_units}")).unwrap();
        assert_eq!(eval_var(v4).verdict, "PASS", "approved scope ADR must pass");
        assert_eq!(eval_at(v4, 8_000).verdict, "PASS", "approved scope ADR at the warning threshold");

        let fallback_ref = v4.replace("ADR-SCOPE-001", "ADR-SCOPE-002");
        fs::write(adr_dir.join("scope-change-record.md"), format!("# ADR-SCOPE-002\n- **Status:** approved\n{matches_units}")).unwrap();
        assert_eq!(eval_var(&fallback_ref).verdict, "PASS");
        fs::write(adr_dir.join("000-unreadable.md"), [0xff]).unwrap();
        let scan_error = eval_var(&fallback_ref);
        assert_eq!(scan_error.verdict, "FAIL");
        assert!(scan_error.diagnostics.iter().any(|d| d.check == "check-scope::scope_change_adr_scan_failed"
            && d.message.contains("000-unreadable.md")));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn prop_loc_split_across_two_files_invariant() {
        let tmp = temp_test_dir("split");
        let (one, two) = (tmp.join("one/src"), tmp.join("two/src"));
        fs::create_dir_all(&one).unwrap();
        fs::create_dir_all(&two).unwrap();
        let a = "\n// comment\n#[cfg(test)]\nconst T: &str = \"ignored\";\npub fn pick<'a, 'b>(x: &'a str, _y: &'b str) -> &'a str {\n    let _c = '\\'';\n    x\n}\n";
        let b = "\n/* nested /* block */ */\n#[cfg(not(test))]\npub fn mul(x: i64, y: i64) -> i64 {\n    x * y\n}\n#[cfg(test)]\nmod tests {\n    #[test] fn t() { assert_eq!(super::mul(2, 3), 6); }\n}\n";
        fs::write(one.join("lib.rs"), format!("{a}\n{b}")).unwrap();
        fs::write(two.join("lib.rs"), a).unwrap();
        fs::write(two.join("extra.rs"), b).unwrap();
        let (l1, _) = count_crate_non_test_loc(&tmp.join("one")).unwrap();
        let (l2, _) = count_crate_non_test_loc(&tmp.join("two")).unwrap();
        assert_eq!(l1, l2);
        assert_eq!(l1, 8);
        let _ = fs::remove_dir_all(&tmp);
    }

    // ========================================================================
    // REVIEW-falsepass-4 3.1: Five LOC counter & target-walker failing cases
    // ========================================================================

    #[test]
    fn loc_nested_inner_cfg_test_does_not_zero_file() {
        // Case 1: nested `#![cfg(test)]` inside a module block MUST NOT zero prior production LOC.
        let mut prod = String::new();
        for n in 0..200 {
            prod.push_str(&format!("pub fn prod_{n}() -> u64 {{ {n} }}\n"));
        }
        let with_inner_mod = format!(
            "{prod}\nmod tests {{\n    #![cfg(test)]\n    #[test]\n    fn t() {{ assert_eq!(super::prod_0(), 0); }}\n}}\n"
        );
        let (loc1, _) = count_non_test_rust_loc_str(&with_inner_mod);
        assert_eq!(loc1, 200, "nested mod tests {{ #![cfg(test)] }} must count all 200 prod lines");

        let with_outer_and_inner = format!(
            "{prod}\n#[cfg(test)]\nmod tests {{\n    #![cfg(test)]\n    #[test]\n    fn t() {{ assert_eq!(super::prod_0(), 0); }}\n}}\n"
        );
        let (loc2, _) = count_non_test_rust_loc_str(&with_outer_and_inner);
        assert_eq!(loc2, 200, "#[cfg(test)] mod tests {{ #![cfg(test)] }} must count all 200 prod lines");

        // File-level `#![cfg(test)]` at brace depth 0 still counts 0 LOC.
        let whole_test_file = "#![cfg(test)]\nmod helper;\npub fn test_only() -> u64 { 42 }\n";
        let (loc3, mods3) = count_non_test_rust_loc_str(whole_test_file);
        assert_eq!(loc3, 0);
        assert_eq!(mods3, vec!["helper".to_string()]);
    }

    #[test]
    fn loc_cfg_test_comma_items_do_not_swallow_next_item() {
        // Case 2: `#[cfg(test)]` on comma-terminated struct fields, generic fields, trailing fields
        // before `}`, enum variants, and function parameters MUST NOT swallow the next production item.
        let src = r#"
pub struct State {
    #[cfg(test)]
    pub hook: u32,
    #[cfg(test)]
    pub map: BTreeMap<String, [u8; 32]>,
    pub real: u32,
    #[cfg(test)]
    pub last_hook: u32
}
pub enum Mode {
    #[cfg(test)]
    Mock { a: u32, b: u32 },
    #[cfg(test)]
    Tuple(u32, u32),
    Real,
}
pub fn handle(#[cfg(test)] h: u32, x: u32) -> u32 {
    x + 1
}
pub fn handle_last(x: u32, #[cfg(test)] h: u32) -> u32 {
    x + 2
}
"#;
        let (loc, _) = count_non_test_rust_loc_str(src);
        // Expected non-test lines:
        // pub struct State { (1) + pub real: u32, (1) + } (1)
        // + pub enum Mode { (1) + Real, (1) + } (1)
        // + pub fn handle(..., x: u32) -> u32 { (1) + x + 1 (1) + } (1)
        // + pub fn handle_last(x: u32, ...) -> u32 { (1) + x + 2 (1) + } (1)
        // Total = 12.
        assert_eq!(loc, 12, "comma/brace/paren-terminated #[cfg(test)] items must not swallow production code");
    }

    #[test]
    fn loc_cfg_test_array_semicolon_and_use_braces_and_raw_strings() {
        // Case 3: `;` inside `[u8; 32]` / `where T: Into<[u8; 4]>` / `const BUF: [u8; 32]`
        // MUST NOT exit skip early; `#[cfg(test)] use foo::{\n bar,\n};` MUST NOT count trailing `;`;
        // blank interior lines in raw strings and `#[doc = r#"]"#]` MUST be lexed accurately.
        let mut test_body = String::new();
        for n in 0..100 {
            test_body.push_str(&format!("    let _x{n} = {n};\n"));
        }
        let src = format!(
            "#[doc = r#\"]\"#]\n\
             pub fn real_fn() -> &'static str {{\n\
                 r#\"\n\n\n\"#\n\
             }}\n\
             #[cfg(test)]\n\
             fn helper<T>(key: [u8; 32]) -> usize\n\
             where\n\
                 T: Into<[u8; 4]>,\n\
             {{\n\
             {test_body}\
                 key.len()\n\
             }}\n\
             #[cfg(test)]\n\
             const BUF: [u8; 32] = [0; 32];\n\
             #[cfg(test)]\n\
             use std::fmt::{{\n\
                 Debug,\n\
                 Display,\n\
             }};\n"
        );
        let (loc, _) = count_non_test_rust_loc_str(&src);
        // Non-test lines:
        // 1: #[doc = r#"]"#]
        // 2: pub fn real_fn() -> &'static str {
        // 3: r#"
        // (two blank lines inside raw string -> NOT counted)
        // 4: "#
        // 5: }
        assert_eq!(loc, 5, "array semicolons, use braces, raw-string blanks, and doc raw-strings must count exactly 5 LOC");
    }

    #[test]
    fn loc_out_of_line_test_mod_follows_rustc_resolution() {
        // Case 4: `#[cfg(test)] mod tests;` in `src/foo.rs` resolves to `src/foo/tests.rs`
        // (and `src/foo/tests/**`), NEVER dropping unrelated production `src/tests.rs`.
        let tmp = temp_test_dir("rustc-mod");
        fs::create_dir_all(tmp.join("src/foo/tests")).unwrap();
        fs::write(tmp.join("Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.0.1\"\nedition = \"2024\"\n").unwrap();
        fs::write(tmp.join("src/lib.rs"), "pub mod foo;\npub mod tests;\n").unwrap();
        fs::write(tmp.join("src/foo.rs"), "pub fn f() -> u32 { 1 }\n#[cfg(test)]\nmod tests;\n").unwrap();
        fs::write(tmp.join("src/foo/tests.rs"), "pub fn test_helper() {\n    let a = 1;\n    let b = 2;\n    assert_eq!(a + b, 3);\n}\n").unwrap();
        fs::write(tmp.join("src/foo/tests/extra.rs"), "pub fn deep_test() -> u32 { 99 }\n").unwrap();
        // Production module named `src/tests.rs` (5 lines of production code)
        fs::write(tmp.join("src/tests.rs"), "pub fn prod_diagnostics() -> u32 {\n    let x = 10;\n    let y = 20;\n    x + y\n}\n").unwrap();

        let (loc, counted) = count_crate_non_test_loc(&tmp).expect("count rustc-mod");
        // Expected: lib.rs (2) + foo.rs (1) + src/tests.rs (5) = 8 LOC.
        assert_eq!(loc, 8, "src/foo/tests.rs must be excluded while src/tests.rs is counted; counted={counted:?}");
        assert!(counted.iter().any(|p| p.ends_with("src/tests.rs")), "production src/tests.rs must be counted");
        assert!(!counted.iter().any(|p| p.ends_with("src/foo/tests.rs")), "test src/foo/tests.rs must be excluded");
        assert!(!counted.iter().any(|p| p.ends_with("src/foo/tests/extra.rs")), "test src/foo/tests/extra.rs must be excluded");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn loc_walks_custom_lib_bin_build_path_and_include() {
        // Case 5: `[lib] path`, `[[bin]] path`, `package.build`, `#[path = "..."] mod`, and `include!`
        // outside `src/` MUST all be walked and counted (previously measured 0 LOC).
        let tmp = temp_test_dir("custom-targets");
        for sub in ["lib", "bins", "scripts", "ext", "gen"] {
            fs::create_dir_all(tmp.join(sub)).unwrap();
        }
        fs::write(
            tmp.join("Cargo.toml"),
            "[package]\nname = \"custom\"\nversion = \"0.0.1\"\nedition = \"2024\"\nbuild = \"scripts/gen.rs\"\n\
             [lib]\npath = \"lib/engine.rs\"\n\
             [[bin]]\nname = \"cli\"\npath = \"bins/cli.rs\"\n",
        )
        .unwrap();
        fs::write(
            tmp.join("lib/engine.rs"),
            "#[path = \"../ext/extra_mod.rs\"]\npub mod extra_mod;\ninclude!(\"../gen/table.rs\");\npub fn core_fn() -> u32 { 1 }\n",
        )
        .unwrap(); // 4 LOC
        fs::write(tmp.join("bins/cli.rs"), "fn main() {\n    println!(\"hi\");\n}\n").unwrap(); // 3 LOC
        fs::write(tmp.join("scripts/gen.rs"), "fn main() {}\n").unwrap(); // 1 LOC
        fs::write(tmp.join("ext/extra_mod.rs"), "pub fn ext() -> u32 {\n    42\n}\n").unwrap(); // 3 LOC
        fs::write(tmp.join("gen/table.rs"), "pub const TBL: [u8; 2] = [1, 2];\n").unwrap(); // 1 LOC

        let (loc, counted) = count_crate_non_test_loc(&tmp).expect("count custom targets");
        assert_eq!(loc, 12, "all 5 non-src files must be counted (4+3+1+3+1=12); counted={counted:?}");
        for suffix in ["lib/engine.rs", "bins/cli.rs", "scripts/gen.rs", "ext/extra_mod.rs", "gen/table.rs"] {
            assert!(counted.iter().any(|p| p.ends_with(suffix)), "missing {suffix} in {counted:?}");
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    // ========================================================================
    // REVIEW-falsepass-4 3.2, 3.4, 3.5 tests
    // ========================================================================

    #[test]
    fn scope_filters_to_profile_reachable_closure_and_budgets_tool_metadata() {
        // 3.2: (a) unreachable M3 crate in `meta.packages` must NOT be dragged into M0 profile;
        //      (b) `--tool-metadata` (`extra_closures`) MUST enter the LOC budget loop.
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("closure-tool");
        let svc_dir = make_valid_test_crate(&tmp, "fpline-service");
        let hydro_dir = make_valid_test_crate(&tmp, "fpline-hydro");
        let xtask_dir = make_valid_test_crate(&tmp, "xtask");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();

        let mut meta = single_crate_meta("fpline-service", &svc_dir);
        let hydro_id = format!("path+file://{}#fpline-hydro@0.0.1", hydro_dir.display());
        meta.packages.insert(hydro_id.clone(), MetaPackage {
            id: hydro_id.clone(), name: "fpline-hydro".into(), version: "0.0.1".into(), source: None, checksum: None,
            license: None, license_file: None, manifest_path: hydro_dir.join("Cargo.toml").to_string_lossy().into(),
            links: None, has_build_script: false, bin_targets: vec![], dependencies: vec![], declared_features: BTreeMap::new(),
        });
        meta.workspace_members.insert(hydro_id.clone());
        meta.resolve_nodes.insert(hydro_id, ResolveNode { id: format!("path+file://{}#fpline-hydro@0.0.1", hydro_dir.display()), features: vec![], deps: vec![] });

        // Primary M0 evaluation: fpline-hydro is NOT reachable from fpline-service -> must NOT fail M0!
        let r_m0 = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "m0-filtered", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(r_m0.verdict, "PASS", "unreachable fpline-hydro must not break M0: {:?}", r_m0.diagnostics);
        assert!(!r_m0.crates.iter().any(|c| c.crate_name == "fpline-hydro"));

        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let live_budgets = fs::read_to_string(repo.join("registries/budgets.toml")).unwrap();
        let xtask_row = live_budgets.split("\n[[crate]]\n")
            .find(|row| row.lines().any(|line| line == "crate = \"xtask\""))
            .expect("live xtask row");
        let planted_row = xtask_row.lines().filter(|line| !line.starts_with("budget_amend = "))
            .map(|line| if line.starts_with("kloc_target = ") { "kloc_target = 1.0" } else { line })
            .collect::<Vec<_>>().join("\n");
        let planted_budgets = tmp.join("budgets.toml");
        fs::write(&planted_budgets, live_budgets.replacen(xtask_row, &planted_row, 1)).unwrap();
        let planted = load_budgets_from_path(&planted_budgets, None).expect("load planted budget registry");
        let row = planted.by_name("xtask").unwrap();
        assert_eq!(row.kloc_target, 1.0);
        assert!(row.budget_amend.is_none());

        // Attach xtask through tool metadata with the same measured LOC for both registries.
        let tool_meta = single_crate_meta("xtask", &xtask_dir);
        let ov = BTreeMap::from([("xtask".to_string(), 28_000)]);
        let tool_opts = ScopeEvalOptions {
            profile: &profile, invocation: "m0-with-tool", registry: &planted, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: Some(&ov), extra_closures: &[("tool", &tool_meta)],
        };
        let r_tool = evaluate_profile_scope(&meta, &tool_opts);
        assert_eq!(r_tool.verdict, "FAIL", "over-budget xtask in --tool-metadata must fail check-scope");
        assert!(
            r_tool.diagnostics.iter().any(|d| d.check == "check-scope::ceiling_exceeded" && d.crate_name == "xtask"),
            "expected ceiling_exceeded for xtask in --tool-metadata, got: {:?}",
            r_tool.diagnostics
        );
        let r_live = evaluate_profile_scope(&meta, &ScopeEvalOptions { registry: &reg, ..tool_opts });
        assert_eq!(r_live.verdict, "PASS", "{:?}", r_live.diagnostics);
        assert_eq!(r_live.crates.iter().find(|row| row.crate_name == "xtask").unwrap().governing_budget_loc, 32_000);
        assert!(r_live.diagnostics.iter().any(|d| d.check == "check-scope::warning_threshold_80pct"
            && d.crate_name == "xtask" && d.severity == "WARN"), "{:?}", r_live.diagnostics);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn neg_missing_contract_crate_dir_and_corrupt_lifts_all_fail() {
        // REVIEW-falsepass-4 3.4: all three silent-PASS fallbacks MUST fail with explicit diagnostics.
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("fallbacks");
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let good_lifts = write_empty_lifts(&tmp);

        // 1. Missing CONTRACT.md -> check-scope::contract_missing
        let c_noc = make_valid_test_crate(&tmp, "fpline-units");
        fs::remove_file(c_noc.join("CONTRACT.md")).unwrap();
        let r1 = evaluate_profile_scope(&single_crate_meta("fpline-units", &c_noc), &ScopeEvalOptions {
            profile: &profile, invocation: "no-contract", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &good_lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(r1.verdict, "FAIL");
        assert!(r1.diagnostics.iter().any(|d| d.check == "check-scope::contract_missing" && d.crate_name == "fpline-units"));

        // 2. Missing crate directory -> check-scope::crate_dir_missing
        let missing_dir = tmp.join("does-not-exist/fpline-units");
        let r2 = evaluate_profile_scope(&single_crate_meta("fpline-units", &missing_dir), &ScopeEvalOptions {
            profile: &profile, invocation: "no-dir", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &good_lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(r2.verdict, "FAIL");
        assert!(r2.diagnostics.iter().any(|d| d.check == "check-scope::crate_dir_missing" && d.crate_name == "fpline-units"));

        // 3a. Missing lifts.toml -> check-scope::lifts_load_error
        let c_ok = make_valid_test_crate(&tmp, "fpline-core");
        let r3a = evaluate_profile_scope(&single_crate_meta("fpline-core", &c_ok), &ScopeEvalOptions {
            profile: &profile, invocation: "missing-lifts", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &tmp.join("missing-lifts.toml"),
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(r3a.verdict, "FAIL");
        assert!(r3a.diagnostics.iter().any(|d| d.check == "check-scope::lifts_load_error"));

        // 3b. Syntactically corrupt lifts.toml -> check-scope::lifts_load_error
        let bad_lifts = tmp.join("corrupt-lifts.toml");
        fs::write(&bad_lifts, "[[lift]\nsource = \"unterminated\n").unwrap();
        let r3b = evaluate_profile_scope(&single_crate_meta("fpline-core", &c_ok), &ScopeEvalOptions {
            profile: &profile, invocation: "corrupt-lifts", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &bad_lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(r3b.verdict, "FAIL");
        assert!(r3b.diagnostics.iter().any(|d| d.check == "check-scope::lifts_load_error"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn neg_unapproved_and_insufficient_adrs_rejected_in_check_scope() {
        // REVIEW-falsepass-4 3.5: proposed BUDGET-AMEND, insufficient proposed_kloc, and
        // rejected/prose-only scope-change ADRs MUST all be rejected by check-scope.
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("adr-strict");
        let cdir = make_valid_test_crate(&tmp, "fpline-units");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = single_crate_meta("fpline-units", &cdir);

        let proposed_md = "# `BUDGET-AMEND-010`\n- **Record ID:** `BUDGET-AMEND-010`\n- **Status:** `proposed`\n\
                           - **Crate:** `fpline-units`\n- **Current kLOC:** `10.0`\n- **Proposed kLOC:** `11.0`\n\
                           - **Raise-or-Split:** `raise`\n- **Consuming beads affected:** `BD-014`\n\n## Reason\nPending.\n";
        let proposed_adr = parse_budget_amend_adr(proposed_md, Path::new("BUDGET-AMEND-010.md")).unwrap();

        let tiny_md = "# `BUDGET-AMEND-011`\n- **Record ID:** `BUDGET-AMEND-011`\n- **Status:** `approved`\n\
                       - **Crate:** `fpline-units`\n- **Current kLOC:** `10.0`\n- **Proposed kLOC:** `0.1`\n\
                       - **Raise-or-Split:** `raise`\n- **Consuming beads affected:** `BD-014`\n\n## Reason\nToo small.\n";
        let tiny_adr = parse_budget_amend_adr(tiny_md, Path::new("BUDGET-AMEND-011.md")).unwrap();

        let ov_over = BTreeMap::from([("fpline-units".to_string(), 10_500)]);
        for (tag, adrs) in [
            ("proposed", vec![proposed_adr]),
            ("insufficient_kloc", vec![tiny_adr]),
        ] {
            let r = evaluate_profile_scope(&meta, &ScopeEvalOptions {
                profile: &profile, invocation: tag, registry: &reg, variances: &BTreeMap::new(),
                budget_adrs: &adrs, adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
                budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
                loc_overrides: Some(&ov_over), extra_closures: &[],
            });
            assert_eq!(r.verdict, "FAIL", "case {tag} must fail over-budget check");
            assert!(r.diagnostics.iter().any(|d| d.check == "check-scope::over_budget_no_adr"));
            assert_eq!(r.crates[0].budget_amend_adr, None);
        }

        // Prose-only mention of ADR-SCOPE-002 in an unrelated approved file must NOT satisfy class 4.
        fs::write(
            adr_dir.join("ADR-OTHER-999.md"),
            "# ADR-OTHER-999\n- **Status:** `approved`\n\n## Notes\nWe rejected ADR-SCOPE-002 earlier.\n",
        ).unwrap();
        let ov_under = BTreeMap::from([("fpline-units".to_string(), 3_500)]);
        let v4 = parse_variances_toml(
            "[[variance]]\ncrate = \"fpline-units\"\nclass = 4\nevidence = \"removed\"\nscope_change_adr = \"ADR-SCOPE-002\"\n",
        ).unwrap();
        let r_prose = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "prose-only", registry: &reg, variances: &v4,
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: Some(&ov_under), extra_closures: &[],
        });
        assert_eq!(r_prose.verdict, "FAIL");
        assert!(r_prose.diagnostics.iter().any(|d| d.check == "check-scope::removed_scope_requires_adr"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn neg_copied_frankensim_in_m0_crate_caught() {
        let reg = load_repo_budgets();
        let tmp = temp_test_dir("copied-fsim");
        let cdir = make_valid_test_crate(&tmp, "fpline-core");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        fs::write(cdir.join("src/lifted_hash.rs"), "//! Provenance: frankensim crates/fs-core/src/hash.rs @ deadbeef; licence Rider\npub fn h() -> u64 { 1 }\n").unwrap();
        let report = evaluate_profile_scope(&single_crate_meta("fpline-core", &cdir), &ScopeEvalOptions {
            profile: &sample_m0_profile(), invocation: "copied-fsim", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
            budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(report.verdict, "FAIL");
        assert!(report.diagnostics.iter().any(|d| d.check == "check-scope::frankensim_copied_in_m0_m2" && d.crate_name == "fpline-core"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn closure_scan_reads_static_text_and_binary_includes() {
        let reg = load_repo_budgets();
        let tmp = temp_test_dir("included-fixture-fsim");
        let cdir = make_valid_test_crate(&tmp, "fpline-core");
        let lifts = write_empty_lifts(&tmp);
        let meta = single_crate_meta("fpline-core", &cdir);
        let profile = sample_m0_profile();
        let fixtures = cdir.join("fixtures");
        fs::create_dir_all(&fixtures).unwrap();
        fs::write(
            cdir.join("src/lib.rs"),
            r#"pub const TEXT: &str = include_str!(/* path */ "../fixtures/example.txt");
pub const BYTES: &[u8] = include_bytes! /* trivia */ (concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/record.bin") /* fixture origin */);
"#,
        ).unwrap();
        let text = fixtures.join("example.txt");
        let binary = fixtures.join("record.bin");
        fs::write(&text, "ordinary fixture\n").unwrap();
        fs::write(&binary, [0xff, 0x00, 0xfe]).unwrap();
        let opts = ScopeEvalOptions {
            profile: &profile, invocation: "included-fixture-fsim", registry: &reg,
            variances: &BTreeMap::new(), budget_adrs: &[], adr_dir: &tmp,
            repo_root: &tmp, lifts_path: &lifts, budgets_digest: "blake3:test",
            profiles_digest: "blake3:test", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        };
        let clean = evaluate_profile_scope(&meta, &opts);
        assert_eq!(clean.verdict, "PASS", "{:?}", clean.diagnostics);
        assert_eq!(clean.crates[0].non_test_loc, 2, "embedded data must not count as Rust LOC");
        assert_eq!(clean.closure_inspection.source_files_inspected, 4);
        let closure = clean.closure_inspection.to_json_value();
        assert_eq!(closure.get("excluded_edge_kinds"), Some(&JsonValue::Array(vec![jstr("dev")])));
        assert_eq!(
            closure.get("dev_only_edges").and_then(JsonValue::as_str),
            Some("out of scope for this normal/build profile; no separate test closure resolved"),
        );

        let marker = b"//! Provenance: frankensim illustrative copied-source marker\n";
        fs::write(&text, marker).unwrap();
        fs::write(&binary, [&[0xff, b'\n'][..], marker.as_slice()].concat()).unwrap();
        let rejected = evaluate_profile_scope(&meta, &opts);
        assert_eq!(rejected.verdict, "FAIL");
        assert_eq!(rejected.closure_inspection.frankensim_violations, 2, "{:?}", rejected.diagnostics);
        for file in ["example.txt", "record.bin"] {
            assert!(rejected.diagnostics.iter().any(|d| {
                d.check == "check-scope::frankensim_copied_in_m0_m2" && d.message.contains(file)
            }), "{:?}", rejected.diagnostics);
        }

        fs::write(
            cdir.join("src/lib.rs"),
            r#"#[doc = include_str!(fixture_path!())]
pub const BYTES: &[u8] = r#include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), fixture_name!()));
"#,
        ).unwrap();
        let unresolved = evaluate_profile_scope(&meta, &opts);
        assert_eq!(unresolved.verdict, "FAIL");
        let include_errors = unresolved.diagnostics.iter()
            .filter(|d| d.check == "check-scope::unresolved_data_include")
            .map(|d| d.message.as_str())
            .collect::<Vec<_>>();
        assert_eq!(include_errors.len(), 2, "{:?}", unresolved.diagnostics);
        assert!(include_errors.iter().any(|msg| msg.contains("lib.rs:1:") && msg.contains("include_str!")));
        assert!(include_errors.iter().any(|msg| msg.contains("lib.rs:2:") && msg.contains("include_bytes!")));
    }

    #[test]
    fn closure_inspection_records_d12_and_blocks_linked_frankensim() {
        let reg = load_repo_budgets();
        let tmp = temp_test_dir("d12");
        let cdir = make_valid_test_crate(&tmp, "fpline-runtime");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let mut meta = single_crate_meta("fpline-runtime", &cdir);
        let root_id = meta.resolve_root.clone().unwrap();
        meta.packages.insert("reg#asupersync@0.7.0".into(), MetaPackage {
            id: "reg#asupersync@0.7.0".into(), name: "asupersync".into(), version: "0.7.0".into(),
            source: Some("registry+https://github.com/rust-lang/crates.io-index".into()), checksum: None,
            license: Some("LicenseRef-MIT-With-OpenAI-Anthropic-Rider".into()), license_file: None,
            manifest_path: String::new(), links: None, has_build_script: false, bin_targets: vec![],
            dependencies: vec![], declared_features: BTreeMap::new(),
        });
        meta.resolve_nodes.insert("reg#asupersync@0.7.0".into(), ResolveNode { id: "reg#asupersync@0.7.0".into(), features: vec![], deps: vec![] });
        meta.resolve_nodes.get_mut(&root_id).unwrap().deps.push(ResolveEdge {
            pkg_id: "reg#asupersync@0.7.0".into(), name: "asupersync".into(), kinds: vec![None],
        });
        let profile = sample_m0_profile();
        let empty_var = BTreeMap::new();
        let run_eval = |m: &CargoMetadata, inv: &'static str| {
            evaluate_profile_scope(m, &ScopeEvalOptions {
                profile: &profile, invocation: inv, registry: &reg, variances: &empty_var,
                budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
                budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
                loc_overrides: None, extra_closures: &[],
            })
        };
        let clean = run_eval(&meta, "d12-clean");
        assert_eq!(clean.verdict, "PASS", "unexpected: {:?}", clean.diagnostics);
        assert!(!clean.closure_inspection.certifies_rider_free);
        assert!(clean.closure_inspection.covered_dependencies.iter().any(|c| c.name == "asupersync"));

        meta.packages.insert("git#fs-matdb@0.1.0".into(), MetaPackage {
            id: "git#fs-matdb@0.1.0".into(), name: "fs-matdb".into(), version: "0.1.0".into(),
            source: Some("git+https://github.com/Dicklesworthstone/frankensim?rev=0123456789abcdef0123456789abcdef01234567".into()),
            checksum: None, license: None, license_file: None, manifest_path: String::new(),
            links: None, has_build_script: false, bin_targets: vec![], dependencies: vec![], declared_features: BTreeMap::new(),
        });
        meta.resolve_nodes.insert("git#fs-matdb@0.1.0".into(), ResolveNode { id: "git#fs-matdb@0.1.0".into(), features: vec![], deps: vec![] });
        meta.resolve_nodes.get_mut(&root_id).unwrap().deps.push(ResolveEdge {
            pkg_id: "git#fs-matdb@0.1.0".into(), name: "fs_matdb".into(), kinds: vec![None],
        });
        let bad = run_eval(&meta, "d12-fsim");
        assert_eq!(bad.verdict, "FAIL");
        assert!(bad.diagnostics.iter().any(|d| d.check == "check-scope::frankensim_linked_in_m0_m2"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn bd012_no_frankensim_in_closure() {
        use crate::check_deps::DirectDep;
        use crate::check_layers::{LayerEvalOptions, evaluate_profile_layers};

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let registry = load_repo_budgets();
        let profile = sample_m0_profile();
        let adr_dir = root.join("docs/adr");
        let lifts = root.join("registries/lifts.toml");
        let baseline = single_crate_meta("fpline-core", &root.join("crates/fpline-core"));
        let core_id = baseline.resolve_root.as_ref().unwrap();
        let invocation = "bd012_no_frankensim_in_closure";
        let layers = |meta: &CargoMetadata| evaluate_profile_layers(meta, &LayerEvalOptions {
            profile: &profile, invocation, registry: &registry, repo_root: root,
            adr_dir: &adr_dir, check_contracts_on_disk: true,
        });
        let scope = |meta: &CargoMetadata| evaluate_profile_scope(meta, &ScopeEvalOptions {
            profile: &profile, invocation, registry: &registry, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: root, lifts_path: &lifts,
            budgets_digest: "blake3:test", profiles_digest: "blake3:test",
            stack_lock_digest: None, loc_overrides: None, extra_closures: &[],
        });
        let clean_layers = layers(&baseline);
        let clean_scope = scope(&baseline);
        assert_eq!(clean_layers.verdict, "PASS", "{:?}", clean_layers.diagnostics);
        assert_eq!(clean_scope.verdict, "PASS", "{:?}", clean_scope.diagnostics);

        for name in ["fs-blake3", "fs-math"] {
            let mut planted = baseline.clone();
            let registry_source = "registry+https://github.com/rust-lang/crates.io-index";
            let id = format!("{registry_source}#{name}@0.1.0");
            // Synthetic Cargo resolution data. Neither package is fetched or built.
            planted.packages.insert(id.clone(), MetaPackage {
                id: id.clone(), name: name.into(), version: "0.1.0".into(),
                source: Some(registry_source.into()),
                checksum: None, license: None, license_file: None, manifest_path: String::new(),
                links: None, has_build_script: false, bin_targets: vec![],
                dependencies: vec![], declared_features: BTreeMap::new(),
            });
            planted.resolve_nodes.insert(id.clone(), ResolveNode {
                id: id.clone(), features: vec![], deps: vec![],
            });
            planted.packages.get_mut(core_id).unwrap().dependencies.push(DirectDep {
                name: name.into(), kind: None, optional: false,
            });
            planted.resolve_nodes.get_mut(core_id).unwrap().deps.push(ResolveEdge {
                pkg_id: id, name: name.replace('-', "_"), kinds: vec![None],
            });

            let layer_result = layers(&planted);
            assert_eq!(layer_result.verdict, "FAIL", "{name}");
            assert!(layer_result.diagnostics.iter().any(|d| {
                d.check == "check-layers::s0_external_dep" && d.from_crate == "fpline-core"
                    && d.to_crate.as_deref() == Some(name)
            }), "{name}: {:?}", layer_result.diagnostics);
            let scope_result = scope(&planted);
            assert_eq!(scope_result.verdict, "FAIL", "{name}");
            assert!(scope_result.diagnostics.iter().any(|d| {
                d.check == "check-scope::frankensim_linked_in_m0_m2" && d.crate_name == name
            }), "{name}: {:?}", scope_result.diagnostics);
        }
    }

    #[test]
    fn prop_registry_order_invariance_scope_and_honest_xtask_count() {
        let reg = load_repo_budgets();
        let mut reg_rev = reg.clone();
        reg_rev.crates.reverse();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("order-xtask");
        let cdir = make_valid_test_crate(&tmp, "fpline-units");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = single_crate_meta("fpline-units", &cdir);
        let ov = BTreeMap::from([("fpline-units".to_string(), 8_500)]);
        let r1 = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "ord", registry: &reg, variances: &BTreeMap::new(), budget_adrs: &[],
            adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts, budgets_digest: "blake3:t",
            profiles_digest: "blake3:t", stack_lock_digest: None, loc_overrides: Some(&ov), extra_closures: &[],
        });
        let r2 = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "ord", registry: &reg_rev, variances: &BTreeMap::new(), budget_adrs: &[],
            adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts, budgets_digest: "blake3:t",
            profiles_digest: "blake3:t", stack_lock_digest: None, loc_overrides: Some(&ov), extra_closures: &[],
        });
        assert_eq!(r1.to_json_value().to_canonical_json(), r2.to_json_value().to_canonical_json());
        let _ = fs::remove_dir_all(&tmp);

        // REVIEW-falsepass-4 3.2 + msg 40663: Honest count AND independent budget-verdict
        // oracle for live `xtask` against live `registries/budgets.toml` and `docs/adr`.
        // Tests verify the checker is correct (without hardcoding BLOCK); CI's live gate
        // enforces repo compliance.
        let xtask_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let repo_root = xtask_dir.parent().expect("repo root");
        let (xtask_loc, files) = count_crate_non_test_loc(xtask_dir).expect("count live xtask");
        assert!(xtask_loc > 0 && !files.is_empty());

        // Independently parse `xtask`'s `kloc_target` directly from `registries/budgets.toml`.
        let budgets_raw = fs::read_to_string(repo_root.join("registries/budgets.toml"))
            .expect("read live registries/budgets.toml");
        let mut expected_kloc: Option<f64> = None;
        for block in budgets_raw.split("[[crate]]").skip(1) {
            let mut is_xtask = false;
            let mut kloc = None;
            for line in block.lines() {
                let t = line.trim();
                if t == r#"crate = "xtask""# {
                    is_xtask = true;
                } else if let Some(rest) = t.strip_prefix("kloc_target")
                    && let Some((_, val)) = rest.split_once('=')
                {
                    kloc = val.trim().parse::<f64>().ok();
                }
            }
            if is_xtask {
                expected_kloc = kloc;
                break;
            }
        }
        let expected_kloc = expected_kloc.expect("xtask kloc_target in budgets.toml");
        let expected_gov_loc = (expected_kloc * 1000.0).round() as u64;

        // Independently scan `docs/adr/BUDGET-AMEND*.md` for any approved/accepted covering ADR.
        let mut has_accepted_covering_amend = false;
        let adr_dir_live = repo_root.join("docs/adr");
        if let Ok(entries) = fs::read_dir(&adr_dir_live) {
            for ent in entries.flatten() {
                let p = ent.path();
                let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !fname.starts_with("BUDGET-AMEND")
                    || !fname.ends_with(".md")
                    || fname.eq_ignore_ascii_case("BUDGET-AMEND-template.md")
                {
                    continue;
                }
                let Ok(body) = fs::read_to_string(&p) else { continue };
                let mut adr_crate = String::new();
                let mut adr_status = String::new();
                let mut adr_current: Option<f64> = None;
                let mut adr_proposed: Option<f64> = None;
                for raw in body.lines() {
                    let t = raw.trim().trim_start_matches('-').trim();
                    let lower = t.to_ascii_lowercase();
                    if (lower.starts_with("**crate:**") || lower.starts_with("crate:"))
                        && let Some((_, v)) = t.split_once(':')
                    {
                        adr_crate = v.replace(['`', '*'], "").trim().to_string();
                    } else if (lower.starts_with("**status:**") || lower.starts_with("status:"))
                        && let Some((_, v)) = t.split_once(':')
                    {
                        adr_status = v.replace(['`', '*'], "").trim().to_ascii_lowercase();
                    } else if (lower.starts_with("**current kloc:**") || lower.starts_with("current kloc:"))
                        && let Some((_, v)) = t.split_once(':')
                    {
                        adr_current = v.replace(['`', '*'], "").trim().parse().ok();
                    } else if (lower.starts_with("**proposed kloc:**") || lower.starts_with("proposed kloc:"))
                        && let Some((_, v)) = t.split_once(':')
                    {
                        let clean = v.replace(['`', '*'], "");
                        adr_proposed = clean.split_whitespace().next().and_then(|s| s.parse::<f64>().ok());
                    }
                }
                let status_approved = (adr_status.starts_with("approved") || adr_status.starts_with("accepted"))
                    && !["proposed", "rejected", "superseded", "draft", "candidate", "pending", "denied", "not", "revoked"]
                        .iter()
                        .any(|bad| adr_status.contains(bad));
                let covers = adr_proposed.is_some_and(|pk| {
                    let p_loc = (pk * 1000.0).round() as u64;
                    pk > 0.0 && p_loc >= xtask_loc && p_loc > expected_gov_loc
                });
                if adr_crate == "xtask" && status_approved && covers && adr_current == Some(expected_kloc) {
                    has_accepted_covering_amend = true;
                }
            }
        }

        // Independent threshold & verdict derivation (0.8x warn, 1.0x ADR gate, 1.15x hard ceiling).
        let (lhs, gov) = (u128::from(xtask_loc) * 100, u128::from(expected_gov_loc));
        let (expected_threshold, expected_verdict) = if expected_gov_loc == 0 || lhs >= gov * 115 {
            (ThresholdVerdict::BlockCeiling, "FAIL")
        } else if lhs >= gov * 100 {
            if has_accepted_covering_amend {
                (ThresholdVerdict::PassAmended, "PASS")
            } else {
                (ThresholdVerdict::FailNoAdr, "FAIL")
            }
        } else if lhs >= gov * 80 {
            (ThresholdVerdict::Warn, "PASS")
        } else {
            (ThresholdVerdict::Pass, "PASS")
        };

        let live_adrs = load_budget_amend_adrs(&adr_dir_live).unwrap();
        let xtask_meta = single_crate_meta("xtask", xtask_dir);
        let live_report = evaluate_profile_scope(&xtask_meta, &ScopeEvalOptions {
            profile: &profile,
            invocation: "live-xtask-budget-check",
            registry: &reg,
            variances: &BTreeMap::new(),
            budget_adrs: &live_adrs,
            adr_dir: &adr_dir_live,
            repo_root,
            lifts_path: &repo_root.join("registries/lifts.toml"),
            budgets_digest: "blake3:live",
            profiles_digest: "blake3:live",
            stack_lock_digest: None,
            loc_overrides: None,
            extra_closures: &[],
        });
        let usage = live_report
            .crates
            .iter()
            .find(|c| c.crate_name == "xtask")
            .expect("xtask usage row");
        assert_eq!(usage.non_test_loc, xtask_loc);
        assert_eq!(usage.governing_budget_loc, expected_gov_loc);
        assert_eq!(usage.threshold, expected_threshold);
        assert_eq!(
            live_report.verdict,
            expected_verdict,
            "live xtask verdict mismatch: measured={} gov={} expected_threshold={} diags={:?}",
            usage.non_test_loc,
            usage.governing_budget_loc,
            expected_threshold.as_str(),
            live_report.diagnostics
        );
        let loc_str = xtask_loc.to_string();
        match expected_threshold {
            ThresholdVerdict::BlockCeiling => assert!(
                live_report.diagnostics.iter().any(|d| d.severity == "FAIL"
                    && d.check == "check-scope::ceiling_exceeded"
                    && d.crate_name == "xtask"
                    && d.message.contains(&loc_str)),
                "expected check-scope::ceiling_exceeded diagnostic citing xtask and {loc_str}, got {:?}",
                live_report.diagnostics
            ),
            ThresholdVerdict::FailNoAdr => assert!(
                live_report.diagnostics.iter().any(|d| d.severity == "FAIL"
                    && d.check == "check-scope::over_budget_no_adr"
                    && d.crate_name == "xtask"
                    && d.message.contains(&loc_str)),
                "expected check-scope::over_budget_no_adr diagnostic citing xtask and {loc_str}, got {:?}",
                live_report.diagnostics
            ),
            ThresholdVerdict::Warn => assert!(
                live_report.diagnostics.iter().any(|d| d.severity == "WARN"
                    && d.check == "check-scope::warning_threshold_80pct"
                    && d.crate_name == "xtask"),
                "expected check-scope::warning_threshold_80pct diagnostic for xtask, got {:?}",
                live_report.diagnostics
            ),
            ThresholdVerdict::Pass | ThresholdVerdict::PassAmended => {}
        }
    }
}
