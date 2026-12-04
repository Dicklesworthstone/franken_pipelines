#![forbid(unsafe_code)]

//! BD-007: `xtask check-flags` — static enforcement of the ten D-02 hard-false flags
//! (§6.5, ADR-LEAD-01, INV-CORE-06, INV-SUB-27, MOR C049/C118, GATE-CORE-02/M0/static,
//! static `filing_claim` forwarding to GATE-FILE-04 / BD-091, REVIEW-falsepass-9 F7.1–F7.3).
//!
//! Inverted deny-by-default rule (F7.1/F7.2): ANY occurrence of the ten canonical flag names
//! (identifiers, string literals, raw strings, `env!`/`option_env!`, `#[arg(env=.. / long=..)]`,
//! serde attributes, `concat!`, kebab-case, SCREAMING_SNAKE_CASE, PascalCase, or config files
//! under a crate) is a violation anywhere in product crate source. The ONLY exemption is an
//! exact structural allow-list inside `fpline-envelope` for zero-sized `HardFalse` definitions,
//! literal `HardFalse` initializers, and read-only `&HardFalse` getters, plus branch-free JSON
//! schema declarations that pin canonical flag properties to `false`. Retired aliases are
//! rejected unconditionally everywhere (including `fpline-envelope`).
//!
//! Std-only; reuses `crate::{hash, json, rust_scan, toml_lite}`, `crate::check_deps`,
//! `crate::check_layers`, and `crate::check_cx`. Emits CI diagnostics only (never `FPLINE-REF-*`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::check_cx::{jnum, jobj, jstr, jstr_arr};
use crate::check_deps::{BuildProfilesManifest, MetaPackage, parse_build_profiles_toml, parse_cargo_metadata_json};
use crate::check_layers::{inactive_profile_row, is_first_party_pkg, reachable_resolved_ids, require_all_profile_roots, select_profile_root_ids};
use crate::check_stack_lock::verify_live_profile_invocation;
use crate::hash::blake3::prefixed_digest as blake3_digest;
use crate::json::{self, Json};
use crate::profile_activation::load_locked_workspace_metadata;
use crate::rust_scan::{collect_crate_all_rs_files, collect_crate_config_files, parse_rust_string_literal, resolve_contained_path, sort_directory_entries};
use crate::toml_lite::{self, Value as TomlValue};

/// Pinned BLAKE3 digest of `data/golden/bd-007/flags-6.5.toml`.
pub const PINNED_FLAGS_GOLDEN_BLAKE3: &str =
    "blake3:400b46db4e68234cd718ea50f55e31f596e3a79e6e8b59dc49abb108e57099f2";

/// The ten canonical D-02 hard-false flags in exact §6.5 order (ADR-LEAD-01).
pub const CANONICAL_FLAGS_6_5: [&str; 10] = [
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
];

/// Retired aliases from `REGISTRIES.md` §5 mapped to their canonical spelling.
pub const CANONICAL_RETIRED_ALIASES: [(&str, &str); 3] = [
    ("return_to_service_authorized", "return_to_service"),
    ("hca_designation_of_record", "hca_designation"),
    ("leak_absence_claim", "no_leak_claim"),
];

// ============================================================================
// Shared Compact Std-Only Rust Lexer & Workspace Crate Discovery (BD-007)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TokKind {
    Ident(String),
    Str(String),
    PathSep,
    Arrow,
    EqEq,
    Ne,
    Le,
    Ge,
    Punct(char),
}

#[derive(Debug, Clone)]
pub(crate) struct Tok {
    pub(crate) kind: TokKind,
    pub(crate) line: usize,
    pub(crate) col: usize,
}

fn is_id_start(c: char) -> bool { c == '_' || c.is_alphabetic() }
fn is_id_cont(c: char) -> bool { c == '_' || c.is_alphanumeric() }

/// Lexes Rust source into identifiers, decoded string literals, and punctuation tokens,
/// skipping `//` and nested `/* */` comments and char literals without confusing `'a` lifetimes.
pub(crate) fn lex_rust(src: &str) -> Vec<Tok> {
    let cs: Vec<char> = src.chars().collect();
    let (n, mut i, mut line, mut col) = (cs.len(), 0usize, 1usize, 1usize);
    let mut out = Vec::new();
    let step = |i: &mut usize, line: &mut usize, col: &mut usize| -> Option<char> {
        let ch = *cs.get(*i)?;
        *i += 1;
        if ch == '\n' { *line += 1; *col = 1; } else { *col += 1; }
        Some(ch)
    };
    while i < n {
        let ch = cs[i];
        if ch.is_whitespace() { step(&mut i, &mut line, &mut col); continue; }
        if ch == '/' && cs.get(i + 1) == Some(&'/') {
            while i < n && cs[i] != '\n' { step(&mut i, &mut line, &mut col); }
            continue;
        }
        if ch == '/' && cs.get(i + 1) == Some(&'*') {
            step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col);
            let mut depth = 1usize;
            while i < n && depth > 0 {
                if cs[i] == '/' && cs.get(i + 1) == Some(&'*') {
                    depth += 1; step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col);
                } else if cs[i] == '*' && cs.get(i + 1) == Some(&'/') {
                    depth -= 1; step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col);
                } else { step(&mut i, &mut line, &mut col); }
            }
            continue;
        }
        // Raw strings: r"...", r#"..."#, br#"..."#, cr#"..."#
        let raw_pre = match (cs.get(i), cs.get(i + 1)) {
            (Some(&'r'), _) => Some(1),
            (Some(&'b' | &'c'), Some(&'r')) => Some(2),
            _ => None,
        };
        if let Some(plen) = raw_pre {
            let mut h = 0usize;
            while cs.get(i + plen + h) == Some(&'#') { h += 1; }
            if cs.get(i + plen + h) == Some(&'"') {
                let (tl, tc) = (line, col);
                for _ in 0..(plen + h + 1) { step(&mut i, &mut line, &mut col); }
                let mut s = String::new();
                while i < n {
                    if cs[i] == '"' && (0..h).all(|k| cs.get(i + 1 + k) == Some(&'#')) {
                        for _ in 0..(1 + h) { step(&mut i, &mut line, &mut col); }
                        break;
                    }
                    if let Some(c) = step(&mut i, &mut line, &mut col) { s.push(c); }
                }
                out.push(Tok { kind: TokKind::Str(s), line: tl, col: tc });
                continue;
            }
        }
        // Normal / byte / C string literal
        if ch == '"' || (matches!(ch, 'b' | 'c') && cs.get(i + 1) == Some(&'"')) {
            let (tl, tc) = (line, col);
            if ch != '"' { step(&mut i, &mut line, &mut col); }
            let start = i;
            step(&mut i, &mut line, &mut col);
            while i < n {
                if cs[i] == '\\' {
                    step(&mut i, &mut line, &mut col);
                    step(&mut i, &mut line, &mut col);
                } else if cs[i] == '"' {
                    step(&mut i, &mut line, &mut col);
                    break;
                } else {
                    step(&mut i, &mut line, &mut col);
                }
            }
            let literal: String = cs[start..i].iter().collect();
            let s = parse_rust_string_literal(&literal).unwrap_or(literal);
            out.push(Tok { kind: TokKind::Str(s), line: tl, col: tc });
            continue;
        }
        // Char / byte-char literal or lifetime
        if (ch == 'b' && cs.get(i + 1) == Some(&'\'')) || ch == '\'' {
            if ch == 'b' { step(&mut i, &mut line, &mut col); }
            let is_char = cs.get(i + 1) == Some(&'\\')
                || (matches!(cs.get(i + 1), Some(&c) if c != '\'' && c != '\n' && c != '\r')
                    && cs.get(i + 2) == Some(&'\''));
            step(&mut i, &mut line, &mut col);
            if is_char {
                while i < n {
                    let c = step(&mut i, &mut line, &mut col).unwrap_or('\n');
                    if c == '\\' { step(&mut i, &mut line, &mut col); }
                    else if c == '\'' || c == '\n' { break; }
                }
            } else if i < n && is_id_start(cs[i]) {
                while i < n && is_id_cont(cs[i]) { step(&mut i, &mut line, &mut col); }
            }
            continue;
        }
        // Raw identifier r#ident or normal identifier
        if (ch == 'r' && cs.get(i + 1) == Some(&'#') && cs.get(i + 2).copied().is_some_and(is_id_start))
            || is_id_start(ch)
        {
            let (tl, tc) = (line, col);
            if ch == 'r' && cs.get(i + 1) == Some(&'#') {
                step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col);
            }
            let mut id = String::new();
            while i < n && is_id_cont(cs[i]) {
                if let Some(c) = step(&mut i, &mut line, &mut col) { id.push(c); }
            }
            out.push(Tok { kind: TokKind::Ident(id), line: tl, col: tc });
            continue;
        }
        let (tl, tc) = (line, col);
        let two = match (ch, cs.get(i + 1)) {
            (':', Some(&':')) => Some(TokKind::PathSep),
            ('-', Some(&'>')) => Some(TokKind::Arrow),
            ('=', Some(&'=')) => Some(TokKind::EqEq),
            ('!', Some(&'=')) => Some(TokKind::Ne),
            ('<', Some(&'=')) => Some(TokKind::Le),
            ('>', Some(&'=')) => Some(TokKind::Ge),
            _ => None,
        };
        if let Some(kind) = two {
            step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col);
            out.push(Tok { kind, line: tl, col: tc });
        } else {
            step(&mut i, &mut line, &mut col);
            out.push(Tok { kind: TokKind::Punct(ch), line: tl, col: tc });
        }
    }
    out
}

/// Discovers packages under `repo_root/crates/*`. A workspace can omit the `crates` directory.
pub(crate) fn discover_crate_roots(root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let crates_dir = root.join("crates");
    match fs::symlink_metadata(&crates_dir) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let metadata = fs::metadata(root)
                .map_err(|e| format!("failed to inspect workspace root {}: {e}", root.display()))?;
            if metadata.is_dir() {
                return Ok(Vec::new());
            }
            return Err(format!("workspace root {} is not a directory", root.display()));
        }
        Err(e) => return Err(format!("failed to inspect {}: {e}", crates_dir.display())),
    }
    resolve_contained_path(root, &crates_dir)?;
    let entries = fs::read_dir(&crates_dir)
        .map_err(|e| format!("failed to read {}: {e}", crates_dir.display()))?;
    let paths = sort_directory_entries(entries.map(|entry| entry.map(|entry| entry.path())))
        .map_err(|e| format!("failed to enumerate {}: {e}", crates_dir.display()))?;

    let mut crates = BTreeMap::new();
    for path in paths {
        let metadata = fs::metadata(&path)
            .map_err(|e| format!("failed to inspect crate entry {}: {e}", path.display()))?;
        if !metadata.is_dir() {
            continue;
        }
        let manifest = path.join("Cargo.toml");
        resolve_contained_path(root, &path)?;
        let checked_manifest = resolve_contained_path(&path, &manifest)?;
        let text = fs::read_to_string(checked_manifest)
            .map_err(|e| format!("failed to read crate manifest {}: {e}", manifest.display()))?;
        let doc = toml_lite::parse(&text)
            .map_err(|e| format!("failed to parse crate manifest {}: {e}", manifest.display()))?;
        let name = doc.root.get("package").and_then(TomlValue::as_table)
            .and_then(|package| package.get("name")).and_then(TomlValue::as_str)
            .filter(|name| !name.trim().is_empty())
            .ok_or_else(|| format!("missing or invalid package.name in crate manifest {}", manifest.display()))?;
        if let Some(previous) = crates.insert(name.to_owned(), path) {
            return Err(format!("duplicate crate package {name} in {} and {}",
                previous.join("Cargo.toml").display(), manifest.display()));
        }
    }
    Ok(crates.into_iter().collect())
}

pub(crate) fn find_matching(lex: &[Tok], open_idx: usize, open: char, close: char) -> usize {
    let (mut depth, mut i) = (0usize, open_idx);
    while i < lex.len() {
        match lex[i].kind {
            TokKind::Punct(c) if c == open => depth += 1,
            TokKind::Punct(c) if c == close => {
                depth = depth.saturating_sub(1);
                if depth == 0 { return i; }
            }
            _ => {}
        }
        i += 1;
    }
    lex.len().saturating_sub(1)
}

// ============================================================================
// Flag Source Resolution (REGISTRIES.md §5 bootstrap vs registries/flags.toml)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagTable {
    pub flags: Vec<String>,
    pub retired_aliases: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParityReport {
    pub ok: bool,
    pub missing: Vec<String>,
    pub extra: Vec<String>,
    pub alias_drift: Vec<String>,
    pub compared_against: String,
}

#[derive(Debug, Clone)]
pub struct LoadedFlagSource {
    pub source_kind: &'static str,
    pub source_path: String,
    pub source_digest: String,
    pub ordered_flags_6_5: Vec<String>,
    pub scan_flags: BTreeSet<String>,
    pub scan_aliases: BTreeMap<String, String>,
    pub parity: ParityReport,
}

fn record_retired_alias(aliases: &mut BTreeMap<String, String>, alias: &str, canonical: &str) -> Result<(), String> {
    if let Some(existing) = aliases.get(alias) {
        if existing != canonical {
            let (first, second) = if existing.as_str() < canonical { (existing.as_str(), canonical) } else { (canonical, existing.as_str()) };
            return Err(format!("conflicting retired alias `{alias}` maps to both `{first}` and `{second}`"));
        }
    } else {
        aliases.insert(alias.to_owned(), canonical.to_owned());
    }
    Ok(())
}

/// Parses `planning/draft/REGISTRIES.md` §5 ("## 5. Hard-false flags") markdown table.
pub fn parse_flags_from_registries_md(md: &str) -> Result<FlagTable, String> {
    let mut in_sec = false;
    let mut flags = Vec::new();
    let mut retired_aliases = BTreeMap::new();
    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("## 5.") && trimmed.to_ascii_lowercase().contains("hard-false flags") {
            in_sec = true;
            continue;
        }
        if in_sec && trimmed.starts_with("## ") { break; }
        if !in_sec || !trimmed.starts_with('|') { continue; }
        let cols: Vec<&str> = trimmed.trim_matches('|').split('|').map(str::trim).collect();
        if cols.len() < 3 || cols[0].parse::<usize>().is_err() { continue; }
        let Some(flag_name) = extract_backticked(cols[1]).into_iter().next() else { continue };
        if flags.contains(&flag_name) {
            return Err(format!("duplicate canonical flag `{flag_name}`"));
        }
        for alias in extract_backticked(cols[2]) {
            if alias != flag_name && alias.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                record_retired_alias(&mut retired_aliases, &alias, &flag_name)?;
            }
        }
        flags.push(flag_name);
    }
    if flags.is_empty() {
        return Err("no hard-false flags parsed from REGISTRIES.md §5".to_owned());
    }
    Ok(FlagTable { flags, retired_aliases })
}

fn extract_backticked(cell: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = cell;
    while let Some(a) = rest.find('`') {
        let after = &rest[a + 1..];
        let Some(b) = after.find('`') else { break };
        let token = after[..b].trim();
        if !token.is_empty() { out.push(token.to_owned()); }
        rest = &after[b + 1..];
    }
    out
}

/// Parses `registries/flags.toml` or `data/golden/bd-007/flags-6.5.toml` via shared `toml_lite`.
pub fn parse_flags_from_toml(src: &str) -> Result<FlagTable, String> {
    let doc = toml_lite::parse(src)?;
    let mut flags = Vec::new();
    let mut retired_aliases = BTreeMap::new();
    let arr = doc.root.get("flag").and_then(TomlValue::as_array)
        .ok_or_else(|| "flags TOML missing `[[flag]]` array".to_owned())?;
    for item in arr {
        let tbl = item.as_table().ok_or_else(|| "[[flag]] entry must be a table".to_owned())?;
        let name = tbl.get("name").and_then(TomlValue::as_str)
            .ok_or_else(|| "[[flag]] missing string `name`".to_owned())?.to_owned();
        if flags.contains(&name) {
            return Err(format!("duplicate canonical flag `{name}`"));
        }
        if let Some(aliases) = tbl.get("retired_aliases").and_then(TomlValue::as_array) {
            for a in aliases {
                if let Some(s) = a.as_str() {
                    record_retired_alias(&mut retired_aliases, s, &name)?;
                }
            }
        }
        flags.push(name);
    }
    if let Some(arr) = doc.root.get("retired_alias").and_then(TomlValue::as_array) {
        for item in arr {
            if let Some(tbl) = item.as_table()
                && let (Some(a), Some(c)) = (
                    tbl.get("alias").and_then(TomlValue::as_str),
                    tbl.get("canonical").and_then(TomlValue::as_str),
                )
            {
                record_retired_alias(&mut retired_aliases, a, c)?;
            }
        }
    }
    if flags.is_empty() {
        return Err("flags TOML declared zero [[flag]] entries".to_owned());
    }
    Ok(FlagTable { flags, retired_aliases })
}

