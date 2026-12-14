#![forbid(unsafe_code)]

//! `xtask check-layers` — BD-003 GATE-SCOPE-01 layer, acyclicity, §42.3 boundary-contract
//! allow/deny, GATE-CORE-14 closure exclusion, L-5 contract/budget, L-7 map membership,
//! and per-`BuildProfile` resolved feature/milestone verification.
//!
//! Std-only; reuses `crate::check_budgets` (BD-002) and `crate::check_deps` (BD-004).
//! Emits CI diagnostics only (exit 0 pass, 1 fail, 2 CLI usage; never `FPLINE-REF-*`).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::check_budgets::{
    BudgetRegistry, BudgetRow, CrateStatus, Layer, Milestone, checked_governing_loc, load_budgets_from_path,
    validate_contract_file,
};
use crate::check_deps::{
    BuildProfile, BuildProfilesManifest, CargoMetadata, MetaPackage,
    parse_build_profiles_toml, parse_cargo_metadata_json,
};
use crate::check_security::{CARGO_METADATA_ONLINE_TIMEOUT, ProcessIo, timed_output};
use crate::json::Json as JsonValue;
use crate::profile_activation::{LockedWorkspaceMetadata, load_locked_workspace_metadata, profile_activation};

const K_LEAF_ADAPTERS: &[(&str, &[&str])] = &[
    ("fpline-materials", &["fs-matdb"]),
    ("fpline-thermo", &["fs-thermochem"]),
    ("fpline-evidence", &["fs-evidence", "fs-eproc", "fs-voi", "fs-robust"]),
    ("fpline-numerics", &["fs-sparse", "fs-surrogate", "fs-ladder", "fsci"]),
];

const ALLOWED_V_TO_V_EDGES: &[(&str, &str)] = &[
    ("fpline-filing", "fpline-harvest"),
    ("fpline-filing", "fpline-xbrl"),
];

const GATE_CORE_14_AUTHZ_DENY_ROOTS: &[&str] = &[
    "fpline-hydro",
    "fpline-prover",
    "fpline-gym-world",
    "fpline-gym-shadow",
];

// ============================================================================
// Shared tiny JSON & CLI helpers (reused by check_scope)
// ============================================================================

pub(crate) fn jstr(s: impl Into<String>) -> JsonValue { JsonValue::Str(s.into()) }
pub(crate) fn jnum(n: impl ToString) -> JsonValue { JsonValue::Number(n.to_string()) }
pub(crate) fn jopt(s: &Option<String>) -> JsonValue {
    s.as_ref().map_or(JsonValue::Null, |v| JsonValue::Str(v.clone()))
}
pub(crate) fn jobj<const N: usize>(entries: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub(crate) struct CommonProfileArgs {
    pub budgets_path: PathBuf,
    pub profiles_path: PathBuf,
    pub selected_profiles: Vec<String>,
    pub metadata_map: BTreeMap<String, PathBuf>,
    pub metadata_dir: Option<PathBuf>,
    pub fixture_root: Option<PathBuf>,
    pub repo_root: PathBuf,
    pub adr_dir: Option<PathBuf>,
    pub allow_live: bool,
    pub json_mode: bool,
}

impl Default for CommonProfileArgs {
    fn default() -> Self {
        Self {
            budgets_path: PathBuf::from("registries/budgets.toml"),
            profiles_path: PathBuf::from("registries/build_profiles.toml"),
            selected_profiles: Vec::new(),
            metadata_map: BTreeMap::new(),
            metadata_dir: None,
            fixture_root: None,
            repo_root: PathBuf::from("."),
            adr_dir: None,
            allow_live: false,
            json_mode: false,
        }
    }
}

impl CommonProfileArgs {
    pub(crate) fn adr_dir(&self) -> PathBuf {
        self.adr_dir.clone().unwrap_or_else(|| self.repo_root.join("docs/adr"))
    }

    pub(crate) fn checked_adr_dir(&self) -> Result<PathBuf, String> {
        let path = self.adr_dir();
        if self.adr_dir.is_some() {
            Ok(path)
        } else {
            crate::rust_scan::resolve_contained_path(&self.repo_root, &path)
        }
    }

    /// Consumes a shared flag at `args[*i]`, advancing `*i` past consumed arguments.
    /// Returns `Ok(true)` if handled, `Ok(false)` if unknown, `Err(msg)` if missing value.
    pub(crate) fn parse_one(&mut self, args: &[String], i: &mut usize) -> Result<bool, String> {
        let flag = args[*i].as_str();
        let next_val = |idx: &mut usize| -> Result<&str, String> {
            *idx += 1;
            args.get(*idx)
                .map(String::as_str)
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag {
            "--budgets" => self.budgets_path = PathBuf::from(next_val(i)?),
            "--profiles" => self.profiles_path = PathBuf::from(next_val(i)?),
            "--profile" => self.selected_profiles.push(next_val(i)?.to_string()),
            "--metadata" => {
                let raw = next_val(i)?;
                let (k, p) = raw.split_once('=').unwrap_or(("*", raw));
                self.metadata_map.insert(k.to_string(), PathBuf::from(p));
            }
            "--metadata-dir" => self.metadata_dir = Some(PathBuf::from(next_val(i)?)),
            "--fixture-root" => self.fixture_root = Some(PathBuf::from(next_val(i)?)),
            "--repo-root" => self.repo_root = PathBuf::from(next_val(i)?),
            "--adr-dir" => self.adr_dir = Some(PathBuf::from(next_val(i)?)),
            "--live" => self.allow_live = true,
            "--json" => self.json_mode = true,
            _ => return Ok(false),
        }
        if self.allow_live && (!self.metadata_map.is_empty() || self.metadata_dir.is_some()) {
            return Err("--live is mutually exclusive with --metadata and --metadata-dir".into());
        }
        Ok(true)
    }

    pub(crate) fn resolve_target_profiles(&self, manifest: &BuildProfilesManifest) -> Result<Vec<String>, String> {
        if self.selected_profiles.is_empty() {
            return Ok(manifest.profiles.keys().cloned().collect());
        }
        for pid in &self.selected_profiles {
            if !manifest.profiles.contains_key(pid) {
                return Err(format!("unknown BuildProfile `{pid}` in {}", self.profiles_path.display()));
            }
        }
        Ok(self.selected_profiles.clone())
    }
}

// ============================================================================
// Public layer-map helpers (consumed by check_scope and downstream BD-007)
// ============================================================================

pub fn crate_layer_map(registry: &BudgetRegistry) -> BTreeMap<String, Layer> {
    registry.crates.iter().map(|r| (r.crate_name.clone(), r.layer)).collect()
}

#[allow(dead_code)]
pub fn crates_in_layers(registry: &BudgetRegistry, layers: &[Layer]) -> Vec<String> {
    let mut out: Vec<String> = registry
        .crates
        .iter()
        .filter(|r| layers.contains(&r.layer))
        .map(|r| r.crate_name.clone())
        .collect();
    out.sort();
    out.dedup();
    out
}

#[allow(dead_code)]
pub fn load_layer_map_from_path(budgets_path: &Path) -> Result<BTreeMap<String, Layer>, String> {
    let reg = load_budgets_from_path(budgets_path, None).map_err(|errs| {
        errs.into_iter().map(|e| format!("{}: {}", e.context, e.message)).collect::<Vec<_>>().join("; ")
    })?;
    Ok(crate_layer_map(&reg))
}

// ============================================================================
// Diagnostic & Report types
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LayerDiagnostic {
    pub profile: String,
    pub invocation: String,
    pub rule: String,
    pub check: String,
    pub from_crate: String,
    pub from_layer: String,
    pub to_crate: Option<String>,
    pub to_layer: Option<String>,
    pub activating_feature: Option<String>,
    pub clause: String,
    pub message: String,
}

impl LayerDiagnostic {
    #[allow(clippy::too_many_arguments)]
    fn new(
        profile: &str,
        invocation: &str,
        rule: &str,
        check: &str,
        from_crate: impl Into<String>,
        from_layer: impl Into<String>,
        to: Option<(&str, &str)>,
        activating_feature: Option<String>,
        clause: &str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            profile: profile.to_string(),
            invocation: invocation.to_string(),
            rule: rule.to_string(),
            check: check.to_string(),
            from_crate: from_crate.into(),
            from_layer: from_layer.into(),
            to_crate: to.map(|(c, _)| c.to_string()),
            to_layer: to.map(|(_, l)| l.to_string()),
            activating_feature,
            clause: clause.to_string(),
            message: message.into(),
        }
    }

    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("activating_feature", jopt(&self.activating_feature)),
            ("check", jstr(&self.check)),
            ("clause", jstr(&self.clause)),
            ("from_crate", jstr(&self.from_crate)),
            ("from_layer", jstr(&self.from_layer)),
            ("invocation", jstr(&self.invocation)),
            ("message", jstr(&self.message)),
            ("profile", jstr(&self.profile)),
            ("rule", jstr(&self.rule)),
            ("to_crate", jopt(&self.to_crate)),
            ("to_layer", jopt(&self.to_layer)),
        ])
    }

    pub fn format_human(&self) -> String {
        let edge = match (&self.to_crate, &self.to_layer) {
            (Some(tc), Some(tl)) => format!("{} ({}) -> {} ({})", self.from_crate, self.from_layer, tc, tl),
            (Some(tc), None) => format!("{} ({}) -> {}", self.from_crate, self.from_layer, tc),
            _ => format!("{} ({})", self.from_crate, self.from_layer),
        };
        format!(
            "[FAIL] check={} rule={} profile={} invocation=\"{}\" edge=\"{}\" feature=\"{}\" clause=\"{}\": {}",
            self.check,
            self.rule,
            self.profile,
            self.invocation,
            edge,
            self.activating_feature.as_deref().unwrap_or("none"),
            self.clause,
            self.message
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileLayerReport {
    pub profile_id: String,
    pub milestone: String,
    pub invocation: String,
    pub packages_checked: usize,
    pub edges_checked: usize,
    pub verdict: String,
    pub diagnostics: Vec<LayerDiagnostic>,
}

impl ProfileLayerReport {
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("diagnostics", JsonValue::Array(self.diagnostics.iter().map(LayerDiagnostic::to_json_value).collect())),
            ("edges_checked", jnum(self.edges_checked)),
            ("invocation", jstr(&self.invocation)),
            ("milestone", jstr(&self.milestone)),
            ("packages_checked", jnum(self.packages_checked)),
            ("profile", jstr(&self.profile_id)),
            ("verdict", jstr(&self.verdict)),
        ])
    }
}

// ============================================================================
// ADR scanning helpers (BUDGET-AMEND and fpline-hub row amendments)
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedBudgetAmendAdr {
    pub record_id: String,
    pub status: String,
    pub crate_name: String,
    pub current_kloc: Option<f64>,
    pub proposed_kloc: Option<f64>,
    pub raise_or_split: Option<String>,
    pub reason: Option<String>,
    pub consuming_beads: Vec<String>,
    pub source_path: PathBuf,
}

impl ParsedBudgetAmendAdr {
    pub fn is_valid_amendment(&self) -> bool {
        crate::check_budgets::is_valid_budget_amend_ref(&self.record_id)
            && !self.record_id.contains("NNN")
            && !self.crate_name.is_empty()
            && !self.crate_name.contains('<')
            && matches!(self.raise_or_split.as_deref(), Some("raise") | Some("split"))
            && self.reason.as_deref().is_some_and(|r| !r.trim().is_empty())
            && !self.consuming_beads.is_empty()
            && self.proposed_kloc.and_then(checked_governing_loc).is_some()
            && self.status.eq_ignore_ascii_case("approved")
    }

    pub fn covers_measured_loc(&self, measured_loc: u64, governing_kloc: f64) -> bool {
        if !self.is_valid_amendment() || self.current_kloc != Some(governing_kloc) {
            return false;
        }
        let Some(governing_loc) = checked_governing_loc(governing_kloc) else {
            return false;
        };
        let Some(proposed_loc) = self.proposed_kloc.and_then(checked_governing_loc) else {
            return false;
        };
        if proposed_loc < measured_loc {
            return false;
        }
        if self.raise_or_split.as_deref() == Some("raise") && proposed_loc <= governing_loc {
            return false;
        }
        true
    }
}

pub(crate) fn is_approved_status_value(raw: &str) -> bool {
    let head = raw
        .split("*(")
        .next()
        .unwrap_or(raw)
        .split(';')
        .next()
        .unwrap_or(raw)
        .split('(')
        .next()
        .unwrap_or(raw)
        .trim()
        .trim_matches('`')
        .trim()
        .to_ascii_lowercase();
    if head.is_empty() {
        return false;
    }
    let words: Vec<&str> = head
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return false;
    }
    if words.iter().any(|w| {
        matches!(
            *w,
            "rejected" | "superseded" | "proposed" | "draft" | "candidate" | "pending" | "denied" | "not" | "revoked"
        )
    }) {
        return false;
    }
    matches!(words[0], "approved" | "accepted")
}

pub(crate) fn parse_adr_status(markdown: &str) -> Option<String> {
    for (idx, raw_line) in markdown.lines().enumerate() {
        let line = raw_line.trim();
        if idx > 0 && line.starts_with("## ") {
            break;
        }
        if idx >= 40 {
            break;
        }
        if let Some(status) = extract_adr_status_field(line) {
            return Some(status.to_string());
        }
    }
    None
}

fn extract_adr_status_field(line: &str) -> Option<&str> {
    if let Some((label, value)) = extract_bullet_field(line)
        && label.eq_ignore_ascii_case("status")
    {
        return Some(value);
    }
    let plain = markdown_list_item_body(line).unwrap_or(line).trim();
    let (label, value) = plain.split_once(':')?;
    label.trim().trim_matches('*').eq_ignore_ascii_case("status").then(|| value.trim())
}

pub(crate) fn has_approved_adr_status(markdown: &str) -> bool {
    parse_adr_status(markdown).is_some_and(|s| is_approved_status_value(&s))
}

