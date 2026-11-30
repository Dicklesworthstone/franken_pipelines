#![forbid(unsafe_code)]

//! `xtask check-scope` — BD-003 GATE-SCOPE-01 non-test Rust LOC budgeting (warn at 80%,
//! BUDGET-AMEND ADR at 100%, hard block at >= 115% including exact equality even with an
//! ADR per PR2), low-LOC variance classes (§42.4 1–5), eligible first-consumer evidence,
//! and §45.7 licence/frankensim closure inspection recorded with §51.10 `GateRecord` fields.
//!
//! Std-only; reuses `check_budgets`, `check_deps`, and `check_layers` helpers.
//! Counts every crate honestly (including `xtask` itself, zero exemptions).
//! Emits CI diagnostics only (exit 0 pass, 1 fail, 2 CLI usage; never `FPLINE-REF-*`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::check_budgets::{BudgetRegistry, BudgetRow, Milestone, load_budgets_from_path, validate_contract_file};
use crate::check_deps::{
    BuildProfile, CargoMetadata, MetaPackage, RiderCheckResult, parse_cargo_metadata_json,
    verify_rider_license_text,
};
use crate::check_layers::{
    CommonProfileArgs, ParsedBudgetAmendAdr, is_bead_id, is_first_party_pkg, jnum, jobj, jopt,
    jstr, load_budget_amend_adrs, load_build_profiles, load_metadata_for_profile,
};
use crate::hash::blake3::prefixed_digest as blake3_digest;
use crate::json::Json as JsonValue;
use crate::toml_lite::{self, Value as TomlValue};

const FRANKENSIM_CRATE_NAMES: &[&str] = &[
    "frankensim", "fs-matdb", "fs-thermochem", "fs-evidence", "fs-eproc", "fs-voi",
    "fs-robust", "fs-sparse", "fs-surrogate", "fs-ladder", "fs-exec", "fs-gasnet",
    "fs-core", "fs-sim",
];

const FRANKENSIM_RUST_IMPORTS: &[&str] = &[
    "frankensim", "fs_matdb", "fs_thermochem", "fs_evidence", "fs_eproc", "fs_voi",
    "fs_robust", "fs_sparse", "fs_surrogate", "fs_ladder", "fs_exec", "fs_gasnet",
];

// ============================================================================
// Non-test Rust LOC counter (lexer-aware, split-invariant)
// ============================================================================