pub fn load_flag_table_file(path: &Path) -> Result<(FlagTable, String, &'static str), String> {
    let bytes = fs::read(path).map_err(|e| format!("failed to read `{}`: {e}", path.display()))?;
    let digest = blake3_digest(&bytes);
    let text = String::from_utf8(bytes).map_err(|e| format!("non-UTF-8 `{}`: {e}", path.display()))?;
    if path.extension().and_then(|e| e.to_str()) == Some("toml") {
        Ok((parse_flags_from_toml(&text)?, digest, "flags_toml"))
    } else {
        Ok((parse_flags_from_registries_md(&text)?, digest, "registries_md_bootstrap"))
    }
}

pub fn resolve_flag_source(
    root: &Path,
    explicit_flags: Option<&Path>,
    compare_path: Option<&Path>,
) -> Result<LoadedFlagSource, String> {
    let chosen = if let Some(p) = explicit_flags {
        p.to_path_buf()
    } else if root.join("registries/flags.toml").is_file() {
        root.join("registries/flags.toml")
    } else {
        root.join("planning/draft/REGISTRIES.md")
    };
    let (active, source_digest, source_kind) = load_flag_table_file(&chosen)?;

    let expected_set: BTreeSet<String> = CANONICAL_FLAGS_6_5.iter().map(|s| (*s).to_owned()).collect();
    let active_set: BTreeSet<String> = active.flags.iter().cloned().collect();
    let mut missing: Vec<String> = expected_set.difference(&active_set).cloned().collect();
    let mut extra: Vec<String> = active_set.difference(&expected_set).cloned().collect();
    let mut compared_against = "plan:6.5-d02".to_owned();

    let mut scan_flags: BTreeSet<String> = active_set.union(&expected_set).cloned().collect();
    let expected_aliases: BTreeMap<String, String> = CANONICAL_RETIRED_ALIASES
        .iter()
        .map(|(a, c)| ((*a).to_owned(), (*c).to_owned()))
        .collect();
    let mut alias_drift = Vec::new();
    let mut check_aliases = |table: &FlagTable, path: &Path| {
        for alias in expected_aliases.keys().chain(table.retired_aliases.keys()).collect::<BTreeSet<_>>() {
            let expected = expected_aliases.get(alias);
            let found = table.retired_aliases.get(alias);
            if found != expected {
                alias_drift.push(format!("{}: alias {alias} expected {expected:?}, found {found:?}", path.display()));
            }
        }
    };
    check_aliases(&active, &chosen);
    let mut scan_aliases = expected_aliases.clone();
    for (a, c) in &active.retired_aliases {
        scan_aliases.entry(a.clone()).or_insert_with(|| c.clone());
    }

    if let Some(cmp_p) = compare_path {
        let (cmp_tbl, _, _) = load_flag_table_file(cmp_p)?;
        check_aliases(&cmp_tbl, cmp_p);
        let cmp_set: BTreeSet<String> = cmp_tbl.flags.iter().cloned().collect();
        for m in cmp_set.difference(&active_set) {
            if !missing.contains(m) { missing.push(m.clone()); }
        }
        for e in active_set.difference(&cmp_set) {
            if !extra.contains(e) { extra.push(e.clone()); }
        }
        for f in cmp_set { scan_flags.insert(f); }
        for (a, c) in cmp_tbl.retired_aliases { scan_aliases.entry(a).or_insert(c); }
        compared_against = cmp_p.display().to_string();
    }
    missing.sort();
    extra.sort();

    let mut ordered_flags_6_5: Vec<String> = CANONICAL_FLAGS_6_5
        .iter()
        .filter(|f| active_set.contains(**f))
        .map(|s| (*s).to_owned())
        .collect();
    for e in &extra { ordered_flags_6_5.push(e.clone()); }

    Ok(LoadedFlagSource {
        source_kind,
        source_path: chosen.display().to_string(),
        source_digest,
        ordered_flags_6_5,
        scan_flags,
        scan_aliases,
        parity: ParityReport {
            ok: missing.is_empty() && extra.is_empty() && alias_drift.is_empty(),
            missing,
            extra,
            alias_drift,
            compared_against,
        },
    })
}

// ============================================================================
// Inverted Static Flag Enforcement Scanner (F7.1 & F7.2)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FlagViolation {
    pub crate_name: String,
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub code: String,
    pub symbol: String,
    pub canonical: String,
    pub detail: String,
}

impl FlagViolation {
    pub fn to_json_value(&self) -> Json {
        jobj(vec![
            ("canonical", jstr(&self.canonical)),
            ("code", jstr(&self.code)),
            ("col", jnum(self.col)),
            ("crate", jstr(&self.crate_name)),
            ("detail", jstr(&self.detail)),
            ("file", jstr(&self.file)),
            ("line", jnum(self.line)),
            ("symbol", jstr(&self.symbol)),
        ])
    }
}

/// Normalizes snake_case, kebab-case, SCREAMING_SNAKE_CASE, and CamelCase/PascalCase
/// (including consecutive-capital acronyms like `HCADesignation` -> `hca_designation` and
/// `MAOPOfRecordClaim` -> `maop_of_record_claim`) into lowercase underscore-separated words.
fn normalize_snake(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len() + 4);
    let mut prev_is_lower_or_digit = false;
    let mut prev_is_upper = false;
    let mut prev_is_sep = true;
    for (idx, &ch) in chars.iter().enumerate() {
        if ch.is_ascii_alphanumeric() {
            let next_is_lower = chars.get(idx + 1).is_some_and(char::is_ascii_lowercase);
            if ch.is_ascii_uppercase()
                && !prev_is_sep
                && (prev_is_lower_or_digit || (prev_is_upper && next_is_lower))
            {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
            prev_is_lower_or_digit = ch.is_ascii_lowercase() || ch.is_ascii_digit();
            prev_is_upper = ch.is_ascii_uppercase();
            prev_is_sep = false;
        } else if !prev_is_sep {
            out.push('_');
            prev_is_lower_or_digit = false;
            prev_is_upper = false;
            prev_is_sep = true;
        }
    }
    out.trim_matches('_').to_owned()
}

/// Returns split points inside all-capital words. A capital followed by a
/// lowercase letter starts a new word, as in `XRay`.
fn capital_word_splits(raw: &str) -> impl Iterator<Item = usize> + '_ {
    let bytes = raw.as_bytes();
    bytes.windows(2).enumerate().filter_map(move |(idx, pair)| {
        (pair[0].is_ascii_uppercase()
            && pair[1].is_ascii_uppercase()
            && !bytes.get(idx + 2).is_some_and(u8::is_ascii_lowercase))
        .then_some(idx + 1)
    })
}

