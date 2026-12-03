#![forbid(unsafe_code)]

//! BD-006: `xtask check-lifts` over `registries/lifts.toml` (schema_version = 2, §41.7, L-6, INV-SUB-22).
//!
//! Verifies `[[lift]]` and `[[analogue]]` rows bidirectionally against `//! Provenance:`
//! target file headers, 40-hex commit SHAs, 64-hex `sha256_at_lift` digests, guard test
//! existence, and the M0–M2 zero-frankensim-lift boundary (B7 D-12 / L2-01).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use crate::check_flags::{Tok, TokKind, lex_rust};
use crate::hash::blake3::hex_digest as blake3_hex;
pub use crate::hash::sha256::hex_digest as sha256_hex;
use crate::json::escape_str as json_escape;
use crate::toml_lite;

pub const EXPECTED_LIFTS_SCHEMA: i64 = 2;

/// Expected upstream origin token in `//! Provenance: <origin> <source> @ <commit>; ...` (§41.7).
pub const EXPECTED_PROVENANCE_ORIGIN: &str = "frankensim";

/// Forbidden M0–M2 lift sources that use rider-free implementations (L-6, §41.7).
const NO_LIFT_ROW_SOURCES: &[&str] = &["fs-blake3", "fs-math"];

// ---------------------------------------------------------------------------
// Schema-2 lifts.toml model & parser (§41.7)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftRow {
    pub source: String,
    pub commit: String,
    pub sha256_at_lift: String,
    pub licence: String,
    pub target: String,
    pub guard_test: String,
    pub retirement_evidence: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalogueRow {
    pub target: String,
    pub upstream: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftsRegistry {
    pub schema_version: i64,
    pub lifts: Vec<LiftRow>,
    pub analogues: Vec<AnalogueRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenanceHeader {
    pub origin: String,
    pub source: String,
    pub commit: String,
    pub licence: String,
    pub changes: String,
    pub left_out: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftDiagnostic {
    pub code: &'static str,
    pub subject: String,
    pub message: String,
}

impl fmt::Display for LiftDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.code, self.subject, self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftsReport {
    pub schema_version: i64,
    pub lift_count: usize,
    pub analogue_count: usize,
    pub scanned_rs_files: usize,
    pub lifts_digest: String,
    pub diagnostics: Vec<LiftDiagnostic>,
}

impl LiftsReport {
    pub fn passed(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

fn is_lower_hex_len(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_safe_rel_path(s: &str) -> bool {
    let p = Path::new(s);
    !s.trim().is_empty()
        && !p.is_absolute()
        && p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn req_str(tbl: &BTreeMap<String, toml_lite::Value>, key: &str, ctx: &str) -> Result<String, String> {
    tbl.get(key)
        .and_then(toml_lite::Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("{ctx}: missing or empty string field `{key}`"))
}

/// Parses and validates a schema-2 `registries/lifts.toml` string.
pub fn parse_lifts_str(text: &str) -> Result<LiftsRegistry, Vec<LiftDiagnostic>> {
    let doc = toml_lite::parse(text).map_err(|e| {
        vec![LiftDiagnostic {
            code: "lifts_parse_error",
            subject: "lifts.toml".to_owned(),
            message: e,
        }]
    })?;

    let mut diags = Vec::new();
    for key in doc.root.keys() {
        if !matches!(key.as_str(), "schema_version" | "lift" | "analogue") {
            diags.push(LiftDiagnostic {
                code: "lifts_unexpected_key",
                subject: key.clone(),
                message: format!("unexpected top-level key `{key}` in lifts.toml"),
            });
        }
    }

    let schema_version = match doc.root.get("schema_version").and_then(toml_lite::Value::as_i64) {
        Some(v) if v == EXPECTED_LIFTS_SCHEMA => v,
        Some(other) => {
            diags.push(LiftDiagnostic {
                code: "lifts_bad_schema",
                subject: "schema_version".to_owned(),
                message: format!("expected `schema_version = {EXPECTED_LIFTS_SCHEMA}`, got {other}"),
            });
            other
        }
        None => {
            diags.push(LiftDiagnostic {
                code: "lifts_bad_schema",
                subject: "schema_version".to_owned(),
                message: format!("missing required `schema_version = {EXPECTED_LIFTS_SCHEMA}`"),
            });
            0
        }
    };

    let mut lifts = Vec::new();
    let mut seen_targets = BTreeSet::new();
    if let Some(lift_val) = doc.root.get("lift") {
        let Some(arr) = lift_val.as_array() else {
            diags.push(LiftDiagnostic {
                code: "lifts_schema_error",
                subject: "lift".to_owned(),
                message: "`lift` must be an array of tables (`[[lift]]`)".to_owned(),
            });
            return Err(diags);
        };
        for (idx, item) in arr.iter().enumerate() {
            let ctx = format!("[[lift]][{idx}]");
            let Some(tbl) = item.as_table() else {
                diags.push(LiftDiagnostic {
                    code: "lifts_schema_error",
                    subject: ctx,
                    message: "entry must be a table".to_owned(),
                });
                continue;
            };
            for key in tbl.keys() {
                if !matches!(
                    key.as_str(),
                    "source" | "commit" | "sha256_at_lift" | "licence" | "target" | "guard_test" | "retirement_evidence"
                ) {
                    diags.push(LiftDiagnostic {
                        code: "lifts_unexpected_key",
                        subject: format!("{ctx}.{key}"),
                        message: format!("unexpected key `{key}` in [[lift]]"),
                    });
                }
            }
            let target = match req_str(tbl, "target", &ctx) {
                Ok(t) => {
                    if !is_safe_rel_path(&t) {
                        diags.push(LiftDiagnostic {
                            code: "lifts_unsafe_path",
                            subject: t.clone(),
                            message: "`target` must be a clean relative path without `..`".to_owned(),
                        });
                    }
                    if !seen_targets.insert(t.clone()) {
                        diags.push(LiftDiagnostic {
                            code: "lifts_duplicate_target",
                            subject: t.clone(),
                            message: format!("duplicate [[lift]] row for target `{t}`"),
                        });
                    }
                    t
                }
                Err(m) => {
                    diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: ctx.clone(), message: m });
                    String::new()
                }
            };
            let label = if target.is_empty() { ctx.clone() } else { target.clone() };
            let source = match req_str(tbl, "source", &label) {
                Ok(s) => s,
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: label.clone(), message: m }); String::new() }
            };
            let commit = match req_str(tbl, "commit", &label) {
                Ok(c) => {
                    if !is_lower_hex_len(&c, 40) {
                        diags.push(LiftDiagnostic {
                            code: "bad_commit",
                            subject: label.clone(),
                            message: format!("`commit` `{c}` must be exactly 40 lowercase hex characters (got {} chars)", c.len()),
                        });
                    }
                    c
                }
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: label.clone(), message: m }); String::new() }
            };
            let sha256_at_lift = match req_str(tbl, "sha256_at_lift", &label) {
                Ok(h) => {
                    if !is_lower_hex_len(&h, 64) {
                        diags.push(LiftDiagnostic {
                            code: "bad_sha256",
                            subject: label.clone(),
                            message: format!("`sha256_at_lift` `{h}` must be exactly 64 lowercase hex characters"),
                        });
                    }
                    h
                }
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: label.clone(), message: m }); String::new() }
            };
            let licence = match req_str(tbl, "licence", &label) {
                Ok(l) => l,
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: label.clone(), message: m }); String::new() }
            };
            let guard_test = match req_str(tbl, "guard_test", &label) {
                Ok(g) => g,
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: label.clone(), message: m }); String::new() }
            };
            let retirement_evidence = match tbl.get("retirement_evidence") {
                None => None,
                Some(v) => match v.as_str().filter(|s| !s.trim().is_empty()) {
                    Some(s) => Some(s.to_owned()),
                    None => {
                        diags.push(LiftDiagnostic {
                            code: "lifts_schema_error",
                            subject: label.clone(),
                            message: "`retirement_evidence` must be a non-empty string when present".to_owned(),
                        });
                        None
                    }
                },
            };
            lifts.push(LiftRow {
                source, commit, sha256_at_lift, licence, target, guard_test, retirement_evidence,
            });
        }
    }

    let mut analogues = Vec::new();
    let mut seen_analogues = BTreeSet::new();
    if let Some(an_val) = doc.root.get("analogue") {
        let Some(arr) = an_val.as_array() else {
            diags.push(LiftDiagnostic {
                code: "lifts_schema_error",
                subject: "analogue".to_owned(),
                message: "`analogue` must be an array of tables (`[[analogue]]`)".to_owned(),
            });
            return Err(diags);
        };
        for (idx, item) in arr.iter().enumerate() {
            let ctx = format!("[[analogue]][{idx}]");
            let Some(tbl) = item.as_table() else {
                diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: ctx, message: "entry must be a table".to_owned() });
                continue;
            };
            for key in tbl.keys() {
                if !matches!(key.as_str(), "target" | "upstream" | "note") {
                    diags.push(LiftDiagnostic {
                        code: "lifts_unexpected_key",
                        subject: format!("{ctx}.{key}"),
                        message: format!("unexpected key `{key}` in [[analogue]]"),
                    });
                }
            }
            let target = match req_str(tbl, "target", &ctx) {
                Ok(t) => {
                    if !is_safe_rel_path(&t) {
                        diags.push(LiftDiagnostic { code: "lifts_unsafe_path", subject: t.clone(), message: "unsafe analogue target path".to_owned() });
                    }
                    if seen_targets.contains(&t) {
                        diags.push(LiftDiagnostic { code: "lifts_analogue_conflict", subject: t.clone(), message: "target cannot appear in both [[lift]] and [[analogue]]".to_owned() });
                    }
                    if !seen_analogues.insert(t.clone()) {
                        diags.push(LiftDiagnostic { code: "lifts_duplicate_analogue", subject: t.clone(), message: "duplicate [[analogue]] target".to_owned() });
                    }
                    t
                }
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: ctx.clone(), message: m }); String::new() }
            };
            let upstream = match req_str(tbl, "upstream", &ctx) {
                Ok(u) => u,
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: ctx.clone(), message: m }); String::new() }
            };
            let note = match req_str(tbl, "note", &ctx) {
                Ok(n) => n,
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: ctx.clone(), message: m }); String::new() }
            };
            analogues.push(AnalogueRow { target, upstream, note });
        }
    }

    diags.sort_by(|a, b| (a.code, &a.subject, &a.message).cmp(&(b.code, &b.subject, &b.message)));
    if !diags.is_empty() {
        return Err(diags);
    }
    Ok(LiftsRegistry { schema_version, lifts, analogues })
}