/// Counts non-test Rust LOC in `src` (excluding blanks, comments, `#![cfg(test)]` files,
/// and `#[cfg(test)]` / `#[test]` items while keeping `#[cfg(not(test))]`).
/// Returns `(non_test_loc, out_of_line_test_mod_names)`.
pub fn count_non_test_rust_loc_str(src: &str) -> (u64, Vec<String>) {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Skip { None, AwaitingItem, InBraces(usize) }

    let bytes = src.as_bytes();
    let len = bytes.len();
    let (mut i, mut loc, mut line_code) = (0usize, 0u64, false);
    let (mut skip, mut saw_mod, mut mod_ident) = (Skip::None, false, String::new());
    let mut test_mods = Vec::new();

    while i < len {
        let b = bytes[i];
        if b == b'\n' {
            if skip == Skip::None && line_code { loc += 1; }
            line_code = false;
            i += 1;
            continue;
        }
        if matches!(b, b'\r' | b' ' | b'\t') { i += 1; continue; }

        // Line comment `//`
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            i += 2;
            while i < len && bytes[i] != b'\n' { i += 1; }
            continue;
        }
        // Nested block comment `/* ... */`
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'\n' {
                    if skip == Skip::None && line_code { loc += 1; }
                    line_code = false;
                    i += 1;
                } else if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
                    depth += 1; i += 2;
                } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    depth -= 1; i += 2;
                } else { i += 1; }
            }
            continue;
        }
        // Raw strings `r#"..."#`, `br#"..."#`, `cr#"..."#`
        if let Some(end) = try_skip_raw_string(bytes, i) {
            if skip == Skip::None { count_literal_lines(&bytes[i..end], &mut line_code, &mut loc); }
            i = end;
            continue;
        }
        // Quoted strings `"..."`, `b"..."`, `c"..."`
        if b == b'"' || (matches!(b, b'b' | b'c') && bytes.get(i + 1) == Some(&b'"')) {
            let start = i;
            i += if b == b'"' { 1 } else { 2 };
            while i < len {
                if bytes[i] == b'\\' { i = (i + 2).min(len); }
                else if bytes[i] == b'"' { i += 1; break; }
                else { i += 1; }
            }
            if skip == Skip::None { count_literal_lines(&bytes[start..i], &mut line_code, &mut loc); }
            continue;
        }
        // Single-scalar / escaped char literal (never mistakes `<'a, 'b>` lifetimes)
        if let Some(end) = try_skip_char_literal(bytes, i) {
            if skip == Skip::None { line_code = true; }
            i = end;
            continue;
        }
        // Attributes `#![...]` / `#[...]`
        if b == b'#' {
            let inner = bytes.get(i + 1) == Some(&b'!') && bytes.get(i + 2) == Some(&b'[');
            let outer = bytes.get(i + 1) == Some(&b'[');
            if inner || outer {
                let open = if inner { i + 2 } else { i + 1 };
                let end = scan_balanced_brackets(bytes, open);
                let attr = &src[open + 1..end.saturating_sub(1)];
                if inner && is_test_cfg_attr(attr) { return (0, test_mods); }
                if skip == Skip::None && outer && is_test_cfg_attr(attr) {
                    skip = Skip::AwaitingItem;
                    saw_mod = false;
                    mod_ident.clear();
                    i = end;
                    continue;
                }
                if skip == Skip::None { count_literal_lines(&bytes[i..end], &mut line_code, &mut loc); }
                i = end;
                continue;
            }
        }

        match skip {
            Skip::AwaitingItem => {
                if b == b'{' {
                    skip = Skip::InBraces(1); saw_mod = false; mod_ident.clear(); i += 1;
                } else if b == b';' {
                    if saw_mod && !mod_ident.is_empty() { test_mods.push(mod_ident.clone()); }
                    skip = Skip::None; saw_mod = false; mod_ident.clear(); i += 1;
                } else if b.is_ascii_alphabetic() || b == b'_' {
                    let s = i;
                    while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
                    let w = &src[s..i];
                    if w == "mod" { saw_mod = true; mod_ident.clear(); }
                    else if saw_mod && mod_ident.is_empty() { mod_ident = w.to_string(); }
                } else { i += 1; }
            }
            Skip::InBraces(d) => {
                skip = match b {
                    b'{' => Skip::InBraces(d + 1),
                    b'}' if d <= 1 => Skip::None,
                    b'}' => Skip::InBraces(d - 1),
                    _ => Skip::InBraces(d),
                };
                i += 1;
            }
            Skip::None => { line_code = true; i += 1; }
        }
    }
    if skip == Skip::None && line_code { loc += 1; }
    test_mods.sort();
    test_mods.dedup();
    (loc, test_mods)
}

fn count_literal_lines(slice: &[u8], line_code: &mut bool, loc: &mut u64) {
    *line_code = true;
    for &b in slice {
        if b == b'\n' {
            if *line_code { *loc += 1; }
            *line_code = true;
        }
    }
}

fn try_skip_raw_string(bytes: &[u8], pos: usize) -> Option<usize> {
    let mut j = pos + usize::from(matches!(bytes[pos], b'b' | b'c'));
    if bytes.get(j) != Some(&b'r') { return None; }
    j += 1;
    let hashes = bytes[j..].iter().take_while(|&&c| c == b'#').count();
    j += hashes;
    if bytes.get(j) != Some(&b'"') { return None; }
    j += 1;
    while j < bytes.len() {
        if bytes[j] == b'"' && bytes[j + 1..].len() >= hashes && bytes[j + 1..j + 1 + hashes].iter().all(|&c| c == b'#') {
            return Some(j + 1 + hashes);
        }
        j += 1;
    }
    Some(bytes.len())
}

fn try_skip_char_literal(bytes: &[u8], pos: usize) -> Option<usize> {
    let j = pos + usize::from(bytes[pos] == b'b' && bytes.get(pos + 1) == Some(&b'\''));
    if bytes.get(j) != Some(&b'\'') || j + 1 >= bytes.len() { return None; }
    if bytes[j + 1] == b'\\' {
        let mut k = (j + 3).min(bytes.len());
        while k < bytes.len() && bytes[k] != b'\'' && bytes[k] != b'\n' && (k - j) <= 12 { k += 1; }
        return (bytes.get(k) == Some(&b'\'')).then_some(k + 1);
    }
    let tail = std::str::from_utf8(&bytes[j + 1..]).ok()?;
    let ch = tail.chars().next()?;
    if matches!(ch, '\'' | '\n' | '\r') { return None; }
    let end = j + 1 + ch.len_utf8();
    (bytes.get(end) == Some(&b'\'')).then_some(end + 1)
}