fn contains_word_bounded_needle(norm: &str, needle: &str) -> bool {
    if norm == needle { return true; }
    let bytes = norm.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = norm[start..].find(needle) {
        let abs = start + pos;
        let end = abs + needle.len();
        let left_ok = abs == 0 || bytes[abs - 1] == b'_';
        let right_ok = end == bytes.len() || bytes[end] == b'_';
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

/// Finds all retired aliases and canonical flags referenced inside `text` across
/// snake_case, kebab-case, SCREAMING_SNAKE_CASE, PascalCase, and env-prefixed forms.
/// Returns `(is_retired_alias, matched_symbol, canonical_flag)`.
fn match_flags_in_text(
    text: &str,
    scan_flags: &BTreeSet<String>,
    retired_aliases: &BTreeMap<String, String>,
) -> Vec<(bool, String, String)> {
    let norm = normalize_snake(text);
    if norm.is_empty() { return Vec::new(); }
    let mut hits = Vec::new();
    let mut matched_alias_spans: Vec<&str> = Vec::new();
    for (alias, canon) in retired_aliases {
        if contains_word_bounded_needle(&norm, alias) {
            hits.push((true, alias.clone(), canon.clone()));
            matched_alias_spans.push(alias.as_str());
        }
    }
    for flag in scan_flags {
        // Avoid double-reporting `return_to_service` when `return_to_service_authorized` matched.
        if matched_alias_spans.iter().any(|a| contains_word_bounded_needle(a, flag)) {
            continue;
        }
        if contains_word_bounded_needle(&norm, flag) {
            hits.push((false, flag.clone(), flag.clone()));
        }
    }
    hits
}

/// Checks `[path::]* HardFalse` followed IMMEDIATELY by `,` or `}` (rejecting `HardFalse(true)`,
/// `HardFalse::from(true)`, `HardFalse<bool>`, `HardFalse { .. }`, etc.).
fn exact_unit_hardfalse_before_delim(lex: &[Tok], start: usize) -> bool {
    let mut r = start;
    if lex.get(r).is_some_and(|t| t.kind == TokKind::PathSep) { r += 1; }
    while lex.get(r).is_some_and(|t| matches!(t.kind, TokKind::Ident(_)))
        && lex.get(r + 1).is_some_and(|t| t.kind == TokKind::PathSep)
    {
        r += 2;
    }
    matches!(lex.get(r).map(|t| &t.kind), Some(TokKind::Ident(rhs)) if rhs == "HardFalse")
        && matches!(lex.get(r + 1).map(|t| &t.kind), Some(TokKind::Punct(',' | '}')))
}

/// Collects the EXACT token indices inside `fpline-envelope` that are structurally proven
/// to be zero-sized `HardFalse` field definitions, literal `HardFalse` unit initializers,
/// or read-only `fn <flag>(&self) -> &HardFalse { &self.<flag> }` getters (F7.2).
fn compute_envelope_structural_allowlist(
    toks: &[Tok],
    scan_flags: &BTreeSet<String>,
) -> (BTreeSet<usize>, Vec<(usize, usize, String)>) {
    let mut allowed = BTreeSet::new();
    let mut structural_errors = Vec::new();

    // 1. Verify any `struct HardFalse` definition in this file is a zero-sized unit struct,
    //    and reject ANY non-unit definition or shadowing of `HardFalse`:
    //    `type HardFalse = ...`, `enum`/`union`/`trait`/`fn HardFalse`, `use ... as HardFalse`,
    //    `let`/`const`/`static` and loop bindings, or `HardFalse: <Type>` parameter/field bindings.
    let mut in_impl_header = false;
    for (i, token) in toks.iter().enumerate() {
        match &token.kind {
            TokKind::Ident(word) if word == "impl" => in_impl_header = true,
            TokKind::Punct('{' | '}' | ';') => in_impl_header = false,
            _ => {}
        }
        if matches!(&toks[i].kind, TokKind::Ident(kw) if kw == "struct")
            && let Some(Tok { kind: TokKind::Ident(name), line, col }) = toks.get(i + 1)
            && name == "HardFalse"
            && toks.get(i + 2).is_none_or(|t| t.kind != TokKind::Punct(';'))
        {
            structural_errors.push((*line, *col, "HardFalse in fpline-envelope must be a zero-sized unit struct `struct HardFalse;`".to_owned()));
        }
        if matches!(&toks[i].kind, TokKind::Ident(kw) if matches!(kw.as_str(), "type" | "enum" | "union" | "trait" | "fn"))
            && let Some(Tok { kind: TokKind::Ident(name), line, col }) = toks.get(i + 1)
            && name == "HardFalse"
        {
            structural_errors.push((*line, *col, "non-unit-struct `HardFalse` declaration (`type`/`enum`/`union`/`trait`/`fn`) is forbidden inside `fpline-envelope`".to_owned()));
        }
        if matches!(&toks[i].kind, TokKind::Ident(kw) if kw == "as")
            && let Some(Tok { kind: TokKind::Ident(name), line, col }) = toks.get(i + 1)
            && name == "HardFalse"
        {
            structural_errors.push((*line, *col, "aliasing `... as HardFalse` is forbidden inside `fpline-envelope`".to_owned()));
        }
        if let TokKind::Ident(kw) = &token.kind
            && matches!(kw.as_str(), "let" | "const" | "static" | "for")
        {
            let mut k = i + 1;
            if toks.get(k).is_some_and(|t| matches!(&t.kind, TokKind::Ident(m) if m == "mut")) { k += 1; }
            // A trait impl target is followed by the body or a where clause.
            // A loop binding (including `mut` or an `@` pattern) does not have that shape.
            let trait_impl_target = kw == "for"
                && in_impl_header
                && k == i + 1
                && toks.get(k + 1).is_some_and(|t| {
                    t.kind == TokKind::Punct('{')
                        || matches!(&t.kind, TokKind::Ident(word) if word == "where")
                });
            if let Some(Tok { kind: TokKind::Ident(name), line, col }) = toks.get(k)
                && name == "HardFalse"
                && !trait_impl_target
            {
                structural_errors.push((*line, *col, "shadowing `HardFalse` binding is forbidden inside `fpline-envelope`".to_owned()));
            }
        }
        if let TokKind::Ident(name) = &toks[i].kind
            && name == "HardFalse"
            && toks.get(i + 1).is_some_and(|t| t.kind == TokKind::Punct(':'))
            && i.checked_sub(1)
                .and_then(|p| toks.get(p))
                .is_none_or(|t| !matches!(&t.kind, TokKind::Ident(w) if w == "where"))
        {
            structural_errors.push((toks[i].line, toks[i].col, "typed parameter/field/binding `HardFalse: ...` shadowing `HardFalse` is forbidden inside `fpline-envelope`".to_owned()));
        }
    }
    if !structural_errors.is_empty() {
        return (allowed, structural_errors);
    }

    // 2. Allow exact `pub struct <Name> { ... <flag>: [path::]HardFalse, ... }` field definitions.
    let mut i = 0;
    while i < toks.len() {
        if matches!(&toks[i].kind, TokKind::Ident(kw) if kw == "struct")
            && toks.get(i + 1).is_some_and(|t| matches!(t.kind, TokKind::Ident(_)))
        {
            let mut k = i + 2;
            while k < toks.len() && !matches!(toks[k].kind, TokKind::Punct('{') | TokKind::Punct('(') | TokKind::Punct(';')) {
                k += 1;
            }
            if k < toks.len() && toks[k].kind == TokKind::Punct('{') {
                let close = find_matching(toks, k, '{', '}');
                let mut m = k + 1;
                while m < close {
                    if let TokKind::Ident(id) = &toks[m].kind
                        && scan_flags.contains(id)
                        && toks.get(m + 1).is_some_and(|t| t.kind == TokKind::Punct(':'))
                        && exact_unit_hardfalse_before_delim(toks, m + 2)
                    {
                        allowed.insert(m);
                    }
                    m += 1;
                }
                i = close + 1;
                continue;
            }
        }
        // 3. Allow exact `fn <flag>(&self) -> &HardFalse { &self.<flag> }` read-only getters.
        if matches!(&toks[i].kind, TokKind::Ident(kw) if kw == "fn")
            && let Some(Tok { kind: TokKind::Ident(fname), .. }) = toks.get(i + 1)
            && scan_flags.contains(fname)
            && toks.get(i + 2).is_some_and(|t| t.kind == TokKind::Punct('('))
            && toks.get(i + 3).is_some_and(|t| t.kind == TokKind::Punct('&'))
            && toks.get(i + 4).is_some_and(|t| matches!(&t.kind, TokKind::Ident(s) if s == "self"))
            && toks.get(i + 5).is_some_and(|t| t.kind == TokKind::Punct(')'))
            && toks.get(i + 6).is_some_and(|t| t.kind == TokKind::Arrow)
            && toks.get(i + 7).is_some_and(|t| t.kind == TokKind::Punct('&'))
        {
            let mut r = i + 8;
            while toks.get(r).is_some_and(|t| matches!(t.kind, TokKind::Ident(_)))
                && toks.get(r + 1).is_some_and(|t| t.kind == TokKind::PathSep)
            {
                r += 2;
            }
            if toks.get(r).is_some_and(|t| matches!(&t.kind, TokKind::Ident(h) if h == "HardFalse"))
                && toks.get(r + 1).is_some_and(|t| t.kind == TokKind::Punct('{'))
                && toks.get(r + 2).is_some_and(|t| t.kind == TokKind::Punct('&'))
                && toks.get(r + 3).is_some_and(|t| matches!(&t.kind, TokKind::Ident(s) if s == "self"))
                && toks.get(r + 4).is_some_and(|t| t.kind == TokKind::Punct('.'))
                && toks.get(r + 5).is_some_and(|t| matches!(&t.kind, TokKind::Ident(f2) if f2 == fname))
                && toks.get(r + 6).is_some_and(|t| t.kind == TokKind::Punct('}'))
            {
                allowed.insert(i + 1);
                allowed.insert(r + 5);
                i = r + 7;
                continue;
            }
        }
        // 4. Allow exact literal `<flag>: [path::]HardFalse` inside a struct initializer (`{` or `,` before `<flag>`).
        if let TokKind::Ident(id) = &toks[i].kind
            && scan_flags.contains(id)
            && i > 0
            && matches!(toks[i - 1].kind, TokKind::Punct('{' | ','))
            && toks.get(i + 1).is_some_and(|t| t.kind == TokKind::Punct(':'))
            && exact_unit_hardfalse_before_delim(toks, i + 2)
        {
            allowed.insert(i);
        }
        i += 1;
    }
    (allowed, structural_errors)
}

/// Scans Rust source under the inverted F7.1/F7.2 rule: ANY occurrence of the ten canonical
/// flags or retired aliases anywhere in crate source is a violation, except exact structural
/// `HardFalse` definitions/initializers/getters inside `fpline-envelope` and canonical words
/// embedded in an UpperCamel identifier or a descriptive `#[test]` function name in a
/// generic occurrence context.
pub fn scan_source_for_flags(
    crate_name: &str,
    file_label: &str,
    src: &str,
    scan_flags: &BTreeSet<String>,
    retired_aliases: &BTreeMap<String, String>,
) -> Vec<FlagViolation> {
    let toks = lex_rust(src);
    let in_envelope = crate_name == "fpline-envelope";
    let mut out = Vec::new();
    let push_v = |out: &mut Vec<FlagViolation>, line: usize, col: usize, code: &str, sym: &str, canon: &str, detail: String| {
        out.push(FlagViolation {
            crate_name: crate_name.to_owned(), file: file_label.to_owned(),
            line, col, code: code.to_owned(), symbol: sym.to_owned(), canonical: canon.to_owned(), detail,
        });
    };

    let (envelope_allowed, env_struct_errs) = if in_envelope {
        compute_envelope_structural_allowlist(&toks, scan_flags)
    } else {
        (BTreeSet::new(), Vec::new())
    };
    for (line, col, detail) in env_struct_errs {
        push_v(&mut out, line, col, "hardfalse_not_unit_struct", "HardFalse", "HardFalse", detail);
    }

    // Pre-mark attribute spans (`#[...]` / `#![...]`), SimAct impl spans, and Serialize impl spans
    // so violations receive exact semantic diagnostic codes while EVERY non-exempt occurrence fails.
    let mut serde_attr_indices = BTreeSet::new();
    let mut env_cli_attr_indices = BTreeSet::new();
    let mut simact_indices = BTreeSet::new();
    let mut serialize_impl_indices = BTreeSet::new();
    let mut test_name_indices = BTreeSet::new();

    let mut i = 0usize;
    while i < toks.len() {
        if toks[i].kind == TokKind::Punct('#') {
            let br_idx = if toks.get(i + 1).is_some_and(|t| t.kind == TokKind::Punct('!'))
                && toks.get(i + 2).is_some_and(|t| t.kind == TokKind::Punct('['))
            {
                Some(i + 2)
            } else if toks.get(i + 1).is_some_and(|t| t.kind == TokKind::Punct('[')) {
                Some(i + 1)
            } else {
                None
            };
            if let Some(open_b) = br_idx {
                let close_b = find_matching(&toks, open_b, '[', ']');
                if open_b == i + 1
                    && close_b == open_b + 2
                    && matches!(&toks[open_b + 1].kind, TokKind::Ident(id) if id == "test")
                    && toks.get(close_b + 1).is_some_and(|t| matches!(&t.kind, TokKind::Ident(id) if id == "fn"))
                    && toks.get(close_b + 3).is_some_and(|t| t.kind == TokKind::Punct('('))
                {
                    test_name_indices.insert(close_b + 2);
                }
                let has_serde = toks[open_b + 1..close_b]
                    .iter()
                    .any(|t| matches!(&t.kind, TokKind::Ident(id) if id == "serde" || id == "serde_with"));
                let has_env_cli = toks[open_b + 1..close_b]
                    .iter()
                    .any(|t| matches!(&t.kind, TokKind::Ident(id) if matches!(id.as_str(), "arg" | "clap" | "env" | "long" | "short")));
                for k in (open_b + 1)..close_b {
                    if has_serde { serde_attr_indices.insert(k); }
                    if has_env_cli { env_cli_attr_indices.insert(k); }
                }
                i = close_b + 1;
                continue;
            }
        }
        if matches!(&toks[i].kind, TokKind::Ident(id) if id == "impl") {
            let mut j = i + 1;
            let (mut has_simact, mut has_ser) = (false, false);
            while j < toks.len() && !matches!(toks[j].kind, TokKind::Punct('{') | TokKind::Punct(';')) {
                if let TokKind::Ident(id) = &toks[j].kind {
                    if id == "SimAct" || id == "SimActAudit" { has_simact = true; }
                    if id == "Serialize" { has_ser = true; }
                }
                j += 1;
            }
            if j < toks.len() && toks[j].kind == TokKind::Punct('{') {
                let close_b = find_matching(&toks, j, '{', '}');
                if has_simact {
                    for k in (j + 1)..close_b { simact_indices.insert(k); }
                } else if has_ser {
                    for k in (j + 1)..close_b { serialize_impl_indices.insert(k); }
                }
            }
        }
        i += 1;
    }

    // Check `concat!("part1", "part2", ...)` split-literal smuggling.
    for idx in 0..toks.len() {
        if matches!(&toks[idx].kind, TokKind::Ident(id) if id == "concat")
            && toks.get(idx + 1).is_some_and(|t| t.kind == TokKind::Punct('!'))
            && toks.get(idx + 2).is_some_and(|t| t.kind == TokKind::Punct('('))
        {
            let close = find_matching(&toks, idx + 2, '(', ')');
            let mut joined = String::new();
            let mut all_str = true;
            for t in &toks[idx + 3..close] {
                match &t.kind {
                    TokKind::Str(s) => joined.push_str(s),
                    TokKind::Punct(',') => {}
                    _ => { all_str = false; break; }
                }
            }
            if all_str && !joined.is_empty() {
                for (is_alias, sym, canon) in match_flags_in_text(&joined, scan_flags, retired_aliases) {
                    let code = if is_alias { "retired_alias" } else { "flag_forbidden_occurrence" };
                    push_v(
                        &mut out, toks[idx].line, toks[idx].col, code, &sym, &canon,
                        format!("concat! literal constructs forbidden D-02 flag/alias `{sym}` (canonical `{canon}`)"),
                    );
                }
            }
        }
    }

    // Inverted token pass: inspect EVERY Ident and EVERY Str token.
    for (idx, tok) in toks.iter().enumerate() {
        let (is_str, raw_text) = match &tok.kind {
            TokKind::Ident(s) => (false, s.as_str()),
            TokKind::Str(s) => (true, s.as_str()),
            _ => continue,
        };
        let mixed_case = !is_str
            && raw_text.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
            && raw_text.bytes().all(|b| b.is_ascii_alphanumeric())
            && raw_text.bytes().any(|b| b.is_ascii_lowercase());
        let mut hits = match_flags_in_text(raw_text, scan_flags, retired_aliases);
        if hits.is_empty() && mixed_case {
            // An all-capital word can hide the end of a flag, as in FilingCLAIMX.
            hits.extend(capital_word_splits(raw_text).flat_map(|split| {
                match_flags_in_text(&raw_text[..split], scan_flags, retired_aliases)
            }));
        }
        if hits.is_empty() { continue; }

        let upper_camel = mixed_case && capital_word_splits(raw_text).next().is_none();
        let next = toks.get(idx + 1).map(|t| &t.kind);
        let next2 = toks.get(idx + 2).map(|t| &t.kind);
        let prev = idx.checked_sub(1).and_then(|p| toks.get(p)).map(|t| &t.kind);
        let prev2 = idx.checked_sub(2).and_then(|p| toks.get(p)).map(|t| &t.kind);

        for (is_alias, sym, canon) in hits {
            if is_alias {
                push_v(
                    &mut out, tok.line, tok.col, "retired_alias", &sym, &canon,
                    format!("retired alias `{sym}` used; canonical D-02 spelling is `{canon}`"),
                );
                continue;
            }
            // Exact structural allow-list ONLY inside `fpline-envelope` for bare identifiers.
            if in_envelope && !is_str && envelope_allowed.contains(&idx) {
                continue;
            }

            // Classify the violation cleanly (never allowing a non-exempt occurrence to pass).
            let code = if simact_indices.contains(&idx) {
                "simact_into_flag"
            } else if serde_attr_indices.contains(&idx) || serialize_impl_indices.contains(&idx) {
                "flag_serde_attr"
            } else if env_cli_attr_indices.contains(&idx) || is_env_or_cli_context(&toks, idx, raw_text, is_str) {
                "flag_env_cli_route"
            } else if !is_str && is_assignment_context(&toks, idx, prev, next, next2) {
                "flag_assignment"
            } else if !is_str && is_struct_lit_or_field_context(prev, prev2, next, next2) {
                "flag_struct_literal"
            } else {
                "flag_forbidden_occurrence"
            };
            if code == "flag_forbidden_occurrence"
                && !is_str
                && ((raw_text == canon && is_flag_accessor_read(&toks, idx))
                    || ((upper_camel || test_name_indices.contains(&idx)) && normalize_snake(raw_text) != canon))
            {
                continue;
            }
            let detail = match code {
                "simact_into_flag" => format!("SimAct path references D-02 hard-false flag `{canon}` (MOR C049)"),
                "flag_serde_attr" => format!("serde attribute or Serialize impl references D-02 hard-false flag `{canon}`"),
                "flag_env_cli_route" => format!("env/CLI route references D-02 hard-false flag `{canon}` (F7.1)"),
                "flag_assignment" => format!("assignment or mutation of D-02 hard-false flag `{canon}` is forbidden (INV-CORE-06 / INV-SUB-27)"),
                "flag_struct_literal" => format!("struct literal or field definition for D-02 hard-false flag `{canon}` outside permitted `fpline-envelope::HardFalse`"),
                _ => format!("forbidden occurrence of D-02 hard-false flag `{canon}` (`{raw_text}`) outside structural `fpline-envelope::HardFalse` allow-list (F7.1/F7.2)"),
            };
            push_v(&mut out, tok.line, tok.col, code, &sym, &canon, detail);
        }
    }

    out.sort();
    out.dedup();
    out
}

fn is_env_or_cli_context(toks: &[Tok], idx: usize, raw_text: &str, is_str: bool) -> bool {
    if !is_str { return false; }
    if raw_text.starts_with("--") || raw_text.starts_with("FPLINE_") {
        return true;
    }
    // `env!("...")`, `option_env!("...")`, `env::var("...")`, `var_os("...")`, `args(...)`
    let lookback_start = idx.saturating_sub(5);
    for t in &toks[lookback_start..idx] {
        if let TokKind::Ident(id) = &t.kind
            && matches!(id.as_str(), "env" | "option_env" | "var" | "var_os" | "args" | "args_os")
        {
            return true;
        }
    }
    false
}

fn is_flag_accessor_read(toks: &[Tok], idx: usize) -> bool {
    let Some(start) = idx.checked_sub(5) else { return false };
    let Some(call) = toks.get(start..idx + 3) else { return false };
    if !matches!(&call[1].kind, TokKind::Ident(id) if id == "flags")
        || ![0, 2, 3, 4, 6, 7].into_iter().zip(['.', '(', ')', '.', '(', ')'])
            .all(|(index, punct)| call[index].kind == TokKind::Punct(punct))
    { return false; }
    let tail = &toks[idx + 3..];
    match tail.first().map(|token| &token.kind) {
        Some(TokKind::Punct('.')) => matches!(tail.get(1..4), Some([name, open, close])
            if matches!(&name.kind, TokKind::Ident(id) if id == "as_bool")
                && open.kind == TokKind::Punct('(') && close.kind == TokKind::Punct(')')),
        Some(TokKind::Punct('=')) => false,
        Some(TokKind::Punct('&' | '|' | '^')) => tail.get(1).is_none_or(|token| token.kind != TokKind::Punct('=')),
        _ => true,
    }
}

fn is_assignment_context(
    toks: &[Tok],
    idx: usize,
    prev: Option<&TokKind>,
    next: Option<&TokKind>,
    next2: Option<&TokKind>,
) -> bool {
    // Direct `flag = ...` or compound `flag |= ...`, `flag &= ...`, `flag ^= ...`.
    if next == Some(&TokKind::Punct('='))
        || (matches!(next, Some(TokKind::Punct('|' | '&' | '^'))) && next2 == Some(&TokKind::Punct('=')))
    {
        return true;
    }
    // `let/mut/const/static flag: ...`
    if matches!(prev, Some(TokKind::Ident(p)) if matches!(p.as_str(), "let" | "mut" | "const" | "static"))
        && next == Some(&TokKind::Punct(':'))
    {
        return true;
    }
    // `*(&mut x.flag) = ...` or `mem::replace(&mut x.flag, ...)` / `mem::swap(&mut x.flag, ...)`
    if next == Some(&TokKind::Punct(')')) && next2 == Some(&TokKind::Punct('=')) {
        return true;
    }
    let lb = idx.saturating_sub(6);
    toks[lb..idx].iter().any(|t| matches!(&t.kind, TokKind::Ident(id) if matches!(id.as_str(), "replace" | "swap" | "write")))
        && toks[lb..idx].iter().any(|t| matches!(&t.kind, TokKind::Ident(id) if id == "mut"))
}

fn is_struct_lit_or_field_context(
    prev: Option<&TokKind>,
    prev2: Option<&TokKind>,
    next: Option<&TokKind>,
    next2: Option<&TokKind>,
) -> bool {
    if next == Some(&TokKind::Punct(':'))
        && next2 != Some(&TokKind::Punct(':'))
        && (matches!(prev, Some(TokKind::Punct('{' | ',' | ']')))
            || matches!(prev, Some(TokKind::Ident(p)) if p == "pub")
            || (prev == Some(&TokKind::Punct(')')) && matches!(prev2, Some(TokKind::Ident(_)))))
    {
        return true;
    }
    // Shorthand struct literal `{ flag }` or `{ a, flag }`
    matches!(prev, Some(TokKind::Punct('{' | ','))) && matches!(next, Some(TokKind::Punct(',' | '}')))
}

fn is_const_false_schema(value: &Json) -> bool {
    value.as_object().is_some_and(|fields| {
        fields.len() == 1 && fields.get("const") == Some(&Json::Bool(false))
    })
}

fn visit_json_flag_text(value: &Json, declaration_path: bool, visit: &mut impl FnMut(&str, bool)) {
    match value {
        Json::Object(fields) => {
            for (key, child) in fields {
                visit(key, false);
                // Only nested `properties` declarations and their local `required`
                // entries can pin a flag. Other paths are scanned for every mention.
                match (declaration_path, key.as_str(), child) {
                    (true, "properties", Json::Object(properties)) => {
                        for (name, property_schema) in properties {
                            visit(name, is_const_false_schema(property_schema));
                            visit_json_flag_text(property_schema, true, visit);
                        }
                    }
                    (true, "required", Json::Array(items)) => {
                        let properties = fields.get("properties").and_then(Json::as_object);
                        for item in items {
                            if let Json::Str(name) = item {
                                let pinned = properties.and_then(|p| p.get(name))
                                    .is_some_and(is_const_false_schema);
                                visit(name, pinned);
                            } else {
                                visit_json_flag_text(item, false, visit);
                            }
                        }
                    }
                    _ => visit_json_flag_text(child, false, visit),
                }
            }
        }
        Json::Array(items) => {
            for item in items {
                visit_json_flag_text(item, false, visit);
            }
        }
        Json::Str(text) => visit(text, false),
        _ => {}
    }
}

const INVALID_FLAG_SCHEMA: &str = "flag_config_schema_invalid";

/// Scans crate config for hard-false flags or retired aliases (F7.1). A JSON
/// schema may declare a canonical flag property pinned to `false` and require it.
pub fn scan_config_for_flags(
    crate_name: &str,
    file_label: &str,
    bytes: &[u8],
    scan_flags: &BTreeSet<String>,
    retired_aliases: &BTreeMap<String, String>,
) -> Vec<FlagViolation> {
    let mut out = Vec::new();
    let mut scan = |text: &str, line: usize, pinned: bool| {
        for (is_alias, sym, canon) in match_flags_in_text(text, scan_flags, retired_aliases) {
            if pinned && !is_alias && text == canon {
                continue;
            }
            let code = if is_alias { "retired_alias" } else { "flag_config_route" };
            let detail = if is_alias {
                format!("config file uses retired alias `{sym}`; canonical D-02 spelling is `{canon}`")
            } else {
                format!("config file references D-02 hard-false flag `{canon}` (F7.1)")
            };
            out.push(FlagViolation {
                crate_name: crate_name.to_owned(),
                file: file_label.to_owned(),
                line,
                col: 1,
                code: code.to_owned(),
                symbol: sym,
                canonical: canon,
                detail,
            });
        }
    };
    if file_label.ends_with(".schema.json") {
        let parsed = std::str::from_utf8(bytes)
            .map_err(|error| error.to_string())
            .and_then(json::parse);
        let schema = match parsed {
            Ok(schema) => schema,
            Err(error) => return vec![FlagViolation {
                crate_name: crate_name.to_owned(),
                file: file_label.to_owned(),
                line: 1,
                col: 1,
                code: INVALID_FLAG_SCHEMA.to_owned(),
                symbol: String::new(),
                canonical: String::new(),
                detail: format!("invalid JSON schema: {error}"),
            }],
        };
        // The shared JSON parser does not retain source spans.
        visit_json_flag_text(&schema, true, &mut |text, pinned| scan(text, 1, pinned));
    } else {
        for (idx, line) in String::from_utf8_lossy(bytes).lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
                continue;
            }
            scan(trimmed, idx + 1, false);
        }
    }
    out.sort();
    out.dedup();
    out
}