/// Parses line 1 of a lifted file:
/// `//! Provenance: frankensim <source> @ <commit>; licence <licence>; Changes: <...>; Left out: <...>`
pub fn parse_provenance_header(first_line: &str) -> Result<ProvenanceHeader, String> {
    let line = first_line.trim_end_matches('\r').trim();
    let body = line
        .strip_prefix("//! Provenance:")
        .ok_or_else(|| "line 1 does not start with `//! Provenance:`".to_string())?
        .trim();

    let parts: Vec<&str> = body.split(';').map(str::trim).collect();
    if parts.len() != 4 {
        return Err(format!(
            "expected 4 semicolon-separated clauses (`<origin> <source> @ <commit>; licence <lic>; Changes: ...; Left out: ...`), got {}",
            parts.len()
        ));
    }

    let (src_part, commit_raw) = parts[0]
        .split_once(" @ ")
        .ok_or_else(|| "first provenance clause missing ` @ <commit>`".to_string())?;
    let (origin, source) = src_part
        .trim()
        .split_once(' ')
        .ok_or_else(|| "first provenance clause must begin with `<origin> <source>`".to_string())?;
    let commit = commit_raw.trim();
    if !is_lower_hex_len(commit, 40) {
        return Err(format!("header commit `{commit}` must be 40 lowercase hex characters"));
    }

    let licence = parts[1]
        .strip_prefix("licence ")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "second provenance clause must start with `licence <id>`".to_string())?;
    let changes = parts[2]
        .strip_prefix("Changes:")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "third provenance clause must start with `Changes:`".to_string())?;
    let left_out = parts[3]
        .strip_prefix("Left out:")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "fourth provenance clause must start with `Left out:`".to_string())?;

    Ok(ProvenanceHeader {
        origin: origin.trim().to_owned(),
        source: source.trim().to_owned(),
        commit: commit.to_owned(),
        licence: licence.to_owned(),
        changes: changes.to_owned(),
        left_out: left_out.to_owned(),
    })
}

fn collect_rs_files(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return; };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    paths.sort();
    for p in paths {
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue; };
        if p.is_dir() {
            if matches!(name, "target" | ".git" | "data" | "planning") {
                continue;
            }
            collect_rs_files(root, &p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs")
            && let Ok(rel) = p.strip_prefix(root)
        {
            let norm = rel.to_string_lossy().replace('\\', "/");
            out.push(norm);
        }
    }
}

fn guard_test_fn_name(guard_test: &str) -> &str {
    guard_test.rsplit("::").next().unwrap_or(guard_test).trim()
}