fn scan_balanced_brackets(bytes: &[u8], open: usize) -> usize {
    let (mut i, mut depth) = (open + 1, 1usize);
    while i < bytes.len() && depth > 0 {
        match bytes[i] {
            b'"' => {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' { i = (i + 2).min(bytes.len()); }
                    else if bytes[i] == b'"' { i += 1; break; }
                    else { i += 1; }
                }
            }
            b'[' => { depth += 1; i += 1; }
            b']' => { depth -= 1; i += 1; }
            _ => i += 1,
        }
    }
    i
}

fn is_test_cfg_attr(raw: &str) -> bool {
    let c: String = raw.chars().filter(|ch| !ch.is_whitespace()).collect();
    if c == "test" || c.ends_with("::test") { return true; }
    c.strip_prefix("cfg(").and_then(|s| s.strip_suffix(')')).is_some_and(cfg_requires_test)
}

fn cfg_requires_test(expr: &str) -> bool {
    if expr == "test" { return true; }
    if expr.starts_with("not(") { return false; }
    let Some(inner) = expr.strip_prefix("all(").and_then(|s| s.strip_suffix(')')) else { return false };
    let (mut depth, mut start) = (0usize, 0usize);
    for (idx, ch) in inner.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                if cfg_requires_test(&inner[start..idx]) { return true; }
                start = idx + 1;
            }
            _ => {}
        }
    }
    cfg_requires_test(&inner[start..])
}

pub fn count_crate_non_test_loc(crate_dir: &Path) -> Result<(u64, Vec<PathBuf>), String> {
    let mut files = Vec::new();
    let src_dir = crate_dir.join("src");
    if src_dir.is_dir() { collect_rs_files_sorted(&src_dir, &mut files)?; }
    let build_rs = crate_dir.join("build.rs");
    if build_rs.is_file() { files.push(build_rs); }
    files.sort();
    files.dedup();

    let (mut excl_files, mut excl_dirs, mut per_file) = (BTreeSet::new(), BTreeSet::new(), BTreeMap::new());
    for p in &files {
        let text = fs::read_to_string(p).map_err(|e| format!("failed to read {}: {e}", p.display()))?;
        let (loc, mods) = count_non_test_rust_loc_str(&text);
        per_file.insert(p.clone(), loc);
        if let Some(parent) = p.parent() {
            for m in mods {
                excl_files.insert(parent.join(format!("{m}.rs")));
                excl_dirs.insert(parent.join(m));
            }
        }
    }

    let (mut total, mut counted) = (0u64, Vec::new());
    for p in files {
        if excl_files.contains(&p) || excl_dirs.iter().any(|d| p.starts_with(d)) { continue; }
        total += per_file[&p];
        counted.push(p);
    }
    Ok((total, counted))
}

fn collect_rs_files_sorted(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("failed to read {}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    paths.sort();
    for p in paths {
        if p.is_dir() { collect_rs_files_sorted(&p, out)?; }
        else if p.extension().and_then(|e| e.to_str()) == Some("rs") { out.push(p); }
    }
    Ok(())
}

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
        if fs::read_to_string(&p).ok().is_some_and(|t| verify_rider_license_text(&t) != RiderCheckResult::NotRider) {
            return Some(format!("D-12 covered licence_file `{lf}` matches sibling rider text"));
        }
    }
    None
}