pub fn parse_budget_amend_adr(markdown: &str, source_path: &Path) -> Option<ParsedBudgetAmendAdr> {
    let (mut record_id, mut status, mut crate_name) = (String::new(), String::new(), String::new());
    let (mut current_kloc, mut proposed_kloc, mut raise_or_split) = (None, None, None);
    let mut consuming_beads = Vec::new();
    let mut seen = BTreeSet::new();
    let mut scalar_indent = None;
    let mut blank_since_field = false;

    for markdown_line in markdown_content_lines(markdown) {
        let line = markdown_line.visible.trim();
        let indent = markdown_line.visible.len() - markdown_line.visible.trim_start().len();
        let heading = line.starts_with("## ") && !markdown_indented_code(&markdown_line.visible);
        if heading && scalar_indent.is_none_or(|field_indent| indent <= field_indent) {
            break;
        }

        for comment in &markdown_line.comments {
            if let Some(label) = budget_metadata_label(comment)
                && !seen.insert(label)
            {
                return None;
            }
        }
        if line.is_empty() {
            blank_since_field |= markdown_line.comments.is_empty();
            continue;
        }
        let label = budget_metadata_label(line);
        let field = extract_bullet_field(line)
            .or_else(|| extract_adr_status_field(line).map(|value| ("status", value)));
        let peer_item = markdown_list_item_body(line).is_some();
        if scalar_indent.is_some_and(|field_indent| {
            indent > field_indent || (!blank_since_field && !peer_item && field.is_none())
        }) {
            return None;
        }
        scalar_indent = None;
        blank_since_field = false;
        if markdown_indented_code(&markdown_line.visible) {
            continue;
        }
        if !markdown_line.comments.is_empty() && (field.is_some() || label.is_some() || peer_item) {
            return None;
        }
        let Some(label) = label else { continue };
        if !seen.insert(label) {
            return None;
        }
        let (_, raw_val) = field?;
        if label != "consuming beads affected" {
            scalar_indent = Some(indent);
        }
        match label {
            "record id" => record_id = budget_field_atom(raw_val)?.to_string(),
            "status" => status = budget_field_atom(raw_val)?.to_string(),
            "crate" => crate_name = budget_field_atom(raw_val)?.to_string(),
            "current kloc" => current_kloc = Some(parse_budget_kloc(raw_val)?),
            "proposed kloc" => proposed_kloc = Some(parse_budget_kloc(raw_val)?),
            "raise-or-split" => raise_or_split = Some(budget_field_atom(raw_val)?.to_ascii_lowercase()),
            "consuming beads affected" => {
                for tok in raw_val.split(|c: char| c == ',' || c.is_whitespace()) {
                    let t = tok.trim_matches(|c: char| matches!(c, '`' | ';' | '.'));
                    if is_bead_id(t) { consuming_beads.push(t.to_string()); }
                }
            }
            _ => {}
        }
    }
    if record_id.is_empty() { return None; }
    consuming_beads.sort();
    consuming_beads.dedup();
    Some(ParsedBudgetAmendAdr {
        record_id,
        status,
        crate_name,
        current_kloc,
        proposed_kloc,
        raise_or_split,
        reason: extract_section_body(markdown, "## Reason"),
        consuming_beads,
        source_path: source_path.to_path_buf(),
    })
}

pub(crate) fn read_adr_markdown(dir: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    let canonical = dir.canonicalize().map_err(|e| format!("failed to resolve ADR directory {}: {e}", dir.display()))?;
    let entries = fs::read_dir(&canonical).map_err(|e| format!("failed to read ADR directory {}: {e}", dir.display()))?;
    let paths = crate::rust_scan::sort_directory_entries(entries.map(|entry| entry.map(|entry| entry.path())))
        .map_err(|e| format!("failed to enumerate ADR directory {}: {e}", dir.display()))?;
    let mut documents = Vec::new();
    for path in paths {
        if path.extension().and_then(|ext| ext.to_str()) != Some("md")
            || path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.eq_ignore_ascii_case("BUDGET-AMEND-template.md"))
        {
            continue;
        }
        if let Some(text) = read_contained_adr(&canonical, &path)? {
            documents.push((path, text));
        }
    }
    Ok(documents)
}

pub(crate) fn read_contained_adr(root: &Path, path: &Path) -> Result<Option<String>, String> {
    let resolved = crate::rust_scan::resolve_contained_path(root, path)?;
    let metadata = fs::metadata(&resolved).map_err(|e| format!("failed to inspect ADR {}: {e}", path.display()))?;
    if metadata.is_dir() { return Ok(None); }
    if !metadata.is_file() { return Err(format!("ADR {} is not a regular file", path.display())); }
    fs::read_to_string(resolved).map(Some).map_err(|e| format!("failed to read ADR {}: {e}", path.display()))
}

pub fn load_budget_amend_adrs(adr_dir: &Path) -> Result<Vec<ParsedBudgetAmendAdr>, String> {
    Ok(parse_budget_amend_documents(&read_adr_markdown(adr_dir)?))
}

fn parse_budget_amend_documents(documents: &[(PathBuf, String)]) -> Vec<ParsedBudgetAmendAdr> {
    documents.iter().filter_map(|(path, text)| parse_budget_amend_adr(text, path)).collect()
}

fn hub_adr_allowed_edges(documents: &[(PathBuf, String)]) -> BTreeSet<String> {
    let mut allowed = BTreeSet::new();
    for (_, text) in documents {
        // REVIEW-falsepass-4 3.5: only approved/accepted ADRs may lift a §42.3 fpline-hub deny.
        if !has_approved_adr_status(text) {
            continue;
        }
        for line in text.lines().map(str::trim) {
            if let Some(rest) = line.strip_prefix("fpline-hub-edge:") {
                let target = rest.trim().trim_matches('`');
                if target.starts_with("fpline-") { allowed.insert(target.to_string()); }
            } else if line.contains("ADR-HUB-EDGE:")
                && let Some(idx) = line.find("fpline-hub -> ")
                && let Some(tok) = line[idx + "fpline-hub -> ".len()..].split_whitespace().next()
            {
                let target = tok.trim_matches(|c: char| matches!(c, '`' | ',' | ';'));
                if target.starts_with("fpline-") { allowed.insert(target.to_string()); }
            }
        }
    }
    allowed
}

pub(crate) fn visible_markdown_lines(text: &str) -> impl Iterator<Item = &str> {
    markdown_content_lines(text).filter_map(|line| line.before_comment.map(str::trim))
}

struct MarkdownContentLine<'a> {
    before_comment: Option<&'a str>,
    visible: Cow<'a, str>,
    comments: Vec<&'a str>,
}

fn markdown_indented_code(line: &str) -> bool {
    line.starts_with("    ") || line.starts_with('\t')
}

fn markdown_content_lines(text: &str) -> impl Iterator<Item = MarkdownContentLine<'_>> {
    let mut comment = false;
    let mut fence: Option<(u8, usize)> = None;
    text.lines().filter_map(move |raw| {
        if let Some((marker, length)) = fence {
            let line = raw.trim_start_matches(' ');
            if raw.len() - line.len() > 3 { return None; }
            let count = line.bytes().take_while(|byte| *byte == marker).count();
            if count >= length && line[count..].trim().is_empty() { fence = None; }
            return None;
        }
        let mut comments = Vec::new();
        let after_open_comment = if comment {
            let Some((hidden, rest)) = raw.split_once("-->") else {
                return Some(MarkdownContentLine {
                    before_comment: None,
                    visible: Cow::Borrowed(""),
                    comments: vec![raw],
                });
            };
            comment = false;
            comments.push(hidden);
            rest
        } else {
            raw
        };
        if markdown_indented_code(after_open_comment) {
            return Some(MarkdownContentLine {
                before_comment: None,
                visible: Cow::Borrowed(after_open_comment),
                comments,
            });
        }
        let line = after_open_comment.trim();
        if let Some(marker @ (b'`' | b'~')) = line.as_bytes().first().copied() {
            let count = line.bytes().take_while(|byte| *byte == marker).count();
            if count >= 3 {
                fence = Some((marker, count));
                return Some(MarkdownContentLine {
                    before_comment: None,
                    visible: Cow::Borrowed(after_open_comment),
                    comments,
                });
            }
        }
        let (before_comment, visible) = if let Some((before, after)) = after_open_comment.split_once("<!--") {
            let mut visible = before.to_owned();
            let mut rest = after;
            loop {
                let Some((hidden, tail)) = rest.split_once("-->") else {
                    comments.push(rest);
                    comment = true;
                    break;
                };
                comments.push(hidden);
                if let Some((before, after)) = tail.split_once("<!--") {
                    visible.push_str(before);
                    rest = after;
                } else {
                    visible.push_str(tail);
                    break;
                }
            }
            (before, Cow::Owned(visible))
        } else {
            (after_open_comment, Cow::Borrowed(after_open_comment))
        };
        Some(MarkdownContentLine { before_comment: Some(before_comment), visible, comments })
    })
}

fn markdown_list_item_body(line: &str) -> Option<&str> {
    let bytes = line.as_bytes();
    let marker_end = match *bytes.first()? {
        b'-' | b'*' | b'+' => 1,
        b'0'..=b'9' => {
            let digits = bytes.iter().take_while(|byte| byte.is_ascii_digit()).count();
            if digits > 9 || !matches!(bytes.get(digits), Some(b'.' | b')')) {
                return None;
            }
            digits + 1
        }
        _ => return None,
    };
    let rest = &line[marker_end..];
    (rest.is_empty() || rest.starts_with([' ', '\t'])).then(|| rest.trim_start())
}

fn budget_metadata_label(line: &str) -> Option<&'static str> {
    let line = line.trim();
    let line = markdown_list_item_body(line).unwrap_or(line);
    let (label, _) = line.split_once(':')?;
    let label = label.trim().trim_matches('*').trim();
    ["record id", "status", "crate", "current kloc", "proposed kloc", "raise-or-split", "consuming beads affected"]
        .into_iter().find(|key| label.eq_ignore_ascii_case(key))
}

pub(crate) fn extract_bullet_field(line: &str) -> Option<(&str, &str)> {
    let rest = markdown_list_item_body(line)?.strip_prefix("**")?;
    let (label, val) = rest.split_once(":**")?;
    Some((label, val.trim()))
}

fn budget_field_atom(value: &str) -> Option<&str> {
    let value = value.trim();
    let atom = if let Some(quoted) = value.strip_prefix('`') {
        quoted.strip_suffix('`')?
    } else {
        value
    };
    (!atom.is_empty() && !atom.contains(|ch: char| ch == '`' || ch.is_whitespace())).then_some(atom)
}