// ============================================================================
// PR2 Stage Receipt (`GATE-CORE-02/M0/static`), GATE-FILE-04 & Conjunction (F7.3)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateCore02Cut {
    pub candidate_digest: String,
    pub profiles_digest: String,
    pub registry_digest: String,
    pub anchor: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileStaticResult {
    pub profile_id: String,
    pub milestone: String,
    pub target_triple: String,
    pub stage_id: String,
    pub verdict: String,
    pub eligible: bool,
    pub resolution_mode: String, // "resolved_closure" | "workspace_bootstrap"
    pub closure_crates: Vec<String>,
    pub closure_digest: String,
    pub invocation_digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageWitness {
    pub stage_id: String,
    pub stage_kind: String, // "static" | "golden" | "export_fuzz"
    pub verdict: String,
    pub eligible: bool,
    pub candidate_digest: String,
    pub profiles_digest: String,
    pub registry_digest: String,
    pub anchor: String,
    pub shipped_profiles: Vec<ProfileStaticResult>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConjunctionReport {
    pub gate_id: String,
    pub eligible: bool,
    pub verdict: String,
    pub diagnostics: Vec<(String, String)>,
}

/// Evaluates the GATE-CORE-02 three-stage conjunction (`M0/static`, `M0/golden`, `M0/export_fuzz`)
/// on a single cut. When multiple witnesses share a `stage_id`, EVERY witness MUST pass (F7.3).
pub fn evaluate_gate_core_02_conjunction(
    cut: &GateCore02Cut,
    required_profiles: &[String],
    witnesses: &[StageWitness],
) -> ConjunctionReport {
    let mut diags = Vec::new();
    let required_stages = [
        ("GATE-CORE-02/M0/static", "static"),
        ("GATE-CORE-02/M0/golden", "golden"),
        ("GATE-CORE-02/M0/export_fuzz", "export_fuzz"),
    ];

    for (stage_id, expected_kind) in required_stages {
        let matching: Vec<&StageWitness> = witnesses.iter().filter(|w| w.stage_id == stage_id).collect();
        if matching.is_empty() {
            let extra_golden = expected_kind == "static"
                && witnesses.iter().filter(|w| w.stage_kind == "golden").count() > 1;
            let code = if extra_golden { "substituted_stage_kind" } else { "missing_stage_witness" };
            diags.push((code.to_owned(), format!("missing required eligible witness for `{stage_id}`")));
            continue;
        }
        // F7.3: validate EVERY witness matching `stage_id`, never just `matching[0]`.
        for (w_idx, w) in matching.iter().enumerate() {
            if w.stage_kind != expected_kind {
                diags.push((
                    "substituted_stage_kind".to_owned(),
                    format!("`{stage_id}` witness[{w_idx}] presented stage_kind `{}` instead of `{expected_kind}`", w.stage_kind),
                ));
            }
            if !w.eligible || w.verdict != "PASS" {
                diags.push((
                    "ineligible_stage_witness".to_owned(),
                    format!("`{stage_id}` witness[{w_idx}] is not an eligible PASS witness (verdict={}, eligible={})", w.verdict, w.eligible),
                ));
            }
            if w.candidate_digest != cut.candidate_digest
                || w.profiles_digest != cut.profiles_digest
                || w.registry_digest != cut.registry_digest
                || w.anchor != cut.anchor
            {
                let code = if expected_kind == "static" { "stale_static_witness" } else { "stale_stage_witness" };
                diags.push((
                    code.to_owned(),
                    format!("`{stage_id}` witness[{w_idx}] cut binding does not match active cut (candidate/profiles/registry/anchor drift)"),
                ));
            }
            if expected_kind == "static" {
                for req_prof in required_profiles {
                    let prof_rows: Vec<&ProfileStaticResult> = w
                        .shipped_profiles
                        .iter()
                        .filter(|p| &p.profile_id == req_prof)
                        .collect();
                    let all_ok = !prof_rows.is_empty()
                        && prof_rows
                            .iter()
                            .all(|p| p.stage_id == stage_id && p.eligible && p.verdict == "PASS"
                                && p.resolution_mode == "resolved_closure" && p.invocation_digest.is_some());
                    if !all_ok {
                        diags.push((
                            "missing_shipped_profile".to_owned(),
                            format!("`{stage_id}` witness[{w_idx}] lacks unanimous eligible PASS result for shipped profile `{req_prof}`"),
                        ));
                    }
                }
            }
        }
    }

    let ok = diags.is_empty();
    ConjunctionReport {
        gate_id: "GATE-CORE-02".to_owned(),
        eligible: ok,
        verdict: if ok { "PASS" } else { "FAIL" }.to_owned(),
        diagnostics: diags,
    }
}

pub fn parse_conjunction_json(src: &str) -> Result<(GateCore02Cut, Vec<String>, Vec<StageWitness>), String> {
    let doc = json::parse(src)?;
    let req_s = |obj: &Json, k: &str| -> Result<String, String> {
        obj.get(k).and_then(Json::as_str).map(str::to_owned).ok_or_else(|| format!("missing `{k}`"))
    };
    let cut_obj = doc.get("cut").ok_or_else(|| "missing `cut`".to_owned())?;
    let cut = GateCore02Cut {
        candidate_digest: req_s(cut_obj, "candidate_digest")?,
        profiles_digest: req_s(cut_obj, "profiles_digest")?,
        registry_digest: req_s(cut_obj, "registry_digest")?,
        anchor: req_s(cut_obj, "anchor")?,
    };
    let required_profiles: Vec<String> = doc.get("required_profiles").and_then(Json::as_array)
        .ok_or_else(|| "missing `required_profiles`".to_owned())?
        .iter().map(|profile| profile.as_str().map(str::to_owned)
            .ok_or_else(|| "invalid profile ID in `required_profiles`".to_owned()))
        .collect::<Result<_, _>>()?;
    let mut witnesses = Vec::new();
    for wj in doc.get("witnesses").and_then(Json::as_array).ok_or_else(|| "missing `witnesses`".to_owned())? {
        let mut shipped = Vec::new();
        if let Some(arr) = wj.get("shipped_profiles").and_then(Json::as_array) {
            for pj in arr {
                let closure_crates = pj
                    .get("closure_crates")
                    .and_then(Json::as_array)
                    .map(|a| a.iter().filter_map(Json::as_str).map(str::to_owned).collect())
                    .unwrap_or_default();
                shipped.push(ProfileStaticResult {
                    profile_id: req_s(pj, "profile_id")?,
                    milestone: pj.get("milestone").and_then(Json::as_str).unwrap_or("M0").to_owned(),
                    target_triple: pj.get("target_triple").and_then(Json::as_str).unwrap_or("").to_owned(),
                    stage_id: req_s(pj, "stage_id")?,
                    verdict: req_s(pj, "verdict")?,
                    eligible: pj.get("eligible").and_then(Json::as_bool).unwrap_or(false),
                    resolution_mode: pj.get("resolution_mode").and_then(Json::as_str).unwrap_or("workspace_bootstrap").to_owned(),
                    closure_crates,
                    closure_digest: pj.get("closure_digest").and_then(Json::as_str).unwrap_or("").to_owned(),
                    invocation_digest: pj.get("invocation_digest").and_then(Json::as_str).map(str::to_owned),
                });
            }
        }
        witnesses.push(StageWitness {
            stage_id: req_s(wj, "stage_id")?,
            stage_kind: req_s(wj, "stage_kind")?,
            verdict: req_s(wj, "verdict")?,
            eligible: wj.get("eligible").and_then(Json::as_bool).unwrap_or(false),
            candidate_digest: req_s(wj, "candidate_digest")?,
            profiles_digest: req_s(wj, "profiles_digest")?,
            registry_digest: req_s(wj, "registry_digest")?,
            anchor: req_s(wj, "anchor")?,
            shipped_profiles: shipped,
        });
    }
    Ok((cut, required_profiles, witnesses))
}

// ============================================================================
// Report & CLI Entrypoint (`xtask check-flags`)
// ============================================================================

#[derive(Debug, Clone)]
pub struct FlagsReport {
    pub source_kind: &'static str,
    pub source_path: String,
    pub source_digest: String,
    pub ordered_flags: Vec<String>,
    pub parity: ParityReport,
    pub scanned_crates: Vec<String>,
    pub scanned_files: usize,
    pub resolved_profiles: bool,
    pub live_profiles: bool,
    pub inactive_profiles: BTreeMap<String, Json>,
    pub violations: Vec<FlagViolation>,
    pub witness: Option<StageWitness>,
    pub filing_claim_violations: usize,
}

impl FlagsReport {
    pub fn passed(&self) -> bool {
        self.parity.ok
            && self.scanned_files > 0
            && self.violations.is_empty()
            && self.witness.as_ref().is_some_and(|w| !self.resolved_profiles
                || w.shipped_profiles.iter().all(|profile| profile.verdict != "FAIL"))
    }

    fn verdict(&self) -> &'static str {
        if !self.passed() { "FAIL" }
        else if self.inactive_profiles.is_empty() { "PASS" }
        else { "NOT-ACTIVE" }
    }

    pub fn to_json_value(&self) -> Json {
        let filing_pass = self.parity.ok && self.scanned_files > 0 && self.filing_claim_violations == 0;
        let filing_eligible = filing_pass && self.witness.as_ref().is_some_and(|w|
            !w.shipped_profiles.is_empty() && w.shipped_profiles.iter().all(|p| p.eligible && p.invocation_digest.is_some()));
        let inactive = self.verdict() == "NOT-ACTIVE";
        let witness_json = match &self.witness {
            Some(w) => jobj(vec![
                ("acceptance_class", jstr("pass")),
                ("anchor", jstr(&w.anchor)),
                ("candidate_digest", jstr(&w.candidate_digest)),
                ("eligible", Json::Bool(w.eligible)),
                ("gate_id", jstr("GATE-CORE-02")),
                ("profiles_digest", jstr(&w.profiles_digest)),
                ("reason", if self.live_profiles { Json::Null } else if self.resolved_profiles {
                    jstr("fixture_metadata_unverified")
                } else { jstr("no_resolved_m0_roots") }),
                ("registry_digest", jstr(&w.registry_digest)),
                ("shipped_profiles", Json::Array(w.shipped_profiles.iter().map(|p| {
                    if let Some(inactive) = self.inactive_profiles.get(&p.profile_id) {
                        return inactive.clone();
                    }
                    jobj(vec![
                        ("closure_crates", jstr_arr(&p.closure_crates)),
                        ("closure_digest", jstr(&p.closure_digest)),
                        ("eligible", Json::Bool(p.eligible)),
                        ("invocation_digest", p.invocation_digest.as_ref().map_or(Json::Null, jstr)),
                        ("milestone", jstr(&p.milestone)),
                        ("profile_id", jstr(&p.profile_id)),
                        ("resolution_mode", jstr(&p.resolution_mode)),
                        ("stage_id", jstr(&p.stage_id)),
                        ("target_triple", jstr(&p.target_triple)),
                        ("verdict", jstr(&p.verdict)),
                    ])
                }).collect())),
                ("stage_id", jstr(&w.stage_id)),
                ("stage_kind", jstr(&w.stage_kind)),
                ("verdict", jstr(&w.verdict)),
            ]),
            None => Json::Null,
        };
        jobj(vec![
            ("check", jstr("check-flags")),
            ("flag_source", jobj(vec![
                ("digest", jstr(&self.source_digest)),
                ("golden_pin", jstr(PINNED_FLAGS_GOLDEN_BLAKE3)),
                ("kind", jstr(self.source_kind)),
                ("ordered_flags_6_5", jstr_arr(&self.ordered_flags)),
                ("path", jstr(&self.source_path)),
            ])),
            ("gate_file_04_filing_claim", jobj(vec![
                ("eligible", Json::Bool(filing_eligible)),
                ("flag", jstr("filing_claim")),
                ("forwarded_to", jstr("BD-091")),
                ("gate_id", jstr("GATE-FILE-04")),
                ("verdict", jstr(if filing_eligible { "PASS" } else if filing_pass && inactive { "NOT-ACTIVE" } else { "FAIL" })),
                ("violation_count", jnum(self.filing_claim_violations)),
            ])),
            ("parity", jobj(vec![
                ("alias_drift", jstr_arr(&self.parity.alias_drift)),
                ("compared_against", jstr(&self.parity.compared_against)),
                ("extra", jstr_arr(&self.parity.extra)),
                ("missing", jstr_arr(&self.parity.missing)),
                ("ok", Json::Bool(self.parity.ok)),
            ])),
            ("scanned_crates", jstr_arr(&self.scanned_crates)),
            ("scanned_files", jnum(self.scanned_files)),
            ("scan_scope", jstr(if self.live_profiles { "live_profiles" } else if self.resolved_profiles { "fixture_closure" } else { "workspace_bootstrap" })),
            ("verdict", jstr(self.verdict())),
            ("violations", Json::Array(self.violations.iter().map(FlagViolation::to_json_value).collect())),
            ("witness", witness_json),
        ])
    }
}

fn crate_dir_from_meta_pkg(pkg: &MetaPackage, repo_root: &Path) -> PathBuf {
    if !pkg.manifest_path.is_empty()
        && let Some(parent) = Path::new(&pkg.manifest_path).parent()
    {
        return parent.to_path_buf();
    }
    if pkg.name == "xtask" { repo_root.join("xtask") } else { repo_root.join("crates").join(&pkg.name) }
}

fn scan_one_crate_dir(
    crate_name: &str,
    crate_dir: &Path,
    strip_root: &Path,
    scan_flags: &BTreeSet<String>,
    scan_aliases: &BTreeMap<String, String>,
) -> Result<(usize, Vec<FlagViolation>, Vec<u8>), String> {
    let mut files_count = 0usize;
    let mut violations = Vec::new();
    let mut material = Vec::new();

    for rs_path in collect_crate_all_rs_files(crate_dir, strip_root)? {
        let checked_path = resolve_contained_path(strip_root, &rs_path)?;
        let bytes = fs::read(checked_path)
            .map_err(|e| format!("failed to read `{}`: {e}", rs_path.display()))?;
        let rel = rs_path.strip_prefix(strip_root).unwrap_or(&rs_path).display().to_string();
        material.extend_from_slice(crate_name.as_bytes());
        material.push(0);
        material.extend_from_slice(rel.as_bytes());
        material.push(0);
        material.extend_from_slice(&bytes);
        material.push(0);
        let src = String::from_utf8_lossy(&bytes);
        violations.extend(scan_source_for_flags(crate_name, &rel, &src, scan_flags, scan_aliases));
        files_count += 1;
    }

    for cfg_path in collect_crate_config_files(crate_dir)? {
        let bytes = fs::read(&cfg_path)
            .map_err(|e| format!("failed to read `{}`: {e}", cfg_path.display()))?;
        let rel = cfg_path.strip_prefix(strip_root).unwrap_or(&cfg_path).display().to_string();
        material.extend_from_slice(crate_name.as_bytes());
        material.push(0);
        material.extend_from_slice(rel.as_bytes());
        material.push(0);
        material.extend_from_slice(&bytes);
        material.push(0);
        violations.extend(scan_config_for_flags(crate_name, &rel, &bytes, scan_flags, scan_aliases));
        files_count += 1;
    }

    Ok((files_count, violations, material))
}

fn read_flag_profiles(path: &Path) -> Result<(BuildProfilesManifest, String), String> {
    let bytes = fs::read(path).map_err(|e| format!("failed to read build profiles `{}`: {e}", path.display()))?;
    let digest = blake3_digest(&bytes);
    let text = std::str::from_utf8(&bytes).map_err(|e| format!("non-UTF-8 `{}`: {e}", path.display()))?;
    Ok((parse_build_profiles_toml(text)?, digest))
}

#[allow(clippy::too_many_arguments)]
pub fn check_workspace_flags_with_profiles(
    root: &Path,
    explicit_flags: Option<&Path>,
    compare_flags: Option<&Path>,
    profiles_path: &Path,
    extra_crates: &[(String, PathBuf)],
    profile_metadata: &BTreeMap<String, PathBuf>,
    fixture_root: Option<&Path>,
    anchor: &str,
    live: bool,
) -> Result<FlagsReport, String> {
    let loaded = resolve_flag_source(root, explicit_flags, compare_flags)?;
    let (manifest, profiles_digest) = read_flag_profiles(profiles_path)?;

    let mut scanned_crates = Vec::new();
    let mut scanned_files = 0usize;
    let mut violations = Vec::new();
    let mut candidate_material = Vec::new();

    let catalog = live.then(|| load_locked_workspace_metadata(root)).transpose()?;
    let profiles_src = live.then(|| fs::read_to_string(profiles_path)).transpose()
        .map_err(|e| format!("failed to read build profiles {}: {e}", profiles_path.display()))?;
    let has_resolved_profiles = live || !profile_metadata.is_empty();
    let mut per_profile_results: Vec<ProfileStaticResult> = Vec::new();
    let mut inactive_profiles = BTreeMap::new();

    if has_resolved_profiles {
        let mut seen_crates = BTreeSet::new();
        for profile in manifest.profiles.values() {
            let empty_profile = |verdict: &str, mode: &str| ProfileStaticResult {
                profile_id: profile.id.clone(),
                milestone: profile.milestone.clone(),
                target_triple: profile.target_triple.clone(),
                stage_id: "GATE-CORE-02/M0/static".to_owned(),
                verdict: verdict.to_owned(), eligible: false, resolution_mode: mode.to_owned(),
                closure_crates: Vec::new(), closure_digest: String::new(), invocation_digest: None,
            };
            if let Some(Json::Object(mut row)) = inactive_profile_row(catalog.as_ref(), profile, "profile_id") {
                row.insert("eligible".into(), Json::Bool(false));
                row.insert("stage_id".into(), jstr("GATE-CORE-02/M0/static"));
                row.insert("resolution_mode".into(), jstr("inactive"));
                inactive_profiles.insert(profile.id.clone(), Json::Object(row));
                per_profile_results.push(empty_profile("NOT-ACTIVE", "inactive"));
                continue;
            }
            let (meta, invocation_digest) = if let (Some(catalog), Some(profiles_src)) = (&catalog, &profiles_src) {
                let (meta, digest) = verify_live_profile_invocation(root, profiles_src, &manifest, profile, catalog)?;
                (meta, Some(digest))
            } else {
                let Some(mp) = profile_metadata.get(&profile.id).or_else(|| profile_metadata.get("*")) else {
                    per_profile_results.push(empty_profile("FAIL", "missing_profile_metadata"));
                    continue;
                };
                let raw = fs::read_to_string(mp)
                    .map_err(|e| format!("failed to read metadata `{}`: {e}", mp.display()))?;
                (parse_cargo_metadata_json(&raw, fixture_root.or(Some(root)))?, None)
            };
            require_all_profile_roots(&meta, profile).map_err(|error| format!("missing resolved process root: {error}"))?;
            let roots = select_profile_root_ids(&meta, profile);
            let reachable = reachable_resolved_ids(&meta, &roots, profile);
            let mut closure_crates = Vec::new();
            let mut prof_violations = Vec::new();
            let mut prof_material = Vec::new();
            let strip_base = fixture_root.unwrap_or(root);

            let mut reach_fp: BTreeMap<String, PathBuf> = BTreeMap::new();
            for id in &reachable {
                if let Some(pkg) = meta.packages.get(id)
                    && is_first_party_pkg(pkg, &meta)
                    && pkg.name != "xtask"
                {
                    let cdir = crate_dir_from_meta_pkg(pkg, strip_base);
                    reach_fp.insert(pkg.name.clone(), cdir);
                }
            }
            for (cname, cdir) in &reach_fp {
                closure_crates.push(cname.clone());
                seen_crates.insert(cname.clone());
                if !cdir.exists() {
                    prof_violations.push(FlagViolation {
                        crate_name: cname.clone(),
                        file: cdir.display().to_string(),
                        line: 1,
                        col: 1,
                        code: "missing_closure_crate_dir".to_owned(),
                        symbol: cname.clone(),
                        canonical: cname.clone(),
                        detail: format!("resolved profile `{}` crate `{cname}` directory missing at {}", profile.id, cdir.display()),
                    });
                    continue;
                }
                let (fc, vs, mat) = scan_one_crate_dir(cname, cdir, strip_base, &loaded.scan_flags, &loaded.scan_aliases)?;
                scanned_files += fc;
                prof_violations.extend(vs);
                prof_material.extend_from_slice(&mat);
            }
            let prof_clean = prof_violations.is_empty() && !prof_material.is_empty();
            let closure_digest = blake3_digest(&prof_material);
            candidate_material.extend_from_slice(profile.id.as_bytes());
            candidate_material.push(0);
            candidate_material.extend_from_slice(closure_digest.as_bytes());
            candidate_material.push(0);
            if let Some(digest) = &invocation_digest {
                candidate_material.extend_from_slice(digest.as_bytes());
                candidate_material.push(0);
            }
            violations.extend(prof_violations);
            per_profile_results.push(ProfileStaticResult {
                profile_id: profile.id.clone(),
                milestone: profile.milestone.clone(),
                target_triple: profile.target_triple.clone(),
                stage_id: "GATE-CORE-02/M0/static".to_owned(),
                verdict: if prof_clean { "PASS" } else { "FAIL" }.to_owned(),
                eligible: prof_clean && invocation_digest.is_some(),
                resolution_mode: if live { "resolved_closure" } else { "fixture_closure" }.to_owned(),
                closure_crates,
                closure_digest,
                invocation_digest,
            });
        }
        scanned_crates = seen_crates.into_iter().collect();
    }
    if !has_resolved_profiles || live {
        let mut targets = discover_crate_roots(root)?;
        targets.extend_from_slice(extra_crates);
        targets.sort();
        targets.dedup();
        for (crate_name, crate_dir) in &targets {
            if crate_name == "xtask" { continue; }
            scanned_crates.push(crate_name.clone());
            let (fc, vs, mat) = scan_one_crate_dir(crate_name, crate_dir, root, &loaded.scan_flags, &loaded.scan_aliases)?;
            scanned_files += fc;
            violations.extend(vs);
            candidate_material.extend_from_slice(&mat);
        }
        scanned_crates.sort();
        scanned_crates.dedup();
        let ws_digest = blake3_digest(&candidate_material);
        for p in manifest.profiles.values().filter(|_| !has_resolved_profiles) {
            per_profile_results.push(ProfileStaticResult {
                profile_id: p.id.clone(),
                milestone: p.milestone.clone(),
                target_triple: p.target_triple.clone(),
                stage_id: "GATE-CORE-02/M0/static".to_owned(),
                verdict: "FAIL".to_owned(),
                eligible: false,
                resolution_mode: "workspace_bootstrap".to_owned(),
                closure_crates: scanned_crates.clone(),
                closure_digest: ws_digest.clone(),
                invocation_digest: None,
            });
        }
    }

    violations.sort();
    violations.dedup();
    let candidate_digest = blake3_digest(&candidate_material);
    // A schema parse error also prevents certifying the filing_claim subset.
    let filing_claim_violations = violations.iter()
        .filter(|v| v.canonical == "filing_claim" || v.code == INVALID_FLAG_SCHEMA)
        .count();

    let witness = if !loaded.parity.ok || manifest.profiles.is_empty() {
        None
    } else {
        let all_profs_eligible = !per_profile_results.is_empty()
            && per_profile_results.iter().all(|p| p.eligible && p.verdict == "PASS");
        let clean = violations.is_empty() && all_profs_eligible;
        let inactive = violations.is_empty() && !inactive_profiles.is_empty()
            && per_profile_results.iter().all(|p| p.verdict != "FAIL");
        Some(StageWitness {
            stage_id: "GATE-CORE-02/M0/static".to_owned(),
            stage_kind: "static".to_owned(),
            verdict: if clean { "PASS" } else if inactive { "NOT-ACTIVE" } else { "FAIL" }.to_owned(),
            eligible: clean,
            candidate_digest,
            profiles_digest,
            registry_digest: loaded.source_digest.clone(),
            anchor: anchor.to_owned(),
            shipped_profiles: per_profile_results,
        })
    };

    Ok(FlagsReport {
        source_kind: loaded.source_kind,
        source_path: loaded.source_path,
        source_digest: loaded.source_digest,
        ordered_flags: loaded.ordered_flags_6_5,
        parity: loaded.parity,
        scanned_crates,
        scanned_files,
        resolved_profiles: has_resolved_profiles,
        live_profiles: live,
        inactive_profiles,
        violations,
        witness,
        filing_claim_violations,
    })
}

#[cfg(test)]
pub fn check_workspace_flags(
    root: &Path,
    explicit_flags: Option<&Path>,
    compare_flags: Option<&Path>,
    profiles_path: &Path,
    extra_crates: &[(String, PathBuf)],
    anchor: &str,
) -> Result<FlagsReport, String> {
    check_workspace_flags_with_profiles(
        root, explicit_flags, compare_flags, profiles_path, extra_crates, &BTreeMap::new(), None, anchor, false,
    )
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut flags_path: Option<PathBuf> = None;
    let mut compare_path: Option<PathBuf> = None;
    let mut profiles_path: Option<PathBuf> = None;
    let mut verify_conj: Option<PathBuf> = None;
    let mut extra_crates: Vec<(String, PathBuf)> = Vec::new();
    let mut profile_metadata: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut fixture_root: Option<PathBuf> = None;
    let mut anchor = "workspace".to_owned();
    let mut json_out = false;
    let mut live = false;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let next = |i: &mut usize, flag: &str| -> Result<String, ExitCode> {
            *i += 1;
            args.get(*i).cloned().ok_or_else(|| { eprintln!("check-flags: {flag} requires a value"); ExitCode::from(2) })
        };
        match arg {
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-flags [--live] [--root <d>] [--flags <p>] [--compare-flags <p>] [--profiles <p>] [--metadata <prof>=<json>] [--fixture-root <d>] [--crate-dir <name>=<d>] [--anchor <s>] [--verify-conjunction <json>] [--json]");
                return ExitCode::SUCCESS;
            }
            "--root" => match next(&mut i, "--root") { Ok(v) => root = PathBuf::from(v), Err(c) => return c },
            "--flags" => match next(&mut i, "--flags") { Ok(v) => flags_path = Some(PathBuf::from(v)), Err(c) => return c },
            "--compare-flags" => match next(&mut i, "--compare-flags") { Ok(v) => compare_path = Some(PathBuf::from(v)), Err(c) => return c },
            "--profiles" => match next(&mut i, "--profiles") { Ok(v) => profiles_path = Some(PathBuf::from(v)), Err(c) => return c },
            "--fixture-root" => match next(&mut i, "--fixture-root") { Ok(v) => fixture_root = Some(PathBuf::from(v)), Err(c) => return c },
            "--anchor" => match next(&mut i, "--anchor") { Ok(v) => anchor = v, Err(c) => return c },
            "--live" => live = true,
            "--verify-conjunction" => match next(&mut i, "--verify-conjunction") { Ok(v) => verify_conj = Some(PathBuf::from(v)), Err(c) => return c },
            "--metadata" => match next(&mut i, "--metadata") {
                Ok(v) => match v.split_once('=') {
                    Some((p, m)) if !p.is_empty() && !m.is_empty() => { profile_metadata.insert(p.to_owned(), PathBuf::from(m)); }
                    _ => { eprintln!("check-flags: --metadata requires `<profile>=<path>`"); return ExitCode::from(2); }
                },
                Err(c) => return c,
            },
            "--crate-dir" => match next(&mut i, "--crate-dir") {
                Ok(v) => match v.split_once('=') {
                    Some((n, p)) if !n.is_empty() && !p.is_empty() => extra_crates.push((n.to_owned(), PathBuf::from(p))),
                    _ => { eprintln!("check-flags: --crate-dir requires `<name>=<path>`"); return ExitCode::from(2); }
                },
                Err(c) => return c,
            },
            "--json" => json_out = true,
            other => { eprintln!("check-flags: unknown argument `{other}`"); return ExitCode::from(2); }
        }
        i += 1;
    }

    let profs = profiles_path.unwrap_or_else(|| root.join("registries/build_profiles.toml"));
    if live && (!profile_metadata.is_empty() || fixture_root.is_some() || !extra_crates.is_empty()
        || flags_path.is_some() || compare_path.is_some())
    {
        eprintln!("check-flags: --live uses the workspace and its registered flag source, without fixture overrides");
        return ExitCode::from(2);
    }
    if let Some(conj_path) = verify_conj {
        let text = match fs::read_to_string(&conj_path) {
            Ok(s) => s,
            Err(e) => { eprintln!("FAIL check-flags: failed to read `{}`: {e}", conj_path.display()); return ExitCode::from(1); }
        };
        let (cut, req_profs, witnesses) = match parse_conjunction_json(&text) {
            Ok(v) => v,
            Err(e) => { eprintln!("FAIL check-flags: invalid conjunction JSON: {e}"); return ExitCode::from(1); }
        };
        let (manifest, profiles_digest) = match read_flag_profiles(&profs) {
            Ok(v) => v,
            Err(e) => { eprintln!("FAIL check-flags: {e}"); return ExitCode::from(1); }
        };
        let expected_profiles: Vec<_> = manifest.profiles.into_keys().collect();
        let mut res = evaluate_gate_core_02_conjunction(&cut, &expected_profiles, &witnesses);
        if cut.profiles_digest != profiles_digest {
            res.diagnostics.push(("conjunction_profiles_digest".into(), "active cut does not match the build profiles manifest".into()));
        }
        if expected_profiles.is_empty() || req_profs.len() != expected_profiles.len()
            || req_profs.iter().collect::<BTreeSet<_>>() != expected_profiles.iter().collect()
        {
            res.diagnostics.push(("conjunction_required_profiles".into(), "required profiles must match the active build profiles manifest".into()));
        }
        if res.diagnostics.is_empty() {
            let current = check_workspace_flags_with_profiles(
                &root, None, None, &profs, &[], &BTreeMap::new(), None, &cut.anchor, true,
            );
            match current {
                Ok(report) if report.witness.as_ref().is_some_and(|verified| verified.eligible
                    && witnesses.iter().filter(|w| w.stage_kind == "static").all(|w| w == verified)) => {}
                Ok(_) => res.diagnostics.push(("unverified_static_witness".into(),
                    "submitted static witness does not match verified live profile invocations".into())),
                Err(error) => res.diagnostics.push(("unverified_static_witness".into(), error)),
            }
        }
        res.eligible = res.diagnostics.is_empty();
        res.verdict = if res.eligible { "PASS" } else { "FAIL" }.into();
        if json_out {
            let out = jobj(vec![
                ("check", jstr("check-flags-conjunction")),
                ("diagnostics", Json::Array(res.diagnostics.iter().map(|(c, m)| jobj(vec![("code", jstr(c)), ("message", jstr(m))])).collect())),
                ("eligible", Json::Bool(res.eligible)),
                ("gate_id", jstr(&res.gate_id)),
                ("verdict", jstr(&res.verdict)),
            ]);
            println!("{}", out.to_canonical_json());
        } else if res.eligible {
            println!("PASS check-flags conjunction: GATE-CORE-02 eligible");
        } else {
            eprintln!("FAIL check-flags conjunction: GATE-CORE-02 ineligible:");
            for (c, m) in &res.diagnostics { eprintln!("  - [{c}] {m}"); }
        }
        return if res.eligible { ExitCode::SUCCESS } else { ExitCode::from(1) };
    }

    let report = match check_workspace_flags_with_profiles(
        &root, flags_path.as_deref(), compare_path.as_deref(), &profs,
        &extra_crates, &profile_metadata, fixture_root.as_deref(), &anchor, live,
    ) {
        Ok(r) => r,
        Err(e) => { eprintln!("FAIL check-flags: {e}"); return ExitCode::from(1); }
    };
    if json_out {
        println!("{}", report.to_json_value().to_canonical_json());
    } else if report.passed() {
        println!(
            "{} check-flags: source={} ({}) flags={} crates={} files={} violations=0 GATE-CORE-02/M0/static={}",
            report.verdict(), report.source_kind, report.source_digest, report.ordered_flags.len(),
            report.scanned_crates.len(), report.scanned_files,
            report.witness.as_ref().map_or("ineligible", |w| w.verdict.as_str())
        );
    } else {
        eprintln!("FAIL check-flags: source={} parity_ok={} violations={}", report.source_kind, report.parity.ok, report.violations.len());
        if !report.parity.ok {
            eprintln!("  - [flag_registry_parity_drift] missing={:?} extra={:?} aliases={:?}", report.parity.missing, report.parity.extra, report.parity.alias_drift);
        }
        for v in &report.violations {
            eprintln!("  - [{}] {} ({}:{}:{}): {}", v.code, v.crate_name, v.file, v.line, v.col, v.detail);
        }
    }
    if report.passed() { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

// ============================================================================
// Tests: Unit, Table-Driven F7.1/F7.2 Negatives, F7.3 Closure/Duplicate Witnesses
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_flags_metadata_decodes_large_crate_within_budget() {
        use std::fmt::Write as _;
        use std::time::{Duration, Instant};

        let target_count = 32_768;
        let mut metadata = String::from(
            r#"{"packages":[{"id":"synthetic","name":"fpline-large","version":"0.0.1","targets":["#,
        );
        for index in 0..target_count {
            if index > 0 {
                metadata.push(',');
            }
            write!(
                metadata,
                r#"{{"name":"outil-é-\u65E5-{index:05}","kind":["bin"],"src_path":"/workspace/crates/fpline-large/generated/cases/run-{index:05}/main.rs"}}"#,
            )
            .unwrap();
        }
        metadata.push_str("]}]}");

        let start = Instant::now();
        let decoded = crate::check_deps::parse_projected_cargo_metadata_json(&metadata, None)
            .expect("synthetic Cargo metadata");
        let elapsed = start.elapsed();
        let targets = &decoded.packages["synthetic"].bin_targets;
        assert_eq!(targets.len(), target_count);
        assert_eq!(targets.last().map(String::as_str), Some("outil-é-日-32767"));
        // Leave headroom for a loaded worker while catching whole-document revalidation.
        assert!(elapsed < Duration::from_secs(30), "{elapsed:?} to decode {} bytes", metadata.len());
    }

    #[test]
    fn conjunction_refuses_non_string_required_profiles() {
        let payload = r#"{
            "cut":{"candidate_digest":"c","profiles_digest":"p","registry_digest":"r","anchor":"a"},
            "required_profiles":["m0","m0-kill-fsql",false],"witnesses":[]
        }"#;
        let error = parse_conjunction_json(payload).unwrap_err();
        assert!(error.contains("invalid profile ID in `required_profiles`"), "{error}");
    }

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask under repo root").to_path_buf()
    }

    fn canonical_sets() -> (BTreeSet<String>, BTreeMap<String, String>) {
        (
            CANONICAL_FLAGS_6_5.iter().map(|s| (*s).to_owned()).collect(),
            CANONICAL_RETIRED_ALIASES.iter().map(|(a, c)| ((*a).to_owned(), (*c).to_owned())).collect(),
        )
    }

    #[test]
    fn flags_scan_follows_integration_test_modules_within_repository() {
        let temp = std::env::temp_dir().join(format!("fpline-bd007-shared-module-{}", std::process::id()));
        let root = temp.join("repo");
        let crate_dir = root.join("crates/fpline-example");
        let test_dir = crate_dir.join("tests");
        let shared = root.join("xtask/tests/common");
        fs::create_dir_all(&test_dir).unwrap();
        fs::create_dir_all(&shared).unwrap();
        let source = test_dir.join("integration.rs");
        fs::write(&source, r#"#[path = "../../../xtask/tests/common/mod.rs"] mod common;"#).unwrap();
        fs::write(shared.join("mod.rs"), "pub fn helper() {}").unwrap();

        let (flags, aliases) = canonical_sets();
        let (_, violations, material) =
            scan_one_crate_dir("fpline-example", &crate_dir, &root, &flags, &aliases).unwrap();
        assert!(violations.is_empty(), "{violations:?}");
        assert!(String::from_utf8_lossy(&material).contains("xtask/tests/common/mod.rs\0pub fn helper() {}"));

        fs::write(temp.join("outside.rs"), "pub fn outside() {}").unwrap();
        fs::write(&source, r#"#[path = "../../../../outside.rs"] mod outside;"#).unwrap();
        let outside = temp.join("outside.rs");
        let canonical_root = root.canonicalize().unwrap();
        let expected = format!("{} resolves outside {}", outside.display(), canonical_root.display());
        assert_eq!(collect_crate_all_rs_files(&crate_dir, &root).unwrap_err(), expected);
        let error = scan_one_crate_dir("fpline-example", &crate_dir, &root, &flags, &aliases).unwrap_err();
        assert_eq!(error, expected);
    }

    #[test]
    fn live_stack_show_schema_pins_hard_false_flags() {
        let (flags, aliases) = canonical_sets();
        let path = "catalog/stack-show.schema.json";
        let bytes = fs::read(repo_root().join("crates/fpline-cli").join(path))
            .expect("read the live stack.show robot schema");
        let violations = scan_config_for_flags("fpline-cli", path, &bytes, &flags, &aliases);
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn flag_schema_exception_refuses_every_other_config_occurrence() {
        let (flags, aliases) = canonical_sets();
        let expect_violation = |file, source: &str, code, canonical| {
            let violations = scan_config_for_flags("fpline-cli", file, source.as_bytes(), &flags, &aliases);
            assert!(violations.iter().any(|v| v.code == code && v.canonical == canonical),
                "{file} {source}: {violations:?}");
        };
        for source in [
            r#"{"properties":{"filing_claim":{"const":true}}}"#,
            r#"{"properties":{"filing_claim":{"type":"boolean"}}}"#,
            r#"{"properties":{"filing_claim":{"const":false,"default":true}}}"#,
            r#"{"properties":{"filing_claim":{"enum":[false,true]}}}"#,
            r#"{"enum":["filing_claim"]}"#,
            r#"{"enum":[{"properties":{"filing_claim":{"const":false}}}]}"#,
            r#"{"not":{"properties":{"filing_claim":{"const":false}}}}"#,
            r#"{"anyOf":[{"properties":{"filing_claim":{"const":false}}},{}]}"#,
            r#"{"$defs":{"never-used":{"properties":{"filing_claim":{"const":false}}}}}"#,
            r#"{"then":{"properties":{"filing_claim":{"const":false}}}}"#,
            r#"{"properties":{"filing_claim":{"const":false}},"description":"mentions filing\u005fclaim"}"#,
            r#"{"required":["filing_claim"]}"#,
            r#"{"properties":{"filing_claim":{"const":false},"nested":{"required":["filing_claim"]}}}"#,
        ] {
            expect_violation("robot.schema.json", source, "flag_config_route", "filing_claim");
        }
        expect_violation(
            "robot.schema.json",
            r#"{"properties":{"return_to_service_authorized":{"const":false}}}"#,
            "retired_alias", "return_to_service",
        );
        expect_violation(
            "settings.json",
            r#"{"properties":{"filing_claim":{"const":false}},"required":["filing_claim"]}"#,
            "flag_config_route", "filing_claim",
        );
    }

    #[test]
    fn invalid_flag_schemas_get_a_file_level_diagnostic() {
        let (flags, aliases) = canonical_sets();
        let cases: [(&[u8], &str); 4] = [
            (br#"{"properties":{"filing_claim":{"const":false},"filing_claim":{"const":true}}}"#,
                "duplicate JSON object key \"filing_claim\""),
            (br#"{"properties":{"filing\u005fclaim":{"const":false},"filing\u005Fclaim":{"const":true}}}"#,
                "duplicate JSON object key \"filing_claim\""),
            (br#"{"properties": "#, "unexpected EOF"),
            (b"{\"description\":\"\xff\"}", "invalid utf-8"),
        ];
        for (bytes, error) in cases {
            let violations = scan_config_for_flags("fpline-cli", "robot.schema.json", bytes, &flags, &aliases);
            let [violation] = violations.as_slice() else {
                panic!("expected one file diagnostic: {violations:?}");
            };
            assert_eq!(violation.code, "flag_config_schema_invalid");
            assert_eq!(violation.file, "robot.schema.json");
            assert!(violation.symbol.is_empty() && violation.canonical.is_empty());
            assert!(violation.detail.contains(error), "{violation:?}");
        }
    }

    #[test]
    fn flag_seed_matrix() {
        let (flags, aliases) = canonical_sets();
        let mut cases = 0usize;
        for &flag in &CANONICAL_FLAGS_6_5 {
            let assign_src = format!("pub fn f(x: &mut Env) {{ x.{flag} = true; }}");
            let v1 = scan_source_for_flags("fpline-stamp", "a.rs", &assign_src, &flags, &aliases);
            assert!(v1.iter().any(|v| v.code == "flag_assignment" && v.symbol == flag), "assignment missed for {flag}: {v1:?}");

            let lit_src = format!("pub fn f() -> Envelope {{ Envelope {{ {flag}: true, ..Envelope::default() }} }}");
            let v2 = scan_source_for_flags("fpline-tariff", "b.rs", &lit_src, &flags, &aliases);
            assert!(v2.iter().any(|v| v.code == "flag_struct_literal" && v.symbol == flag), "struct literal missed for {flag}: {v2:?}");

            let serde_src = format!("pub struct S {{ #[serde(rename = \"{flag}\")] pub x: bool }}");
            let v3 = scan_source_for_flags("fpline-integrity", "c.rs", &serde_src, &flags, &aliases);
            assert!(v3.iter().any(|v| v.code == "flag_serde_attr" && v.symbol == flag), "serde attr missed for {flag}: {v3:?}");

            cases += 3;
        }
        assert_eq!(cases, 30, "flag_seed_matrix must verify all 10 flags x 3 forms = 30 cases");
    }

    #[test]
    fn f7_1_and_f7_2_table_driven_bypass_negatives() {
        let (flags, aliases) = canonical_sets();
        // Every bypass shape from REVIEW-falsepass-9 F7.1 & F7.2 MUST be rejected.
        let rust_cases: &[(&str, &str, &str, &str)] = &[
            // F7.1 env, config-reader, and CLI routes
            ("env_var_screaming", "fpline-cli", r#"pub fn f() -> bool { std::env::var("FPLINE_EXECUTION_AUTHORIZED").is_ok() }"#, "execution_authorized"),
            ("option_env_macro", "fpline-service", r#"pub const X: Option<&str> = option_env!("NO_LEAK_CLAIM");"#, "no_leak_claim"),
            ("env_macro", "fpline-stamp", r#"pub const Y: &str = env!("FILING_CLAIM");"#, "filing_claim"),
            ("clap_arg_env", "fpline-cli", r#"pub struct Cli { #[arg(env = "EXECUTION_AUTHORIZED")] pub a: bool }"#, "execution_authorized"),
            ("clap_arg_long_kebab", "fpline-cli", r#"pub struct Cli { #[arg(long = "return-to-service")] pub a: bool }"#, "return_to_service"),
            ("cli_args_iter", "fpline-cli", r#"pub fn f(args: &[String]) -> bool { args.iter().any(|a| a == "--execution-authorized") }"#, "execution_authorized"),
            ("config_toml_reader", "fpline-tariff", r#"pub fn f(tbl: &Map) -> bool { tbl.get("tariff_effectiveness_claim").is_some() }"#, "tariff_effectiveness_claim"),
            ("config_index_reader", "fpline-integrity", r#"pub fn f(cfg: &Map) -> bool { cfg["hca_designation"] }"#, "hca_designation"),
            // F7.2a generic / lowercase struct literals
            ("generic_turbofish_struct_lit", "fpline-tariff", r#"pub fn f() -> Env<V1> { Env::<V1> { execution_authorized: true } }"#, "execution_authorized"),
            ("lowercase_alias_struct_lit", "fpline-tariff", r#"type env = Env; pub fn f() -> env { env { integrity_signoff: true } }"#, "integrity_signoff"),
            // F7.2b fpline-envelope HardFalse spoofing & shorthand bypasses
            ("envelope_hardfalse_tuple_true", "fpline-envelope", r#"pub fn f() -> Env { Env { execution_authorized: HardFalse(true) } }"#, "execution_authorized"),
            ("envelope_hardfalse_from_true", "fpline-envelope", r#"pub fn f() -> Env { Env { execution_authorized: HardFalse::from(true) } }"#, "execution_authorized"),
            ("envelope_hardfalse_generic_bool", "fpline-envelope", r#"pub struct Env { pub execution_authorized: HardFalse<bool> }"#, "execution_authorized"),
            ("envelope_shorthand_param", "fpline-envelope", r#"pub fn make(execution_authorized: bool) -> Env { Env { execution_authorized } }"#, "execution_authorized"),
            ("envelope_hardfalse_not_unit", "fpline-envelope", r#"pub struct HardFalse(pub bool);"#, "HardFalse"),
            ("envelope_hardfalse_shadowing", "fpline-envelope", r#"pub fn f() -> Env { let HardFalse = true; Env { execution_authorized: HardFalse } }"#, "HardFalse"),
            // F7.2c attribute and serialization bypasses
            ("cfg_attr_serde_rename", "fpline-integrity", r#"pub struct S { #[cfg_attr(all(), serde(rename = "maop_of_record_claim"))] pub x: bool }"#, "maop_of_record_claim"),
            ("const_key_serialize_field", "fpline-stamp", r#"const K: &str = "custody_transfer_certified"; impl Serialize for S { fn serialize<T>(&self, s: T) { s.serialize_field(K, &true); } }"#, "custody_transfer_certified"),
            ("json_macro_literal", "fpline-claim", r#"pub fn f() { let _ = serde_json::json!({"regulatory_compliance_claim": true}); }"#, "regulatory_compliance_claim"),
            ("map_insert_literal", "fpline-claim", r#"pub fn f(m: &mut Map) { m.insert("filing_claim", true); }"#, "filing_claim"),
            ("concat_split_literal", "fpline-claim", r#"pub const S: &str = concat!("execution_", "authorized");"#, "execution_authorized"),
            // F7.2d compound assignment, deref/mem::replace, inherent SimAct, K-crate read
            ("bitor_assign", "fpline-stamp", r#"pub fn f(e: &mut Env) { e.execution_authorized |= true; }"#, "execution_authorized"),
            ("deref_mut_assign", "fpline-stamp", r#"pub fn f(e: &mut Env) { *(&mut e.no_leak_claim) = true; }"#, "no_leak_claim"),
            ("mem_replace_mut", "fpline-stamp", r#"pub fn f(e: &mut Env) { let _ = std::mem::replace(&mut e.return_to_service, true); }"#, "return_to_service"),
            ("simact_inherent_method", "fpline-gym-world", r#"impl SimAct { pub fn to_env(&self) -> Env { Env { execution_authorized: true } } }"#, "execution_authorized"),
            ("flag_accessor_setter", "fpline-ratebase", r#"pub fn set(env: &Envelope) { env.flags().filing_claim().set(true); }"#, "filing_claim"),
            ("pascal_case_ident", "fpline-claim", r#"pub struct ExecutionAuthorized(pub bool);"#, "execution_authorized"),
        ];

        for &(label, crate_name, src, want_canon) in rust_cases {
            let v = scan_source_for_flags(crate_name, "src/lib.rs", src, &flags, &aliases);
            let route = matches!(label, "env_var_screaming" | "option_env_macro" | "env_macro"
                | "clap_arg_env" | "clap_arg_long_kebab" | "cli_args_iter");
            assert!(
                v.iter().any(|d| d.canonical == want_canon && (!route || d.code == "flag_env_cli_route")),
                "bypass case `{label}` in `{crate_name}` MUST fail citing `{want_canon}`, got {v:?}"
            );
        }

        // F7.1 config file routes (.toml, .json, .env, .yaml)
        let cfg_cases: &[(&str, &str, &str)] = &[
            ("config.toml", "execution_authorized = true\n", "execution_authorized"),
            ("settings.json", r#"{"no_leak_claim": true}"#, "no_leak_claim"),
            (".env", "FPLINE_FILING_CLAIM=1\n", "filing_claim"),
            ("override.yaml", "tariff-effectiveness-claim: true\n", "tariff_effectiveness_claim"),
        ];
        for &(file, text, want_canon) in cfg_cases {
            let v = scan_config_for_flags("fpline-service", file, text.as_bytes(), &flags, &aliases);
            assert!(
                v.iter().any(|d| d.code == "flag_config_route" && d.canonical == want_canon),
                "config route `{file}` MUST fail citing `{want_canon}`, got {v:?}"
            );
        }

        // F7.2 residual negatives: reject HardFalse spoofs via bindings, declarations, or aliases.
        let f72_env_spoofs: &[(&str, &str)] = &[
            (
                "envelope_loop_binding_hardfalse",
                "pub fn spoof() { for HardFalse in [true] { let _ = Flags { execution_authorized: HardFalse }; } }",
            ),
            (
                "envelope_mut_loop_binding_hardfalse",
                "pub fn spoof() { for mut HardFalse in [true] { let _ = Flags { execution_authorized: HardFalse }; } }",
            ),
            (
                "envelope_at_pattern_loop_binding_hardfalse",
                "pub fn spoof() { for HardFalse @ _ in [true] { let _ = Flags { execution_authorized: HardFalse }; } }",
            ),
            (
                "envelope_type_alias_hardfalse",
                "pub type HardFalse = bool;\npub struct F { pub execution_authorized: HardFalse }\n",
            ),
            (
                "envelope_enum_hardfalse",
                "pub enum HardFalse { True, False }\npub struct F { pub execution_authorized: HardFalse }\n",
            ),
            (
                "envelope_union_hardfalse",
                "pub union HardFalse { pub b: bool }\npub struct F { pub execution_authorized: HardFalse }\n",
            ),
            (
                "envelope_use_as_hardfalse",
                "use core::primitive::bool as HardFalse;\npub struct F { pub execution_authorized: HardFalse }\n",
            ),
            (
                "envelope_param_hardfalse_bool",
                "pub fn spoof(HardFalse: bool) -> Flags { Flags { execution_authorized: HardFalse } }\n",
            ),
        ];
        for &(label, src) in f72_env_spoofs {
            let v = scan_source_for_flags("fpline-envelope", "src/lib.rs", src, &flags, &aliases);
            assert!(
                v.iter().any(|d| d.code == "hardfalse_not_unit_struct")
                    && v.iter().any(|d| d.canonical == "execution_authorized"),
                "F7.2 envelope spoof `{label}` MUST emit both hardfalse_not_unit_struct and flag violation; got {v:?}"
            );
        }

        // Nit: `normalize_snake` handles consecutive capitals (`HCADesignation`, `MAOPOfRecordClaim`).
        assert_eq!(normalize_snake("HCADesignation"), "hca_designation");
        assert_eq!(normalize_snake("MAOPOfRecordClaim"), "maop_of_record_claim");
        let v_acro = scan_source_for_flags(
            "fpline-integrity",
            "src/lib.rs",
            "pub struct HCADesignation(pub bool);\npub struct MAOPOfRecordClaim(pub bool);\n",
            &flags,
            &aliases,
        );
        assert!(v_acro.iter().any(|d| d.canonical == "hca_designation"), "{v_acro:?}");
        assert!(v_acro.iter().any(|d| d.canonical == "maop_of_record_claim"), "{v_acro:?}");
    }

    #[test]
    fn typed_read_ok() {
        let (flags, aliases) = canonical_sets();
        let source = "pub fn read(env: &Envelope) -> HardFalse { env.flags().filing_claim() }";
        assert!(scan_source_for_flags("fpline-ratebase", "src/lib.rs", source, &flags, &aliases).is_empty());
    }

    #[test]
    fn serde_flag_spelling_is_decoded() {
        let (flags, aliases) = canonical_sets();
        for literal in [
            r#""filing\x5fclaim""#, r#""filing\u{5f}claim""#, r#""filing\nclaim""#, r##"r#"filing_claim"#"##,
        ] {
            let source = format!("pub struct S {{ #[serde(rename = {literal})] pub x: bool }}");
            let violations = scan_source_for_flags("fpline-ratebase", "src/lib.rs", &source, &flags, &aliases);
            assert!(violations.iter().any(|d| d.code == "flag_serde_attr" && d.canonical == "filing_claim"),
                "{literal}: {violations:?}");
        }
    }

    #[test]
    fn envelope_const_and_static_hardfalse_report_keyword_diagnostic() {
        let (flags, aliases) = canonical_sets();
        for keyword in ["const", "static"] {
            let src = format!(
                "{keyword} HardFalse: bool = true;\n\
                 fn spoof() -> Flags {{ Flags {{ execution_authorized: HardFalse }} }}"
            );
            let violations =
                scan_source_for_flags("fpline-envelope", "src/lib.rs", &src, &flags, &aliases);
            assert!(
                violations.iter().any(|v| {
                    v.code == "hardfalse_not_unit_struct"
                        && v.detail == "shadowing `HardFalse` binding is forbidden inside `fpline-envelope`"
                }) && violations.iter().any(|v| v.canonical == "execution_authorized"),
                "`{keyword}` must emit the keyword-binding and flag diagnostics: {violations:?}"
            );
        }
    }

    #[test]
    fn retired_alias() {
        let (flags, aliases) = canonical_sets();
        for &(alias, canonical) in &CANONICAL_RETIRED_ALIASES {
            let src = format!("pub fn f(x: &mut Env) {{ x.{alias} = true; }}");
            let v = scan_source_for_flags("fpline-integrity", "a.rs", &src, &flags, &aliases);
            assert!(
                v.iter().any(|d| d.code == "retired_alias" && d.symbol == alias && d.canonical == canonical && d.detail.contains(canonical)),
                "retired alias `{alias}` must fail naming canonical `{canonical}`: {v:?}"
            );
            let serde_src = format!("pub struct S {{ #[serde(alias = \"{alias}\")] pub f: bool }}");
            let vs = scan_source_for_flags("fpline-envelope", "b.rs", &serde_src, &flags, &aliases);
            assert!(
                vs.iter().any(|d| d.code == "retired_alias" && d.symbol == alias && d.canonical == canonical),
                "retired alias `{alias}` must be rejected even inside fpline-envelope: {vs:?}"
            );
        }
    }

    #[test]
    fn envelope_definition_ok() {
        let (flags, aliases) = canonical_sets();
        let src = fs::read_to_string(repo_root().join("data/fixtures/bd-007/seeded/valid_envelope_hardfalse.rs"))
            .expect("valid_envelope_hardfalse.rs fixture exists");
        let v = scan_source_for_flags("fpline-envelope", "src/lib.rs", &src, &flags, &aliases);
        assert!(v.is_empty(), "permitted structural HardFalse envelope definitions must pass: {v:?}");
    }

    #[test]
    fn envelope_hardfalse_serde_impls_pass() {
        let (flags, aliases) = canonical_sets();
        let src = r#"
pub struct HardFalse;

impl serde::Serialize for HardFalse {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(false)
    }
}

impl<'de> serde::Deserialize<'de> for HardFalse
where
    HardFalse: Sized,
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if <bool as serde::Deserialize<'de>>::deserialize(deserializer)? {
            Err(serde::de::Error::custom("protected flag must be false"))
        } else {
            Ok(Self)
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flags {
    execution_authorized: HardFalse,
    filing_claim: HardFalse,
}
"#;
        let violations = scan_source_for_flags("fpline-envelope", "src/flags.rs", src, &flags, &aliases);
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn envelope_serde_cannot_serialize_a_protected_flag_as_true() {
        let (flags, aliases) = canonical_sets();
        let src = r#"
pub struct Flags;

impl serde::Serialize for Flags {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut fields = serializer.serialize_struct("Flags", 1)?;
        fields.serialize_field("filing_claim", &true)?;
        fields.end()
    }
}
"#;
        let violations = scan_source_for_flags("fpline-envelope", "src/flags.rs", src, &flags, &aliases);
        assert!(
            violations.iter().any(|v| v.code == "flag_serde_attr" && v.canonical == "filing_claim"),
            "explicit true wire field must fail: {violations:?}"
        );
    }

    #[test]
    fn simact_into_flag() {
        let (flags, aliases) = canonical_sets();
        let src = fs::read_to_string(repo_root().join("data/fixtures/bd-007/seeded/simact_into_flag.rs"))
            .expect("simact_into_flag.rs fixture exists");
        let v = scan_source_for_flags("fpline-gym-world", "src/lib.rs", &src, &flags, &aliases);
        assert!(
            v.iter().any(|d| d.code == "simact_into_flag" && d.canonical == "execution_authorized"),
            "From<SimAct> targeting a flag field must be rejected: {v:?}"
        );
    }

    #[test]
    fn prop_order_world_and_local_rename_invariance() {
        let root = repo_root();
        let golden = root.join("data/golden/bd-007/flags-6.5.toml");
        let source = fs::read_to_string(&golden).unwrap();
        let marker = "\n[[flag]]\n";
        let mut sections = source.split(marker);
        let mut reversed = sections.next().unwrap().to_owned();
        for section in sections.collect::<Vec<_>>().into_iter().rev() {
            reversed.push_str(marker);
            reversed.push_str(section);
        }
        assert_ne!(parse_flags_from_toml(&source).unwrap().flags, parse_flags_from_toml(&reversed).unwrap().flags);
        let permuted_path = std::env::temp_dir().join(format!("bd007-permuted-{}.toml", std::process::id()));
        fs::write(&permuted_path, reversed).unwrap();
        let normal = resolve_flag_source(&root, Some(&golden), None).unwrap();
        let permuted = resolve_flag_source(&root, Some(&permuted_path), None).unwrap();
        let _ = fs::remove_file(&permuted_path);
        assert!(normal.parity.ok && permuted.parity.ok);

        for &flag in &CANONICAL_FLAGS_6_5 {
            for world in ["World::G", "World::S", "World::L"] {
                for local in ["env", "rec", "alpha_ctx", "out_envelope"] {
                    let src = format!("pub fn emit({local}: &mut Envelope) {{ let _w = {world}; {local}.{flag} = true; }}");
                    let v_a = scan_source_for_flags("fpline-claim", "m.rs", &src, &normal.scan_flags, &normal.scan_aliases);
                    let v_b = scan_source_for_flags("fpline-claim", "m.rs", &src, &permuted.scan_flags, &permuted.scan_aliases);
                    assert_eq!(v_a.len(), 1);
                    assert_eq!(v_a[0].code, "flag_assignment");
                    assert_eq!(v_a[0].canonical, flag);
                    assert_eq!(v_a[0].code, v_b[0].code);
                    assert_eq!(v_a[0].canonical, v_b[0].canonical);
                }
            }
        }
    }

    #[test]
    fn descriptive_flag_words_in_test_names_do_not_exempt_test_bodies() {
        let (flags, aliases) = canonical_sets();
        let scan = |source| scan_source_for_flags("fpline-claim", "tests/claim_replay.rs", source, &flags, &aliases);
        let source = "#[test]\nfn filing_claim_cold_replay_restores_source_records() {}";
        let violations = scan(source);
        assert!(violations.is_empty(), "{violations:?}");

        let bad = source.replace("{}", "{ fixture().filing_claim = true; }");
        let violations = scan(&bad);
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert_eq!(violations[0].code, "flag_assignment");
        assert_eq!(violations[0].canonical, "filing_claim");

        let violations = scan("#[test]\nfn filing_claim() {}");
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert_eq!(violations[0].code, "flag_forbidden_occurrence");
        assert_eq!(violations[0].canonical, "filing_claim");
    }

    #[test]
    fn descriptive_flag_words_in_function_names_require_a_direct_test_attribute() {
        let (flags, aliases) = canonical_sets();
        for (case, source, line) in [
            ("ordinary function", "fn filing_claim_shortcut() {}", 1),
            ("cfg(test)", "#[cfg(test)]\nfn filing_claim_x() {}", 2),
            ("namespaced test", "#[tokio::test]\nfn filing_claim_x() {}", 2),
            ("doc comment", "/// #[test]\nfn filing_claim_x() {}", 2),
            ("attribute on preceding item", "#[test]\nfn preceding_test() {}\nfn filing_claim_x() {}", 3),
        ] {
            let violations = scan_source_for_flags("fpline-claim", "src/lib.rs", source, &flags, &aliases);
            assert_eq!(violations.len(), 1, "{case}: {violations:?}");
            let violation = &violations[0];
            assert_eq!((violation.line, violation.col), (line, 4), "{case}: {violation:?}");
            assert_eq!(violation.code, "flag_forbidden_occurrence", "{case}: {violation:?}");
            assert_eq!(violation.canonical, "filing_claim", "{case}: {violation:?}");
        }
    }

    #[test]
    fn descriptive_flag_words_in_production_bindings_and_reads_are_refused() {
        let (flags, aliases) = canonical_sets();
        let source = concat!(
            "fn emit(requested: bool) {\n",
            "    let filing_claim_enabled = requested;\n",
            "    if filing_claim_enabled { std::hint::black_box(true); }\n",
            "}\n",
        );
        let violations = scan_source_for_flags("fpline-claim", "src/lib.rs", source, &flags, &aliases);
        let actual: Vec<_> = violations.iter()
            .map(|v| (v.line, v.col, v.code.as_str(), v.canonical.as_str()))
            .collect();
        assert_eq!(actual, [
            (2, 9, "flag_assignment", "filing_claim"),
            (3, 8, "flag_forbidden_occurrence", "filing_claim"),
        ]);
    }

    #[test]
    fn descriptive_test_names_do_not_exempt_retired_aliases() {
        let (flags, aliases) = canonical_sets();
        let source = "#[test]\nfn return_to_service_authorized_replay() {}";
        let violations = scan_source_for_flags("fpline-claim", "tests/claim_replay.rs", source, &flags, &aliases);
        assert_eq!(violations.len(), 1, "{violations:?}");
        let violation = &violations[0];
        assert_eq!((violation.line, violation.col), (2, 4));
        assert_eq!(violation.code, "retired_alias");
        assert_eq!(violation.symbol, "return_to_service_authorized");
        assert_eq!(violation.canonical, "return_to_service");
    }

    #[test]
    fn upper_camel_type_names_may_contain_strict_flag_fragments() {
        let (flags, aliases) = canonical_sets();
        let source = r#"
struct FilingClaimTiming { observed_at: u64 }
impl FilingClaimTiming {
    fn new() -> Self { Self { observed_at: 0 } }
}
fn at_time(timing: FilingClaimTiming) -> FilingClaimTiming {
    FilingClaimTiming { observed_at: timing.observed_at }
}
fn default_time() -> FilingClaimTiming { FilingClaimTiming::new() }
struct FilingClaimX;
"#;
        let violations = scan_source_for_flags("fpline-claim", "src/filing_reported.rs", source, &flags, &aliases);
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn upper_camel_exception_preserves_flag_diagnostics() {
        let (flags, aliases) = canonical_sets();
        for (source, code, symbol, canonical) in [
            ("struct FilingClaim;", "flag_forbidden_occurrence", "filing_claim", "filing_claim"),
            ("struct FILING_CLAIM;", "flag_forbidden_occurrence", "filing_claim", "filing_claim"),
            ("struct filingClaim;", "flag_forbidden_occurrence", "filing_claim", "filing_claim"),
            ("struct FILINGClaimX;", "flag_forbidden_occurrence", "filing_claim", "filing_claim"),
            ("struct FilingCLAIMX;", "flag_forbidden_occurrence", "filing_claim", "filing_claim"),
            ("const FILING_CLAIM_ENABLED: bool = true;", "flag_assignment", "filing_claim", "filing_claim"),
            ("fn check() { if FILING_CLAIM_ENABLED { observe(); } }",
                "flag_forbidden_occurrence", "filing_claim", "filing_claim"),
            ("fn make() -> FilingClaimTiming { FilingClaimTiming { filing_claim: true } }",
                "flag_struct_literal", "filing_claim", "filing_claim"),
            (r#"#[derive(serde::Serialize)] struct Wire { #[doc = "field"] FilingClaimEnabled: bool }"#,
                "flag_struct_literal", "filing_claim", "filing_claim"),
            (r#"#[serde(rename = "filing_claim")] struct FilingClaimTiming;"#,
                "flag_serde_attr", "filing_claim", "filing_claim"),
            ("struct ReturnToServiceAuthorizedTiming;",
                "retired_alias", "return_to_service_authorized", "return_to_service"),
        ] {
            let violations = scan_source_for_flags("fpline-claim", "src/lib.rs", source, &flags, &aliases);
            assert_eq!(violations.len(), 1, "{source}: {violations:?}");
            let violation = &violations[0];
            assert_eq!(
                (violation.code.as_str(), violation.symbol.as_str(), violation.canonical.as_str()),
                (code, symbol, canonical),
                "{source}: {violation:?}",
            );
        }
    }

    #[test]
    fn prop_bootstrap_and_flags_toml_parity_and_drift() {
        let root = repo_root();
        let golden = root.join("data/golden/bd-007/flags-6.5.toml");
        let reg_md = root.join("planning/draft/REGISTRIES.md");
        let profs = root.join("registries/build_profiles.toml");

        let r_boot = check_workspace_flags(&root, Some(&reg_md), Some(&golden), &profs, &[], "cut-1")
            .expect("bootstrap check");
        let r_toml = check_workspace_flags(&root, Some(&golden), Some(&reg_md), &profs, &[], "cut-1")
            .expect("flags.toml check");
        assert!(r_boot.passed() && r_toml.passed(),
            "bootstrap parity={:?}, violations={:?}\nTOML parity={:?}, violations={:?}",
            r_boot.parity, r_boot.violations, r_toml.parity, r_toml.violations);
        assert_eq!(r_boot.source_kind, "registries_md_bootstrap");
        assert_eq!(r_toml.source_kind, "flags_toml");
        assert_eq!(r_boot.ordered_flags, CANONICAL_FLAGS_6_5.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        assert_eq!(r_boot.ordered_flags, r_toml.ordered_flags);

        let tmp = std::env::temp_dir().join(format!("fpline-bd007-drift-{}.toml", std::process::id()));
        let drifted = "schema = 1\n[[flag]]\nname = \"execution_authorized\"\n[[flag]]\nname = \"bogus_extra_flag\"\n";
        fs::write(&tmp, drifted).expect("write drifted flags");
        let r_drift = check_workspace_flags(&root, Some(&tmp), Some(&reg_md), &profs, &[], "cut-1")
            .expect("drift scan completes");
        let _ = fs::remove_file(&tmp);
        assert!(!r_drift.parity.ok);
        assert!(r_drift.parity.missing.contains(&"tariff_effectiveness_claim".to_owned()));
        assert!(r_drift.parity.extra.contains(&"bogus_extra_flag".to_owned()));
        assert!(r_drift.witness.is_none(), "bootstrap drift must withhold static witness");
        assert!(!r_drift.passed());
    }

    #[test]
    fn retired_alias_target_drift_withholds_witness() {
        let root = repo_root();
        let golden = root.join("data/golden/bd-007/flags-6.5.toml");
        let tmp = std::env::temp_dir().join(format!("bd007-alias-drift-{}.toml", std::process::id()));
        let original = fs::read_to_string(golden).unwrap();
        let mut source = original.replacen(r#"retired_aliases = ["return_to_service_authorized"]"#, "retired_aliases = []", 1);
        assert_ne!(source, original);
        source.push_str("\n[[retired_alias]]\nalias = \"return_to_service_authorized\"\ncanonical = \"filing_claim\"\n");
        fs::write(&tmp, source).unwrap();
        let report = check_workspace_flags(
            &root, Some(&tmp), None, &root.join("registries/build_profiles.toml"), &[], "alias-drift",
        ).unwrap();
        let _ = fs::remove_file(&tmp);
        assert!(!report.passed() && report.witness.is_none());
        assert!(report.parity.missing.is_empty() && report.parity.extra.is_empty());
        assert_eq!(report.parity.alias_drift.len(), 1);
        assert!(report.parity.alias_drift[0].contains("return_to_service_authorized"));
        assert!(report.parity.alias_drift[0].contains("filing_claim"));
    }

    #[test]
    fn flag_load_refuses_duplicate_canonical_rows_and_alias_conflicts_in_either_order() {
        let md_header = "## 5. Hard-false flags\n";
        let md_wrong = "| 6 | `filing_claim` | `return_to_service_authorized` |\n";
        let md_right = "| 7 | `return_to_service` | `return_to_service_authorized` |\n";
        let toml_wrong = "[[flag]]\nname = \"filing_claim\"\nretired_aliases = [\"return_to_service_authorized\"]\n";
        let toml_right = "[[flag]]\nname = \"return_to_service\"\nretired_aliases = [\"return_to_service_authorized\"]\n";
        let conflict = "conflicting retired alias `return_to_service_authorized` maps to both `filing_claim` and `return_to_service`";
        for (first, second) in [(md_wrong, md_right), (md_right, md_wrong)] {
            assert_eq!(parse_flags_from_registries_md(&format!("{md_header}{first}{second}")).unwrap_err(), conflict);
        }
        for (first, second) in [(toml_wrong, toml_right), (toml_right, toml_wrong)] {
            assert_eq!(parse_flags_from_toml(&format!("{first}{second}")).unwrap_err(), conflict);
        }
        let standalone = "[[retired_alias]]\nalias = \"return_to_service_authorized\"\ncanonical = \"filing_claim\"\n";
        assert_eq!(parse_flags_from_toml(&format!("{toml_right}{standalone}")).unwrap_err(), conflict);
        let duplicate = "duplicate canonical flag `return_to_service`";
        assert_eq!(parse_flags_from_registries_md(&format!("{md_header}{md_right}{md_right}")).unwrap_err(), duplicate);
        assert_eq!(parse_flags_from_toml(&format!("{toml_right}{toml_right}")).unwrap_err(), duplicate);
    }

    #[test]
    fn f7_3_per_profile_resolved_closure_isolation_and_duplicate_witness_rejection() {
        // 1. Per-profile closure isolation: a violation in a crate reachable ONLY in `m0`
        //    (and NOT in `m0-kill-fsql`) must fail `m0` while `m0-kill-fsql` stays PASS.
        let root = repo_root();
        let tmp = std::env::temp_dir().join(format!("fpline-bd007-f73-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        for c in ["fpline-service", "fpline-cli", "fpline-fsql-only"] {
            fs::create_dir_all(tmp.join(format!("crates/{c}/src"))).unwrap();
            fs::write(tmp.join(format!("crates/{c}/Cargo.toml")), format!("[package]\nname = \"{c}\"\nversion = \"0.0.1\"\nedition = \"2024\"\n")).unwrap();
        }
        fs::write(tmp.join("crates/fpline-service/src/lib.rs"), "pub fn ok() -> u32 { 1 }\n").unwrap();
        fs::write(tmp.join("crates/fpline-cli/src/lib.rs"), "pub fn cli_ok() -> u32 { 2 }\n").unwrap();
        // Seed violation ONLY in `fpline-fsql-only`, which is reachable ONLY in `m0`.
        fs::write(tmp.join("crates/fpline-fsql-only/src/lib.rs"), "pub fn leak() -> bool { std::env::var(\"EXECUTION_AUTHORIZED\").is_ok() }\n").unwrap();
        fs::write(tmp.join("crates/fpline-fsql-only/robot.schema.json"), br#"{"properties": "#).unwrap();

        let mk_pkg = |name: &str| {
            format!(
                r#"{{"id":"path+file://${{FIXTURE_ROOT}}/crates/{name}#0.0.1","name":"{name}","version":"0.0.1","source":null,"manifest_path":"${{FIXTURE_ROOT}}/crates/{name}/Cargo.toml","dependencies":[],"targets":[{{"kind":["lib"],"name":"{name}"}}],"features":{{}}}}"#
            )
        };
        let meta_m0 = format!(
            r#"{{"packages":[{},{},{}],"workspace_members":["path+file://${{FIXTURE_ROOT}}/crates/fpline-service#0.0.1","path+file://${{FIXTURE_ROOT}}/crates/fpline-cli#0.0.1","path+file://${{FIXTURE_ROOT}}/crates/fpline-fsql-only#0.0.1"],"resolve":{{"root":null,"nodes":[{{"id":"path+file://${{FIXTURE_ROOT}}/crates/fpline-service#0.0.1","deps":[{{"pkg":"path+file://${{FIXTURE_ROOT}}/crates/fpline-fsql-only#0.0.1","name":"fpline_fsql_only","dep_kinds":[{{"kind":null}}]}}],"features":["m0"]}},{{"id":"path+file://${{FIXTURE_ROOT}}/crates/fpline-cli#0.0.1","deps":[],"features":["m0"]}},{{"id":"path+file://${{FIXTURE_ROOT}}/crates/fpline-fsql-only#0.0.1","deps":[],"features":[]}}]}}}}"#,
            mk_pkg("fpline-service"), mk_pkg("fpline-cli"), mk_pkg("fpline-fsql-only")
        );
        let meta_kf = format!(
            r#"{{"packages":[{},{},{}],"workspace_members":["path+file://${{FIXTURE_ROOT}}/crates/fpline-service#0.0.1","path+file://${{FIXTURE_ROOT}}/crates/fpline-cli#0.0.1","path+file://${{FIXTURE_ROOT}}/crates/fpline-fsql-only#0.0.1"],"resolve":{{"root":null,"nodes":[{{"id":"path+file://${{FIXTURE_ROOT}}/crates/fpline-service#0.0.1","deps":[],"features":["m0"]}},{{"id":"path+file://${{FIXTURE_ROOT}}/crates/fpline-cli#0.0.1","deps":[],"features":["m0"]}},{{"id":"path+file://${{FIXTURE_ROOT}}/crates/fpline-fsql-only#0.0.1","deps":[],"features":[]}}]}}}}"#,
            mk_pkg("fpline-service"), mk_pkg("fpline-cli"), mk_pkg("fpline-fsql-only")
        );
        let m0_p = tmp.join("m0.json");
        let kf_p = tmp.join("m0-kill-fsql.json");
        fs::write(&m0_p, meta_m0).unwrap();
        fs::write(&kf_p, meta_kf).unwrap();

        let pmap = BTreeMap::from([
            ("m0".to_owned(), m0_p),
            ("m0-kill-fsql".to_owned(), kf_p),
        ]);
        let rep = check_workspace_flags_with_profiles(
            &root,
            None,
            None,
            &root.join("registries/build_profiles.toml"),
            &[],
            &pmap,
            Some(&tmp),
            "cut-f73",
            false,
        ).expect("per-profile resolved closure check");
        let _ = fs::remove_dir_all(&tmp);

        let w = rep.witness.as_ref().expect("witness emitted");
        let m0_res = w.shipped_profiles.iter().find(|p| p.profile_id == "m0").expect("m0 result");
        let kf_res = w.shipped_profiles.iter().find(|p| p.profile_id == "m0-kill-fsql").expect("kf result");
        assert_eq!(m0_res.resolution_mode, "fixture_closure");
        assert_eq!(kf_res.resolution_mode, "fixture_closure");
        assert_eq!(m0_res.verdict, "FAIL", "m0 reaches fpline-fsql-only and must FAIL");
        assert!(!m0_res.eligible);
        assert_eq!(kf_res.verdict, "PASS", "m0-kill-fsql does not reach fpline-fsql-only and must PASS");
        assert!(!kf_res.eligible);
        assert_ne!(m0_res.closure_digest, kf_res.closure_digest);
        assert!(!rep.passed(), "overall witness fails while m0 fails");
        assert!(rep.violations.iter().any(|v| v.canonical == "execution_authorized"));
        assert!(rep.violations.iter().any(|v| v.code == INVALID_FLAG_SCHEMA));
        let report_json = rep.to_json_value();
        let filing = report_json.get("gate_file_04_filing_claim").expect("filing report");
        assert_eq!(filing.get("eligible").and_then(Json::as_bool), Some(false));
        assert_eq!(filing.get("verdict").and_then(Json::as_str), Some("FAIL"));

        // 2. Duplicate stage_id conjunction: [w_static_pass, w_static_fail, w_golden, w_fuzz] MUST FAIL.
        let cut = GateCore02Cut {
            candidate_digest: "blake3:1111111111111111111111111111111111111111111111111111111111111111".into(),
            profiles_digest: "blake3:2222222222222222222222222222222222222222222222222222222222222222".into(),
            registry_digest: "blake3:3333333333333333333333333333333333333333333333333333333333333333".into(),
            anchor: "cut-dup".into(),
        };
        let mk_prof = |pid: &str, ok: bool| ProfileStaticResult {
            profile_id: pid.into(), milestone: "M0".into(), target_triple: "x86_64-unknown-linux-gnu".into(),
            stage_id: "GATE-CORE-02/M0/static".into(), verdict: if ok { "PASS" } else { "FAIL" }.into(),
            eligible: ok, resolution_mode: "resolved_closure".into(), closure_crates: vec![], closure_digest: String::new(),
            invocation_digest: Some("fixture-invocation".into()),
        };
        let w_pass = StageWitness {
            stage_id: "GATE-CORE-02/M0/static".into(), stage_kind: "static".into(),
            verdict: "PASS".into(), eligible: true,
            candidate_digest: cut.candidate_digest.clone(), profiles_digest: cut.profiles_digest.clone(),
            registry_digest: cut.registry_digest.clone(), anchor: cut.anchor.clone(),
            shipped_profiles: vec![mk_prof("m0", true), mk_prof("m0-kill-fsql", true)],
        };
        let mut w_fail = w_pass.clone();
        w_fail.verdict = "FAIL".into();
        w_fail.eligible = false;
        let w_gold = StageWitness {
            stage_id: "GATE-CORE-02/M0/golden".into(), stage_kind: "golden".into(),
            verdict: "PASS".into(), eligible: true,
            candidate_digest: cut.candidate_digest.clone(), profiles_digest: cut.profiles_digest.clone(),
            registry_digest: cut.registry_digest.clone(), anchor: cut.anchor.clone(), shipped_profiles: vec![],
        };
        let w_fuzz = StageWitness {
            stage_id: "GATE-CORE-02/M0/export_fuzz".into(), stage_kind: "export_fuzz".into(),
            verdict: "PASS".into(), eligible: true,
            candidate_digest: cut.candidate_digest.clone(), profiles_digest: cut.profiles_digest.clone(),
            registry_digest: cut.registry_digest.clone(), anchor: cut.anchor.clone(), shipped_profiles: vec![],
        };
        let dup_rep = evaluate_gate_core_02_conjunction(
            &cut,
            &["m0".into(), "m0-kill-fsql".into()],
            &[w_pass, w_fail, w_gold, w_fuzz],
        );
        assert!(!dup_rep.eligible, "conflicting duplicate stage witness MUST fail conjunction: {dup_rep:?}");
        assert!(dup_rep.diagnostics.iter().any(|(c, _)| c == "ineligible_stage_witness"));
    }

    #[test]
    fn golden_flags_digest_and_seeded_fixtures() {
        let root = repo_root();
        let golden_bytes = fs::read(root.join("data/golden/bd-007/flags-6.5.toml")).expect("read golden");
        assert_eq!(blake3_digest(&golden_bytes), PINNED_FLAGS_GOLDEN_BLAKE3, "golden flags-6.5.toml BLAKE3 pin mismatch");

        let manifest_text = fs::read_to_string(root.join("data/fixtures/bd-007/seeded/manifest.toml")).expect("read manifest");
        let doc = toml_lite::parse(&manifest_text).expect("parse manifest");
        assert_eq!(doc.root.get("golden_flags_blake3").and_then(TomlValue::as_str), Some(PINNED_FLAGS_GOLDEN_BLAKE3));

        let (flags, aliases) = canonical_sets();
        for item in doc.root.get("fixture").and_then(TomlValue::as_array).expect("[[fixture]]") {
            let tbl = item.as_table().expect("fixture table");
            let file = tbl.get("file").and_then(TomlValue::as_str).expect("file");
            let crate_name = tbl.get("crate").and_then(TomlValue::as_str).expect("crate");
            let check = tbl.get("check").and_then(TomlValue::as_str).expect("check");
            let expect = tbl.get("expect").and_then(TomlValue::as_str).expect("expect");
            let pin = tbl.get("blake3").and_then(TomlValue::as_str).expect("blake3");
            let p = root.join("data/fixtures/bd-007/seeded").join(file);
            let bytes = fs::read(&p).expect("read fixture");
            assert_eq!(blake3_digest(&bytes), pin, "fixture digest mismatch for {file}");
            if check == "check-flags" {
                let src = String::from_utf8(bytes).expect("utf8");
                let v = scan_source_for_flags(crate_name, file, &src, &flags, &aliases);
                if expect == "PASS" {
                    assert!(v.is_empty(), "expected PASS for {file}, got {v:?}");
                } else {
                    let want_code = tbl.get("expected_code").and_then(TomlValue::as_str).expect("expected_code");
                    let want_sym = tbl.get("expected_symbol").and_then(TomlValue::as_str).expect("expected_symbol");
                    assert!(
                        v.iter().any(|d| d.code == want_code && d.symbol == want_sym),
                        "fixture {file} must fail with ({want_code}, {want_sym}), got {v:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn stage_negative_controls_and_gate_file_04_forwarding() {
        let root = repo_root();
        let report = check_workspace_flags(
            &root, None, None, &root.join("registries/build_profiles.toml"), &[], "cut-m0",
        ).expect("live repo check-flags");
        assert!(report.passed(), "live check-flags parity={:?}, violations={:?}", report.parity, report.violations);
        let workspace = report.witness.clone().expect("workspace scan witness");
        assert!(!workspace.eligible);
        let mut w_static = workspace.clone();
        w_static.eligible = true;
        w_static.verdict = "PASS".to_owned();
        for p in &mut w_static.shipped_profiles {
            p.eligible = true;
            p.verdict = "PASS".to_owned();
            p.resolution_mode = "resolved_closure".to_owned();
            p.invocation_digest = Some("fixture-invocation".into());
        }
        assert_eq!(w_static.stage_id, "GATE-CORE-02/M0/static");
        assert_eq!(w_static.shipped_profiles.len(), 2, "must cover all shipped profiles (m0, m0-kill-fsql)");
        let json_val = report.to_json_value();
        assert_eq!(json_val.get("gate_file_04_filing_claim").and_then(|g| g.get("eligible")).and_then(Json::as_bool), Some(false));
        assert_eq!(json_val.get("gate_file_04_filing_claim").and_then(|g| g.get("forwarded_to")).and_then(Json::as_str), Some("BD-091"));

        let cut = GateCore02Cut {
            candidate_digest: w_static.candidate_digest.clone(),
            profiles_digest: w_static.profiles_digest.clone(),
            registry_digest: w_static.registry_digest.clone(),
            anchor: w_static.anchor.clone(),
        };
        let req_profs = vec!["m0".to_owned(), "m0-kill-fsql".to_owned()];
        let mk_companion = |id: &str, kind: &str| StageWitness {
            stage_id: id.to_owned(), stage_kind: kind.to_owned(), verdict: "PASS".to_owned(), eligible: true,
            candidate_digest: cut.candidate_digest.clone(), profiles_digest: cut.profiles_digest.clone(),
            registry_digest: cut.registry_digest.clone(), anchor: cut.anchor.clone(), shipped_profiles: vec![],
        };
        let w_golden = mk_companion("GATE-CORE-02/M0/golden", "golden");
        let w_fuzz = mk_companion("GATE-CORE-02/M0/export_fuzz", "export_fuzz");

        let ok = evaluate_gate_core_02_conjunction(&cut, &req_profs, &[w_static.clone(), w_golden.clone(), w_fuzz.clone()]);
        assert!(ok.eligible, "valid 3-stage conjunction must pass: {ok:?}");
        let mut spoofed = w_static.clone();
        spoofed.shipped_profiles[0].resolution_mode = "workspace_bootstrap".to_owned();
        let r = evaluate_gate_core_02_conjunction(&cut, &req_profs, &[spoofed, w_golden.clone(), w_fuzz.clone()]);
        assert!(!r.eligible && r.diagnostics.iter().any(|(c, _)| c == "missing_shipped_profile"), "{r:?}");
        let r = evaluate_gate_core_02_conjunction(&cut, &req_profs, &[workspace, w_golden.clone(), w_fuzz.clone()]);
        assert!(!r.eligible && r.diagnostics.iter().any(|(c, _)| c == "ineligible_stage_witness"), "{r:?}");

        let mut missing_prof = w_static.clone();
        missing_prof.shipped_profiles.retain(|p| p.profile_id != "m0-kill-fsql");
        let r1 = evaluate_gate_core_02_conjunction(&cut, &req_profs, &[missing_prof, w_golden.clone(), w_fuzz.clone()]);
        assert!(!r1.eligible && r1.diagnostics.iter().any(|(c, _)| c == "missing_shipped_profile"), "{r1:?}");

        let mut stale = w_static.clone();
        stale.candidate_digest = "blake3:0000000000000000000000000000000000000000000000000000000000000000".to_owned();
        let r2 = evaluate_gate_core_02_conjunction(&cut, &req_profs, &[stale, w_golden.clone(), w_fuzz.clone()]);
        assert!(!r2.eligible && r2.diagnostics.iter().any(|(c, _)| c == "stale_static_witness"), "{r2:?}");

        let mut subst = w_static;
        subst.stage_kind = "golden".to_owned();
        let r3 = evaluate_gate_core_02_conjunction(&cut, &req_profs, &[subst, w_golden, w_fuzz]);
        assert!(!r3.eligible && r3.diagnostics.iter().any(|(c, _)| c == "substituted_stage_kind"), "{r3:?}");
    }
}