pub fn scan_text_for_copied_frankensim(text: &str, is_cargo_toml: bool) -> Vec<(usize, String)> {
    let mut hits = Vec::new();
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
        if lower.contains("provenance:") && (lower.contains("frankensim") || FRANKENSIM_CRATE_NAMES.iter().any(|c| lower.contains(c))) {
            hits.push((ln, format!("§41.7 provenance header cites frankensim (`{trimmed}`)")));
        } else if lower.contains("copied from frankensim") || lower.contains("lifted from frankensim")
            || lower.contains("origin: frankensim") || lower.contains("source: frankensim")
            || (lower.contains("copyright") && lower.contains("frankensim"))
            || lower.contains("frankensim/crates/")
        {
            hits.push((ln, format!("copied frankensim origin marker (`{trimmed}`)")));
        } else if !trimmed.starts_with("//") {
            for imp in FRANKENSIM_RUST_IMPORTS {
                if lower.starts_with(&format!("use {imp}")) || lower.contains(&format!(" use {imp}::"))
                    || lower.contains(&format!(" use {imp};")) || lower.starts_with(&format!("extern crate {imp}"))
                {
                    hits.push((ln, format!("Rust import references frankensim `{imp}` (`{trimmed}`)")));
                    break;
                }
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

fn load_lifts_rows(path: &Path) -> Vec<(String, String, String)> {
    let Ok(text) = fs::read_to_string(path) else { return Vec::new() };
    let Ok(doc) = toml_lite::parse(&text) else { return Vec::new() };
    let root = doc.root;
    root.get("lift").and_then(TomlValue::as_array).unwrap_or(&[]).iter().filter_map(|item| {
        let t = item.as_table()?;
        let s = t.get("source").and_then(TomlValue::as_str).unwrap_or("").to_string();
        let tgt = t.get("target").and_then(TomlValue::as_str).unwrap_or("").to_string();
        let lic = t.get("licence").and_then(TomlValue::as_str).unwrap_or("").to_string();
        (!s.is_empty() || !tgt.is_empty()).then_some((s, tgt, lic))
    }).collect()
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

fn extract_earliest_consuming_bead(contract_path: &Path) -> Option<String> {
    fs::read_to_string(contract_path).ok()?.lines().find(|l| l.contains("Earliest consuming bead"))?
        .split(|c: char| c.is_whitespace() || matches!(c, '`' | '(' | ')' | ',' | ':'))
        .find(|t| is_bead_id(t))
        .map(ToOwned::to_owned)
}

fn scope_change_adr_exists(adr_dir: &Path, adr_ref: &str) -> bool {
    let c = adr_ref.trim();
    if c.is_empty() || c.contains('<') { return false; }
    if adr_dir.join(c).is_file() || adr_dir.join(format!("{c}.md")).is_file() { return true; }
    fs::read_dir(adr_dir).ok().into_iter().flatten().filter_map(Result::ok).any(|e| {
        let p = e.path();
        p.is_file()
            && p.extension().and_then(|x| x.to_str()) == Some("md")
            && p.file_name().and_then(|x| x.to_str()).is_some_and(|n| !n.eq_ignore_ascii_case("BUDGET-AMEND-template.md"))
            && (p.file_name().and_then(|x| x.to_str()).is_some_and(|n| n.starts_with(c))
                || fs::read_to_string(&p).ok().is_some_and(|b| b.contains(c)))
    })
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

pub fn evaluate_profile_scope(meta: &CargoMetadata, opts: &ScopeEvalOptions<'_>) -> ProfileScopeReport {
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

    let fp_pkgs: BTreeMap<String, &MetaPackage> = meta.packages.values()
        .filter(|p| is_first_party_pkg(p, meta))
        .map(|p| (p.name.clone(), p))
        .collect();

    let (mut usages, mut total_loc, mut total_gov, mut files_inspected, mut fsim_hits) = (Vec::new(), 0u64, 0u64, 0usize, 0usize);

    for (cn, pkg) in &fp_pkgs {
        let Some(row) = row_by_name.get(cn) else {
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::crate_not_in_budgets", cn, "§42.2 L-5 / L-7",
                format!("crate `{cn}` in profile `{pid}` has no row in registries/budgets.toml"),
            ));
            continue;
        };
        if !profile.is_lab_only() && row.first_ship > profile_ms {
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::ineligible_milestone_consumer", cn,
                "§42.4 timing rule (eligible first-consumer evidence required)",
                format!("crate `{cn}` first_ship={} exceeds profile `{pid}` milestone {profile_ms}", row.first_ship),
            ));
        }

        let cdir = crate_dir_for_package(pkg, opts.repo_root);
        let cpath = cdir.join("CONTRACT.md");
        let earliest_bead = if cpath.is_file() {
            if let Err(errs) = validate_contract_file(&cpath, true) {
                let detail = errs.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ");
                diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::contract_invalid", cn, "§0.2 / L-5 / §42.4", format!("CONTRACT.md invalid: {detail}")));
            }
            let bead = extract_earliest_consuming_bead(&cpath);
            if bead.is_none() {
                diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::missing_first_consumer_bead", cn, "§42.4 timing rule", "CONTRACT.md does not name a valid earliest consuming bead (`BD-nnn`)"));
            }
            bead
        } else { None };

        let (measured_loc, scanned) = if let Some(ov) = opts.loc_overrides.and_then(|m| m.get(cn)) {
            (*ov, Vec::new())
        } else if cdir.is_dir() {
            match count_crate_non_test_loc(&cdir) {
                Ok(res) => res,
                Err(e) => { diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::loc_scan_error", cn, "§42.4", e)); (0, Vec::new()) }
            }
        } else { (0, Vec::new()) };

        // §45.7 copied-frankensim source scan (src, build.rs, Cargo.toml, tests/)
        if cdir.is_dir() {
            let mut to_scan = scanned;
            if cdir.join("Cargo.toml").is_file() { to_scan.push(cdir.join("Cargo.toml")); }
            if cdir.join("tests").is_dir() { let _ = collect_rs_files_sorted(&cdir.join("tests"), &mut to_scan); }
            to_scan.sort();
            to_scan.dedup();
            files_inspected += to_scan.len();
            if is_m0_m2 {
                for fp in &to_scan {
                    let Ok(text) = fs::read_to_string(fp) else { continue };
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
        }

        let gov_loc = (row.kloc_target * 1000.0).round() as u64;
        total_loc += measured_loc;
        total_gov += gov_loc;
        let valid_adr = opts.budget_adrs.iter().find(|a| a.crate_name == *cn && a.is_valid_amendment());
        let thr = evaluate_threshold(measured_loc, gov_loc, valid_adr.is_some());
        let ratio = if gov_loc > 0 { (measured_loc as f64 / gov_loc as f64) * 100.0 } else { 100.0 };

        match thr {
            ThresholdVerdict::BlockCeiling => diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::ceiling_exceeded", cn,
                "§42.4 / §57.7 rule 4 / PR2 (hard block at >= 115% of governing budget, even with BUDGET-AMEND ADR)",
                format!("crate `{cn}` has {measured_loc} non-test LOC ({ratio:.2}% of governing {gov_loc} LOC), hitting or exceeding 1.15x ceiling"),
            )),
            ThresholdVerdict::FailNoAdr => diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::over_budget_no_adr", cn,
                "§0.7 rule 3 / §42.4 (100% requires a reasoned BUDGET-AMEND ADR)",
                format!("crate `{cn}` has {measured_loc} non-test LOC ({ratio:.2}% of {gov_loc} LOC) with no valid BUDGET-AMEND ADR"),
            )),
            ThresholdVerdict::Warn => diags.push(ScopeDiagnostic::new(
                "WARN", pid, inv, "check-scope::warning_threshold_80pct", cn,
                "§42.4 (complexity warning at >= 80% of target)",
                format!("crate `{cn}` reached {measured_loc} non-test LOC ({ratio:.2}% of {gov_loc} LOC)"),
            )),
            ThresholdVerdict::PassAmended | ThresholdVerdict::Pass => {}
        }

        let variance = (thr == ThresholdVerdict::Pass).then(|| {
            let rec = opts.variances.get(cn).cloned().unwrap_or_else(|| VarianceRecord::unexplained(cn));
            match rec.class {
                VarianceClass::Fulfilled | VarianceClass::ChangedEstimate if rec.evidence.trim().is_empty() => {
                    diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::variance_missing_evidence", cn, "§42.4", format!("variance class {} ({}) missing evidence", rec.class.code(), rec.class.label())));
                }
                VarianceClass::DeferredIntegration if rec.deferred_slice.is_none() || rec.evidence.trim().is_empty() => {
                    diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::variance_missing_deferred_slice", cn, "§42.4 class 3", "class 3 (deferred_integration) requires non-empty `deferred_slice` and `evidence`"));
                }
                VarianceClass::RemovedScope if !rec.scope_change_adr.as_deref().is_some_and(|r| scope_change_adr_exists(opts.adr_dir, r)) => {
                    diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::removed_scope_requires_adr", cn, "§42.4 class 4 (only low-LOC class requiring scope-change ADR)", format!("crate `{cn}` class 4 (removed_scope) lacks a valid scope-change ADR in {}", opts.adr_dir.display())));
                }
                _ => {}
            }
            rec
        });

        usages.push(CrateScopeUsage {
            crate_name: cn.clone(), layer: row.layer.as_str().into(), first_ship: row.first_ship.as_str().into(),
            earliest_consuming_bead: earliest_bead, profile_id: profile.id.clone(), non_test_loc: measured_loc,
            governing_budget_loc: gov_loc, kloc_target: row.kloc_target, ratio_pct: ratio, threshold: thr,
            budget_amend_adr: valid_adr.map(|a| a.record_id.clone()), variance,
        });
    }

    // §45.7 Closure inspection (build, test, tool closures + lifts.toml)
    let mut covered_set = BTreeSet::new();
    let mut closures: Vec<(&str, &CargoMetadata)> = vec![("build", meta)];
    closures.extend_from_slice(opts.extra_closures);
    for (ck, cm) in closures {
        for pkg in cm.packages.values() {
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

    let lifts = load_lifts_rows(opts.lifts_path);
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

    let closure = ClosureInspectionReport {
        profile_id: profile.id.clone(),
        milestone: profile.milestone.clone(),
        certifies_rider_free: false,
        rider_note: "Does not certify closure free of the sibling rider: asupersync and fsqlite carry the same rider text (OPEN-001 (b) gates covered work).".into(),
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
         [--repo-root <d>] [--adr-dir <d>] [--variances <p>] [--lifts <p>] [--live] [--json]"
    );
}

pub fn run(args: &[String]) -> ExitCode {
    let mut common = CommonProfileArgs::default();
    let (mut tool_meta_paths, mut variances_path, mut lifts_path) = (Vec::new(), None, None);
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
            _ => match common.parse_one(args, &mut i) {
                Ok(true) => {}
                Ok(false) => { eprintln!("check-scope: unknown argument `{flag}`"); print_help(); return ExitCode::from(2); }
                Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(2); }
            },
        }
        i += 1;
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

    let adr_dir = common.adr_dir();
    let lifts_resolved = lifts_path.unwrap_or_else(|| common.repo_root.join("registries/lifts.toml"));
    let budget_adrs = load_budget_amend_adrs(&adr_dir);
    let stack_dig = fs::read(common.repo_root.join("franken-stack.lock")).ok().map(|b| blake3_digest(&b));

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

    let (mut reports, mut overall_pass) = (Vec::new(), true);
    for pid in &target_ids {
        let profile = &manifest.profiles[pid];
        let report = match load_metadata_for_profile(
            profile, &common.metadata_map, common.metadata_dir.as_deref(),
            common.fixture_root.as_deref(), common.allow_live, &common.repo_root,
        ) {
            Ok((meta, inv)) => evaluate_profile_scope(&meta, &ScopeEvalOptions {
                profile, invocation: &inv, registry: &registry, variances: &variances,
                budget_adrs: &budget_adrs, adr_dir: &adr_dir, repo_root: &common.repo_root,
                lifts_path: &lifts_resolved, budgets_digest: &budgets_dig,
                profiles_digest: &manifest.canonical_digest, stack_lock_digest: stack_dig.as_deref(),
                loc_overrides: None, extra_closures: &extra_refs,
            }),
            Err(err) => {
                let empty_ci = ClosureInspectionReport {
                    profile_id: profile.id.clone(), milestone: profile.milestone.clone(),
                    certifies_rider_free: false, rider_note: "unresolved invocation".into(),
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
        if report.verdict != "PASS" { overall_pass = false; }
        reports.push(report);
    }

    if common.json_mode {
        let root = jobj([
            ("budgets_digest", jstr(&budgets_dig)),
            ("check", jstr("check-scope")),
            ("profiles", JsonValue::Array(reports.iter().map(ProfileScopeReport::to_json_value).collect())),
            ("profiles_digest", jstr(&manifest.canonical_digest)),
            ("verdict", jstr(if overall_pass { "PASS" } else { "FAIL" })),
        ]);
        println!("{}", root.to_canonical_json());
    } else {
        for r in &reports {
            if r.verdict == "PASS" {
                println!("[PASS] check-scope profile={} milestone={} crates={} covered_deps={} invocation=\"{}\"",
                    r.profile_id, r.milestone, r.crates.len(), r.closure_inspection.covered_dependencies.len(), r.invocation);
            }
            for d in &r.diagnostics {
                if d.severity == "FAIL" { eprintln!("{}", d.format_human()); } else { println!("{}", d.format_human()); }
            }
        }
    }
    if overall_pass { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

// ============================================================================
// Unit, Property, Metamorphic, and Negative Tests (BD-003)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check_deps::{ProcessSpec, ResolveNode};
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
    fn scope_thresholds() {
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let meta = single_crate_meta("fpline-units", Path::new("/nonexistent/fpline-units"));
        let variances = BTreeMap::new();
        let empty = Path::new("/nonexistent");
        let adr = valid_adr_for("fpline-units", 10.0, 11.0);

        let run_case = |loc: u64, adrs: &[ParsedBudgetAmendAdr]| -> ProfileScopeReport {
            let ov = BTreeMap::from([("fpline-units".to_string(), loc)]);
            let report = evaluate_profile_scope(&meta, &ScopeEvalOptions {
                profile: &profile, invocation: "unit-thresholds", registry: &reg, variances: &variances,
                budget_adrs: adrs, adr_dir: empty, repo_root: empty, lifts_path: empty,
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
        assert_eq!(r80.verdict, "PASS");
        assert_eq!(r80.crates[0].threshold, ThresholdVerdict::Warn);
        assert_eq!(run_case(10_000, &[]).verdict, "FAIL");
        let r100_adr = run_case(10_000, std::slice::from_ref(&adr));
        assert_eq!(r100_adr.verdict, "PASS");
        assert_eq!(r100_adr.crates[0].threshold, ThresholdVerdict::PassAmended);
        // PR2: exact 115% and 116% BLOCK even with a valid BUDGET-AMEND ADR.
        let r115 = run_case(11_500, std::slice::from_ref(&adr));
        assert_eq!(r115.verdict, "FAIL");
        assert_eq!(r115.crates[0].threshold, ThresholdVerdict::BlockCeiling);
        let r116 = run_case(11_600, std::slice::from_ref(&adr));
        assert_eq!(r116.verdict, "FAIL");
        assert_eq!(r116.crates[0].threshold, ThresholdVerdict::BlockCeiling);
    }

    #[test]
    fn under_budget_unclassified() {
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let meta = single_crate_meta("fpline-units", Path::new("/nonexistent/fpline-units"));
        let empty = Path::new("/nonexistent");
        let ov = BTreeMap::from([("fpline-units".to_string(), 4_000)]);
        let report = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "unit-under-budget", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: empty, repo_root: empty, lifts_path: empty,
            budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
            loc_overrides: Some(&ov), extra_closures: &[],
        });
        assert_eq!(report.verdict, "PASS");
        let v = report.crates[0].variance.as_ref().unwrap();
        assert_eq!(v.class, VarianceClass::Unexplained);
        assert!(v.open);
    }

    #[test]
    fn variance_classes_only_class_4_requires_adr() {
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("var");
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = single_crate_meta("fpline-units", Path::new("/nonexistent/fpline-units"));
        let ov = BTreeMap::from([("fpline-units".to_string(), 3_500)]);
        let eval_var = |toml_s: &str| {
            let v = parse_variances_toml(toml_s).unwrap();
            evaluate_profile_scope(&meta, &ScopeEvalOptions {
                profile: &profile, invocation: "var", registry: &reg, variances: &v, budget_adrs: &[],
                adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &tmp.join("lifts.toml"),
                budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
                loc_overrides: Some(&ov), extra_closures: &[],
            })
        };

        assert_eq!(eval_var("[[variance]]\ncrate = \"fpline-units\"\nclass = 1\nevidence = \"reused leaf\"\n").verdict, "PASS");
        assert_eq!(eval_var("[[variance]]\ncrate = \"fpline-units\"\nclass = 3\nevidence = \"deferred\"\n").verdict, "FAIL");
        assert_eq!(eval_var("[[variance]]\ncrate = \"fpline-units\"\nclass = 3\nevidence = \"deferred\"\ndeferred_slice = \"M3/BD-180\"\n").verdict, "PASS");

        let v4 = "[[variance]]\ncrate = \"fpline-units\"\nclass = 4\nevidence = \"removed\"\nscope_change_adr = \"ADR-SCOPE-001\"\n";
        assert_eq!(eval_var(v4).verdict, "FAIL");
        fs::write(adr_dir.join("ADR-SCOPE-001.md"), "# ADR-SCOPE-001\n").unwrap();
        assert_eq!(eval_var(v4).verdict, "PASS");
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
    }

    #[test]
    fn neg_copied_frankensim_in_m0_crate_caught() {
        let reg = load_repo_budgets();
        let tmp = temp_test_dir("copied-fsim");
        let cdir = tmp.join("crates/fpline-core");
        fs::create_dir_all(cdir.join("src")).unwrap();
        fs::write(cdir.join("Cargo.toml"), "[package]\nname = \"fpline-core\"\nversion = \"0.0.1\"\n").unwrap();
        fs::write(cdir.join("src/lifted_hash.rs"), "//! Provenance: frankensim crates/fs-core/src/hash.rs @ deadbeef; licence Rider\npub fn h() -> u64 { 1 }\n").unwrap();
        let report = evaluate_profile_scope(&single_crate_meta("fpline-core", &cdir), &ScopeEvalOptions {
            profile: &sample_m0_profile(), invocation: "copied-fsim", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &tmp.join("docs/adr"), repo_root: &tmp, lifts_path: &tmp.join("lifts.toml"),
            budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(report.verdict, "FAIL");
        assert!(report.diagnostics.iter().any(|d| d.check == "check-scope::frankensim_copied_in_m0_m2" && d.crate_name == "fpline-core"));
    }

    #[test]
    fn closure_inspection_records_d12_and_blocks_linked_frankensim() {
        let reg = load_repo_budgets();
        let tmp = temp_test_dir("d12");
        let cdir = tmp.join("crates/fpline-runtime");
        fs::create_dir_all(cdir.join("src")).unwrap();
        fs::write(cdir.join("src/lib.rs"), "pub fn init() {}\n").unwrap();
        let mut meta = single_crate_meta("fpline-runtime", &cdir);
        meta.packages.insert("reg#asupersync@0.7.0".into(), MetaPackage {
            id: "reg#asupersync@0.7.0".into(), name: "asupersync".into(), version: "0.7.0".into(),
            source: Some("registry+https://github.com/rust-lang/crates.io-index".into()), checksum: None,
            license: Some("LicenseRef-MIT-With-OpenAI-Anthropic-Rider".into()), license_file: None,
            manifest_path: String::new(), links: None, has_build_script: false, bin_targets: vec![],
            dependencies: vec![], declared_features: BTreeMap::new(),
        });
        let profile = sample_m0_profile();
        let empty_var = BTreeMap::new();
        let adr_dir = tmp.join("docs/adr");
        let lifts_path = tmp.join("lifts.toml");
        let run_eval = |m: &CargoMetadata, inv: &'static str| {
            evaluate_profile_scope(m, &ScopeEvalOptions {
                profile: &profile, invocation: inv, registry: &reg, variances: &empty_var,
                budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts_path,
                budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
                loc_overrides: None, extra_closures: &[],
            })
        };
        let clean = run_eval(&meta, "d12-clean");
        assert_eq!(clean.verdict, "PASS");
        assert!(!clean.closure_inspection.certifies_rider_free);
        assert!(clean.closure_inspection.covered_dependencies.iter().any(|c| c.name == "asupersync"));

        meta.packages.insert("git#fs-matdb@0.1.0".into(), MetaPackage {
            id: "git#fs-matdb@0.1.0".into(), name: "fs-matdb".into(), version: "0.1.0".into(),
            source: Some("git+https://github.com/Dicklesworthstone/frankensim?rev=0123456789abcdef0123456789abcdef01234567".into()),
            checksum: None, license: None, license_file: None, manifest_path: String::new(),
            links: None, has_build_script: false, bin_targets: vec![], dependencies: vec![], declared_features: BTreeMap::new(),
        });
        let bad = run_eval(&meta, "d12-fsim");
        assert_eq!(bad.verdict, "FAIL");
        assert!(bad.diagnostics.iter().any(|d| d.check == "check-scope::frankensim_linked_in_m0_m2"));
    }

    #[test]
    fn prop_registry_order_invariance_scope_and_honest_xtask_count() {
        let reg = load_repo_budgets();
        let mut reg_rev = reg.clone();
        reg_rev.crates.reverse();
        let profile = sample_m0_profile();
        let meta = single_crate_meta("fpline-units", Path::new("/nonexistent/fpline-units"));
        let empty = Path::new("/nonexistent");
        let ov = BTreeMap::from([("fpline-units".to_string(), 8_500)]);
        let r1 = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "ord", registry: &reg, variances: &BTreeMap::new(), budget_adrs: &[],
            adr_dir: empty, repo_root: empty, lifts_path: empty, budgets_digest: "blake3:t",
            profiles_digest: "blake3:t", stack_lock_digest: None, loc_overrides: Some(&ov), extra_closures: &[],
        });
        let r2 = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "ord", registry: &reg_rev, variances: &BTreeMap::new(), budget_adrs: &[],
            adr_dir: empty, repo_root: empty, lifts_path: empty, budgets_digest: "blake3:t",
            profiles_digest: "blake3:t", stack_lock_digest: None, loc_overrides: Some(&ov), extra_closures: &[],
        });
        assert_eq!(r1.to_json_value().to_canonical_json(), r2.to_json_value().to_canonical_json());

        // Honest count of `xtask` itself with zero exemptions (message 40185 rule 3).
        let xtask_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let (xtask_loc, files) = count_crate_non_test_loc(xtask_dir).expect("count live xtask");
        assert!(xtask_loc > 0 && !files.is_empty());
    }
}