fn parse_budget_kloc(value: &str) -> Option<f64> {
    budget_field_atom(value)?.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

fn extract_section_body(markdown: &str, heading_prefix: &str) -> Option<String> {
    let (mut in_sec, mut lines) = (false, Vec::new());
    for line in markdown.lines().map(str::trim) {
        if line.starts_with("## ") {
            if in_sec { break; }
            in_sec = line.starts_with(heading_prefix);
        } else if in_sec && !line.is_empty() {
            lines.push(line);
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

pub fn is_bead_id(s: &str) -> bool {
    s.strip_prefix("BD-").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
}

// ============================================================================
// §42.3 main_deps allow-list parsing
// ============================================================================

struct ParsedMainDeps {
    direct_crates: BTreeMap<String, Option<Milestone>>,
    allows_domain_ke: bool,
    allows_all_below_h: bool,
    allows_all: bool,
}

fn resolve_short_crate_name(token: &str, known: &BTreeSet<String>) -> Option<String> {
    let c = token.trim().trim_matches(|ch: char| matches!(ch, '`' | ',' | ';' | '.'));
    if c.is_empty() { return None; }
    if known.contains(c) { return Some(c.to_string()); }
    let p = format!("fpline-{c}");
    known.contains(&p).then_some(p)
}

fn parse_row_main_deps(row: &BudgetRow, known: &BTreeSet<String>) -> ParsedMainDeps {
    let mut parsed = ParsedMainDeps {
        direct_crates: BTreeMap::new(),
        allows_domain_ke: false,
        allows_all_below_h: false,
        allows_all: false,
    };
    for entry in &row.main_deps {
        let t = entry.trim();
        if t.starts_with("no ") || t.contains("no `fpline-books`") { continue; }
        if t.contains("domain K/E") { parsed.allows_domain_ke = true; continue; }
        if t.starts_with("all,") || t == "all" { parsed.allows_all = true; continue; }
        if t == "R" || t.contains("V, E and K") { parsed.allows_all_below_h = true; continue; }
        let head = t.split('(').next().unwrap_or(t).trim();
        if let Some((lhs, rhs)) = head.split_once(" from ") {
            if let Some(cn) = resolve_short_crate_name(lhs, known) {
                parsed.direct_crates.insert(cn, rhs.split_whitespace().next().and_then(Milestone::parse));
            }
            continue;
        }
        for tok in head.split(|c: char| matches!(c, ',' | ';') || c.is_whitespace()) {
            if let Some(cn) = resolve_short_crate_name(tok, known) {
                parsed.direct_crates.entry(cn).or_insert(None);
            }
        }
    }
    parsed
}

fn compute_milestone_allow_lists(
    registry: &BudgetRegistry,
    profile_ms: Milestone,
    hub_adr_edges: &BTreeSet<String>,
) -> BTreeMap<String, BTreeSet<String>> {
    let known: BTreeSet<String> = registry.crates.iter().map(|r| r.crate_name.clone()).collect();
    let direct: BTreeMap<String, ParsedMainDeps> = registry
        .crates
        .iter()
        .map(|r| (r.crate_name.clone(), parse_row_main_deps(r, &known)))
        .collect();

    let mut result = BTreeMap::new();
    for row in &registry.crates {
        let mut allowed = BTreeSet::new();
        let spec = &direct[&row.crate_name];
        if row.crate_name == "fpline-hub" {
            allowed.extend(registry.crates.iter().filter(|r| r.layer == Layer::S0).map(|r| r.crate_name.clone()));
            allowed.extend(["fpline-forecast".to_string(), "fpline-formats".to_string()]);
            allowed.extend(hub_adr_edges.iter().cloned());
        } else if spec.allows_all {
            allowed.extend(known.iter().filter(|c| *c != &row.crate_name).cloned());
        } else if spec.allows_all_below_h {
            allowed.extend(
                registry.crates.iter()
                    .filter(|r| matches!(r.layer, Layer::S0 | Layer::R | Layer::K | Layer::E | Layer::V))
                    .map(|r| r.crate_name.clone()),
            );
        } else {
            if spec.allows_domain_ke {
                allowed.extend(
                    registry.crates.iter()
                        .filter(|r| matches!(r.layer, Layer::S0 | Layer::K | Layer::E)
                            && r.crate_name != row.crate_name && r.crate_name != "fpline-envelope")
                        .map(|r| r.crate_name.clone()),
                );
            }
            let mut q = VecDeque::new();
            for (dep, min_ms) in &spec.direct_crates {
                if min_ms.is_none_or(|m| profile_ms >= m) && allowed.insert(dep.clone()) {
                    q.push_back(dep.clone());
                }
            }
            while let Some(curr) = q.pop_front() {
                if let Some(cs) = direct.get(&curr) {
                    for (nd, min_ms) in &cs.direct_crates {
                        if min_ms.is_none_or(|m| profile_ms >= m)
                            && nd != &row.crate_name && allowed.insert(nd.clone())
                        {
                            q.push_back(nd.clone());
                        }
                    }
                }
            }
            if matches!(row.layer, Layer::R | Layer::K | Layer::E | Layer::V | Layer::U) {
                allowed.extend(
                    registry.crates.iter()
                        .filter(|r| r.layer == Layer::S0 && r.crate_name != "fpline-envelope")
                        .map(|r| r.crate_name.clone()),
                );
            }
        }
        result.insert(row.crate_name.clone(), allowed);
    }
    result
}

// ============================================================================
// Core evaluation engine
// ============================================================================

pub struct LayerEvalOptions<'a> {
    pub profile: &'a BuildProfile,
    pub invocation: &'a str,
    pub registry: &'a BudgetRegistry,
    pub repo_root: &'a Path,
    pub adr_dir: &'a Path,
    pub check_contracts_on_disk: bool,
}

pub(crate) fn is_first_party_pkg(pkg: &MetaPackage, meta: &CargoMetadata) -> bool {
    meta.workspace_members.contains(&pkg.id)
        || pkg.source.is_none()
        || pkg.name.starts_with("fpline-")
        || pkg.name == "xtask"
}

fn feature_milestone(feat: &str) -> Option<Milestone> {
    match feat.to_ascii_lowercase().as_str() {
        "m0" | "milestone-m0" | "profile-m0" => Some(Milestone::M0),
        "m1" | "milestone-m1" | "profile-m1" => Some(Milestone::M1),
        "m2" | "milestone-m2" | "profile-m2" => Some(Milestone::M2),
        "m3" | "milestone-m3" | "profile-m3" => Some(Milestone::M3),
        "m4" | "milestone-m4" | "profile-m4" => Some(Milestone::M4),
        "m5" | "milestone-m5" | "profile-m5" => Some(Milestone::M5),
        "m6" | "milestone-m6" | "profile-m6" => Some(Milestone::M6),
        _ => None,
    }
}

fn edge_kind_in_profile(kind: &Option<String>, profile: &BuildProfile) -> bool {
    match kind.as_deref() {
        None | Some("build") => true,
        Some("dev") => profile.allows_edge_class("dev") || profile.is_lab_only(),
        _ => false,
    }
}

pub(crate) fn select_profile_root_ids(meta: &CargoMetadata, profile: &BuildProfile) -> BTreeSet<String> {
    let wanted_pkgs: BTreeSet<&str> = profile.process.values().map(|p| p.package.as_str()).collect();
    let wanted_bins: BTreeSet<&str> = profile.binaries.iter().map(String::as_str).collect();
    let mut roots: BTreeSet<String> = meta
        .packages
        .iter()
        .filter(|(_, p)| wanted_pkgs.contains(p.name.as_str()) || p.bin_targets.iter().any(|b| wanted_bins.contains(b.as_str())))
        .map(|(id, _)| id.clone())
        .collect();
    if roots.is_empty() {
        if let Some(rr) = &meta.resolve_root {
            roots.insert(rr.clone());
        } else if !meta.workspace_members.is_empty() {
            roots.extend(meta.workspace_members.iter().cloned());
        } else {
            roots.extend(meta.packages.iter().filter(|(_, p)| is_first_party_pkg(p, meta)).map(|(id, _)| id.clone()));
        }
    }
    roots
}

pub(crate) fn require_all_profile_roots(meta: &CargoMetadata, profile: &BuildProfile) -> Result<(), String> {
    if profile.process.is_empty() {
        return Err(format!("profile `{}` has no declared processes", profile.id));
    }
    for (process, spec) in &profile.process {
        meta.profile_package_id(&spec.package)
            .map_err(|error| format!("profile `{}` process `{process}`: {error}", profile.id))?;
    }
    Ok(())
}

pub(crate) fn reachable_resolved_ids(meta: &CargoMetadata, roots: &BTreeSet<String>, profile: &BuildProfile) -> BTreeSet<String> {
    let mut visited = BTreeSet::new();
    let mut q: VecDeque<String> = roots.iter().cloned().collect();
    while let Some(curr) = q.pop_front() {
        if !visited.insert(curr.clone()) { continue; }
        if let Some(node) = meta.resolve_nodes.get(&curr) {
            let next: BTreeSet<&str> = node.deps.iter()
                .filter(|e| e.kinds.iter().any(|k| edge_kind_in_profile(k, profile)))
                .map(|e| e.pkg_id.as_str())
                .collect();
            for nxt in next {
                if !visited.contains(nxt) { q.push_back(nxt.to_string()); }
            }
        }
    }
    visited
}

fn infer_activating_feature(from_pkg: &MetaPackage, to_crate: &str, resolved_features: &[String]) -> String {
    let mut matches: Vec<String> = resolved_features
        .iter()
        .filter(|feat| {
            from_pkg.declared_features.get(*feat).is_some_and(|targets| {
                targets.iter().any(|t| {
                    t.strip_prefix("dep:").unwrap_or(t).split('/').next().unwrap_or(t).trim_end_matches('?') == to_crate
                })
            })
        })
        .map(|feat| format!("{}/{feat}", from_pkg.name))
        .collect();
    if !matches.is_empty() {
        matches.sort();
        matches.dedup();
        return matches.join(", ");
    }
    if from_pkg.dependencies.iter().any(|d| d.name == to_crate && d.optional) {
        return if resolved_features.is_empty() {
            format!("optional-dep:{to_crate}")
        } else {
            format!("{}/[{}]", from_pkg.name, resolved_features.join(","))
        };
    }
    "declared(non-optional)".to_string()
}

fn compute_authorized_features(meta: &CargoMetadata, profile: &BuildProfile) -> BTreeMap<String, BTreeSet<String>> {
    let pkg_by_name: BTreeMap<&str, &MetaPackage> = meta.packages.values()
        .filter(|p| is_first_party_pkg(p, meta))
        .map(|p| (p.name.as_str(), p))
        .collect();
    let mut auth: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut q = VecDeque::new();
    for (pn, feats) in &profile.features {
        for f in feats {
            if auth.entry(pn.clone()).or_default().insert(f.clone()) {
                q.push_back((pn.clone(), f.clone()));
            }
        }
    }
    while let Some((pn, feat)) = q.pop_front() {
        let Some(targets) = pkg_by_name.get(pn.as_str()).and_then(|p| p.declared_features.get(&feat)) else { continue };
        for t in targets {
            if t.starts_with("dep:") { continue; }
            let (tp, tf) = match t.split_once('/') {
                Some((lhs, rhs)) => (lhs.trim_end_matches('?').to_string(), rhs.to_string()),
                None => (pn.clone(), t.clone()),
            };
            if auth.entry(tp.clone()).or_default().insert(tf.clone()) {
                q.push_back((tp, tf));
            }
        }
    }
    auth
}

fn find_canonical_cycles(adj: &BTreeMap<String, BTreeSet<String>>) -> Vec<Vec<String>> {
    let mut found: BTreeSet<Vec<String>> = BTreeSet::new();
    for start in adj.keys() {
        let mut init = BTreeSet::new();
        init.insert(start.clone());
        let mut stack = vec![(start.clone(), vec![start.clone()], init)];
        while let Some((curr, path, vis)) = stack.pop() {
            for nxt in adj.get(&curr).into_iter().flatten() {
                if nxt == start {
                    found.insert(path.clone());
                } else if nxt > start && !vis.contains(nxt) {
                    let mut np = path.clone();
                    np.push(nxt.clone());
                    let mut nv = vis.clone();
                    nv.insert(nxt.clone());
                    stack.push((nxt.clone(), np, nv));
                }
            }
        }
    }
    found.into_iter().collect()
}

fn shortest_path(adj: &BTreeMap<String, BTreeSet<String>>, start: &str, goal: &str) -> Option<Vec<String>> {
    let (mut q, mut parent, mut vis) = (
        VecDeque::new(),
        BTreeMap::<String, String>::new(),
        BTreeSet::new(),
    );
    vis.insert(start.to_string());
    q.push_back(start.to_string());
    while let Some(curr) = q.pop_front() {
        for nxt in adj.get(&curr).into_iter().flatten() {
            if nxt == goal {
                let mut path = vec![goal.to_string(), curr.clone()];
                let mut cur = curr;
                while let Some(p) = parent.get(&cur) {
                    path.push(p.clone());
                    cur = p.clone();
                }
                path.reverse();
                return Some(path);
            }
            if vis.insert(nxt.clone()) {
                parent.insert(nxt.clone(), curr.clone());
                q.push_back(nxt.clone());
            }
        }
    }
    None
}

/// GATE-COUP-01 applies to normal and build paths even in a CI invocation
/// that also enables dev edges. Check resolved package identities, since
/// Cargo's dependency name may be an alias.
fn check_coupon_boundary(
    meta: &CargoMetadata,
    profile: &BuildProfile,
    invocation: &str,
    layers: &BTreeMap<String, Layer>,
    diagnostics: &mut Vec<LayerDiagnostic>,
) {
    let forbidden = |name: &str| {
        let name = name.to_ascii_lowercase().replace('_', "-");
        name.starts_with("fpline-coupon") || name.starts_with("fpline-lab")
            || (name.starts_with("fpline-") && (name.contains("oracle") || name.contains("fixture")))
    };
    // The gate evaluator and xtask are also consumed independently of the
    // daemon/CLI process pair. Inspect them when present in this invocation.
    let roots = meta.packages.iter().filter_map(|(id, p)| {
        let process_root = !profile.is_lab_only()
            && (profile.process.values().any(|spec| spec.package == p.name)
                || p.bin_targets.iter().any(|b| profile.binaries.contains(b)));
        let gate_root = matches!(p.name.as_str(),
            "fpline-service" | "fpline-cli" | "fpline-registry" | "xtask");
        (gate_root || process_root).then(|| id.clone())
    }).collect();
    let mut production = profile.clone();
    production.edge_classes_allowed = vec!["normal".into(), "build".into()];
    for id in reachable_resolved_ids(meta, &roots, &production) {
        let Some(pkg) = meta.packages.get(&id) else { continue };
        let mut leaks = BTreeSet::new();
        for edge in meta.resolve_nodes.get(&id).into_iter().flat_map(|n| &n.deps) {
            if !edge.kinds.iter().any(|k| edge_kind_in_profile(k, &production)) { continue; }
            let name = meta.packages.get(&edge.pkg_id).map_or(&edge.name, |p| &p.name);
            if forbidden(name) { leaks.insert(name.as_str()); }
        }
        for dep in &pkg.dependencies {
            if !dep.optional && edge_kind_in_profile(&dep.kind, &production) && forbidden(&dep.name) {
                leaks.insert(&dep.name);
            }
        }
        for target in leaks {
            diagnostics.push(LayerDiagnostic::new(
                &profile.id, invocation, "GATE-COUP-01", "check-layers::oracle_in_product_closure",
                &pkg.name, layers.get(&pkg.name).map_or("external", |l| l.as_str()),
                Some((target, "T")), None, "§52.3 / INV-COUP-01",
                format!("production dependency from `{}` to `{target}` links test or oracle code", pkg.name),
            ));
        }
    }
}

pub fn evaluate_profile_layers(meta: &CargoMetadata, opts: &LayerEvalOptions<'_>) -> ProfileLayerReport {
    let mut diags: Vec<LayerDiagnostic> = Vec::new();
    let profile = opts.profile;
    let pid = profile.id.as_str();
    let inv = opts.invocation;
    let profile_ms = Milestone::parse(&profile.milestone).unwrap_or(Milestone::M0);

    let row_by_name: BTreeMap<String, &BudgetRow> = opts.registry.crates.iter().map(|r| (r.crate_name.clone(), r)).collect();
    let layer_by_name = crate_layer_map(opts.registry);
    check_coupon_boundary(meta, profile, inv, &layer_by_name, &mut diags);
    let adr_documents = match read_adr_markdown(opts.adr_dir) {
        Ok(documents) => documents,
        Err(error) => {
            diags.push(LayerDiagnostic::new(
                pid, inv, "PR2", "check-layers::adr_scan_failed", pid, "profile", None, None,
                "§0.7 / §42.4 (ADR evidence must be readable)", error,
            ));
            Vec::new()
        }
    };
    let budget_adrs = parse_budget_amend_documents(&adr_documents);
    let hub_adr_edges = hub_adr_allowed_edges(&adr_documents);
    let allow_lists = compute_milestone_allow_lists(opts.registry, profile_ms, &hub_adr_edges);

    let roots = select_profile_root_ids(meta, profile);
    let reachable = reachable_resolved_ids(meta, &roots, profile);
    let id_to_pkg: BTreeMap<&str, &MetaPackage> = meta.packages.iter().map(|(id, p)| (id.as_str(), p)).collect();
    let fp_in_closure: BTreeMap<String, &MetaPackage> = reachable
        .iter()
        .filter_map(|id| meta.packages.get(id))
        .filter(|p| is_first_party_pkg(p, meta))
        .map(|p| (p.name.clone(), p))
        .collect();

    if meta.resolve_nodes.is_empty() {
        diags.push(LayerDiagnostic::new(
            pid, inv, "L-1", "check-layers::missing_resolved_invocation", pid, "profile", None, None,
            "§40.2 / §42.2 L-1 (resolved BuildProfile invocation required)",
            "cargo metadata contains no resolved graph; declared-only inspection cannot pass GATE-SCOPE-01",
        ));
    }

    // 1. L-5 (budgets row & ten-section CONTRACT.md) and L-7 (crate in §42.3 map)
    let mut checked_l5: BTreeSet<String> = BTreeSet::new();
    for pkg in fp_in_closure.values() {
        checked_l5.insert(pkg.name.clone());
        match row_by_name.get(&pkg.name) {
            None => {
                diags.push(LayerDiagnostic::new(
                    pid, inv, "L-5", "check-layers::l5_budget_missing", &pkg.name, "unmapped", None, None,
                    "§42.2 L-5 (every crate has a budgets.toml row)",
                    format!("active crate `{}` has no row in registries/budgets.toml", pkg.name),
                ));
                if !budget_adrs.iter().any(|a| a.crate_name == pkg.name && a.is_valid_amendment()) {
                    diags.push(LayerDiagnostic::new(
                        pid, inv, "L-7", "check-layers::l7_crate_not_in_map", &pkg.name, "unmapped", None, None,
                        "§42.2 L-7 (crate outside §42.3 map requires BUDGET-AMEND ADR before first commit)",
                        format!("crate `{}` is not in registries/budgets.toml and has no valid BUDGET-AMEND ADR", pkg.name),
                    ));
                }
            }
            Some(row) if opts.check_contracts_on_disk => {
                let cpath = if !pkg.manifest_path.is_empty() {
                    Path::new(&pkg.manifest_path).parent().map(|d| d.join("CONTRACT.md")).unwrap_or_else(|| default_contract_path(opts.repo_root, &pkg.name))
                } else {
                    row.contract.as_ref().map(|r| opts.repo_root.join(r)).unwrap_or_else(|| default_contract_path(opts.repo_root, &pkg.name))
                };
                check_contract_file_l5(opts.repo_root, &pkg.name, row.layer, &cpath, pid, inv, &mut diags);
            }
            Some(_) => {}
        }
    }
    if opts.check_contracts_on_disk {
        for row in &opts.registry.crates {
            if row.status == CrateStatus::Active && !checked_l5.contains(&row.crate_name) {
                let cpath = row.contract.as_ref().map(|r| opts.repo_root.join(r))
                    .unwrap_or_else(|| default_contract_path(opts.repo_root, &row.crate_name));
                check_contract_file_l5(opts.repo_root, &row.crate_name, row.layer, &cpath, pid, inv, &mut diags);
            }
        }
    }

    // 2. Milestone & Feature isolation (later-milestone crates/features, role-scorer, cross-package unification)
    let auth_feats = compute_authorized_features(meta, profile);
    let is_scorer = profile.binaries.iter().any(|b| b == "fpline-scored")
        || profile.process.values().any(|p| p.role == "scorer");

    for (pkg_name, pkg) in &fp_in_closure {
        let fl = layer_by_name.get(pkg_name).map_or("unmapped", |l| l.as_str());
        if let Some(row) = row_by_name.get(pkg_name) {
            if !profile.is_lab_only() && row.first_ship > profile_ms {
                let f = meta.resolve_nodes.get(&pkg.id).filter(|n| !n.features.is_empty()).map(|n| n.features.join(","));
                diags.push(LayerDiagnostic::new(
                    pid, inv, "profile-milestone", "check-layers::later_milestone_crate_in_profile",
                    pkg_name, fl, None, f,
                    "§42.2 / §42.4 timing rule (early profile builds without later-milestone crates)",
                    format!("crate `{pkg_name}` (first_ship={}) entered {profile_ms} profile `{pid}`", row.first_ship),
                ));
            }
            if row.layer == Layer::T && !profile.is_lab_only() && !profile.allows_edge_class("dev") {
                diags.push(LayerDiagnostic::new(
                    pid, inv, "L-1", "check-layers::dev_tool_in_product_closure", pkg_name, "T", None, None,
                    "§42.2 L-1 (Layer T is dev-only and must not enter product closures)",
                    format!("dev-only Layer T crate `{pkg_name}` appeared in production profile `{pid}`"),
                ));
            }
        }
        if let Some(node) = meta.resolve_nodes.get(&pkg.id) {
            for feat in &node.features {
                if let Some(f_ms) = feature_milestone(feat) && f_ms > profile_ms {
                    diags.push(LayerDiagnostic::new(
                        pid, inv, "profile-feature", "check-layers::later_milestone_feature",
                        pkg_name, fl, None, Some(format!("{pkg_name}/{feat}")),
                        "§42.2 / §42.4 (later-milestone feature forbidden in earlier profile)",
                        format!("later-milestone feature `{feat}` ({f_ms}) resolved on `{pkg_name}` in {profile_ms} profile `{pid}`"),
                    ));
                }
                if feat == "role-scorer" && !is_scorer {
                    diags.push(LayerDiagnostic::new(
                        pid, inv, "profile-feature", "check-layers::role_scorer_isolation",
                        pkg_name, fl, None, Some(format!("{pkg_name}/role-scorer")),
                        "§42.2 / D-20 / D-32 (`fplined` and `fpline-scored` require isolated BuildProfiles)",
                        format!("feature `role-scorer` resolved on `{pkg_name}` inside non-scorer profile `{pid}`"),
                    ));
                }
                if !auth_feats.get(pkg_name).is_some_and(|s| s.contains(feat)) {
                    let act = find_cross_package_activator(meta, pkg_name, feat)
                        .unwrap_or_else(|| format!("unification:{pkg_name}/{feat}"));
                    diags.push(LayerDiagnostic::new(
                        pid, inv, "profile-feature", "check-layers::cross_package_feature_activation",
                        pkg_name, fl, None, Some(act.clone()),
                        "§40.2 / §42.2 (per-BuildProfile isolated feature resolution)",
                        format!("unauthorized feature `{feat}` resolved on `{pkg_name}` in profile `{pid}` (activated via {act})"),
                    ));
                }
            }
        }
    }

    // 3. Directed graph construction (resolved + declared non-optional), cycles, edges, GATE-CORE-14
    let mut fp_adj: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut checked_edges: BTreeMap<(String, String, bool), String> = BTreeMap::new();
    for (from_name, from_pkg) in &fp_in_closure {
        fp_adj.entry(from_name.clone()).or_default();
        let rfeats = meta.resolve_nodes.get(&from_pkg.id).map(|n| n.features.as_slice()).unwrap_or(&[]);
        if let Some(node) = meta.resolve_nodes.get(&from_pkg.id) {
            for edge in &node.deps {
                if !edge.kinds.iter().any(|k| edge_kind_in_profile(k, profile)) { continue; }
                let Some(to_pkg) = id_to_pkg.get(edge.pkg_id.as_str()) else { continue };
                let is_ext = !is_first_party_pkg(to_pkg, meta);
                if !is_ext { fp_adj.entry(from_name.clone()).or_default().insert(to_pkg.name.clone()); }
                checked_edges.entry((from_name.clone(), to_pkg.name.clone(), is_ext))
                    .or_insert_with(|| infer_activating_feature(from_pkg, &to_pkg.name, rfeats));
            }
        }
        for dep in &from_pkg.dependencies {
            if dep.optional || !edge_kind_in_profile(&dep.kind, profile) { continue; }
            let is_ext = !row_by_name.contains_key(&dep.name)
                && !fp_in_closure.contains_key(&dep.name)
                && !dep.name.starts_with("fpline-") && dep.name != "xtask";
            if !is_ext { fp_adj.entry(from_name.clone()).or_default().insert(dep.name.clone()); }
            checked_edges.entry((from_name.clone(), dep.name.clone(), is_ext))
                .or_insert_with(|| "declared(non-optional)".to_string());
        }
    }

    for cycle in find_canonical_cycles(&fp_adj) {
        let mut disp = cycle.clone();
        disp.push(cycle[0].clone());
        let fc = &cycle[0];
        let tc = cycle.get(1).unwrap_or(fc);
        diags.push(LayerDiagnostic::new(
            pid, inv, "L-1", "check-layers::cycle", fc,
            layer_by_name.get(fc).map_or("unmapped", |l| l.as_str()),
            Some((tc, layer_by_name.get(tc).map_or("unmapped", |l| l.as_str()))),
            Some("resolved-graph".to_string()),
            "§42.2 L-1 (every dependency graph must be acyclic)",
            format!("dependency cycle detected: {}", disp.join(" -> ")),
        ));
    }

    let mut edges_checked = 0usize;
    for ((fc, tc, is_ext), feat) in &checked_edges {
        edges_checked += 1;
        let Some(&fl) = layer_by_name.get(fc) else { continue };
        if *is_ext {
            check_external_edge(fc, fl, tc, feat, pid, inv, &mut diags);
            continue;
        }
        let Some(&tl) = layer_by_name.get(tc) else { continue };
        let layer_denied = check_workspace_layer_edge(fc, fl, tc, tl, feat, pid, inv, &mut diags);
        let named_denied = check_forbidden_named_edge(fc, fl, tc, tl, feat, &hub_adr_edges, pid, inv, &mut diags);
        if !layer_denied && !named_denied && let Some(row) = row_by_name.get(fc)
            && !(row.crate_name == "fpline-hub" && hub_adr_edges.contains(tc))
            && allow_lists.get(fc).is_some_and(|a| !a.contains(tc))
        {
            let short = tc.strip_prefix("fpline-").unwrap_or(tc);
            let future = row.main_deps.iter().any(|e| e.contains(" from M") && (e.starts_with(short) || e.starts_with(tc)));
            let (chk, clause, msg) = if future {
                ("check-layers::milestone_gated_dep", "§42.3 / §42.4 (milestone-gated dependency)",
                 format!("edge `{fc}` -> `{tc}` is milestone-gated in §42.3 and ineligible in {profile_ms} profile `{pid}`"))
            } else {
                ("check-layers::main_deps_allowlist", "P5 §42.2 L-1 / §42.3 (\"Depends on\" allow-list)",
                 format!("edge `{fc}` ({fl}) -> `{tc}` ({tl}) is outside `{fc}`'s §42.3 main_deps allow-list"))
            };
            diags.push(LayerDiagnostic::new(
                pid, inv, "L-1/§42.3", chk, fc, fl.as_str(), Some((tc, tl.as_str())), Some(feat.clone()), clause, msg,
            ));
        }
    }

    // Transitive `serde` check for S0 crates other than `fpline-envelope`.
    for (pn, pkg) in &fp_in_closure {
        if layer_by_name.get(pn) == Some(&Layer::S0) && pn != "fpline-envelope"
            && !diags.iter().any(|d| d.check == "check-layers::serde_outside_envelope" && d.from_crate == *pn)
        {
            let sub = reachable_resolved_ids(meta, &BTreeSet::from([pkg.id.clone()]), profile);
            if sub.iter().any(|id| id_to_pkg.get(id.as_str()).is_some_and(|p| matches!(p.name.as_str(), "serde" | "serde_derive"))) {
                diags.push(LayerDiagnostic::new(
                    pid, inv, "L-1", "check-layers::serde_outside_envelope", pn, "S0",
                    Some(("serde", "external")), Some("transitive-closure".to_string()),
                    "§42.2 L-1 (serde allowed in fpline-envelope only within S0)",
                    format!("S0 crate `{pn}` transitively reaches `serde`, permitted only in `fpline-envelope`"),
                ));
            }
        }
    }

    // GATE-CORE-14 transitive closure exclusion (`fpline-hydro`, `fpline-prover`, Shadow generator ->* `fpline-authz`).
    for &root in GATE_CORE_14_AUTHZ_DENY_ROOTS {
        if fp_adj.contains_key(root) && let Some(path) = shortest_path(&fp_adj, root, "fpline-authz") {
            diags.push(LayerDiagnostic::new(
                pid, inv, "L-1/GATE-CORE-14", "check-layers::authz_closure_deny", root,
                layer_by_name.get(root).map_or("unmapped", |l| l.as_str()),
                Some(("fpline-authz", "K")), Some("transitive-closure".to_string()),
                "GATE-CORE-14 closure exclusion (P2 §6.11; P5 §42.2 L-1; P7 §52.3)",
                format!("resolved closure of `{root}` reaches `fpline-authz` via path: {}", path.join(" -> ")),
            ));
        }
    }

    diags.sort();
    diags.dedup();
    ProfileLayerReport {
        profile_id: profile.id.clone(),
        milestone: profile.milestone.clone(),
        invocation: inv.to_string(),
        packages_checked: fp_in_closure.len(),
        edges_checked,
        verdict: if diags.is_empty() { "PASS" } else { "FAIL" }.to_string(),
        diagnostics: diags,
    }
}

fn find_cross_package_activator(meta: &CargoMetadata, target: &str, feat: &str) -> Option<String> {
    let (n1, n2) = (format!("{target}/{feat}"), format!("{target}?/{feat}"));
    let mut acts: Vec<String> = Vec::new();
    for pkg in meta.packages.values().filter(|p| p.name != target) {
        let active: BTreeSet<&str> = meta.resolve_nodes.get(&pkg.id)
            .map(|n| n.features.iter().map(String::as_str).collect()).unwrap_or_default();
        for (fk, targets) in &pkg.declared_features {
            if (active.is_empty() || active.contains(fk.as_str()))
                && targets.iter().any(|t| *t == n1 || *t == n2)
            {
                acts.push(format!("{}/{fk}", pkg.name));
            }
        }
    }
    acts.sort();
    acts.dedup();
    (!acts.is_empty()).then(|| acts.join(", "))
}

fn default_contract_path(repo_root: &Path, crate_name: &str) -> PathBuf {
    if crate_name == "xtask" {
        repo_root.join("xtask/CONTRACT.md")
    } else if matches!(crate_name, "fpline-mcp" | "fpline-fa-conformance" | "fpline-simbridge") {
        repo_root.join("satellites").join(crate_name).join("CONTRACT.md")
    } else {
        repo_root.join("crates").join(crate_name).join("CONTRACT.md")
    }
}

fn check_contract_file_l5(
    root: &Path,
    crate_name: &str,
    layer: Layer,
    path: &Path,
    pid: &str,
    inv: &str,
    diags: &mut Vec<LayerDiagnostic>,
) {
    let contained = crate::rust_scan::resolve_contained_path(root, path);
    let Ok(path) = contained else {
        diags.push(LayerDiagnostic::new(
            pid, inv, "L-5", "check-layers::l5_contract_missing", crate_name, layer.as_str(), None, None,
            "§42.2 L-5 (every active crate has a ten-section CONTRACT.md)",
            format!("active crate `{crate_name}` has no readable in-workspace CONTRACT.md: {}", contained.unwrap_err()),
        ));
        return;
    };
    if let Err(errs) = validate_contract_file(&path, true) {
        let detail = errs.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ");
        diags.push(LayerDiagnostic::new(
            pid, inv, "L-5", "check-layers::l5_contract_invalid", crate_name, layer.as_str(), None, None,
            "§42.2 L-5 / §0.2 (ten-section filled CONTRACT.md)",
            format!("active crate `{crate_name}` failed BD-002 CONTRACT.md validation ({}): {detail}", path.display()),
        ));
    }
}

fn check_external_edge(
    fc: &str, fl: Layer, ext: &str, feat: &str, pid: &str, inv: &str, diags: &mut Vec<LayerDiagnostic>,
) {
    let err: Option<(&str, &str, String)> = match fl {
        Layer::S0 => match ext {
            "serde" | "serde_derive" | "serde_core" if fc != "fpline-envelope" => Some((
                "check-layers::serde_outside_envelope",
                "§42.2 L-1 (serde allowed in fpline-envelope only within S0)",
                format!("S0 crate `{fc}` depends on `{ext}`, permitted only in `fpline-envelope`"),
            )),
            "blake3" | "libm" if fc != "fpline-core" => Some((
                "check-layers::fd_core_00_outside_core",
                "§42.2 L-1 (FD-CORE-00 crates allowed in fpline-core only)",
                format!("S0 crate `{fc}` depends on FD-CORE-00 leaf `{ext}`, permitted only in `fpline-core`"),
            )),
            "serde" | "serde_derive" | "serde_core" | "blake3" | "libm" => None,
            _ => Some((
                "check-layers::s0_external_dep",
                "§42.2 L-1 (S0 may depend only on S0 and std)",
                format!("S0 crate `{fc}` depends on unauthorized external crate `{ext}`"),
            )),
        },
        Layer::R if ext != "asupersync" && ext != "fsqlite" && !ext.starts_with("fsqlite-") => Some((
            "check-layers::r_external_dep",
            "§42.2 L-1 (R may depend on S0, R, asupersync, fsqlite)",
            format!("R crate `{fc}` depends on unauthorized external crate `{ext}`"),
        )),
        Layer::K if !K_LEAF_ADAPTERS.iter().any(|(a, ls)| *a == fc && ls.iter().any(|l| ext == *l || ext.starts_with(&format!("{l}-")))) => Some((
            "check-layers::k_external_dep",
            "§42.2 L-1 (K may depend on S0, K, and the four admitted leaf adapters)",
            format!("K crate `{fc}` depends on non-admitted external crate `{ext}`"),
        )),
        Layer::E => Some((
            "check-layers::e_external_dep",
            "§42.2 L-1 (E may depend on S0, K, E only)",
            format!("E crate `{fc}` depends on unauthorized external crate `{ext}`"),
        )),
        Layer::V if !(fc == "fpline-retrieve" && (ext == "fsfs" || ext.starts_with("fsfs-"))) => Some((
            "check-layers::v_external_dep",
            "§42.2 L-1 (V may depend on S0, K, and named V-to-V filing parser edges)",
            format!("V crate `{fc}` depends on unauthorized external crate `{ext}`"),
        )),
        Layer::U if !(fc == "fpline-tui" && (ext == "ftui" || ext.starts_with("ftui-"))) => Some((
            "check-layers::u_external_dep",
            "§42.2 L-1 (U may depend on S0, R, verbs, and ftui for fpline-tui)",
            format!("U crate `{fc}` depends on unauthorized external crate `{ext}`"),
        )),
        Layer::T if fc == "xtask" => Some((
            "check-layers::xtask_std_only",
            "§42.3 (`xtask` depends on std only)",
            format!("`xtask` depends on external crate `{ext}`, violating its std-only contract"),
        )),
        _ => None,
    };
    if let Some((chk, clause, msg)) = err {
        diags.push(LayerDiagnostic::new(
            pid, inv, "L-1", chk, fc, fl.as_str(), Some((ext, "external")), Some(feat.to_string()), clause, msg,
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn check_workspace_layer_edge(
    fc: &str, fl: Layer, tc: &str, tl: Layer, feat: &str, pid: &str, inv: &str, diags: &mut Vec<LayerDiagnostic>,
) -> bool {
    if fl == Layer::U && tl == Layer::H {
        diags.push(LayerDiagnostic::new(
            pid, inv, "L-1", "check-layers::u_to_h_direct", fc, "U", Some((tc, "H")), Some(feat.to_string()),
            "§42.2 L-1 (U reaches H over its socket only; direct U -> H edge forbidden)",
            format!("U crate `{fc}` directly depends on H crate `{tc}`; U crates must reach H over its socket only"),
        ));
        return true;
    }
    let allowed = match fl {
        Layer::S0 => tl == Layer::S0,
        Layer::R => matches!(tl, Layer::S0 | Layer::R),
        Layer::K => matches!(tl, Layer::S0 | Layer::K),
        Layer::E => matches!(tl, Layer::S0 | Layer::K | Layer::E),
        Layer::V => matches!(tl, Layer::S0 | Layer::K) || (tl == Layer::V && ALLOWED_V_TO_V_EDGES.contains(&(fc, tc))),
        Layer::H => matches!(tl, Layer::S0 | Layer::R | Layer::K | Layer::E | Layer::V),
        Layer::U => matches!(tl, Layer::S0 | Layer::R) || (tl == Layer::U && tc == "fpline-verbs" && fc != "fpline-verbs"),
        Layer::T => true,
        Layer::Satellite => matches!(tl, Layer::S0 | Layer::Satellite),
    };
    if !allowed {
        let chk = if fl == tl { "check-layers::same_layer_disallowed" } else { "check-layers::upward_edge" };
        diags.push(LayerDiagnostic::new(
            pid, inv, "L-1", chk, fc, fl.as_str(), Some((tc, tl.as_str())), Some(feat.to_string()),
            "§42.2 L-1 (layer table forbids this dependency direction)",
            format!("forbidden layer edge `{fc}` ({fl}) -> `{tc}` ({tl}) violates §42.2 L-1 layer matrix"),
        ));
        return true;
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn check_forbidden_named_edge(
    fc: &str, fl: Layer, tc: &str, tl: Layer, feat: &str, hub_adrs: &BTreeSet<String>,
    pid: &str, inv: &str, diags: &mut Vec<LayerDiagnostic>,
) -> bool {
    let denied = match (fc, tc) {
        ("fpline-fa-bridge", "fpline-books") => Some((
            "§42.3 boundary contract: fpline-fa-bridge row specifies \"no `fpline-books` edge\" (§25.15)",
            "forbidden named crate edge `fpline-fa-bridge` -> `fpline-books`".to_string(),
        )),
        ("fpline-gasday", "fpline-prover") | ("fpline-prover", "fpline-gasday") => Some((
            "§42.3 boundary contract: Gasday and Prover compose \"without a crate edge between the kernels\"",
            format!("forbidden named crate edge `{fc}` -> `{tc}` between Gasday and Prover"),
        )),
        ("fpline-prover", "fpline-decide") | ("fpline-decide", "fpline-prover") => Some((
            "§42.3 boundary contract: VOI composition (§26.5) specifies \"no Prover-to-Manifold or Manifold-to-Prover crate edge\"",
            format!("forbidden named crate edge `{fc}` -> `{tc}` between Prover and Manifold"),
        )),
        ("fpline-hub", target) if tl != Layer::S0 && target != "fpline-forecast" && target != "fpline-formats" && !hub_adrs.contains(target) => Some((
            "§42.3 boundary contract: \"The Hub adds no dependency on the supplying domain kernels\"",
            format!("forbidden named crate edge `fpline-hub` -> `{target}` outside §42.3 main_deps and S0 without an ADR"),
        )),
        _ => None,
    };
    if let Some((clause, msg)) = denied {
        diags.push(LayerDiagnostic::new(
            pid, inv, "L-1/§42.3", "check-layers::forbidden_named_edge",
            fc, fl.as_str(), Some((tc, tl.as_str())), Some(feat.to_string()), clause, msg,
        ));
        return true;
    }
    false
}

// ============================================================================
// Metadata loading helpers (shared with check_scope)
// ============================================================================

pub fn load_build_profiles(path: &Path) -> Result<BuildProfilesManifest, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let manifest = parse_build_profiles_toml(&text)?;
    if manifest.profiles.is_empty() {
        return Err(format!("{} declares zero BuildProfiles; a schema-only shell cannot pass GATE-SCOPE-01", path.display()));
    }
    Ok(manifest)
}

/// Build the exact `cargo metadata` argv for a `BuildProfile`, honoring `profile.features`
/// with `--no-default-features` so each profile resolves in isolation (A-04 / A-08 / §40.2,
/// REVIEW-falsepass-4 3.3).
pub fn build_live_cargo_metadata_args(profile: &BuildProfile) -> Vec<String> {
    let mut args = vec![
        "metadata".to_string(),
        "--format-version".to_string(),
        "1".to_string(),
        "--filter-platform".to_string(),
        profile.target_triple.clone(),
        "--no-default-features".to_string(),
    ];
    let mut feat_specs: Vec<String> = Vec::new();
    for (pkg, feats) in &profile.features {
        let mut sorted = feats.clone();
        sorted.sort();
        sorted.dedup();
        for f in sorted {
            let trimmed = f.trim();
            if !trimmed.is_empty() {
                feat_specs.push(format!("{pkg}/{trimmed}"));
            }
        }
    }
    feat_specs.sort();
    feat_specs.dedup();
    if !feat_specs.is_empty() {
        args.push("--features".to_string());
        args.push(feat_specs.join(","));
    }
    args
}

pub(crate) fn load_locked_profile_metadata(
    profile: &BuildProfile,
    repo_root: &Path,
) -> Result<(String, String), String> {
    let mut cargo_args = build_live_cargo_metadata_args(profile);
    cargo_args.push("--locked".to_owned());
    let invocation = format!("cargo {} [profile:{}]", cargo_args.join(" "), profile.id);
    let cargo_bin = std::env::var_os("CARGO").unwrap_or_else(|| std::ffi::OsString::from("cargo"));
    let output = timed_output(
        Command::new(cargo_bin).args(&cargo_args).current_dir(repo_root),
        CARGO_METADATA_ONLINE_TIMEOUT,
        ProcessIo::Capture,
    )
    .map_err(|error| format!("failed to execute `{invocation}`: {error}"))?;
    if !output.status.success() {
        return Err(format!("`{invocation}` failed: {}", String::from_utf8_lossy(&output.stderr).trim()));
    }
    let raw = String::from_utf8(output.stdout)
        .map_err(|error| format!("non-UTF-8 output from `{invocation}`: {error}"))?;
    Ok((raw, invocation))
}

pub(crate) fn live_activation_metadata(
    live: bool,
    repo_root: &Path,
) -> Result<Option<LockedWorkspaceMetadata>, String> {
    live.then(|| load_locked_workspace_metadata(repo_root)).transpose()
}

pub(crate) fn inactive_profile_row(
    catalog: Option<&LockedWorkspaceMetadata>,
    profile: &BuildProfile,
    id_key: &'static str,
) -> Option<JsonValue> {
    let proof = profile_activation(profile, catalog?).inactive_proof(&profile.id)?;
    Some(jobj([
        (id_key, jstr(&profile.id)),
        ("milestone", jstr(&profile.milestone)),
        ("verdict", jstr("NOT-ACTIVE")),
        ("activation", proof.missing),
        ("activation_digest", jstr(proof.digest)),
        ("reason", jstr(proof.reason)),
        ("reason_code", jstr("profile_not_active")),
    ]))
}

pub(crate) fn profile_rows_verdict(rows: &[JsonValue]) -> &'static str {
    if rows.is_empty() || rows.iter().any(|row| {
        !matches!(row.get("verdict").and_then(JsonValue::as_str), Some("PASS" | "WARN" | "NOT-ACTIVE"))
    }) {
        "FAIL"
    } else if rows.iter().any(|row| row.get("verdict").and_then(JsonValue::as_str) == Some("NOT-ACTIVE")) {
        "NOT-ACTIVE"
    } else {
        "PASS"
    }
}

pub fn load_metadata_for_profile(
    profile: &BuildProfile,
    metadata_map: &BTreeMap<String, PathBuf>,
    metadata_dir: Option<&Path>,
    fixture_root: Option<&Path>,
    allow_live_cargo: bool,
    repo_root: &Path,
) -> Result<(CargoMetadata, String), String> {
    let validate = |raw: &str, root: Option<&Path>, invocation| {
        let meta = parse_cargo_metadata_json(raw, root)?;
        require_all_profile_roots(&meta, profile)?;
        Ok((meta, invocation))
    };
    if let Some(path) = metadata_map.get(&profile.id).or_else(|| metadata_map.get("*")) {
        let raw = fs::read_to_string(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        return validate(&raw, fixture_root, format!("fixture:{} [profile:{}]", path.display(), profile.id));
    }
    if let Some(dir) = metadata_dir {
        let cand = dir.join(format!("{}.json", profile.id));
        if cand.is_file() {
            let raw = fs::read_to_string(&cand).map_err(|e| format!("failed to read {}: {e}", cand.display()))?;
            return validate(&raw, fixture_root, format!("fixture:{} [profile:{}]", cand.display(), profile.id));
        }
    }
    if allow_live_cargo {
        let (raw, inv) = load_locked_profile_metadata(profile, repo_root)?;
        return validate(&raw, None, inv);
    }
    Err(format!("no resolved cargo metadata invocation supplied for profile `{}`", profile.id))
}

// ============================================================================
// CLI entrypoint
// ============================================================================

fn print_help() {
    eprintln!(
        "Usage: xtask check-layers [--budgets <p>] [--profiles <p>] [--profile <id>] \
         [--metadata [<id>=]<p>] [--metadata-dir <d>] [--fixture-root <d>] [--repo-root <d>] \
         [--adr-dir <d>] [--skip-disk-contracts] [--live] [--json]"
    );
}

pub fn run(args: &[String]) -> ExitCode {
    let mut common = CommonProfileArgs::default();
    let mut check_contracts_on_disk = true;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => { print_help(); return ExitCode::SUCCESS; }
            "--skip-disk-contracts" => check_contracts_on_disk = false,
            _ => match common.parse_one(args, &mut i) {
                Ok(true) => {}
                Ok(false) => { eprintln!("check-layers: unknown argument `{}`", args[i]); print_help(); return ExitCode::from(2); }
                Err(e) => { eprintln!("check-layers: {e}"); return ExitCode::from(2); }
            },
        }
        i += 1;
    }

    let registry = match load_budgets_from_path(&common.budgets_path, None) {
        Ok(r) => r,
        Err(errs) => {
            for e in errs { eprintln!("check-layers: budgets error ({}): {}", e.context, e.message); }
            return ExitCode::from(1);
        }
    };
    let manifest = match load_build_profiles(&common.profiles_path) {
        Ok(m) => m,
        Err(e) => { eprintln!("check-layers: {e}"); return ExitCode::from(1); }
    };
    let target_ids = match common.resolve_target_profiles(&manifest) {
        Ok(ids) => ids,
        Err(e) => { eprintln!("check-layers: {e}"); return ExitCode::from(1); }
    };

    let adr_dir = match common.checked_adr_dir() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("check-layers::adr_scan_failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let activation = match live_activation_metadata(common.allow_live, &common.repo_root) {
        Ok(catalog) => catalog,
        Err(error) => { eprintln!("check-layers: locked workspace metadata: {error}"); return ExitCode::FAILURE; }
    };
    let mut reports = Vec::new();

    for pid in &target_ids {
        let profile = &manifest.profiles[pid];
        if let Some(row) = inactive_profile_row(activation.as_ref(), profile, "profile") {
            if !common.json_mode { println!("[NOT-ACTIVE] check-layers {}", row.to_canonical_json()); }
            reports.push(row);
            continue;
        }
        let report = match load_metadata_for_profile(
            profile, &common.metadata_map, common.metadata_dir.as_deref(),
            common.fixture_root.as_deref(), common.allow_live, &common.repo_root,
        ) {
            Ok((meta, inv)) => evaluate_profile_layers(&meta, &LayerEvalOptions {
                profile, invocation: &inv, registry: &registry, repo_root: &common.repo_root,
                adr_dir: &adr_dir, check_contracts_on_disk,
            }),
            Err(err) => ProfileLayerReport {
                profile_id: profile.id.clone(),
                milestone: profile.milestone.clone(),
                invocation: "unresolved".to_string(),
                packages_checked: 0,
                edges_checked: 0,
                verdict: "FAIL".to_string(),
                diagnostics: vec![LayerDiagnostic::new(
                    pid, "unresolved", "L-1", "check-layers::missing_resolved_invocation",
                    pid, "profile", None, None,
                    "§40.2 / BD-004 (named, resolved BuildProfile invocation required)", err,
                )],
            },
        };
        if !common.json_mode {
            if report.verdict == "PASS" {
                println!("[PASS] check-layers profile={} milestone={} packages={} edges={} invocation=\"{}\"",
                    report.profile_id, report.milestone, report.packages_checked, report.edges_checked, report.invocation);
            } else {
                for diagnostic in &report.diagnostics { eprintln!("{}", diagnostic.format_human()); }
            }
        }
        reports.push(report.to_json_value());
    }

    let verdict = profile_rows_verdict(&reports);
    if common.json_mode {
        let root = jobj([
            ("activation_history", if common.allow_live { jstr("current_workspace_snapshot_only") } else { JsonValue::Null }),
            ("check", jstr("check-layers")),
            ("evidence_class", jstr(if common.allow_live { "live" } else { "fixture" })),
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
    use crate::check_budgets::load_budgets_from_str;
    use crate::check_deps::{DirectDep, ProcessSpec, ResolveEdge, ResolveNode};
    use std::sync::atomic::{AtomicU64, Ordering};

    static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_test_dir(tag: &str) -> PathBuf {
        let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("fpline-bd003-layers-{tag}-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn load_repo_budgets() -> BudgetRegistry {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("registries/budgets.toml");
        load_budgets_from_path(&path, None).expect("load repo registries/budgets.toml")
    }

    fn make_profile(id: &str, milestone: &str, features: &[(&str, &[&str])]) -> BuildProfile {
        let f_map = features.iter().map(|(p, fs)| ((*p).to_string(), fs.iter().map(|s| (*s).to_string()).collect())).collect();
        let mut procs = BTreeMap::new();
        procs.insert("fplined".to_string(), ProcessSpec { os_user: "fplined".into(), role: "daemon".into(), package: "fpline-service".into(), uses_runtime: true, satellite: false });
        procs.insert("fpline".to_string(), ProcessSpec { os_user: "fpline-operator".into(), role: "cli".into(), package: "fpline-cli".into(), uses_runtime: true, satellite: false });
        BuildProfile {
            id: id.into(),
            binaries: vec!["fplined".into(), "fpline".into()],
            features: f_map,
            target_triple: "x86_64-unknown-linux-gnu".into(),
            milestone: milestone.into(),
            fallbacks: vec![],
            process: procs,
            edge_classes_allowed: vec!["normal".into(), "build".into()],
        }
    }

    fn ws_id(name: &str) -> String { format!("path+file:///ws/crates/{name}#{name}@0.0.1") }
    fn ext_id(name: &str, ver: &str) -> String { format!("registry+https://github.com/rust-lang/crates.io-index#{name}@{ver}") }

    fn add_ws_pkg(meta: &mut CargoMetadata, name: &str, deps: &[(&str, &str)], features: &[&str], df: &[(&str, &[&str])]) {
        let id = ws_id(name);
        meta.workspace_members.insert(id.clone());
        let bin_targets = match name { "fpline-service" => vec!["fplined".into()], "fpline-cli" => vec!["fpline".into()], _ => vec![] };
        meta.packages.insert(id.clone(), MetaPackage {
            id: id.clone(), name: name.into(), version: "0.0.1".into(), source: None, checksum: None,
            license: None, license_file: None, manifest_path: format!("/ws/crates/{name}/Cargo.toml"),
            links: None, has_build_script: false, bin_targets,
            dependencies: deps.iter().map(|(dn, _)| DirectDep { name: (*dn).into(), kind: None, optional: false }).collect(),
            declared_features: df.iter().map(|(k, vs)| ((*k).into(), vs.iter().map(|s| (*s).into()).collect())).collect(),
        });
        meta.resolve_nodes.insert(id.clone(), ResolveNode {
            id,
            features: features.iter().map(|s| (*s).into()).collect(),
            deps: deps.iter().map(|(dn, did)| ResolveEdge { pkg_id: (*did).into(), name: dn.replace('-', "_"), kinds: vec![None] }).collect(),
        });
    }

    fn add_ext_pkg(meta: &mut CargoMetadata, name: &str, ver: &str) {
        let id = ext_id(name, ver);
        meta.packages.insert(id.clone(), MetaPackage {
            id: id.clone(), name: name.into(), version: ver.into(),
            source: Some("registry+https://github.com/rust-lang/crates.io-index".into()),
            checksum: None, license: Some("MIT OR Apache-2.0".into()), license_file: None,
            manifest_path: format!("/cargo/{name}-{ver}/Cargo.toml"), links: None, has_build_script: false,
            bin_targets: vec![], dependencies: vec![], declared_features: BTreeMap::new(),
        });
        meta.resolve_nodes.insert(id.clone(), ResolveNode { id, features: vec![], deps: vec![] });
    }

    fn clean_m0_metadata() -> CargoMetadata {
        let mut meta = CargoMetadata { workspace_root: "/ws".into(), workspace_members: BTreeSet::new(), packages: BTreeMap::new(), resolve_root: None, resolve_nodes: BTreeMap::new() };
        add_ext_pkg(&mut meta, "blake3", "1.5.5");
        add_ext_pkg(&mut meta, "serde", "1.0.219");
        add_ext_pkg(&mut meta, "asupersync", "0.7.0");
        let (id_b3, id_serde, id_asup) = (ext_id("blake3", "1.5.5"), ext_id("serde", "1.0.219"), ext_id("asupersync", "0.7.0"));
        let (id_core, id_fmt, id_u, id_m, id_t, id_reg, id_env, id_rt, id_cl, id_az, id_vb) = (
            ws_id("fpline-core"), ws_id("fpline-formats"), ws_id("fpline-units"), ws_id("fpline-money"),
            ws_id("fpline-time"), ws_id("fpline-registry"), ws_id("fpline-envelope"), ws_id("fpline-runtime"),
            ws_id("fpline-claim"), ws_id("fpline-authz"), ws_id("fpline-verbs"),
        );
        add_ws_pkg(&mut meta, "fpline-core", &[("blake3", &id_b3)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-formats", &[("fpline-core", &id_core)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-units", &[("fpline-core", &id_core), ("fpline-formats", &id_fmt)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-money", &[("fpline-units", &id_u), ("fpline-formats", &id_fmt)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-time", &[("fpline-core", &id_core)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-registry", &[("fpline-formats", &id_fmt)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-envelope", &[("fpline-registry", &id_reg), ("serde", &id_serde)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-runtime", &[("fpline-core", &id_core), ("asupersync", &id_asup)], &["m0"], &[("m0", &[])]);
        add_ws_pkg(&mut meta, "fpline-claim", &[("fpline-units", &id_u), ("fpline-money", &id_m), ("fpline-time", &id_t)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-authz", &[("fpline-claim", &id_cl)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-verbs", &[("fpline-registry", &id_reg), ("fpline-envelope", &id_env)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-service", &[("fpline-runtime", &id_rt), ("fpline-claim", &id_cl), ("fpline-authz", &id_az)], &["m0"], &[("m0", &[])]);
        add_ws_pkg(&mut meta, "fpline-cli", &[("fpline-verbs", &id_vb), ("fpline-runtime", &id_rt)], &["m0"], &[("m0", &[])]);
        meta
    }

    fn clean_m0_profile() -> BuildProfile {
        make_profile("m0", "M0", &[("fpline-service", &["m0"]), ("fpline-runtime", &["m0"]), ("fpline-cli", &["m0"])])
    }

    #[test]
    fn profile_loader_requires_all_declared_process_packages() {
        let dir = temp_test_dir("missing-process");
        let path = dir.join("metadata.json");
        let fixture = BTreeMap::from([("m0".into(), path.clone())]);
        let profile = clean_m0_profile();
        let snapshot = |ids: &[&str]| {
            let members = ids.iter().map(|id| format!("{id:?}")).collect::<Vec<_>>().join(",");
            let packages = ids.iter().map(|id| format!(r#"{{"id":{id:?},"name":{id:?},"version":"1.0.0"}}"#))
                .collect::<Vec<_>>().join(",");
            let nodes = ids.iter().map(|id| format!(r#"{{"id":{id:?}}}"#)).collect::<Vec<_>>().join(",");
            format!(r#"{{"workspace_members":[{members}],"packages":[{packages}],"resolve":{{"nodes":[{nodes}]}}}}"#)
        };
        fs::write(&path, snapshot(&["fpline-service", "fpline-cli"])).unwrap();
        assert!(load_metadata_for_profile(&profile, &fixture, None, None, false, &dir).is_ok());
        fs::write(&path, snapshot(&["fpline-service"])).unwrap();
        let error = load_metadata_for_profile(&profile, &fixture, None, None, false, &dir).unwrap_err();
        assert!(error.contains("process `fpline`") && error.contains("fpline-cli"), "{error}");
    }

    #[test]
    fn live_and_fixture_profile_flags_are_mutually_exclusive() {
        let parse = |flags: &[&str]| -> Result<(), String> {
            let args = flags.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
            let mut common = CommonProfileArgs::default();
            let mut i = 0;
            while i < args.len() {
                assert!(common.parse_one(&args, &mut i)?);
                i += 1;
            }
            Ok(())
        };
        assert!(parse(&["--live"]).is_ok());
        for fixture in ["--metadata", "--metadata-dir"] {
            assert!(parse(&[fixture, "fixture-path"]).is_ok());
            for flags in [
                ["--live", fixture, "fixture-path"],
                [fixture, "fixture-path", "--live"],
            ] {
                assert!(parse(&flags).unwrap_err().contains("mutually exclusive"));
            }
        }
    }

    fn eval(meta: &CargoMetadata, profile: &BuildProfile, reg: &BudgetRegistry) -> ProfileLayerReport {
        let empty = Path::new("/nonexistent-bd003-test");
        static EMPTY_ADRS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        let adr_dir = EMPTY_ADRS.get_or_init(|| temp_test_dir("empty-adrs"));
        let report = evaluate_profile_layers(meta, &LayerEvalOptions {
            profile, invocation: "unit-test-invocation", registry: reg,
            repo_root: empty, adr_dir, check_contracts_on_disk: false,
        });
        for d in &report.diagnostics {
            assert!(!d.message.contains("FPLINE-REF-") && !d.clause.contains("FPLINE-REF-"), "must never emit FPLINE-REF-*: {d:?}");
        }
        report
    }

    #[test]
    fn layers_reports_adr_directory_and_read_failures() {
        let root = temp_test_dir("adr-io");
        let adr_dir = root.join("adrs");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = clean_m0_metadata();
        let profile = clean_m0_profile();
        let registry = load_repo_budgets();
        let check = |dir: &Path| evaluate_profile_layers(&meta, &LayerEvalOptions {
            profile: &profile, invocation: "unit-adr-io", registry: &registry,
            repo_root: &root, adr_dir: dir, check_contracts_on_disk: false,
        });
        assert_eq!(check(&adr_dir).verdict, "PASS");
        let path = adr_dir.join("ADR-IO.md");
        fs::write(&path, [0xff]).unwrap();
        for (dir, detail) in [(&path, "failed to read ADR directory"), (&adr_dir, "failed to read ADR")] {
            let report = check(dir);
            assert_eq!(report.verdict, "FAIL");
            assert!(report.diagnostics.iter().any(|d| d.check == "check-layers::adr_scan_failed" && d.message.contains(detail)));
        }
    }

    #[test]
    #[cfg(unix)]
    fn default_adr_directory_must_resolve_within_the_repository() {
        use std::os::unix::fs::symlink;
        let temp = temp_test_dir("adr-default-root");
        let root = temp.join("repo");
        let outside = temp.join("outside");
        let default = root.join("docs/adr");
        fs::create_dir_all(&default).unwrap();
        fs::create_dir_all(&outside).unwrap();
        let mut common = CommonProfileArgs { repo_root: root, ..Default::default() };
        assert_eq!(common.checked_adr_dir().unwrap(), default.canonicalize().unwrap());

        let escaped = temp.join("escaped");
        fs::create_dir_all(escaped.join("docs")).unwrap();
        symlink(&outside, escaped.join("docs/adr")).unwrap();
        common.repo_root = escaped;
        let error = common.checked_adr_dir().unwrap_err();
        assert!(error.contains("docs/adr") && error.contains("resolves outside"), "{error}");

        common.adr_dir = Some(outside.clone());
        assert_eq!(common.checked_adr_dir().unwrap(), outside);
    }

    #[test]
    #[cfg(unix)]
    fn adr_scan_accepts_contained_files_and_rejects_outside_links() {
        use std::os::unix::fs::symlink;
        let root = temp_test_dir("adr-links");
        let adr_dir = root.join("adrs");
        fs::create_dir_all(&adr_dir).unwrap();
        let approved = "# ADR-HUB-001\n- **Status:** approved\nfpline-hub-edge: fpline-tariff\n";
        let local = adr_dir.join("local.txt");
        fs::write(&local, approved).unwrap();
        symlink(&local, adr_dir.join("inside.md")).unwrap();
        assert!(hub_adr_allowed_edges(&read_adr_markdown(&adr_dir).unwrap()).contains("fpline-tariff"));

        let outside = root.join("outside.md");
        fs::write(&outside, approved).unwrap();
        symlink(outside, adr_dir.join("outside.md")).unwrap();
        let error = read_adr_markdown(&adr_dir).unwrap_err();
        assert!(error.contains("outside.md") && error.contains("resolves outside"), "{error}");
        assert!(load_budget_amend_adrs(&adr_dir).is_err());
    }

    #[test]
    fn clean_m0_passes() {
        let report = eval(&clean_m0_metadata(), &clean_m0_profile(), &load_repo_budgets());
        assert_eq!(report.verdict, "PASS", "unexpected: {:?}", report.diagnostics);
    }

    #[test]
    fn bd966_a_conversion_kernel_cannot_depend_on_its_service_adapter() {
        let mut meta = clean_m0_metadata();
        let profile = clean_m0_profile();
        let budgets = load_repo_budgets();
        assert_eq!(eval(&meta, &profile, &budgets).verdict, "PASS");
        meta.resolve_nodes.get_mut(&ws_id("fpline-units")).unwrap().deps.push(ResolveEdge {
            pkg_id: ws_id("fpline-service"), name: "fpline_service".into(), kinds: vec![None],
        });
        let report = eval(&meta, &profile, &budgets);
        assert_eq!(report.verdict, "FAIL");
        assert!(report.diagnostics.iter().any(|d| d.check == "check-layers::upward_edge"
            && d.from_crate == "fpline-units" && d.to_crate.as_deref() == Some("fpline-service")));
    }

    #[test]
    fn upward_edge() {
        let mut meta = clean_m0_metadata();
        meta.resolve_nodes.get_mut(&ws_id("fpline-claim")).unwrap().deps.push(ResolveEdge {
            pkg_id: ws_id("fpline-runtime"), name: "fpline_runtime".into(), kinds: vec![None],
        });
        let r = eval(&meta, &clean_m0_profile(), &load_repo_budgets());
        assert_eq!(r.verdict, "FAIL");
        assert!(r.diagnostics.iter().any(|d| d.check == "check-layers::upward_edge" && d.from_crate == "fpline-claim" && d.to_crate.as_deref() == Some("fpline-runtime")));
    }

    #[test]
    fn authz_cycle() {
        let mut meta = clean_m0_metadata();
        meta.resolve_nodes.get_mut(&ws_id("fpline-claim")).unwrap().deps.push(ResolveEdge {
            pkg_id: ws_id("fpline-authz"), name: "fpline_authz".into(), kinds: vec![None],
        });
        let r = eval(&meta, &clean_m0_profile(), &load_repo_budgets());
        assert_eq!(r.verdict, "FAIL");
        assert!(r.diagnostics.iter().any(|d| d.check == "check-layers::cycle" && d.message.contains("fpline-authz") && d.message.contains("fpline-claim")));
    }

    #[test]
    fn serde_outside_envelope() {
        let mut meta = clean_m0_metadata();
        meta.resolve_nodes.get_mut(&ws_id("fpline-units")).unwrap().deps.push(ResolveEdge {
            pkg_id: ext_id("serde", "1.0.219"), name: "serde".into(), kinds: vec![None],
        });
        let r = eval(&meta, &clean_m0_profile(), &load_repo_budgets());
        assert_eq!(r.verdict, "FAIL");
        assert!(r.diagnostics.iter().any(|d| d.check == "check-layers::serde_outside_envelope" && d.from_crate == "fpline-units"));
    }

    #[test]
    fn u_to_h_direct() {
        let mut meta = clean_m0_metadata();
        meta.resolve_nodes.get_mut(&ws_id("fpline-cli")).unwrap().deps.push(ResolveEdge {
            pkg_id: ws_id("fpline-service"), name: "fpline_service".into(), kinds: vec![None],
        });
        let r = eval(&meta, &clean_m0_profile(), &load_repo_budgets());
        assert_eq!(r.verdict, "FAIL");
        assert!(r.diagnostics.iter().any(|d| d.check == "check-layers::u_to_h_direct" && d.from_crate == "fpline-cli" && d.message.contains("socket")));
    }

    #[test]
    fn crate_not_in_map() {
        let mut meta = clean_m0_metadata();
        let core_id = ws_id("fpline-core");
        add_ws_pkg(&mut meta, "fpline-foo", &[("fpline-core", &core_id)], &[], &[]);
        meta.resolve_nodes.get_mut(&ws_id("fpline-service")).unwrap().deps.push(ResolveEdge {
            pkg_id: ws_id("fpline-foo"), name: "fpline_foo".into(), kinds: vec![None],
        });
        let r = eval(&meta, &clean_m0_profile(), &load_repo_budgets());
        assert_eq!(r.verdict, "FAIL");
        assert!(r.diagnostics.iter().any(|d| d.rule == "L-7" && d.check == "check-layers::l7_crate_not_in_map" && d.from_crate == "fpline-foo"));
    }

    #[test]
    fn contract_or_budget_missing() {
        let mut reg = load_repo_budgets();
        // This temporary workspace has only these budgeted crates; activation of
        // unrelated real workspace crates must not add missing fixture contracts.
        reg.crates.retain(|row| matches!(row.crate_name.as_str(), "fpline-core" | "fpline-formats" | "xtask"));
        let tmp = temp_test_dir("l5");
        let filled = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("xtask/CONTRACT.md")).unwrap();
        for d in ["crates/fpline-core", "crates/fpline-formats", "crates/fpline-unbudgeted", "xtask"] {
            fs::create_dir_all(tmp.join(d)).unwrap();
        }
        fs::write(tmp.join("crates/fpline-formats/CONTRACT.md"), filled.split("## Known gaps").next().unwrap()).unwrap();
        fs::write(tmp.join("crates/fpline-unbudgeted/CONTRACT.md"), &filled).unwrap();
        fs::write(tmp.join("xtask/CONTRACT.md"), &filled).unwrap();

        let mut meta = CargoMetadata { workspace_root: tmp.to_string_lossy().into(), workspace_members: BTreeSet::new(), packages: BTreeMap::new(), resolve_root: None, resolve_nodes: BTreeMap::new() };
        let (core_id, fmt_id, unb_id) = (ws_id("fpline-core"), ws_id("fpline-formats"), ws_id("fpline-unbudgeted"));
        add_ws_pkg(&mut meta, "fpline-core", &[], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-formats", &[("fpline-core", &core_id)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-unbudgeted", &[("fpline-formats", &fmt_id)], &[], &[]);
        for (id, cn) in [(&core_id, "fpline-core"), (&fmt_id, "fpline-formats"), (&unb_id, "fpline-unbudgeted")] {
            meta.packages.get_mut(id).unwrap().manifest_path = tmp.join("crates").join(cn).join("Cargo.toml").to_string_lossy().into();
        }
        meta.resolve_root = Some(unb_id);
        let profile = BuildProfile { id: "m0-l5".into(), binaries: vec![], features: BTreeMap::new(), target_triple: "x86_64-unknown-linux-gnu".into(), milestone: "M0".into(), fallbacks: vec![], process: BTreeMap::new(), edge_classes_allowed: vec!["normal".into(), "build".into()] };
        let r = evaluate_profile_layers(&meta, &LayerEvalOptions { profile: &profile, invocation: "unit-l5", registry: &reg, repo_root: &tmp, adr_dir: &tmp.join("docs/adr"), check_contracts_on_disk: true });
        let l5: Vec<&LayerDiagnostic> = r.diagnostics.iter().filter(|d| d.rule == "L-5").collect();
        assert_eq!(l5.len(), 3, "expected 3 L-5 failures, got: {l5:?}");
        assert!(l5.iter().any(|d| d.from_crate == "fpline-core" && d.check == "check-layers::l5_contract_missing"));
        assert!(l5.iter().any(|d| d.from_crate == "fpline-formats" && d.check == "check-layers::l5_contract_invalid"));
        assert!(l5.iter().any(|d| d.from_crate == "fpline-unbudgeted" && d.check == "check-layers::l5_budget_missing"));
    }

    #[test]
    fn forbidden_named_edge() {
        let mut meta = clean_m0_metadata();
        let profile = make_profile("m1", "M1", &[("fpline-service", &["m0", "m1"]), ("fpline-runtime", &["m0"]), ("fpline-cli", &["m0"])]);
        let (fmt, mon, cl, books, fab) = (ws_id("fpline-formats"), ws_id("fpline-money"), ws_id("fpline-claim"), ws_id("fpline-books"), ws_id("fpline-fa-bridge"));
        add_ws_pkg(&mut meta, "fpline-books", &[("fpline-money", &mon), ("fpline-claim", &cl)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-fa-bridge", &[("fpline-formats", &fmt), ("fpline-books", &books)], &[], &[]);
        let svc = meta.resolve_nodes.get_mut(&ws_id("fpline-service")).unwrap();
        svc.features.push("m1".into());
        svc.deps.push(ResolveEdge { pkg_id: fab, name: "fpline_fa_bridge".into(), kinds: vec![None] });
        let r = eval(&meta, &profile, &load_repo_budgets());
        assert!(r.diagnostics.iter().any(|d| d.check == "check-layers::forbidden_named_edge" && d.from_crate == "fpline-fa-bridge" && d.to_crate.as_deref() == Some("fpline-books") && d.clause.contains("§42.3")));
    }

    #[test]
    fn forbidden_named_edges_gasday_prover_decide_hub() {
        let mut meta = clean_m0_metadata();
        let profile = make_profile("m1", "M1", &[("fpline-service", &["m0", "m1"]), ("fpline-runtime", &["m0"]), ("fpline-cli", &["m0"])]);
        let (cl, tm, u, mon, fmt, fc, trf, eos, dec, prv, gd, hub) = (
            ws_id("fpline-claim"), ws_id("fpline-time"), ws_id("fpline-units"), ws_id("fpline-money"),
            ws_id("fpline-formats"), ws_id("fpline-forecast"), ws_id("fpline-tariff"), ws_id("fpline-eos"),
            ws_id("fpline-decide"), ws_id("fpline-prover"), ws_id("fpline-gasday"), ws_id("fpline-hub"),
        );
        add_ws_pkg(&mut meta, "fpline-forecast", &[("fpline-claim", &cl)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-tariff", &[("fpline-claim", &cl), ("fpline-money", &mon), ("fpline-time", &tm)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-eos", &[("fpline-units", &u)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-decide", &[("fpline-claim", &cl), ("fpline-forecast", &fc)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-prover", &[("fpline-claim", &cl), ("fpline-eos", &eos), ("fpline-decide", &dec)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-gasday", &[("fpline-claim", &cl), ("fpline-time", &tm), ("fpline-tariff", &trf), ("fpline-prover", &prv)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-hub", &[("fpline-forecast", &fc), ("fpline-formats", &fmt), ("fpline-tariff", &trf)], &[], &[]);
        let svc = meta.resolve_nodes.get_mut(&ws_id("fpline-service")).unwrap();
        svc.features.push("m1".into());
        svc.deps.push(ResolveEdge { pkg_id: gd, name: "fpline_gasday".into(), kinds: vec![None] });
        svc.deps.push(ResolveEdge { pkg_id: hub, name: "fpline_hub".into(), kinds: vec![None] });
        let r = eval(&meta, &profile, &load_repo_budgets());
        for (f, t) in [("fpline-prover", "fpline-decide"), ("fpline-gasday", "fpline-prover"), ("fpline-hub", "fpline-tariff")] {
            assert!(r.diagnostics.iter().any(|d| d.check == "check-layers::forbidden_named_edge" && d.from_crate == f && d.to_crate.as_deref() == Some(t) && d.clause.contains("§42.3")), "missing {f} -> {t}");
        }
    }

    #[test]
    fn authz_closure_deny() {
        let mut meta = clean_m0_metadata();
        let profile = make_profile("m1", "M1", &[("fpline-service", &["m0", "m1"]), ("fpline-runtime", &["m0"]), ("fpline-cli", &["m0"])]);
        let (cl, az, fc, gc, gw) = (ws_id("fpline-claim"), ws_id("fpline-authz"), ws_id("fpline-forecast"), ws_id("fpline-gym-contract"), ws_id("fpline-gym-world"));
        add_ws_pkg(&mut meta, "fpline-forecast", &[("fpline-claim", &cl)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-gym-contract", &[("fpline-claim", &cl), ("fpline-forecast", &fc), ("fpline-authz", &az)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-gym-world", &[("fpline-gym-contract", &gc)], &[], &[]);
        let svc = meta.resolve_nodes.get_mut(&ws_id("fpline-service")).unwrap();
        svc.features.push("m1".into());
        svc.deps.push(ResolveEdge { pkg_id: gw, name: "fpline_gym_world".into(), kinds: vec![None] });
        let r = eval(&meta, &profile, &load_repo_budgets());
        assert!(r.diagnostics.iter().any(|d| d.check == "check-layers::authz_closure_deny" && d.from_crate == "fpline-gym-world" && d.clause.contains("GATE-CORE-14") && d.message.contains("fpline-gym-world -> fpline-gym-contract -> fpline-authz")));
    }

    #[test]
    fn prop_order_invariance_graph_and_registry() {
        let reg = load_repo_budgets();
        let mut reg_rev = reg.clone();
        reg_rev.crates.reverse();
        let mut meta = clean_m0_metadata();
        meta.resolve_nodes.get_mut(&ws_id("fpline-claim")).unwrap().deps.push(ResolveEdge { pkg_id: ws_id("fpline-runtime"), name: "fpline_runtime".into(), kinds: vec![None] });
        let mut meta_rev = meta.clone();
        for n in meta_rev.resolve_nodes.values_mut() { n.deps.reverse(); n.features.reverse(); }
        let p = clean_m0_profile();
        let (r1, r2) = (eval(&meta, &p, &reg), eval(&meta_rev, &p, &reg_rev));
        assert_eq!(r1.verdict, r2.verdict);
        assert_eq!(r1.diagnostics, r2.diagnostics);
    }

    #[test]
    fn coupon_boundary_rejects_aliased_production_links_even_in_mixed_ci() {
        let reg = load_repo_budgets();
        let mut profile = clean_m0_profile();
        profile.edge_classes_allowed.push("dev".into());
        for root in ["fpline-service", "fpline-registry", "fpline-cli", "xtask"] {
            for target in ["fpline-coupon", "fpline-lab", "fpline-oracle-tools", "fpline-ka-fixtures"] {
                let mut meta = clean_m0_metadata();
                add_ws_pkg(&mut meta, "xtask", &[], &[], &[]);
                add_ws_pkg(&mut meta, target, &[], &[], &[]);
                let source = ws_id(root);
                let leak = |meta: &CargoMetadata| eval(meta, &profile, &reg).diagnostics.iter().any(|d|
                    d.check == "check-layers::oracle_in_product_closure"
                        && d.from_crate == root && d.to_crate.as_deref() == Some(target));
                meta.resolve_nodes.get_mut(&source).unwrap().deps.push(ResolveEdge {
                    pkg_id: ws_id(target), name: "renamed".into(), kinds: vec![Some("dev".into())],
                });
                assert!(!leak(&meta), "dev-only {root} -> {target}");
                for kind in [None, Some("build".into())] {
                    let edge = meta.resolve_nodes.get_mut(&source).unwrap().deps.last_mut().unwrap();
                    edge.kinds = vec![Some("dev".into()), kind];
                    assert!(leak(&meta), "production {root} -> {target}");
                }
                meta.resolve_nodes.get_mut(&source).unwrap().deps.pop();
                meta.packages.get_mut(&source).unwrap().dependencies.push(DirectDep {
                    name: target.into(), kind: None, optional: false,
                });
                assert!(leak(&meta), "missing resolved edge for declared {root} -> {target}");
            }
        }
    }

    #[test]
    fn coupon_boundary_follows_build_paths_but_stops_at_a_dev_only_parent() {
        let mut meta = clean_m0_metadata();
        let reg = load_repo_budgets();
        let mut profile = clean_m0_profile();
        profile.edge_classes_allowed.push("dev".into());
        add_ws_pkg(&mut meta, "fpline-coupon", &[], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-lab", &[("fpline-coupon", &ws_id("fpline-coupon"))], &[], &[]);
        let svc = ws_id("fpline-service");
        meta.resolve_nodes.get_mut(&svc).unwrap().deps.push(ResolveEdge {
            pkg_id: ws_id("fpline-lab"), name: "lab".into(), kinds: vec![Some("dev".into())],
        });
        let leaks = |m: &CargoMetadata| eval(m, &profile, &reg).diagnostics.iter()
            .filter(|d| d.check == "check-layers::oracle_in_product_closure").count();
        assert_eq!(leaks(&meta), 0);
        meta.resolve_nodes.get_mut(&svc).unwrap().deps.last_mut().unwrap().kinds = vec![Some("build".into())];
        assert_eq!(leaks(&meta), 2);
    }

    #[test]
    fn prop_separately_profiled_dev_tool_leaves_product_clean() {
        let mut meta = clean_m0_metadata();
        let svc_id = ws_id("fpline-service");
        add_ws_pkg(&mut meta, "fpline-coupon", &[("fpline-service", &svc_id)], &[], &[]);
        assert_eq!(eval(&meta, &clean_m0_profile(), &load_repo_budgets()).verdict, "PASS");
    }

    #[test]
    fn prop_later_milestone_feature_in_m0_always_fails() {
        let reg = load_repo_budgets();
        for feat in ["m1", "m2", "m3", "m4", "m5", "m6", "role-scorer"] {
            let mut meta = clean_m0_metadata();
            meta.resolve_nodes.get_mut(&ws_id("fpline-service")).unwrap().features.push(feat.into());
            let p = make_profile("m0", "M0", &[("fpline-service", &["m0", feat]), ("fpline-runtime", &["m0"]), ("fpline-cli", &["m0"])]);
            assert_eq!(eval(&meta, &p, &reg).verdict, "FAIL", "feature `{feat}` in M0 must fail");
        }
    }

    #[test]
    fn neg_cross_package_feature_activation_caught() {
        let mut meta = clean_m0_metadata();
        let rt_id = ws_id("fpline-runtime");
        meta.resolve_nodes.get_mut(&rt_id).unwrap().features.push("extra-unified".into());
        add_ws_pkg(&mut meta, "fpline-coupon", &[("fpline-runtime", &rt_id)], &["pull-extra"], &[("pull-extra", &["fpline-runtime/extra-unified"])]);
        let r = eval(&meta, &clean_m0_profile(), &load_repo_budgets());
        assert!(r.diagnostics.iter().any(|d| d.check == "check-layers::cross_package_feature_activation" && d.activating_feature.as_deref().unwrap_or("").contains("fpline-coupon/pull-extra")));
    }

    #[test]
    fn helper_crates_in_layers_for_bd007() {
        let reg = load_repo_budgets();
        let ke = crates_in_layers(&reg, &[Layer::K, Layer::E]);
        assert_eq!(ke.len(), 44);
        assert!(ke.contains(&"fpline-claim".into()) && ke.contains(&"fpline-hydro".into()));
        let raw = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("registries/budgets.toml")).unwrap();
        assert_eq!(crate_layer_map(&load_budgets_from_str(&raw).unwrap()).len(), 75);
    }

    #[test]
    fn live_cargo_metadata_honors_profile_features_isolation() {
        // REVIEW-falsepass-4 3.3: m0 and m0-kill-fsql must produce distinct cargo metadata argv
        // with --no-default-features and exact --features tokens.
        let live_profiles = load_build_profiles(
            &Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("registries/build_profiles.toml"),
        )
        .expect("load live build_profiles.toml");
        let args_m0 = build_live_cargo_metadata_args(&live_profiles.profiles["m0"]);
        let args_kill = build_live_cargo_metadata_args(&live_profiles.profiles["m0-kill-fsql"]);
        assert_ne!(args_m0, args_kill, "m0 and m0-kill-fsql must not invoke identical cargo metadata");
        assert!(args_m0.iter().any(|a| a == "--no-default-features"));
        assert!(args_kill.iter().any(|a| a == "--no-default-features"));
        let joined_m0 = args_m0.join(" ");
        let joined_kill = args_kill.join(" ");
        assert!(joined_m0.contains("fpline-service/projection-fsqlite") && joined_m0.contains("fpline-projection/fsqlite"));
        assert!(joined_kill.contains("fpline-service/projection-segments") && joined_kill.contains("fpline-projection/segments-only"));

        // Execute real `cargo metadata` through `load_metadata_for_profile(..., allow_live_cargo = true)`
        // on a temporary virtual workspace with two mutually distinct optional path dependencies
        // enabled in `default = ["feat-fsql", "feat-seg"]`.
        let tmp = temp_test_dir("live-feats");
        for sub in ["app/src", "dep-fsql/src", "dep-seg/src"] {
            fs::create_dir_all(tmp.join(sub)).unwrap();
        }
        fs::write(tmp.join("Cargo.toml"), "[workspace]\nresolver = \"3\"\nmembers = [\"app\", \"dep-fsql\", \"dep-seg\"]\n").unwrap();
        fs::write(tmp.join("dep-fsql/Cargo.toml"), "[package]\nname = \"dep-fsql\"\nversion = \"0.1.0\"\nedition = \"2024\"\n").unwrap();
        fs::write(tmp.join("dep-fsql/src/lib.rs"), "pub fn f() {}\n").unwrap();
        fs::write(tmp.join("dep-seg/Cargo.toml"), "[package]\nname = \"dep-seg\"\nversion = \"0.1.0\"\nedition = \"2024\"\n").unwrap();
        fs::write(tmp.join("dep-seg/src/lib.rs"), "pub fn s() {}\n").unwrap();
        fs::write(
            tmp.join("app/Cargo.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
             [features]\ndefault = [\"feat-fsql\", \"feat-seg\"]\nfeat-fsql = [\"dep:dep-fsql\"]\nfeat-seg = [\"dep:dep-seg\"]\n\
             [dependencies]\ndep-fsql = { path = \"../dep-fsql\", optional = true }\ndep-seg = { path = \"../dep-seg\", optional = true }\n",
        ).unwrap();
        fs::write(tmp.join("app/src/lib.rs"), "pub fn run() {}\n").unwrap();
        fs::write(
            tmp.join("Cargo.lock"),
            r#"version = 4

[[package]]
name = "app"
version = "0.1.0"
dependencies = ["dep-fsql", "dep-seg"]

[[package]]
name = "dep-fsql"
version = "0.1.0"

[[package]]
name = "dep-seg"
version = "0.1.0"
"#,
        ).unwrap();

        let mk_prof = |id: &str, feat: &str| {
            let mut procs = BTreeMap::new();
            procs.insert("app".into(), ProcessSpec { os_user: "u".into(), role: "daemon".into(), package: "app".into(), uses_runtime: false, satellite: false });
            BuildProfile {
                id: id.into(),
                binaries: vec![],
                features: BTreeMap::from([("app".into(), vec![feat.into()])]),
                target_triple: "x86_64-unknown-linux-gnu".into(),
                milestone: "M0".into(),
                fallbacks: vec![],
                process: procs,
                edge_classes_allowed: vec!["normal".into(), "build".into()],
            }
        };
        let p_fsql = mk_prof("prof-fsql", "feat-fsql");
        let p_seg = mk_prof("prof-seg", "feat-seg");
        let (meta_fsql, inv_fsql) = load_metadata_for_profile(&p_fsql, &BTreeMap::new(), None, None, true, &tmp).expect("live metadata prof-fsql");
        let (meta_seg, inv_seg) = load_metadata_for_profile(&p_seg, &BTreeMap::new(), None, None, true, &tmp).expect("live metadata prof-seg");
        assert!(inv_fsql.contains("--no-default-features") && inv_fsql.contains("app/feat-fsql"));
        assert!(inv_seg.contains("--no-default-features") && inv_seg.contains("app/feat-seg"));

        let reach_names = |m: &CargoMetadata, p: &BuildProfile| -> BTreeSet<String> {
            let roots = select_profile_root_ids(m, p);
            reachable_resolved_ids(m, &roots, p)
                .into_iter()
                .filter_map(|id| m.packages.get(&id).map(|pkg| pkg.name.clone()))
                .collect()
        };
        let names_fsql = reach_names(&meta_fsql, &p_fsql);
        let names_seg = reach_names(&meta_seg, &p_seg);
        assert!(names_fsql.contains("dep-fsql") && !names_fsql.contains("dep-seg"), "prof-fsql leaked dep-seg: {names_fsql:?}");
        assert!(names_seg.contains("dep-seg") && !names_seg.contains("dep-fsql"), "prof-seg leaked dep-fsql: {names_seg:?}");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn neg_unapproved_hub_edge_adr_rejected_and_approved_accepted() {
        // REVIEW-falsepass-4 3.5: proposed, rejected, superseded, and statusless hub-edge ADRs
        // MUST NOT lift the §42.3 fpline-hub boundary deny; only approved/accepted ADRs may.
        let reg = load_repo_budgets();
        let mut meta = clean_m0_metadata();
        let profile = make_profile("m1", "M1", &[("fpline-service", &["m0", "m1"]), ("fpline-runtime", &["m0"]), ("fpline-cli", &["m0"])]);
        let (cl, tm, mon, fmt, fc, trf, hub) = (
            ws_id("fpline-claim"), ws_id("fpline-time"), ws_id("fpline-money"),
            ws_id("fpline-formats"), ws_id("fpline-forecast"), ws_id("fpline-tariff"), ws_id("fpline-hub"),
        );
        add_ws_pkg(&mut meta, "fpline-forecast", &[("fpline-claim", &cl)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-tariff", &[("fpline-claim", &cl), ("fpline-money", &mon), ("fpline-time", &tm)], &[], &[]);
        add_ws_pkg(&mut meta, "fpline-hub", &[("fpline-forecast", &fc), ("fpline-formats", &fmt), ("fpline-tariff", &trf)], &[], &[]);
        let svc = meta.resolve_nodes.get_mut(&ws_id("fpline-service")).unwrap();
        svc.features.push("m1".into());
        svc.deps.push(ResolveEdge { pkg_id: hub, name: "fpline_hub".into(), kinds: vec![None] });

        for (tag, md) in [
            ("proposed", "# ADR-HUB-001\n- **Status:** `proposed`\nfpline-hub-edge: fpline-tariff\n"),
            ("rejected", "# ADR-HUB-001\n- **Status:** `rejected`\nfpline-hub-edge: fpline-tariff\n"),
            ("superseded", "# ADR-HUB-001\n- **Status:** `superseded`\nfpline-hub-edge: fpline-tariff\n"),
            ("candidate", "# ADR-HUB-001\nStatus: implemented candidate\nfpline-hub-edge: fpline-tariff\n"),
            ("missing_status", "# ADR-HUB-001\nfpline-hub-edge: fpline-tariff\n"),
        ] {
            let tmp = temp_test_dir(&format!("hub-{tag}"));
            let adr_dir = tmp.join("adr");
            fs::create_dir_all(&adr_dir).unwrap();
            fs::write(adr_dir.join("ADR-HUB-001.md"), md).unwrap();
            let r = evaluate_profile_layers(&meta, &LayerEvalOptions {
                profile: &profile, invocation: "hub-adr-neg", registry: &reg,
                repo_root: &tmp, adr_dir: &adr_dir, check_contracts_on_disk: false,
            });
            assert!(
                r.diagnostics.iter().any(|d| d.check == "check-layers::forbidden_named_edge" && d.from_crate == "fpline-hub" && d.to_crate.as_deref() == Some("fpline-tariff")),
                "unapproved hub ADR `{tag}` must NOT lift fpline-hub -> fpline-tariff deny: {:?}",
                r.diagnostics
            );
            let _ = fs::remove_dir_all(&tmp);
        }

        // Approved ADR lifts the specific fpline-tariff edge.
        let tmp_ok = temp_test_dir("hub-approved");
        let adr_dir = tmp_ok.join("adr");
        fs::create_dir_all(&adr_dir).unwrap();
        fs::write(adr_dir.join("ADR-HUB-001.md"), "# ADR-HUB-001\n- **Status:** `approved`\nfpline-hub-edge: fpline-tariff\n").unwrap();
        let r_ok = evaluate_profile_layers(&meta, &LayerEvalOptions {
            profile: &profile, invocation: "hub-adr-ok", registry: &reg,
            repo_root: &tmp_ok, adr_dir: &adr_dir, check_contracts_on_disk: false,
        });
        assert!(
            !r_ok.diagnostics.iter().any(|d| d.check == "check-layers::forbidden_named_edge" && d.from_crate == "fpline-hub"),
            "approved hub ADR should lift fpline-hub -> fpline-tariff: {:?}",
            r_ok.diagnostics
        );
        let _ = fs::remove_dir_all(&tmp_ok);
    }

    #[test]
    fn neg_unapproved_or_insufficient_budget_amend_adr_rejected() {
        // REVIEW-falsepass-4 3.5: BUDGET-AMEND ADRs require approved status and sufficient proposed_kloc.
        let mk = |status: &str, prop_line: &str| -> Option<ParsedBudgetAmendAdr> {
            let md = format!(
                "# `BUDGET-AMEND-009`\n- **Record ID:** `BUDGET-AMEND-009`\n- **Status:** `{status}`\n\
                 - **Crate:** `fpline-units`\n- **Current kLOC:** `10.0`\n{prop_line}\
                 - **Raise-or-Split:** `raise`\n- **Consuming beads affected:** `BD-014`\n\n## Reason\nDetails.\n"
            );
            parse_budget_amend_adr(&md, Path::new("BUDGET-AMEND-009.md"))
        };
        for status in ["proposed", "rejected", "superseded"] {
            assert!(!mk(status, "- **Proposed kLOC:** `11.0`\n").unwrap().is_valid_amendment());
        }
        assert!(mk("implemented candidate", "- **Proposed kLOC:** `11.0`\n").is_none());
        assert!(!mk("approved", "").unwrap().is_valid_amendment(), "missing Proposed kLOC must be invalid");
        let oversized = mk("approved", "- **Proposed kLOC:** `100000000000000000.0`\n").unwrap();
        assert!(oversized.proposed_kloc.is_some());
        assert!(!oversized.is_valid_amendment());
        assert!(!oversized.covers_measured_loc(10_500, 10.0));

        let tiny = mk("approved", "- **Proposed kLOC:** `0.1`\n").unwrap();
        assert!(tiny.is_valid_amendment());
        assert!(!tiny.covers_measured_loc(10_500, 10.0), "Proposed kLOC 0.1 must NOT cover 10,500 LOC");

        let ok = mk("approved", "- **Proposed kLOC:** `11.0`\n").unwrap();
        assert!(ok.covers_measured_loc(10_500, 10.0));
        assert!(!ok.covers_measured_loc(11_100, 10.0));
    }
}