fn parse_guard_test_path(guard_test: &str) -> Option<(Vec<String>, String)> {
    let mut segs: Vec<String> = Vec::new();
    for raw in guard_test.split("::") {
        let s = raw.trim();
        if s.is_empty() {
            return None;
        }
        segs.push(s.to_owned());
    }
    if segs.first().map(String::as_str) == Some("crate") {
        segs.remove(0);
    }
    let fn_name = segs.pop()?;
    Some((segs, fn_name))
}

fn mod_segments_from_rel(rel: &Path) -> Vec<String> {
    let mut parts: Vec<String> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(os) => os.to_str().map(str::to_owned),
            _ => None,
        })
        .collect();
    let Some(last) = parts.pop() else { return Vec::new(); };
    let stem = last.strip_suffix(".rs").unwrap_or(&last);
    if !matches!(stem, "lib" | "main" | "mod") {
        parts.push(stem.to_owned());
    }
    parts
}

fn file_base_modules(crate_dir: &Path, file_abs: &Path) -> Vec<Vec<String>> {
    let Ok(rel) = file_abs.strip_prefix(crate_dir) else { return Vec::new(); };
    if let Ok(under_src) = rel.strip_prefix("src") {
        return vec![mod_segments_from_rel(under_src)];
    }
    if let Ok(under_tests) = rel.strip_prefix("tests") {
        let tail = mod_segments_from_rel(under_tests);
        let mut with_prefix = Vec::with_capacity(tail.len() + 1);
        with_prefix.push("tests".to_owned());
        with_prefix.extend(tail.iter().cloned());
        return vec![tail, with_prefix];
    }
    vec![mod_segments_from_rel(rel)]
}

fn is_test_attribute(inner: &[Tok]) -> bool {
    if inner.is_empty() {
        return false;
    }
    if inner.len() == 1 {
        return matches!(&inner[0].kind, TokKind::Ident(id) if id == "test");
    }
    let Some(Tok { kind: TokKind::Ident(last), .. }) = inner.last() else { return false; };
    if last != "test" {
        return false;
    }
    let prefix = &inner[..inner.len() - 1];
    matches!(prefix.last().map(|t| &t.kind), Some(TokKind::PathSep))
        && prefix.iter().all(|t| match &t.kind {
            TokKind::PathSep => true,
            TokKind::Ident(id) => matches!(id.as_str(), "core" | "std" | "prelude" | "v1"),
            _ => false,
        })
}

fn skip_balanced(lex: &[Tok], start: usize, open: char, close: char) -> usize {
    let mut depth = 0usize;
    let mut i = start;
    while i < lex.len() {
        match lex[i].kind {
            TokKind::Punct(c) if c == open => depth += 1,
            TokKind::Punct(c) if c == close => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    lex.len()
}

fn file_has_guard_test(
    content: &str,
    base_mods: &[Vec<String>],
    is_target_file: bool,
    declared_mods: &[String],
    want_fn: &str,
) -> bool {
    let lex = lex_rust(content);
    let mut brace_stack: Vec<Option<String>> = Vec::new();
    let mut has_test_attr = false;
    let mut i = 0usize;

    while i < lex.len() {
        match &lex[i].kind {
            TokKind::Punct('#') => {
                if matches!(lex.get(i + 1).map(|t| &t.kind), Some(TokKind::Punct('!')))
                    && matches!(lex.get(i + 2).map(|t| &t.kind), Some(TokKind::Punct('[')))
                {
                    i = skip_balanced(&lex, i + 2, '[', ']');
                    continue;
                }
                if matches!(lex.get(i + 1).map(|t| &t.kind), Some(TokKind::Punct('['))) {
                    let end = skip_balanced(&lex, i + 1, '[', ']');
                    let inner_end = end.saturating_sub(1);
                    if i + 2 <= inner_end && is_test_attribute(&lex[i + 2..inner_end]) {
                        has_test_attr = true;
                    }
                    i = end;
                    continue;
                }
                i += 1;
            }
            TokKind::Ident(id) if id == "pub" => {
                i += 1;
                if matches!(lex.get(i).map(|t| &t.kind), Some(TokKind::Punct('('))) {
                    i = skip_balanced(&lex, i, '(', ')');
                }
            }
            TokKind::Ident(id) if matches!(id.as_str(), "async" | "unsafe") => {
                i += 1;
            }
            TokKind::Ident(id) if id == "extern" => {
                i += 1;
                if matches!(lex.get(i).map(|t| &t.kind), Some(TokKind::Str(_))) {
                    i += 1;
                }
            }
            TokKind::Ident(id) if id == "const" => {
                let next_is_fn_qual = matches!(
                    lex.get(i + 1).map(|t| &t.kind),
                    Some(TokKind::Ident(nid)) if matches!(nid.as_str(), "fn" | "unsafe" | "extern")
                );
                if !next_is_fn_qual {
                    has_test_attr = false;
                }
                i += 1;
            }
            TokKind::Ident(id) if id == "fn" => {
                let matched_fn = match (lex.get(i + 1).map(|t| &t.kind), lex.get(i + 2).map(|t| &t.kind)) {
                    (Some(TokKind::Ident(name)), Some(TokKind::Punct('('))) => Some(name.as_str()),
                    _ => None,
                };
                if has_test_attr
                    && brace_stack.iter().all(Option::is_some)
                    && matched_fn == Some(want_fn)
                {
                    let inline_mods: Vec<&str> = brace_stack.iter().filter_map(|m| m.as_deref()).collect();
                    for base in base_mods {
                        let matches_mod = if declared_mods.is_empty() {
                            (base.is_empty() && inline_mods.is_empty())
                                || (is_target_file && inline_mods.is_empty())
                        } else {
                            base.len() + inline_mods.len() == declared_mods.len()
                                && base
                                    .iter()
                                    .map(String::as_str)
                                    .chain(inline_mods.iter().copied())
                                    .eq(declared_mods.iter().map(String::as_str))
                        };
                        if matches_mod {
                            return true;
                        }
                    }
                }
                has_test_attr = false;
                i += 1;
            }
            TokKind::Ident(id) if id == "mod" => {
                has_test_attr = false;
                if let Some(TokKind::Ident(mod_name)) = lex.get(i + 1).map(|t| &t.kind) {
                    if matches!(lex.get(i + 2).map(|t| &t.kind), Some(TokKind::Punct('{'))) {
                        brace_stack.push(Some(mod_name.clone()));
                        i += 3;
                        continue;
                    }
                    i += 2;
                    continue;
                }
                i += 1;
            }
            TokKind::Punct('{') => {
                brace_stack.push(None);
                has_test_attr = false;
                i += 1;
            }
            TokKind::Punct('}') => {
                brace_stack.pop();
                has_test_attr = false;
                i += 1;
            }
            TokKind::Punct(';') => {
                has_test_attr = false;
                i += 1;
            }
            TokKind::Ident(id)
                if matches!(
                    id.as_str(),
                    "struct" | "enum" | "trait" | "impl" | "type" | "static" | "use" | "union" | "macro_rules"
                ) =>
            {
                has_test_attr = false;
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }
    false
}

fn crate_has_guard_test(root: &Path, target_rel: &str, guard_test: &str) -> bool {
    let Some((declared_mods, fn_name)) = parse_guard_test_path(guard_test) else {
        return false;
    };
    let mut comps = Path::new(target_rel).components();
    let crate_dir = match (comps.next(), comps.next()) {
        (Some(Component::Normal(top)), Some(Component::Normal(c))) if top == "crates" || top == "satellites" => {
            root.join(top).join(c)
        }
        (Some(Component::Normal(top)), _) => root.join(top),
        _ => return false,
    };
    let target_abs = root.join(target_rel);
    if let Ok(content) = fs::read_to_string(&target_abs) {
        let base_mods = file_base_modules(&crate_dir, &target_abs);
        if file_has_guard_test(&content, &base_mods, true, &declared_mods, &fn_name) {
            return true;
        }
    }
    let mut rs_files = Vec::new();
    collect_rs_files(root, &crate_dir, &mut rs_files);
    rs_files.iter().any(|rel| {
        let abs = root.join(rel);
        if abs == target_abs {
            return false;
        }
        let Ok(content) = fs::read_to_string(&abs) else { return false; };
        let base_mods = file_base_modules(&crate_dir, &abs);
        file_has_guard_test(&content, &base_mods, false, &declared_mods, &fn_name)
    })
}

/// Runs bidirectional `check-lifts` verification over `root` and `lifts`.
pub fn check_workspace_lifts(
    root: &Path,
    lifts: &LiftsRegistry,
    lifts_digest: String,
    upstream_root: Option<&Path>,
    enforce_m0_zero_lifts: bool,
) -> LiftsReport {
    let mut diags = Vec::new();

    // 1. M0–M2 zero-frankensim-lift policy (D-12, L2-01, L-6)
    if enforce_m0_zero_lifts && !lifts.lifts.is_empty() {
        diags.push(LiftDiagnostic {
            code: "m0_frankensim_lift_forbidden",
            subject: "registries/lifts.toml".to_owned(),
            message: format!(
                "M0–M2 closure must declare 0 frankensim lifts (D-12 / L2-01), found {}",
                lifts.lifts.len()
            ),
        });
    }
    for row in &lifts.lifts {
        for forbidden_src in NO_LIFT_ROW_SOURCES {
            if row.source.contains(forbidden_src) {
                diags.push(LiftDiagnostic {
                    code: "forbidden_m0_lift_source",
                    subject: row.target.clone(),
                    message: format!(
                        "source `{}` must not carry a lifts.toml row in M0–M2 (L-6: rider-free core hash/det used)",
                        row.source
                    ),
                });
            }
        }
    }

    // Index lift rows by target path in a BTreeMap so verification is 100% order-independent.
    let by_target: BTreeMap<&str, &LiftRow> = lifts.lifts.iter().map(|r| (r.target.as_str(), r)).collect();

    // 2. Row -> target file checks (orphan row, header mismatch, guard test, upstream sha256)
    for (target, row) in &by_target {
        let abs = root.join(target);
        let content = match fs::read_to_string(&abs) {
            Ok(c) => c,
            Err(_) => {
                diags.push(LiftDiagnostic {
                    code: "orphan_lift_row",
                    subject: (*target).to_owned(),
                    message: format!("[[lift]] target `{target}` does not exist on disk"),
                });
                continue;
            }
        };
        let first_line = content.lines().next().unwrap_or("");
        if !first_line.trim_start().starts_with("//! Provenance:") {
            diags.push(LiftDiagnostic {
                code: "orphan_lift_row",
                subject: (*target).to_owned(),
                message: format!("[[lift]] target `{target}` lacks required line-1 `//! Provenance:` header"),
            });
            continue;
        }
        match parse_provenance_header(first_line) {
            Ok(hdr) => {
                if hdr.origin != EXPECTED_PROVENANCE_ORIGIN {
                    diags.push(LiftDiagnostic {
                        code: "mismatched_lift_header",
                        subject: (*target).to_owned(),
                        message: format!(
                            "Provenance header origin `{}` must be `{EXPECTED_PROVENANCE_ORIGIN}`",
                            hdr.origin
                        ),
                    });
                }
                if hdr.source != row.source {
                    diags.push(LiftDiagnostic {
                        code: "mismatched_lift_header",
                        subject: (*target).to_owned(),
                        message: format!(
                            "Provenance header source `{}` disagrees with [[lift]] row source `{}`",
                            hdr.source, row.source
                        ),
                    });
                }
                if hdr.commit != row.commit {
                    diags.push(LiftDiagnostic {
                        code: "mismatched_lift_header",
                        subject: (*target).to_owned(),
                        message: format!(
                            "Provenance header commit `{}` disagrees with [[lift]] row commit `{}`",
                            hdr.commit, row.commit
                        ),
                    });
                }
                if hdr.licence != row.licence {
                    diags.push(LiftDiagnostic {
                        code: "mismatched_lift_header",
                        subject: (*target).to_owned(),
                        message: format!(
                            "Provenance header licence `{}` disagrees with [[lift]] row licence `{}`",
                            hdr.licence, row.licence
                        ),
                    });
                }
            }
            Err(e) => {
                diags.push(LiftDiagnostic {
                    code: "malformed_lift_header",
                    subject: (*target).to_owned(),
                    message: e,
                });
            }
        }

        // Guard test existence check
        if !crate_has_guard_test(root, target, &row.guard_test) {
            diags.push(LiftDiagnostic {
                code: "missing_guard_test",
                subject: (*target).to_owned(),
                message: format!(
                    "guard_test `{}` (fn `{}`) not found in target crate",
                    row.guard_test,
                    guard_test_fn_name(&row.guard_test)
                ),
            });
        }

        // Optional upstream SHA-256 verification (`sha256_at_lift`)
        if let Some(up_root) = upstream_root {
            if !is_safe_rel_path(&row.source) {
                diags.push(LiftDiagnostic {
                    code: "lifts_unsafe_path",
                    subject: row.source.clone(),
                    message: "unsafe upstream source path".to_owned(),
                });
            } else {
                let up_abs = up_root.join(&row.source);
                match fs::read(&up_abs) {
                    Ok(bytes) => {
                        let actual_sha = sha256_hex(&bytes);
                        if actual_sha != row.sha256_at_lift {
                            diags.push(LiftDiagnostic {
                                code: "sha256_drift",
                                subject: (*target).to_owned(),
                                message: format!(
                                    "upstream `{}` sha256 `{actual_sha}` disagrees with `sha256_at_lift` `{}`",
                                    row.source, row.sha256_at_lift
                                ),
                            });
                        }
                    }
                    Err(e) => diags.push(LiftDiagnostic {
                        code: "upstream_source_missing",
                        subject: row.source.clone(),
                        message: format!("failed to read upstream `{}`: {e}", up_abs.display()),
                    }),
                }
            }
        }
    }

    // 3. Check analogue target existence
    for an in &lifts.analogues {
        if !root.join(&an.target).is_file() {
            diags.push(LiftDiagnostic {
                code: "orphan_analogue_row",
                subject: an.target.clone(),
                message: format!("[[analogue]] target `{}` does not exist on disk", an.target),
            });
        }
    }

    // 4. File -> row reverse scan (missing_lift_row): scan crates/, satellites/, xtask/src/
    let mut rs_files = Vec::new();
    for subdir in ["crates", "satellites", "xtask/src"] {
        let dir = root.join(subdir);
        if dir.is_dir() {
            collect_rs_files(root, &dir, &mut rs_files);
        }
    }
    rs_files.sort();
    rs_files.dedup();

    for rel in &rs_files {
        if let Ok(content) = fs::read_to_string(root.join(rel)) {
            let first_line = content.lines().next().unwrap_or("");
            if first_line.trim_start().starts_with("//! Provenance:") && !by_target.contains_key(rel.as_str()) {
                diags.push(LiftDiagnostic {
                    code: "missing_lift_row",
                    subject: rel.clone(),
                    message: format!("file `{rel}` carries a `//! Provenance:` header with no matching [[lift]] row in lifts.toml (L-6)"),
                });
            }
        }
    }

    diags.sort_by(|a, b| (a.code, &a.subject, &a.message).cmp(&(b.code, &b.subject, &b.message)));

    LiftsReport {
        schema_version: lifts.schema_version,
        lift_count: lifts.lifts.len(),
        analogue_count: lifts.analogues.len(),
        scanned_rs_files: rs_files.len(),
        lifts_digest,
        diagnostics: diags,
    }
}

fn next_arg(args: &[String], i: &mut usize, flag: &str) -> Result<PathBuf, ExitCode> {
    *i += 1;
    args.get(*i).map(PathBuf::from).ok_or_else(|| {
        eprintln!("check-lifts: {flag} requires a path");
        ExitCode::from(2)
    })
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut lifts_path = PathBuf::from("registries/lifts.toml");
    let mut upstream_root: Option<PathBuf> = None;
    let mut enforce_m0_zero = true;
    let mut json_out = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => match next_arg(args, &mut i, "--root") { Ok(p) => root = p, Err(c) => return c },
            "--lifts" => match next_arg(args, &mut i, "--lifts") { Ok(p) => lifts_path = p, Err(c) => return c },
            "--upstream" => match next_arg(args, &mut i, "--upstream") { Ok(p) => upstream_root = Some(p), Err(c) => return c },
            "--allow-lifts" => enforce_m0_zero = false,
            "--json" => json_out = true,
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-lifts [--root <dir>] [--lifts <p>] [--upstream <dir>] [--allow-lifts] [--json]");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("check-lifts: unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let bytes = match fs::read(&lifts_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("FAIL check-lifts: failed to read `{}`: {e}", lifts_path.display());
            return ExitCode::from(1);
        }
    };
    let lifts_digest = format!("blake3:{}", blake3_hex(&bytes));
    let text = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("FAIL check-lifts: `{}` is not valid UTF-8: {e}", lifts_path.display());
            return ExitCode::from(1);
        }
    };
    let lifts = match parse_lifts_str(&text) {
        Ok(l) => l,
        Err(errs) => {
            if json_out {
                let es: Vec<String> = errs.iter().map(|d| json_escape(&d.to_string())).collect();
                println!(
                    "{{\"check\":\"check-lifts\",\"verdict\":\"FAIL\",\"lifts_digest\":{},\"errors\":[{}]}}",
                    json_escape(&lifts_digest),
                    es.join(",")
                );
            } else {
                eprintln!("FAIL check-lifts ({}):", lifts_path.display());
                for e in errs { eprintln!("  - {e}"); }
            }
            return ExitCode::from(1);
        }
    };

    let report = check_workspace_lifts(
        &root,
        &lifts,
        lifts_digest,
        upstream_root.as_deref(),
        enforce_m0_zero,
    );
    let passed = report.passed();

    if json_out {
        let es: Vec<String> = report.diagnostics.iter().map(|d| json_escape(&d.to_string())).collect();
        println!(
            "{{\"check\":\"check-lifts\",\"verdict\":\"{}\",\"schema_version\":{},\"lift_count\":{},\"analogue_count\":{},\"scanned_rs_files\":{},\"lifts_digest\":{},\"errors\":[{}]}}",
            if passed { "PASS" } else { "FAIL" },
            report.schema_version,
            report.lift_count,
            report.analogue_count,
            report.scanned_rs_files,
            json_escape(&report.lifts_digest),
            es.join(",")
        );
    } else if passed {
        println!(
            "PASS check-lifts: schema_version={}, lifts={}, analogues={}, scanned_rs={}, digest={}",
            report.schema_version,
            report.lift_count,
            report.analogue_count,
            report.scanned_rs_files,
            report.lifts_digest
        );
    } else {
        eprintln!("FAIL check-lifts ({}):", lifts_path.display());
        for d in &report.diagnostics {
            eprintln!("  - {d}");
        }
    }

    if passed { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

// ---------------------------------------------------------------------------
// Tests: Unit, Property/Metamorphic, Golden, and Negative (BD-006 check-lifts)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits directly under repository root")
            .to_path_buf()
    }

    struct SplitMix64(u64);
    impl SplitMix64 {
        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
    }

    #[test]
    fn clean_m0_workspace_has_zero_frankensim_lifts() {
        let root = repo_root();
        let path = root.join("registries/lifts.toml");
        let bytes = fs::read(&path).expect("read registries/lifts.toml");
        let dig = format!("blake3:{}", blake3_hex(&bytes));
        let text = String::from_utf8(bytes).expect("UTF-8 lifts.toml");
        let lifts = parse_lifts_str(&text).expect("parse registries/lifts.toml");
        assert_eq!(lifts.schema_version, 2);
        assert_eq!(lifts.lifts.len(), 0, "M0 lifts.toml must declare zero frankensim lifts");
        let report = check_workspace_lifts(&root, &lifts, dig, None, true);
        assert!(report.passed(), "clean M0 workspace must pass check-lifts: {:?}", report.diagnostics);
    }

    #[test]
    fn golden_lift_pair_fixture_passes_bidirectional_and_sha256() {
        let root = repo_root();
        let dir = root.join("data/fixtures/bd-006/lift-pair");
        let bytes = fs::read(dir.join("lifts.toml")).expect("read lift-pair/lifts.toml");
        let dig = format!("blake3:{}", blake3_hex(&bytes));
        let lifts = parse_lifts_str(&String::from_utf8(bytes).expect("UTF-8")).expect("parse lift-pair");
        assert_eq!(lifts.lifts.len(), 1);

        let report = check_workspace_lifts(
            &dir.join("workspace"),
            &lifts,
            dig,
            Some(&dir.join("upstream")),
            false,
        );
        assert!(report.passed(), "synthetic lift-pair must pass: {:?}", report.diagnostics);

        // Verify all 29 BLAKE3 pins in data/golden/bd-006/digests.blake3
        let pin_text = fs::read_to_string(root.join("data/golden/bd-006/digests.blake3"))
            .expect("read bd-006 digests.blake3");
        let mut count = 0;
        for line in pin_text.lines().filter(|l| !l.trim().is_empty()) {
            let (exp, rel) = line.split_once("  ").expect("pin line format");
            let file_bytes = fs::read(root.join(rel)).expect("read pinned fixture");
            assert_eq!(format!("blake3:{}", blake3_hex(&file_bytes)), exp, "pin drift on {rel}");
            count += 1;
        }
        assert_eq!(count, 29, "expected all 29 BD-006 golden/fixture pins");
    }

    #[test]
    fn mismatched_lift_header() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-mismatched-header");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let lifts = parse_lifts_str(&text).expect("parse lifts");
        let report = check_workspace_lifts(&dir, &lifts, "blake3:0".to_owned(), None, false);
        assert!(!report.passed());
        assert!(
            report.diagnostics.iter().any(|d| d.code == "mismatched_lift_header"),
            "expected mismatched_lift_header, got: {:?}",
            report.diagnostics
        );
    }

    #[test]
    fn orphan_lift_row() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-orphan-row");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let lifts = parse_lifts_str(&text).expect("parse lifts");
        let report = check_workspace_lifts(&dir, &lifts, "blake3:0".to_owned(), None, false);
        assert!(!report.passed());
        assert!(
            report.diagnostics.iter().any(|d| d.code == "orphan_lift_row"),
            "expected orphan_lift_row, got: {:?}",
            report.diagnostics
        );
    }

    #[test]
    fn missing_lift_row() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-missing-row");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let lifts = parse_lifts_str(&text).expect("parse lifts");
        let report = check_workspace_lifts(&dir, &lifts, "blake3:0".to_owned(), None, false);
        assert!(!report.passed());
        assert!(
            report.diagnostics.iter().any(|d| d.code == "missing_lift_row"),
            "expected missing_lift_row, got: {:?}",
            report.diagnostics
        );
    }

    #[test]
    fn bad_commit() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-bad-commit");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let errs = parse_lifts_str(&text).expect_err("39-hex commit must fail");
        assert!(
            errs.iter().any(|d| d.code == "bad_commit"),
            "expected bad_commit diagnostic, got: {errs:?}"
        );
    }

    #[test]
    fn lift_sha256_drift_rejected() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-sha256-drift");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let lifts = parse_lifts_str(&text).expect("parse lifts");
        let report = check_workspace_lifts(
            &dir.join("workspace"),
            &lifts,
            "blake3:0".to_owned(),
            Some(&dir.join("upstream")),
            false,
        );
        assert!(!report.passed());
        assert!(
            report.diagnostics.iter().any(|d| d.code == "sha256_drift"),
            "expected sha256_drift diagnostic, got: {:?}",
            report.diagnostics
        );
    }

    #[test]
    fn m0_zero_lifts_and_l6_no_lift_row_sources_rejected() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-pair");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let lifts = parse_lifts_str(&text).expect("parse lifts");
        // With enforce_m0_zero_lifts = true, even a syntactically valid lift row must fail M0.
        let m0_report = check_workspace_lifts(&dir.join("workspace"), &lifts, "blake3:0".to_owned(), None, true);
        assert!(!m0_report.passed());
        assert!(
            m0_report.diagnostics.iter().any(|d| d.code == "m0_frankensim_lift_forbidden"),
            "expected m0_frankensim_lift_forbidden, got: {:?}",
            m0_report.diagnostics
        );

        // L-6: fs-blake3 and fs-math receive no lift row (rider-free implementations used).
        for source in ["crates/fs-blake3/src/lib.rs", "crates/fs-math/src/det.rs"] {
            let mut l6_lifts = lifts.clone();
            l6_lifts.lifts[0].source = source.to_owned();
            let l6_report = check_workspace_lifts(&dir.join("workspace"), &l6_lifts, "blake3:0".to_owned(), None, false);
            assert!(!l6_report.passed());
            assert!(
                l6_report.diagnostics.iter().any(|d| d.code == "forbidden_m0_lift_source"),
                "expected forbidden_m0_lift_source for {source}, got: {:?}",
                l6_report.diagnostics
            );
        }

        // Missing guard_test must fail
        let mut bad_guard = lifts;
        bad_guard.lifts[0].guard_test = "math::tests::nonexistent_guard".to_owned();
        let guard_report = check_workspace_lifts(&dir.join("workspace"), &bad_guard, "blake3:0".to_owned(), None, false);
        assert!(!guard_report.passed());
        assert!(
            guard_report.diagnostics.iter().any(|d| d.code == "missing_guard_test"),
            "expected missing_guard_test, got: {:?}",
            guard_report.diagnostics
        );
    }

    #[test]
    fn prop_reordering_lifts_rows_preserves_verdicts() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-pair");
        let base_text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let base_lifts = parse_lifts_str(&base_text).expect("parse");

        // Build a 4-row synthetic registry mixing valid + orphan + bad-guard targets
        let mut rows = vec![base_lifts.lifts[0].clone()];
        for i in 1..4 {
            rows.push(LiftRow {
                source: format!("crates/synthetic-demo/src/extra_{i}.rs"),
                commit: "0123456789abcdef0123456789abcdef01234567".to_owned(),
                sha256_at_lift: "a".repeat(64),
                licence: "LicenseRef-Synthetic-Test-Only".to_owned(),
                target: format!("crates/fpline-synth-demo/src/missing_{i}.rs"),
                guard_test: format!("tests::guard_{i}"),
                retirement_evidence: None,
            });
        }
        let baseline_reg = LiftsRegistry { schema_version: 2, lifts: rows.clone(), analogues: vec![] };
        let baseline = check_workspace_lifts(&dir.join("workspace"), &baseline_reg, "blake3:0".to_owned(), None, false);

        let mut rng = SplitMix64(0xBD00_0006_1234_5678);
        for trial in 0..64 {
            let mut perm = rows.clone();
            for i in (1..perm.len()).rev() {
                let j = (rng.next_u64() as usize) % (i + 1);
                perm.swap(i, j);
            }
            let reg = LiftsRegistry { schema_version: 2, lifts: perm, analogues: vec![] };
            let got = check_workspace_lifts(&dir.join("workspace"), &reg, "blake3:0".to_owned(), None, false);
            assert_eq!(got.passed(), baseline.passed(), "verdict changed on trial {trial}");
            assert_eq!(got.diagnostics, baseline.diagnostics, "diagnostics changed on trial {trial}");
        }
    }

    fn base_lift_toml() -> &'static str {
        "schema_version = 2\n\n[[lift]]\n\
         source = \"crates/synthetic-demo/src/math.rs\"\n\
         commit = \"0123456789abcdef0123456789abcdef01234567\"\n\
         sha256_at_lift = \"aaf211beb6d0844b634dbd1c64827088db81e09fd0efcec603a95a89f9dd192c\"\n\
         licence = \"LicenseRef-Synthetic-Test-Only\"\n\
         target = \"crates/fpline-synth-demo/src/math.rs\"\n\
         guard_test = \"math::tests::synthetic_guard_identity\"\n"
    }

    fn valid_provenance_line() -> &'static str {
        "//! Provenance: frankensim crates/synthetic-demo/src/math.rs @ 0123456789abcdef0123456789abcdef01234567; licence LicenseRef-Synthetic-Test-Only; Changes: synthetic; Left out: none"
    }

    #[test]
    fn neg_guard_test_requires_real_test_attr_in_declared_module() {
        let base = std::env::temp_dir().join(format!("fpline-bd006-guard-{}", std::process::id()));
        let lifts = parse_lifts_str(base_lift_toml()).expect("parse base lift");
        let hdr = valid_provenance_line();

        type GuardCase = (&'static str, &'static str, Option<(&'static str, &'static str)>);
        let neg_cases: &[GuardCase] = &[
            (
                "line-comment",
                "mod tests {\n    // #[test] fn synthetic_guard_identity() {}\n}\n",
                None,
            ),
            (
                "block-comment-and-str",
                "mod tests {\n    /* #[test] fn synthetic_guard_identity() {} */\n    const S: &str = \"#[test] fn synthetic_guard_identity() {}\";\n}\n",
                None,
            ),
            (
                "missing-test-attr",
                "mod tests {\n    fn synthetic_guard_identity() {}\n}\n",
                None,
            ),
            (
                "wrong-inline-module",
                "mod wrong_tests {\n    #[test]\n    fn synthetic_guard_identity() {}\n}\n",
                None,
            ),
            (
                "wrong-sibling-file",
                "mod tests {}\n",
                Some((
                    "crates/fpline-synth-demo/src/other.rs",
                    "mod tests {\n    #[test]\n    fn synthetic_guard_identity() {}\n}\n",
                )),
            ),
            (
                "nested-inside-fn-body",
                "mod tests {\n    fn wrapper() {\n        #[test]\n        fn synthetic_guard_identity() {}\n    }\n}\n",
                None,
            ),
        ];

        for (label, body, extra_file) in neg_cases {
            let ws = base.join(label);
            let math_path = ws.join("crates/fpline-synth-demo/src/math.rs");
            fs::create_dir_all(math_path.parent().unwrap()).expect("mkdir");
            fs::write(&math_path, format!("{hdr}\n{body}")).expect("write math.rs");
            if let Some((rel, content)) = extra_file {
                let p = ws.join(rel);
                fs::create_dir_all(p.parent().unwrap()).expect("mkdir extra");
                fs::write(&p, content).expect("write extra");
            }
            let report = check_workspace_lifts(&ws, &lifts, "blake3:0".to_owned(), None, false);
            assert!(!report.passed(), "case `{label}` must be rejected");
            assert!(
                report.diagnostics.iter().any(|d| d.code == "missing_guard_test"),
                "case `{label}` expected missing_guard_test, got: {:?}", report.diagnostics
            );
            assert_eq!(report.diagnostics.len(), 1, "case `{label}` should only fail missing_guard_test: {:?}", report.diagnostics);
        }

        // Positive control: real #[test] + extra attribute in declared module passes (including `crate::` prefix)
        let ws_ok = base.join("valid-with-should-panic");
        let math_ok = ws_ok.join("crates/fpline-synth-demo/src/math.rs");
        fs::create_dir_all(math_ok.parent().unwrap()).expect("mkdir ok");
        fs::write(
            &math_ok,
            format!("{hdr}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    #[should_panic]\n    pub fn synthetic_guard_identity() {{}}\n}}\n"),
        ).expect("write valid math.rs");
        let rep_ok = check_workspace_lifts(&ws_ok, &lifts, "blake3:0".to_owned(), None, false);
        assert!(rep_ok.passed(), "real #[test] fn in declared module must pass: {:?}", rep_ok.diagnostics);

        let mut with_crate_prefix = lifts;
        with_crate_prefix.lifts[0].guard_test = "crate::math::tests::synthetic_guard_identity".to_owned();
        let rep_crate = check_workspace_lifts(&ws_ok, &with_crate_prefix, "blake3:0".to_owned(), None, false);
        assert!(rep_crate.passed(), "`crate::` qualified guard_test must pass: {:?}", rep_crate.diagnostics);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn neg_lift_header_origin_source_licence_mismatches_individually() {
        let base = std::env::temp_dir().join(format!("fpline-bd006-hdr-{}", std::process::id()));
        let lifts = parse_lifts_str(base_lift_toml()).expect("parse base lift");
        let valid_body = "\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn synthetic_guard_identity() {}\n}\n";

        let cases: &[(&str, &str, &str)] = &[
            (
                "bad-origin",
                "//! Provenance: otherrepo crates/synthetic-demo/src/math.rs @ 0123456789abcdef0123456789abcdef01234567; licence LicenseRef-Synthetic-Test-Only; Changes: synthetic; Left out: none",
                "origin",
            ),
            (
                "bad-source",
                "//! Provenance: frankensim crates/synthetic-demo/src/wrong.rs @ 0123456789abcdef0123456789abcdef01234567; licence LicenseRef-Synthetic-Test-Only; Changes: synthetic; Left out: none",
                "source",
            ),
            (
                "bad-licence",
                "//! Provenance: frankensim crates/synthetic-demo/src/math.rs @ 0123456789abcdef0123456789abcdef01234567; licence MIT; Changes: synthetic; Left out: none",
                "licence",
            ),
        ];

        for (label, bad_hdr, field_word) in cases {
            let ws = base.join(label);
            let math_path = ws.join("crates/fpline-synth-demo/src/math.rs");
            fs::create_dir_all(math_path.parent().unwrap()).expect("mkdir");
            fs::write(&math_path, format!("{bad_hdr}{valid_body}")).expect("write");
            let report = check_workspace_lifts(&ws, &lifts, "blake3:0".to_owned(), None, false);
            assert!(!report.passed(), "case `{label}` must fail");
            assert_eq!(report.diagnostics.len(), 1, "case `{label}` should trigger exactly 1 diagnostic: {:?}", report.diagnostics);
            assert_eq!(report.diagnostics[0].code, "mismatched_lift_header");
            assert!(
                report.diagnostics[0].message.contains(field_word),
                "case `{label}` message must mention `{field_word}`, got: {}", report.diagnostics[0].message
            );
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn neg_orphan_lift_row_missing_target_file() {
        let ws = std::env::temp_dir().join(format!("fpline-bd006-orphan-missing-{}", std::process::id()));
        fs::create_dir_all(ws.join("crates/fpline-synth-demo/src")).expect("mkdir");
        let lifts = parse_lifts_str(base_lift_toml()).expect("parse base lift");
        // Intentionally do NOT create `crates/fpline-synth-demo/src/math.rs`.
        let report = check_workspace_lifts(&ws, &lifts, "blake3:0".to_owned(), None, false);
        let _ = fs::remove_dir_all(&ws);
        assert!(!report.passed());
        assert_eq!(report.diagnostics.len(), 1, "missing target file must emit only orphan_lift_row: {:?}", report.diagnostics);
        assert_eq!(report.diagnostics[0].code, "orphan_lift_row");
        assert!(
            report.diagnostics[0].message.contains("does not exist on disk"),
            "expected missing-file orphan_lift_row branch, got: {}", report.diagnostics[0].message
        );
    }

    #[test]
    fn analogue_rows_valid_and_negative_branches() {
        let base = std::env::temp_dir().join(format!("fpline-bd006-analogue-{}", std::process::id()));
        let ws = base.join("ws");
        let target_abs = ws.join("crates/fpline-core/src/hash.rs");
        fs::create_dir_all(target_abs.parent().unwrap()).expect("mkdir");
        fs::write(&target_abs, "// Original rider-free BLAKE3 wrapper.\n").expect("write target");

        let valid_toml = "\
            schema_version = 2\n\n\
            [[analogue]]\n\
            target = \"crates/fpline-core/src/hash.rs\"\n\
            upstream = \"crates/fs-blake3/src/lib.rs\"\n\
            note = \"Original crates.io blake3 wrapper; watch upstream vector additions.\"\n";
        let reg = parse_lifts_str(valid_toml).expect("valid [[analogue]] must parse");
        assert_eq!(reg.analogues.len(), 1);
        assert_eq!(reg.lifts.len(), 0);
        // Valid [[analogue]] passes even under M0 zero-frankensim-lifts enforcement.
        let rep_ok = check_workspace_lifts(&ws, &reg, "blake3:0".to_owned(), None, true);
        assert!(rep_ok.passed(), "valid [[analogue]] must pass check-lifts: {:?}", rep_ok.diagnostics);
        assert_eq!(rep_ok.analogue_count, 1);

        // Missing target file triggers `orphan_analogue_row`.
        let orphan_toml = valid_toml.replace("hash.rs", "missing_analogue.rs");
        let reg_orphan = parse_lifts_str(&orphan_toml).expect("parses syntactically");
        let rep_orphan = check_workspace_lifts(&ws, &reg_orphan, "blake3:0".to_owned(), None, true);
        assert!(!rep_orphan.passed());
        assert!(
            rep_orphan.diagnostics.iter().any(|d| d.code == "orphan_analogue_row"),
            "expected orphan_analogue_row, got: {:?}", rep_orphan.diagnostics
        );

        // CLI check_lifts::run on valid vs orphan analogue manifests
        let ok_lifts_file = base.join("lifts-analogue-ok.toml");
        let bad_lifts_file = base.join("lifts-analogue-orphan.toml");
        fs::write(&ok_lifts_file, valid_toml).expect("write ok lifts");
        fs::write(&bad_lifts_file, &orphan_toml).expect("write bad lifts");
        assert_eq!(
            run(&["--root".into(), ws.display().to_string(), "--lifts".into(), ok_lifts_file.display().to_string(), "--json".into()]),
            ExitCode::SUCCESS,
            "CLI check-lifts must pass valid [[analogue]]"
        );
        assert_ne!(
            run(&["--root".into(), ws.display().to_string(), "--lifts".into(), bad_lifts_file.display().to_string(), "--json".into()]),
            ExitCode::SUCCESS,
            "CLI check-lifts must fail orphan [[analogue]]"
        );

        // Conflict (same target in [[lift]] and [[analogue]]), duplicate [[analogue]], and unexpected key.
        let conflict_toml = format!(
            "{}\n[[analogue]]\ntarget = \"crates/fpline-synth-demo/src/math.rs\"\nupstream = \"crates/synthetic-demo/src/math.rs\"\nnote = \"conflict\"\n",
            base_lift_toml()
        );
        let errs_conflict = parse_lifts_str(&conflict_toml).expect_err("lift+analogue same target must fail");
        assert!(errs_conflict.iter().any(|d| d.code == "lifts_analogue_conflict"));

        let dup_toml = format!("{valid_toml}\n[[analogue]]\ntarget = \"crates/fpline-core/src/hash.rs\"\nupstream = \"crates/fs-blake3/src/lib.rs\"\nnote = \"dup\"\n");
        let errs_dup = parse_lifts_str(&dup_toml).expect_err("duplicate [[analogue]] must fail");
        assert!(errs_dup.iter().any(|d| d.code == "lifts_duplicate_analogue"));

        let extra_key_toml = format!("{valid_toml}bogus = \"nope\"\n");
        let errs_key = parse_lifts_str(&extra_key_toml).expect_err("unexpected key in [[analogue]] must fail");
        assert!(errs_key.iter().any(|d| d.code == "lifts_unexpected_key"));

        let _ = fs::remove_dir_all(&base);
    }
}
