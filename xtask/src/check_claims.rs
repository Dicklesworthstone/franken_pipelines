#![forbid(unsafe_code)]

//! BD-007: `xtask check-claims` — static enforcement of INV-CORE-13 / P5 §38.11 / GATE-UNITS-01
//! (REVIEW-falsepass-9 F7.4–F7.5).
//!
//! Denies by default any bare `f64` or `f32` (or transitively tainted `type` / `use ... as` alias)
//! crossing a public boundary (`pub fn`, generic/where bounds, `pub` struct/tuple fields, `pub enum`
//! variants, `pub trait` methods/consts/associated types, `pub type`, `pub use`, `pub const`/`static`,
//! public trait `impl` headers/members) as well as `as f64`/`as f32` casts inside K/E bodies.
//! Dimensionless positions pass only behind a named newtype or an explicit in-comment exemption
//! naming the item, each exempted parameter/return slot, and a meaningful >= 20-char reason.
//! Body casts require an individual review in `registries/claim_cast_exemptions.toml`.
//!
//! Std-only; reuses `crate::rust_scan` (single shared `cfg(test)` stripper + Cargo target walker),
//! `crate::check_budgets`, `crate::check_layers`, `crate::check_flags::{lex_rust, find_matching,
//! discover_crate_roots}`, `crate::check_cx`, and `crate::hash`. CI diagnostics only.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::fs;

use crate::check_budgets::{Layer, load_budgets_from_path};
use crate::check_cx::{jnum, jobj, jstr, jstr_arr, rust_use_leaves};
use crate::check_flags::{Tok, TokKind, discover_crate_roots, find_matching, lex_rust};
use crate::check_layers::{crate_layer_map, crates_in_layers, is_bead_id};
use crate::hash::blake3::prefixed_digest as blake3_digest;
use crate::json::Json;
use crate::profile_activation::load_locked_workspace_metadata;
use crate::rust_scan::{collect_crate_non_test_sources, resolve_contained_path, strip_cfg_test_preserving_lines};
use crate::toml_lite::{self, Value as TomlValue};

// ============================================================================
// Data Structures
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClaimViolation {
    pub crate_name: String,
    pub layer: String,
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub code: String,
    pub symbol: String,
    pub float_ref: String,
    pub detail: String,
}

impl ClaimViolation {
    pub fn to_json_value(&self) -> Json {
        jobj(vec![
            ("code", jstr(&self.code)),
            ("col", jnum(self.col)),
            ("crate", jstr(&self.crate_name)),
            ("detail", jstr(&self.detail)),
            ("file", jstr(&self.file)),
            ("float_ref", jstr(&self.float_ref)),
            ("layer", jstr(&self.layer)),
            ("line", jnum(self.line)),
            ("symbol", jstr(&self.symbol)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClaimExemption {
    pub crate_name: String,
    pub layer: String,
    pub file: String,
    pub line: usize,
    pub item: String,
    pub params: Vec<String>,
    pub reason: String,
    pub cast: Option<ClaimCastSite>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClaimCastSite {
    col: usize,
    expression: String,
    cast_index: usize,
    owner_bead: String,
    helpers: Vec<String>,
}

impl ClaimExemption {
    pub fn to_json_value(&self) -> Json {
        let mut fields = vec![
            ("crate", jstr(&self.crate_name)),
            ("file", jstr(&self.file)),
            ("item", jstr(&self.item)),
            ("layer", jstr(&self.layer)),
            ("line", jnum(self.line)),
            ("params", jstr_arr(&self.params)),
            ("reason", jstr(&self.reason)),
        ];
        if let Some(site) = &self.cast {
            fields.extend([
                ("col", jnum(site.col)),
                ("expression", jstr(&site.expression)),
                ("cast_index", jnum(site.cast_index)),
                ("owner_bead", jstr(&site.owner_bead)),
                ("helpers", jstr_arr(&site.helpers)),
            ]);
        }
        jobj(fields)
    }
}

#[derive(Debug, Clone)]
pub struct ClaimsReport {
    pub budgets_digest: String,
    pub registered_ke_crates: Vec<String>,
    pub scanned_ke_crates: Vec<String>,
    pub scanned_files: usize,
    pub violations: Vec<ClaimViolation>,
    pub exemptions: Vec<ClaimExemption>,
}

impl ClaimsReport {
    pub fn passed(&self) -> bool { self.scanned_files > 0 && self.violations.is_empty() }

    pub fn to_json_value(&self) -> Json {
        jobj(vec![
            ("budgets_digest", jstr(&self.budgets_digest)),
            ("check", jstr("check-claims")),
            ("exemptions", Json::Array(self.exemptions.iter().map(ClaimExemption::to_json_value).collect())),
            ("registered_ke_crate_count", jnum(self.registered_ke_crates.len())),
            ("scanned_files", jnum(self.scanned_files)),
            ("scanned_ke_crates", jstr_arr(&self.scanned_ke_crates)),
            ("verdict", jstr(if self.passed() { "PASS" } else { "FAIL" })),
            ("violations", Json::Array(self.violations.iter().map(ClaimViolation::to_json_value).collect())),
        ])
    }
}

// ============================================================================
// Comment-Only In-Source Dimensionless Exemption Parser (F7.5)
// ============================================================================

#[derive(Debug, Clone)]
struct ParsedExemption {
    line: usize,
    item: String,
    params: Vec<String>,
    reason: String,
}

/// Extracts only actual Rust comments (`//`, `///`, `//!`, and nested `/* ... */`) with their
/// 1-based ending line number, skipping strings, raw strings, and char literals so directives
/// inside string literals or `#[doc = "..."]` attributes are NEVER accepted as exemptions.
fn extract_comments_with_lines(src: &str) -> Vec<(usize, String)> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let (mut i, mut line) = (0usize, 1usize);
    let mut out = Vec::new();
    while i < len {
        let b = bytes[i];
        if b == b'\n' { line += 1; i += 1; continue; }
        // Line comment (`//`, `///`, `//!`)
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            let start = i + 2;
            i += 2;
            while i < len && bytes[i] != b'\n' { i += 1; }
            out.push((line, src[start..i].to_owned()));
            continue;
        }
        // Nested block comment (`/* ... */`)
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let start = i + 2;
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'\n' { line += 1; i += 1; }
                else if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') { depth += 1; i += 2; }
                else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') { depth -= 1; i += 2; }
                else { i += 1; }
            }
            let body_end = if depth == 0 { i.saturating_sub(2) } else { i };
            out.push((line, src[start..body_end].to_owned()));
            continue;
        }
        // Raw string (`r"..."`, `r#"..."#`, `br#"..."#`, `cr#"..."#`)
        let raw_off = if b == b'r' {
            Some(i)
        } else if matches!(b, b'b' | b'c') && bytes.get(i + 1) == Some(&b'r') {
            Some(i + 1)
        } else {
            None
        };
        if let Some(ri) = raw_off {
            let mut j = ri + 1;
            let mut hashes = 0usize;
            while j < len && bytes[j] == b'#' { hashes += 1; j += 1; }
            if j < len && bytes[j] == b'"' {
                j += 1;
                while j < len {
                    if bytes[j] == b'\n' { line += 1; j += 1; continue; }
                    if bytes[j] == b'"' {
                        let mut k = 0usize;
                        while k < hashes && bytes.get(j + 1 + k) == Some(&b'#') { k += 1; }
                        if k == hashes { j += 1 + hashes; break; }
                    }
                    j += 1;
                }
                i = j;
                continue;
            }
        }
        // Quoted string (`"..."`, `b"..."`, `c"..."`)
        if b == b'"' || (matches!(b, b'b' | b'c') && bytes.get(i + 1) == Some(&b'"')) {
            i += if b == b'"' { 1 } else { 2 };
            while i < len {
                if bytes[i] == b'\\' {
                    if bytes.get(i + 1) == Some(&b'\n') { line += 1; }
                    i = (i + 2).min(len);
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    if bytes[i] == b'\n' { line += 1; }
                    i += 1;
                }
            }
            continue;
        }
        // Char literal (avoiding `'a` lifetimes)
        if (b == b'b' && bytes.get(i + 1) == Some(&b'\'')) || b == b'\'' {
            let q = if b == b'b' { i + 1 } else { i };
            if bytes.get(q + 1) == Some(&b'\\') {
                i = q + 2;
                while i < len && bytes[i] != b'\'' && bytes[i] != b'\n' { i += 1; }
                if i < len && bytes[i] == b'\'' { i += 1; }
                continue;
            }
            if let Some(&ch) = bytes.get(q + 1)
                && ch != b'\'' && ch != b'\n' && ch != b'\r'
                && bytes.get(q + 2) == Some(&b'\'')
            {
                i = q + 3;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Validates that an exemption reason is genuine human rationale: >= 20 chars, >= 6 distinct
/// alphabetic characters, no single non-whitespace character dominating > 66%, and >= 2 words
/// of length >= 2 containing alphabetic characters.
fn is_meaningful_reason(reason: &str) -> bool {
    let trimmed = reason.trim();
    if trimmed.chars().count() < 20 { return false; }
    let mut distinct_alpha = BTreeSet::new();
    let mut char_counts: BTreeMap<char, usize> = BTreeMap::new();
    let mut non_ws = 0usize;
    for ch in trimmed.chars() {
        if !ch.is_whitespace() {
            let lc = ch.to_ascii_lowercase();
            non_ws += 1;
            *char_counts.entry(lc).or_insert(0) += 1;
            if lc.is_alphabetic() {
                distinct_alpha.insert(lc);
            }
        }
    }
    if distinct_alpha.len() < 6 || non_ws == 0 { return false; }
    let max_freq = char_counts.values().copied().max().unwrap_or(0);
    if max_freq * 3 > non_ws * 2 { return false; }
    let alpha_words = trimmed
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .filter(|w| w.chars().count() >= 2 && w.chars().any(char::is_alphabetic))
        .count();
    alpha_words >= 2
}

/// Parses `fpline-claims-exempt(item = "...", params = ["...", ...], reason = "...")` directives
/// strictly from Rust comments. Missing `params`, empty `params`, short/degenerate `reason`, or
/// directives embedded in strings/attributes are rejected.
fn parse_exemptions_from_src(src: &str) -> Vec<ParsedExemption> {
    let mut out = Vec::new();
    for (line_no, comment) in extract_comments_with_lines(src) {
        let mut rest = comment.as_str();
        while let Some(pos) = rest.find("fpline-claims-exempt(") {
            let after = &rest[pos + "fpline-claims-exempt(".len()..];
            let Some(end) = find_balanced_paren_end(after) else { break };
            let inner = &after[..end];
            let item = extract_kv_str(inner, "item");
            let params = extract_kv_str_list(inner, "params")
                .or_else(|| extract_kv_str(inner, "param").map(|p| vec![p]));
            let reason = extract_kv_str(inner, "reason");
            if let (Some(it), Some(ps), Some(rs)) = (item, params, reason) {
                let it = it.trim().to_owned();
                let ps: Vec<String> = ps
                    .into_iter()
                    .map(|p| p.trim().to_owned())
                    .filter(|p| !p.is_empty())
                    .collect();
                let rs = rs.trim().to_owned();
                if !it.is_empty() && !ps.is_empty() && is_meaningful_reason(&rs) {
                    out.push(ParsedExemption { line: line_no, item: it, params: ps, reason: rs });
                }
            }
            rest = &after[end + 1..];
        }
    }
    out
}

fn find_balanced_paren_end(s: &str) -> Option<usize> {
    let mut in_str = false;
    let mut esc = false;
    let mut depth = 1usize;
    for (idx, ch) in s.char_indices() {
        if in_str {
            if esc { esc = false; }
            else if ch == '\\' { esc = true; }
            else if ch == '"' { in_str = false; }
        } else {
            match ch {
                '"' => in_str = true,
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 { return Some(idx); }
                }
                _ => {}
            }
        }
    }
    None
}

fn find_kv_value<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let mut in_str = false;
    let mut esc = false;
    let bytes = s.as_bytes();
    let key_bytes = key.as_bytes();
    for (i, ch) in s.char_indices() {
        if in_str {
            if esc { esc = false; }
            else if ch == '\\' { esc = true; }
            else if ch == '"' { in_str = false; }
            continue;
        }
        if ch == '"' { in_str = true; continue; }
        if bytes[i..].starts_with(key_bytes) {
            let before_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            let after_key = i + key_bytes.len();
            let after_ok = after_key == bytes.len()
                || !(bytes[after_key].is_ascii_alphanumeric() || bytes[after_key] == b'_');
            if before_ok && after_ok {
                let tail = s[after_key..].trim_start();
                if let Some(after_eq) = tail.strip_prefix('=') {
                    return Some(after_eq.trim_start());
                }
            }
        }
    }
    None
}

fn parse_quoted_prefix(s: &str) -> Option<(String, &str)> {
    let rest = s.strip_prefix('"')?;
    let mut out = String::new();
    let mut esc = false;
    for (idx, ch) in rest.char_indices() {
        if esc { out.push(ch); esc = false; }
        else if ch == '\\' { esc = true; }
        else if ch == '"' { return Some((out, &rest[idx + 1..])); }
        else { out.push(ch); }
    }
    None
}

fn extract_kv_str(s: &str, key: &str) -> Option<String> {
    let val = find_kv_value(s, key)?;
    parse_quoted_prefix(val).map(|(v, _)| v)
}

fn extract_kv_str_list(s: &str, key: &str) -> Option<Vec<String>> {
    let val = find_kv_value(s, key)?;
    let mut rest = val.strip_prefix('[')?.trim_start();
    let mut items = Vec::new();
    while !rest.is_empty() {
        if rest.starts_with(']') { return Some(items); }
        let (elem, after) = parse_quoted_prefix(rest)?;
        items.push(elem);
        rest = after.trim_start();
        if let Some(r) = rest.strip_prefix(',') {
            rest = r.trim_start();
        } else if rest.starts_with(']') {
            return Some(items);
        } else {
            return None;
        }
    }
    None
}

fn match_exemption<'a>(
    exemptions: &'a [ParsedExemption],
    item_line: usize,
    item_names: &[&str],
    slot_names: &[&str],
) -> Option<&'a ParsedExemption> {
    exemptions.iter().rev().find(|e| {
        e.line < item_line
            && item_line.saturating_sub(e.line) <= 6
            && item_names.iter().any(|n| e.item == *n)
            && e.params.iter().any(|p| slot_names.iter().any(|s| p == *s))
    })
}

// ============================================================================
// Depth-Aware Token Helpers & Crate-Wide Type/Use Alias Taint Propagation
// ============================================================================

fn is_bare_pub(lex: &[Tok], pub_idx: usize) -> bool {
    if !matches!(&lex[pub_idx].kind, TokKind::Ident(id) if id == "pub") {
        return false;
    }
    if lex.get(pub_idx + 1).is_some_and(|t| t.kind == TokKind::Punct('('))
        && let Some(Tok { kind: TokKind::Ident(vis), .. }) = lex.get(pub_idx + 2)
        && matches!(vis.as_str(), "crate" | "super" | "self" | "in")
    {
        return false;
    }
    true
}

/// Depth-aware scan until a top-level punctuation character in `stop_on` (never stopping on `;`
/// inside `[u8; 4]`, `,` inside `(...)`/`<...>`, or `(` inside `<F: Fn(u32)>`).
fn scan_top_level(toks: &[Tok], start: usize, limit: usize, stop_on: &[char], track_angles: bool) -> usize {
    let (mut dp, mut db, mut dc, mut da) = (0usize, 0usize, 0usize, 0usize);
    let mut k = start;
    while k < limit {
        if dp == 0 && db == 0 && dc == 0 && (!track_angles || da == 0)
            && let TokKind::Punct(c) = toks[k].kind
            && stop_on.contains(&c)
        {
            return k;
        }
        match toks[k].kind {
            TokKind::Punct('(') => dp += 1,
            TokKind::Punct(')') => dp = dp.saturating_sub(1),
            TokKind::Punct('[') => db += 1,
            TokKind::Punct(']') => db = db.saturating_sub(1),
            TokKind::Punct('{') => dc += 1,
            TokKind::Punct('}') => dc = dc.saturating_sub(1),
            TokKind::Punct('<') if track_angles && dp == 0 && db == 0 && dc == 0 => da += 1,
            TokKind::Punct('>') if track_angles && dp == 0 && db == 0 && dc == 0 => da = da.saturating_sub(1),
            _ => {}
        }
        k += 1;
    }
    limit
}

fn find_matching_angles(toks: &[Tok], open_idx: usize, limit: usize) -> usize {
    let (mut da, mut dp, mut db, mut dc) = (0usize, 0usize, 0usize, 0usize);
    let mut k = open_idx;
    while k < limit {
        match toks[k].kind {
            TokKind::Punct('(') => dp += 1,
            TokKind::Punct(')') => dp = dp.saturating_sub(1),
            TokKind::Punct('[') => db += 1,
            TokKind::Punct(']') => db = db.saturating_sub(1),
            TokKind::Punct('{') => dc += 1,
            TokKind::Punct('}') => dc = dc.saturating_sub(1),
            TokKind::Punct('<') if dp == 0 && db == 0 && dc == 0 => da += 1,
            TokKind::Punct('>') if dp == 0 && db == 0 && dc == 0 => {
                da = da.saturating_sub(1);
                if da == 0 { return k; }
            }
            _ => {}
        }
        k += 1;
    }
    limit.saturating_sub(1)
}

fn scan_field_end(toks: &[Tok], start: usize, limit: usize) -> usize {
    scan_top_level(toks, start, limit, &[','], true)
}

fn skip_leading_attrs(toks: &[Tok], mut k: usize, limit: usize) -> usize {
    while k < limit && toks[k].kind == TokKind::Punct('#')
        && toks.get(k + 1).is_some_and(|t| t.kind == TokKind::Punct('['))
    {
        k = (find_matching(toks, k + 1, '[', ']') + 1).min(limit);
    }
    k
}

fn source_module(file: &str) -> String {
    let path = file.strip_prefix("src/").or_else(|| file.rsplit_once("/src/").map(|(_, path)| path));
    match path {
        None | Some("lib.rs" | "main.rs" | "mod.rs") => "crate".into(),
        Some(path) => {
            let module = path.strip_suffix("/mod.rs").or_else(|| path.strip_suffix(".rs")).unwrap_or(path);
            format!("crate::{}", module.replace('/', "::"))
        }
    }
}

fn named_path(toks: &[Tok], start: usize) -> Option<(String, usize)> {
    let absolute = toks.get(start).is_some_and(|token| token.kind == TokKind::PathSep);
    let mut last = start + usize::from(absolute);
    let TokKind::Ident(first) = &toks.get(last)?.kind else { return None; };
    let mut path = if absolute { format!("::{first}") } else { first.clone() };
    while let Some([Tok { kind: TokKind::PathSep, .. }, Tok { kind: TokKind::Ident(next), .. }]) = toks.get(last + 1..last + 3) {
        path.push_str("::");
        path.push_str(next);
        last += 2;
    }
    Some((path, last))
}

fn path_is_tainted(mut path: &str, mut module: &str, tainted: &BTreeSet<String>) -> bool {
    if matches!(path.strip_prefix("::").unwrap_or(path), "f64" | "f32" | "core::primitive::f64" | "core::primitive::f32"
        | "std::primitive::f64" | "std::primitive::f32")
    {
        return true;
    }
    if path.starts_with("crate::") {
        return tainted.contains(path);
    }
    if let Some(absolute) = path.strip_prefix("::") {
        return tainted.contains(absolute);
    }
    if let Some(local) = path.strip_prefix("self::") {
        return tainted.contains(&format!("{module}::{local}"));
    }
    let relative_to_parent = path.starts_with("super::");
    while let Some(parent) = path.strip_prefix("super::") {
        let Some((suffix_removed, _)) = module.rsplit_once("::") else { return false; };
        module = suffix_removed;
        path = parent;
    }
    tainted.contains(&format!("{module}::{path}")) || (!relative_to_parent && tainted.contains(path))
}

/// Keep local bindings under their module path, and use Cargo names only for
/// exported paths crossing a crate boundary.
fn collect_type_aliases(
    toks: &[Tok], module: &str, aliases: &mut BTreeMap<String, BTreeSet<String>>, public: &mut BTreeSet<String>,
) {
    let mut i = 0usize;
    while i < toks.len() {
        if let Some((name, body)) = inline_module(toks, i) {
            let close = find_matching(toks, body, '{', '}').min(toks.len());
            if let Some(items) = toks.get(body + 1..close) {
                collect_type_aliases(items, &format!("{module}::{name}"), aliases, public);
            }
            i = close + 1;
            continue;
        }
        let exported = i > 0 && is_bare_pub(toks, i - 1);
        if matches!(&toks[i].kind, TokKind::Ident(id) if id == "type")
            && let Some(Tok { kind: TokKind::Ident(name), .. }) = toks.get(i + 1)
        {
            let eq_or_semi = scan_top_level(toks, i + 2, toks.len(), &['=', ';'], true);
            if eq_or_semi < toks.len() && toks[eq_or_semi].kind == TokKind::Punct('=') {
                let key = format!("{module}::{name}");
                let rhs_end = scan_top_level(toks, eq_or_semi + 1, toks.len(), &[';'], false);
                let entry = aliases.entry(key.clone()).or_default();
                let rhs = &toks[..rhs_end];
                let mut j = eq_or_semi + 1;
                while j < rhs_end {
                    if let Some((path, last)) = named_path(rhs, j) {
                        entry.insert(path);
                        j = last;
                    }
                    j += 1;
                }
                if exported { public.insert(key); }
                i = rhs_end + 1;
            } else {
                i = eq_or_semi + 1;
            }
            continue;
        }
        if matches!(&toks[i].kind, TokKind::Ident(id) if id == "use") {
            let semi = scan_top_level(toks, i + 1, toks.len(), &[';'], false);
            for leaf in rust_use_leaves(&toks[i + 1..semi]) {
                if leaf.is_glob { continue; }
                let Some(name) = leaf.alias.as_ref().or_else(|| leaf.segs.last()) else { continue; };
                if name == "_" { continue; }
                let key = format!("{module}::{name}");
                aliases.entry(key.clone()).or_default().insert(leaf.segs.join("::"));
                if exported { public.insert(key); }
            }
            i = semi + 1;
            continue;
        }
        i += 1;
    }
}

fn inline_module(toks: &[Tok], start: usize) -> Option<(&str, usize)> {
    match toks.get(start..start + 3)? {
        [Tok { kind: TokKind::Ident(keyword), .. }, Tok { kind: TokKind::Ident(name), .. },
            Tok { kind: TokKind::Punct('{'), .. }] if keyword == "mod" => Some((name, start + 2)),
        _ => None,
    }
}

fn compute_tainted_types(
    aliases: &BTreeMap<String, BTreeSet<String>>, inherited: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut tainted = inherited.clone();
    loop {
        let before = tainted.len();
        for (alias, refs) in aliases {
            let (module, _) = alias.rsplit_once("::").expect("module-qualified alias key");
            if refs.iter().any(|path| path_is_tainted(path, module, &tainted)) {
                tainted.insert(alias.clone());
            }
        }
        if tainted.len() == before { return tainted; }
    }
}

/// Returns every tainted type path in a signature, skipping attributes.
fn find_all_tainted_floats(slice: &[Tok], module: &str, tainted: &BTreeSet<String>) -> Vec<(String, usize, usize)> {
    let mut hits = Vec::new();
    let mut i = 0usize;
    while i < slice.len() {
        let after_attrs = skip_leading_attrs(slice, i, slice.len());
        if after_attrs != i {
            i = after_attrs;
            continue;
        }
        if let Some((path, last)) = named_path(slice, i) {
            if path_is_tainted(&path, module, tainted) && let TokKind::Ident(name) = &slice[last].kind {
                hits.push((name.clone(), slice[last].line, slice[last].col));
            }
            i = last;
        }
        i += 1;
    }
    hits
}

fn extract_param_name(pat: &[Tok], fallback_idx: usize) -> String {
    let mut k = skip_leading_attrs(pat, 0, pat.len());
    while k < pat.len()
        && matches!(&pat[k].kind, TokKind::Ident(id) if matches!(id.as_str(), "mut" | "ref"))
    {
        k += 1;
    }
    if k + 1 == pat.len()
        && let TokKind::Ident(id) = &pat[k].kind
    {
        return id.clone();
    }
    format!("param_{fallback_idx}")
}

fn extract_head_type_ident(slice: &[Tok]) -> String {
    let mut last = String::new();
    let mut i = 0usize;
    while i < slice.len() {
        if slice[i].kind == TokKind::Punct('<') {
            i = find_matching_angles(slice, i, slice.len()) + 1;
            continue;
        }
        if let TokKind::Ident(id) = &slice[i].kind
            && !matches!(id.as_str(), "dyn" | "impl" | "const" | "mut" | "unsafe")
        {
            last = id.clone();
        }
        i += 1;
    }
    if last.is_empty() { "unknown".to_owned() } else { last }
}

// ============================================================================
// Public Boundary & K/E Cast Inspector (F7.4 & F7.5)
// ============================================================================

const CAST_EXEMPTION_REGISTRY: &str = "registries/claim_cast_exemptions.toml";

struct ReviewedCast {
    crate_name: String,
    file: String,
    item: String,
    expression: String,
    expression_tokens: Vec<TokKind>,
    cast_index: usize,
    target_offset: usize,
    item_digest: String,
    reason: String,
    owner_bead: String,
    helpers: Vec<String>,
}

struct ReviewedHelper {
    crate_name: String,
    file: String,
    item: String,
    item_digest: String,
}

#[derive(Default)]
struct CastReviews {
    casts: Vec<ReviewedCast>,
    helpers: BTreeMap<String, ReviewedHelper>,
}

fn is_item_digest(value: &str) -> bool {
    value.strip_prefix("blake3:").is_some_and(|hex| {
        hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

fn parse_cast_exemptions(text: &str) -> Result<CastReviews, String> {
    let doc = toml_lite::parse(text)?;
    let root = &doc.root;
    let owner_bead = root.get("owner_bead").and_then(TomlValue::as_str).filter(|id| is_bead_id(id));
    let rows = root.get("cast").and_then(TomlValue::as_array);
    let (Some(owner_bead), Some(rows)) = (owner_bead, rows) else {
        return Err("cast exemption registry requires owner_bead and [[cast]] records".into());
    };
    if root.keys().any(|key| !matches!(key.as_str(), "schema" | "owner_bead" | "cast" | "helper"))
        || root.get("schema").and_then(TomlValue::as_i64) != Some(2)
    {
        return Err("invalid cast exemption registry schema".into());
    }
    let mut helpers = BTreeMap::new();
    if let Some(entries) = root.get("helper") {
        for entry in entries.as_array().ok_or("expected [[helper]] records")? {
            let fields = entry.as_table().filter(|fields| fields.len() == 5).ok_or("invalid helper record")?;
            let required = |key: &str| fields.get(key).and_then(TomlValue::as_str)
                .filter(|value| !value.trim().is_empty()).ok_or_else(|| format!("helper requires {key}"));
            let id = required("id")?;
            let item_digest = required("item_digest")?;
            if !is_item_digest(item_digest) {
                return Err(format!("helper {id}: invalid item_digest"));
            }
            let helper = ReviewedHelper {
                crate_name: required("crate")?.to_owned(), file: required("file")?.to_owned(),
                item: required("item")?.to_owned(), item_digest: item_digest.to_owned(),
            };
            if helpers.insert(id.to_owned(), helper).is_some() {
                return Err(format!("duplicate reviewed helper {id}"));
            }
        }
    }
    let casts = rows.iter().enumerate().map(|(index, row)| {
        let error = |message: &str| format!("cast exemption {}: {message}", index + 1);
        let fields = row.as_table().filter(|fields| fields.len() == 8)
            .ok_or_else(|| error("expected crate, file, item, expression, cast_index, item_digest, reason, and helpers"))?;
        let required = |key: &str| fields.get(key).and_then(TomlValue::as_str)
            .filter(|value| !value.trim().is_empty()).ok_or_else(|| error(key));
        let crate_name = required("crate")?;
        let file = required("file")?;
        let item = required("item")?;
        let reason = required("reason")?;
        let item_digest = required("item_digest")?;
        let expression = required("expression")?;
        let cast_index = fields.get("cast_index").and_then(TomlValue::as_i64)
            .and_then(|value| usize::try_from(value).ok()).filter(|&value| value > 0)
            .ok_or_else(|| error("cast_index must be a positive integer"))?;
        if !is_meaningful_reason(reason) {
            return Err(error("reason must explain the conversion"));
        }
        if !is_item_digest(item_digest) {
            return Err(error("item_digest must be a lowercase BLAKE3 digest"));
        }
        let mut reviewed_helpers = BTreeSet::new();
        for entry in fields.get("helpers").and_then(TomlValue::as_array).ok_or_else(|| error("expected helpers array"))? {
            let id = entry.as_str().filter(|id| helpers.contains_key(*id))
                .ok_or_else(|| error("helper must name a registered reviewed item"))?;
            if !reviewed_helpers.insert(id.to_owned()) {
                return Err(error("duplicate helper reference"));
            }
        }
        let expression_tokens: Vec<_> = lex_rust(expression).into_iter().map(|token| token.kind).collect();
        let target_offset = expression_tokens.windows(2).enumerate().filter_map(|(at, pair)| {
            match pair {
                [TokKind::Ident(keyword), TokKind::Ident(ty)]
                    if keyword == "as" && matches!(ty.as_str(), "f64" | "f32") => Some(at + 1),
                _ => None,
            }
        }).nth(cast_index - 1).ok_or_else(|| error("cast_index does not identify a float cast in expression"))?;
        Ok(ReviewedCast {
            crate_name: crate_name.to_owned(), file: file.to_owned(), item: item.to_owned(),
            expression: expression.to_owned(), expression_tokens, cast_index, target_offset,
            item_digest: item_digest.to_owned(), reason: reason.to_owned(), owner_bead: owner_bead.to_owned(),
            helpers: reviewed_helpers.into_iter().collect(),
        })
    }).collect::<Result<Vec<_>, _>>()?;
    Ok(CastReviews { casts, helpers })
}

fn load_cast_exemptions(root: &Path) -> Result<CastReviews, String> {
    let path = root.join(CAST_EXEMPTION_REGISTRY);
    match fs::symlink_metadata(&path) {
        Ok(_) => {},
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(CastReviews::default()),
        Err(error) => return Err(format!("failed to inspect {}: {error}", path.display())),
    }
    let path = resolve_contained_path(root, &path)?;
    let text = fs::read_to_string(&path).map_err(|error| format!("failed to read {}: {error}", path.display()))?;
    parse_cast_exemptions(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn token_byte_offset(src: &str, lines: &[usize], token: &Tok) -> usize {
    let line_start = lines[token.line - 1];
    line_start + src[line_start..].char_indices().nth(token.col - 1).expect("token position in source").0
}

fn reviewed_module_prefix(crate_name: &str, file: &str) -> Option<String> {
    let module = file.strip_prefix(&format!("crates/{crate_name}/src/"))?
        .strip_suffix(".rs").filter(|stem| !stem.contains('/'))?;
    Some(if module == "lib" { "crate::".to_owned() } else { format!("crate::{module}::") })
}

struct FunctionSpan<'a> {
    name: &'a str,
    inherent_type: Option<&'a str>,
    start: usize,
    open: usize,
    close: usize,
}

impl FunctionSpan<'_> {
    fn digest(&self, src: &str, lines: &[usize], toks: &[Tok]) -> String {
        let start = token_byte_offset(src, lines, &toks[self.start]);
        let end = token_byte_offset(src, lines, &toks[self.close]) + 1;
        blake3_digest(&src.as_bytes()[start..end])
    }
}

/// Walk file-scope free functions and methods of unqualified inherent impls.
/// Nested items, trait impls and attributed impl blocks cannot match a review.
fn visit_reviewable_functions<'a>(
    toks: &'a [Tok], start: usize, limit: usize, inherent_type: Option<&'a str>,
    visit: &mut impl FnMut(FunctionSpan<'a>),
) {
    let (mut i, mut item_start) = (start, start);
    while i < limit {
        match &toks[i].kind {
            TokKind::Ident(keyword) if keyword == "fn" => {
                let open = scan_top_level(toks, i + 1, limit, &['{', ';'], false);
                if open < limit && toks[open].kind == TokKind::Punct('{') {
                    let close = find_matching(toks, open, '{', '}');
                    if close >= limit { return; }
                    if let Some(Tok { kind: TokKind::Ident(name), .. }) = toks.get(i + 1)
                        && toks[close].kind == TokKind::Punct('}')
                    {
                        visit(FunctionSpan { name, inherent_type, start: item_start, open, close });
                    }
                    item_start = close + 1;
                    i = item_start;
                    continue;
                }
            }
            TokKind::Ident(keyword) if keyword == "impl" && inherent_type.is_none() && item_start == i => {
                if let Some(Tok { kind: TokKind::Ident(name), .. }) = toks.get(i + 1)
                    && i + 2 < limit && toks[i + 2].kind == TokKind::Punct('{')
                {
                    let close = find_matching(toks, i + 2, '{', '}');
                    if close >= limit || toks[close].kind != TokKind::Punct('}') { return; }
                    visit_reviewable_functions(toks, i + 3, close, Some(name), visit);
                    item_start = close + 1;
                    i = item_start;
                    continue;
                }
            }
            TokKind::Punct(open @ ('(' | '[' | '{')) => {
                let close = match open { '(' => ')', '[' => ']', _ => '}' };
                i = find_matching(toks, i, *open, close);
                if *open == '{' { item_start = i + 1; }
            }
            TokKind::Punct(';') => item_start = i + 1,
            _ => {}
        }
        i += 1;
    }
}

fn helper_matches(helper: &ReviewedHelper, src: &str) -> bool {
    let Some(prefix) = reviewed_module_prefix(&helper.crate_name, &helper.file) else { return false; };
    let Some(suffix) = helper.item.strip_prefix(&prefix) else { return false; };
    let (inherent_type, name) = match suffix.split_once("::") {
        Some((ty, name)) => (Some(ty), name),
        None => (None, suffix),
    };
    let src = strip_cfg_test_preserving_lines(src);
    let toks = lex_rust(&src);
    let lines: Vec<_> = std::iter::once(0).chain(src.match_indices('\n').map(|(at, _)| at + 1)).collect();
    let mut found = None;
    let mut ambiguous = false;
    visit_reviewable_functions(&toks, 0, toks.len(), None, &mut |span| {
        if span.name == name && span.inherent_type == inherent_type {
            ambiguous |= found.replace(span.digest(&src, &lines, &toks)).is_some();
        }
    });
    !ambiguous && found.as_deref() == Some(helper.item_digest.as_str())
}

impl CastReviews {
    fn eligible(&self, verified: &BTreeSet<&str>) -> Vec<&ReviewedCast> {
        self.casts.iter().filter(|cast| cast.helpers.iter().all(|id| verified.contains(id.as_str()))).collect()
    }

    fn verified_helpers(&self, root: &Path) -> Result<BTreeSet<&str>, String> {
        let mut verified = BTreeSet::new();
        for (id, helper) in &self.helpers {
            if reviewed_module_prefix(&helper.crate_name, &helper.file).is_none() { continue; }
            let path = root.join(&helper.file);
            match fs::symlink_metadata(&path) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(format!("failed to inspect {}: {error}", path.display())),
                Ok(_) => {},
            }
            let path = resolve_contained_path(root, &path)?;
            let src = fs::read_to_string(&path).map_err(|error| format!("failed to read {}: {error}", path.display()))?;
            if helper_matches(helper, &src) { verified.insert(id.as_str()); }
        }
        Ok(verified)
    }
}

/// Match a reviewed expression only in its pinned file-scope free function.
fn reviewed_cast_sites<'a>(
    crate_name: &str, file: &str, src: &str, toks: &[Tok], reviews: &[&'a ReviewedCast],
) -> BTreeMap<usize, Option<&'a ReviewedCast>> {
    let mut sites = BTreeMap::new();
    let Some(prefix) = reviewed_module_prefix(crate_name, file) else { return sites; };
    let reviews: Vec<_> = reviews.iter().copied().filter(|review| review.crate_name == crate_name && review.file == file).collect();
    if reviews.is_empty() { return sites; }
    let lines: Vec<_> = std::iter::once(0).chain(src.match_indices('\n').map(|(at, _)| at + 1)).collect();
    let mut matched_reviews = BTreeMap::new();
    visit_reviewable_functions(toks, 0, toks.len(), None, &mut |span| {
        if span.inherent_type.is_some() { return; }
        for (row, review) in reviews.iter().copied().enumerate()
            .filter(|(_, review)| review.item.strip_prefix(&prefix) == Some(span.name))
        {
            if review.item_digest != span.digest(src, &lines, toks) { continue; }
            let mut matches = toks[span.open + 1..span.close].windows(review.expression_tokens.len())
                .enumerate().filter(|(_, window)| window.iter().map(|token| &token.kind).eq(&review.expression_tokens));
            if let Some((start, _)) = matches.next() && matches.next().is_none() {
                let target = span.open + 1 + start + review.target_offset;
                if let Some(previous) = matched_reviews.insert(row, target) {
                    sites.insert(previous, None);
                    sites.insert(target, None);
                } else {
                    sites.entry(target).and_modify(|site| *site = None).or_insert(Some(review));
                }
            }
        }
    });
    sites
}

struct ScanCtx<'a> {
    crate_name: &'a str,
    layer: &'a str,
    file: &'a str,
    module: String,
    tainted: &'a BTreeSet<String>,
    exemptions_src: &'a [ParsedExemption],
    reviewed_casts: BTreeMap<usize, Option<&'a ReviewedCast>>,
    violations: Vec<ClaimViolation>,
    active_exemptions: Vec<ClaimExemption>,
}

impl<'a> ScanCtx<'a> {
    #[allow(clippy::too_many_arguments)]
    fn record_slot_checks(
        &mut self,
        code: &str,
        symbol: &str,
        item_names: &[&str],
        slot_label: &str,
        slot_names: &[&str],
        item_line: usize,
        ty_slice: &[Tok],
        context: &str,
    ) {
        let hits = find_all_tainted_floats(ty_slice, &self.module, self.tainted);
        if hits.is_empty() { return; }
        if let Some(ex) = match_exemption(self.exemptions_src, item_line, item_names, slot_names) {
            self.active_exemptions.push(ClaimExemption {
                crate_name: self.crate_name.to_owned(),
                layer: self.layer.to_owned(),
                file: self.file.to_owned(),
                line: ex.line,
                item: ex.item.clone(),
                params: ex.params.clone(),
                reason: ex.reason.clone(),
                cast: None,
            });
            return;
        }
        for (float_ref, fline, fcol) in hits {
            self.violations.push(ClaimViolation {
                crate_name: self.crate_name.to_owned(),
                layer: self.layer.to_owned(),
                file: self.file.to_owned(),
                line: fline,
                col: fcol,
                code: code.to_owned(),
                symbol: symbol.to_owned(),
                float_ref: float_ref.clone(),
                detail: format!(
                    "{context} `{symbol}` ({slot_label}) exposes bare float `{float_ref}` at public {} boundary (INV-CORE-13)",
                    self.layer
                ),
            });
        }
    }

    fn inspect_generic_params(&mut self, code: &str, symbol: &str, item_line: usize, gen_slice: &[Tok], context: &str) {
        let mut k = 0usize;
        let mut g_idx = 0usize;
        while k < gen_slice.len() {
            let entry_end = scan_field_end(gen_slice, k, gen_slice.len());
            let entry = &gen_slice[k..entry_end];
            let s = skip_leading_attrs(entry, 0, entry.len());
            if s < entry.len() {
                let bound_sep = scan_top_level(entry, s, entry.len(), &[':', '='], true);
                if bound_sep < entry.len() {
                    let pname_owned;
                    let pname = match &entry[s].kind {
                        TokKind::Ident(id) if id == "const" => match entry.get(s + 1).map(|t| &t.kind) {
                            Some(TokKind::Ident(cid)) => cid.as_str(),
                            _ => { pname_owned = format!("const_{g_idx}"); pname_owned.as_str() }
                        },
                        TokKind::Ident(id) => id.as_str(),
                        _ => { pname_owned = format!("generic_{g_idx}"); pname_owned.as_str() }
                    };
                    let gslot = format!("generic:{pname}");
                    self.record_slot_checks(
                        code,
                        symbol,
                        &[symbol],
                        &gslot,
                        &[&gslot, pname],
                        item_line,
                        &entry[bound_sep + 1..],
                        context,
                    );
                }
            }
            g_idx += 1;
            k = entry_end + 1;
        }
    }

    fn scan_body_for_float_casts(&mut self, toks: &[Tok], start: usize, end: usize, symbol: &str) {
        let mut i = start;
        while i < end {
            if matches!(&toks[i].kind, TokKind::Ident(id) if id == "use") {
                i = (scan_top_level(toks, i + 1, end, &[';'], false) + 1).min(end);
                continue;
            }
            if matches!(&toks[i].kind, TokKind::Ident(id) if id == "extern")
                && toks.get(i + 1).is_some_and(|t| matches!(&t.kind, TokKind::Ident(c) if c == "crate"))
            {
                i = (scan_top_level(toks, i + 2, end, &[';'], false) + 1).min(end);
                continue;
            }
            if matches!(&toks[i].kind, TokKind::Ident(id) if id == "as") {
                let mut j = i + 1;
                while j < end && toks[j].kind == TokKind::Punct('*') {
                    j += 1;
                    if j < end && matches!(&toks[j].kind, TokKind::Ident(m) if m == "const" || m == "mut") {
                        j += 1;
                    }
                }
                if let Some((path, last)) = named_path(&toks[..end], j)
                    && path_is_tainted(&path, &self.module, self.tainted)
                    && let TokKind::Ident(ty) = &toks[last].kind
                {
                    j = last;
                    if let Some(Some(review)) = self.reviewed_casts.remove(&j) {
                        self.active_exemptions.push(ClaimExemption {
                            crate_name: self.crate_name.to_owned(),
                            layer: self.layer.to_owned(),
                            file: self.file.to_owned(),
                            line: toks[j].line,
                            item: review.item.clone(),
                            params: Vec::new(),
                            reason: review.reason.clone(),
                            cast: Some(ClaimCastSite {
                                col: toks[j].col,
                                expression: review.expression.clone(),
                                cast_index: review.cast_index,
                                owner_bead: review.owner_bead.clone(),
                                helpers: review.helpers.clone(),
                            }),
                        });
                    } else {
                        self.violations.push(ClaimViolation {
                            crate_name: self.crate_name.to_owned(),
                            layer: self.layer.to_owned(),
                            file: self.file.to_owned(),
                            line: toks[j].line,
                            col: toks[j].col,
                            code: "bare_float_cast".to_owned(),
                            symbol: symbol.to_owned(),
                            float_ref: ty.clone(),
                            detail: format!(
                                "K/E body `{symbol}` performs bare float cast `as {ty}` in {} crate (INV-CORE-13)",
                                self.layer
                            ),
                        });
                    }
                    i = j + 1;
                    continue;
                }
            }
            i += 1;
        }
    }

    fn inspect_fn_sig(&mut self, lex: &[Tok], fn_idx: usize, limit: usize, context: &str) -> usize {
        let Some(Tok { kind: TokKind::Ident(name), line: item_line, .. }) = lex.get(fn_idx + 1) else {
            return (fn_idx + 1).min(limit);
        };
        let mut j = fn_idx + 2;
        if j < limit && lex[j].kind == TokKind::Punct('<') {
            let gen_close = find_matching_angles(lex, j, limit);
            self.inspect_generic_params("bare_float_signature", name, *item_line, &lex[j + 1..gen_close], context);
            j = (gen_close + 1).min(limit);
        }
        if j >= limit || lex[j].kind != TokKind::Punct('(') { return j; }
        let params_end = find_matching(lex, j, '(', ')').min(limit.saturating_sub(1));

        // 1. Inspect every parameter individually by slot name.
        let mut pk = j + 1;
        let mut p_idx = 0usize;
        while pk < params_end {
            let end = scan_field_end(lex, pk, params_end);
            let pslice = &lex[pk..end];
            let s = skip_leading_attrs(pslice, 0, pslice.len());
            if s < pslice.len() {
                let colon = scan_top_level(pslice, s, pslice.len(), &[':'], true);
                if colon < pslice.len() {
                    let pname = extract_param_name(&pslice[s..colon], p_idx);
                    let pslot_label = format!("param `{pname}`");
                    self.record_slot_checks(
                        "bare_float_signature",
                        name,
                        &[name],
                        &pslot_label,
                        &[pname.as_str()],
                        *item_line,
                        &pslice[colon + 1..],
                        context,
                    );
                }
            }
            p_idx += 1;
            pk = end + 1;
        }

        // 2. Scan return type and optional `where` clause up to top-level `{` or `;`
        //    (depth-aware so `;` inside `[u8; 4]` NEVER truncates the return type).
        let hdr_start = (params_end + 1).min(limit);
        let hdr_end = scan_top_level(lex, hdr_start, limit, &['{', ';'], false);
        let mut where_idx = hdr_end;
        let mut scan_k = hdr_start;
        let (mut dp, mut db, mut dc) = (0usize, 0usize, 0usize);
        while scan_k < hdr_end {
            match &lex[scan_k].kind {
                TokKind::Punct('(') => dp += 1,
                TokKind::Punct(')') => dp = dp.saturating_sub(1),
                TokKind::Punct('[') => db += 1,
                TokKind::Punct(']') => db = db.saturating_sub(1),
                TokKind::Punct('{') => dc += 1,
                TokKind::Punct('}') => dc = dc.saturating_sub(1),
                TokKind::Ident(w) if w == "where" && dp == 0 && db == 0 && dc == 0 => {
                    where_idx = scan_k;
                    break;
                }
                _ => {}
            }
            scan_k += 1;
        }
        // Return type between `->` and `where_idx`
        if let Some(arrow_rel) = lex[hdr_start..where_idx].iter().position(|t| t.kind == TokKind::Arrow) {
            let ret_start = hdr_start + arrow_rel + 1;
            self.record_slot_checks(
                "bare_float_signature",
                name,
                &[name],
                "return",
                &["return"],
                *item_line,
                &lex[ret_start..where_idx],
                context,
            );
        }
        // Where bounds between `where` and `hdr_end`
        if where_idx < hdr_end {
            self.record_slot_checks(
                "bare_float_signature",
                name,
                &[name],
                "where",
                &["where"],
                *item_line,
                &lex[where_idx + 1..hdr_end],
                context,
            );
        }

        // 3. Scan body for `as f64`/`as f32` casts.
        if hdr_end < limit && lex[hdr_end].kind == TokKind::Punct('{') {
            let body_close = find_matching(lex, hdr_end, '{', '}').min(limit.saturating_sub(1));
            self.scan_body_for_float_casts(lex, hdr_end + 1, body_close, name);
            (body_close + 1).min(limit)
        } else {
            (hdr_end + 1).min(limit)
        }
    }

    fn inspect_struct_body(&mut self, toks: &[Tok], struct_name: &str, open_idx: usize, limit: usize) -> usize {
        if toks[open_idx].kind == TokKind::Punct('{') {
            let close = find_matching(toks, open_idx, '{', '}').min(limit.saturating_sub(1));
            let mut k = open_idx + 1;
            while k < close {
                k = skip_leading_attrs(toks, k, close);
                if k >= close { break; }
                let end = scan_field_end(toks, k, close);
                if is_bare_pub(toks, k)
                    && let Some(Tok { kind: TokKind::Ident(fname), line: fline, .. }) = toks.get(k + 1)
                    && toks.get(k + 2).is_some_and(|t| t.kind == TokKind::Punct(':'))
                {
                    let qualified = format!("{struct_name}::{fname}");
                    let fslot = format!("field `{fname}`");
                    self.record_slot_checks(
                        "bare_float_field",
                        fname,
                        &[struct_name, qualified.as_str(), fname.as_str()],
                        &fslot,
                        &[fname.as_str()],
                        *fline,
                        &toks[k + 3..end],
                        "public struct field",
                    );
                }
                k = end + 1;
            }
            (close + 1).min(limit)
        } else if toks[open_idx].kind == TokKind::Punct('(') {
            let close = find_matching(toks, open_idx, '(', ')').min(limit.saturating_sub(1));
            let (mut k, mut field_idx) = (open_idx + 1, 0usize);
            while k < close {
                let end = scan_field_end(toks, k, close);
                let fk = skip_leading_attrs(toks, k, end);
                if fk < end && is_bare_pub(toks, fk) {
                    let sym = format!("{struct_name}.{field_idx}");
                    let idx_str = field_idx.to_string();
                    let fslot = format!("tuple field {field_idx}");
                    self.record_slot_checks(
                        "bare_float_field",
                        &sym,
                        &[struct_name, sym.as_str()],
                        &fslot,
                        &[idx_str.as_str()],
                        toks[fk].line,
                        &toks[fk + 1..end],
                        "public tuple field",
                    );
                }
                field_idx += 1;
                k = end + 1;
            }
            (close + 1).min(limit)
        } else {
            (open_idx + 1).min(limit)
        }
    }

    fn inspect_enum_body(&mut self, toks: &[Tok], enum_name: &str, open_idx: usize, limit: usize) -> usize {
        let close = find_matching(toks, open_idx, '{', '}').min(limit.saturating_sub(1));
        let mut k = open_idx + 1;
        while k < close {
            k = skip_leading_attrs(toks, k, close);
            if k >= close { break; }
            if let TokKind::Ident(vname) = &toks[k].kind {
                let vline = toks[k].line;
                let sym = format!("{enum_name}::{vname}");
                if toks.get(k + 1).is_some_and(|t| t.kind == TokKind::Punct('(')) {
                    let c = find_matching(toks, k + 1, '(', ')').min(close);
                    let (mut ek, mut eidx) = (k + 2, 0usize);
                    while ek < c {
                        let eend = scan_field_end(toks, ek, c);
                        let idx_s = eidx.to_string();
                        self.record_slot_checks(
                            "bare_float_field",
                            &sym,
                            &[enum_name, sym.as_str(), vname.as_str()],
                            &format!("variant `{vname}.{eidx}`"),
                            &[idx_s.as_str(), vname.as_str()],
                            vline,
                            &toks[ek..eend],
                            "public enum variant",
                        );
                        eidx += 1;
                        ek = eend + 1;
                    }
                    k = c + 1;
                    continue;
                } else if toks.get(k + 1).is_some_and(|t| t.kind == TokKind::Punct('{')) {
                    let c = find_matching(toks, k + 1, '{', '}').min(close);
                    let mut ek = k + 2;
                    while ek < c {
                        ek = skip_leading_attrs(toks, ek, c);
                        if ek >= c { break; }
                        let eend = scan_field_end(toks, ek, c);
                        if let Some(Tok { kind: TokKind::Ident(fname), .. }) = toks.get(ek)
                            && toks.get(ek + 1).is_some_and(|t| t.kind == TokKind::Punct(':'))
                        {
                            self.record_slot_checks(
                                "bare_float_field",
                                &sym,
                                &[enum_name, sym.as_str(), vname.as_str()],
                                &format!("variant `{vname}.{fname}`"),
                                &[fname.as_str(), vname.as_str()],
                                vline,
                                &toks[ek + 2..eend],
                                "public enum variant",
                            );
                        }
                        ek = eend + 1;
                    }
                    k = c + 1;
                    continue;
                }
            }
            k += 1;
        }
        (close + 1).min(limit)
    }

    fn inspect_trait_or_impl_members(&mut self, lex: &[Tok], open_idx: usize, limit: usize, context: &str) -> usize {
        let close = find_matching(lex, open_idx, '{', '}').min(limit.saturating_sub(1));
        let mut k = open_idx + 1;
        while k < close {
            k = skip_leading_attrs(lex, k, close);
            if k >= close { break; }
            if let TokKind::Ident(id) = &lex[k].kind {
                if id == "fn" {
                    k = self.inspect_fn_sig(lex, k, close, context);
                    continue;
                }
                if id == "const"
                    && let Some(Tok { kind: TokKind::Ident(cname), line: cline, .. }) = lex.get(k + 1)
                    && lex.get(k + 2).is_some_and(|t| t.kind == TokKind::Punct(':'))
                {
                    let ty_end = scan_top_level(lex, k + 3, close, &['=', ';'], false);
                    self.record_slot_checks(
                        "bare_float_const",
                        cname,
                        &[cname],
                        "const",
                        &["const", "value", cname.as_str()],
                        *cline,
                        &lex[k + 3..ty_end],
                        context,
                    );
                    let semi = if ty_end < close && lex[ty_end].kind == TokKind::Punct('=') {
                        let s = scan_top_level(lex, ty_end + 1, close, &[';'], false);
                        self.scan_body_for_float_casts(lex, ty_end + 1, s, cname);
                        s
                    } else {
                        ty_end
                    };
                    k = (semi + 1).min(close);
                    continue;
                }
                if id == "type"
                    && let Some(Tok { kind: TokKind::Ident(tname), line: tline, .. }) = lex.get(k + 1)
                {
                    let semi = scan_top_level(lex, k + 2, close, &[';'], false);
                    self.record_slot_checks(
                        "bare_float_type_alias",
                        tname,
                        &[tname],
                        "type",
                        &["type", "alias", tname.as_str()],
                        *tline,
                        &lex[k + 2..semi],
                        context,
                    );
                    k = (semi + 1).min(close);
                    continue;
                }
            }
            k += 1;
        }
        (close + 1).min(limit)
    }

    fn inspect_pub_use(&mut self, toks: &[Tok], use_idx: usize, limit: usize) -> usize {
        let semi = scan_top_level(toks, use_idx + 1, limit, &[';'], false);
        for leaf in rust_use_leaves(&toks[use_idx + 1..semi]) {
            if leaf.is_glob { continue; }
            let Some(name) = leaf.alias.as_ref().or_else(|| leaf.segs.last()) else { continue; };
            let binding = Tok { kind: TokKind::Ident(name.clone()), line: leaf.line, col: leaf.col };
            self.record_slot_checks(
                "bare_float_type_alias", name, &[name], "alias", &["alias", "type", name],
                toks[use_idx].line, &[binding], "public use re-export",
            );
        }
        (semi + 1).min(limit)
    }

    fn inspect_items(&mut self, toks: &[Tok], start: usize, end: usize) {
        let mut i = start;
        while i < end {
            if toks[i].kind == TokKind::Punct('#') && toks.get(i + 1).is_some_and(|t| t.kind == TokKind::Punct('[')) {
                i = (find_matching(toks, i + 1, '[', ']') + 1).min(end);
                continue;
            }
            if let Some((name, body)) = inline_module(toks, i) {
                let close = find_matching(toks, body, '{', '}').min(end.saturating_sub(1));
                let nested = format!("{}::{name}", self.module);
                let outer = std::mem::replace(&mut self.module, nested);
                self.inspect_items(toks, body + 1, close);
                self.module = outer;
                i = close + 1;
                continue;
            }
            // Bare `pub` item
            if is_bare_pub(toks, i) {
                let mut j = i + 1;
                while j < end && matches!(&toks[j].kind, TokKind::Ident(id) if matches!(id.as_str(), "async" | "unsafe" | "const" | "extern")) {
                    if matches!(&toks[j].kind, TokKind::Ident(id) if id == "const")
                        && toks.get(j + 1).is_some_and(|n| !matches!(&n.kind, TokKind::Ident(x) if x == "fn"))
                    {
                        break;
                    }
                    if matches!(&toks[j].kind, TokKind::Ident(id) if id == "extern")
                        && toks.get(j + 1).is_some_and(|n| matches!(n.kind, TokKind::Str(_)))
                    {
                        j += 2;
                        continue;
                    }
                    j += 1;
                }
                if j >= end { break; }
                match &toks[j].kind {
                    TokKind::Ident(kw) if kw == "fn" => {
                        i = self.inspect_fn_sig(toks, j, end, "public fn");
                        continue;
                    }
                    TokKind::Ident(kw) if kw == "use" => {
                        i = self.inspect_pub_use(toks, j, end);
                        continue;
                    }
                    TokKind::Ident(kw) if kw == "type" => {
                        if let Some(Tok { kind: TokKind::Ident(name), line: tline, .. }) = toks.get(j + 1) {
                            let mut k = j + 2;
                            if k < end && toks[k].kind == TokKind::Punct('<') {
                                let gc = find_matching_angles(toks, k, end);
                                self.inspect_generic_params("bare_float_type_alias", name, *tline, &toks[k + 1..gc], "public type alias");
                                k = (gc + 1).min(end);
                            }
                            let eq_or_semi = scan_top_level(toks, k, end, &['=', ';'], false);
                            if eq_or_semi < end && toks[eq_or_semi].kind == TokKind::Punct('=') {
                                let semi = scan_top_level(toks, eq_or_semi + 1, end, &[';'], false);
                                self.record_slot_checks(
                                    "bare_float_type_alias",
                                    name,
                                    &[name],
                                    "type",
                                    &["type", "alias", name.as_str()],
                                    *tline,
                                    &toks[eq_or_semi + 1..semi],
                                    "public type alias",
                                );
                                i = (semi + 1).min(end);
                            } else {
                                i = (eq_or_semi + 1).min(end);
                            }
                            continue;
                        }
                    }
                    TokKind::Ident(kw) if kw == "struct" => {
                        if let Some(Tok { kind: TokKind::Ident(sname), line: sline, .. }) = toks.get(j + 1) {
                            let mut k = j + 2;
                            if k < end && toks[k].kind == TokKind::Punct('<') {
                                let gc = find_matching_angles(toks, k, end);
                                self.inspect_generic_params("bare_float_field", sname, *sline, &toks[k + 1..gc], "public struct generic");
                                k = (gc + 1).min(end);
                            }
                            if k < end && toks[k].kind == TokKind::Punct('(') {
                                // Tuple struct: `pub struct S<...>(...) where ...;`
                                k = self.inspect_struct_body(toks, sname, k, end);
                                let semi = scan_top_level(toks, k, end, &[';'], false);
                                if k < semi && matches!(&toks[k].kind, TokKind::Ident(w) if w == "where") {
                                    self.record_slot_checks("bare_float_field", sname, &[sname], "where", &["where"], *sline, &toks[k + 1..semi], "public struct where");
                                }
                                i = (semi + 1).min(end);
                                continue;
                            }
                            // Named or unit struct: scan to top-level `{` or `;` (NEVER stopping on `(` inside `where F: Fn(u32)`!)
                            let body_start = scan_top_level(toks, k, end, &['{', ';'], false);
                            if k < body_start && matches!(&toks[k].kind, TokKind::Ident(w) if w == "where") {
                                self.record_slot_checks("bare_float_field", sname, &[sname], "where", &["where"], *sline, &toks[k + 1..body_start], "public struct where");
                            }
                            i = if body_start < end && toks[body_start].kind == TokKind::Punct('{') {
                                self.inspect_struct_body(toks, sname, body_start, end)
                            } else {
                                (body_start + 1).min(end)
                            };
                            continue;
                        }
                    }
                    TokKind::Ident(kw) if kw == "enum" => {
                        if let Some(Tok { kind: TokKind::Ident(ename), line: eline, .. }) = toks.get(j + 1) {
                            let mut k = j + 2;
                            if k < end && toks[k].kind == TokKind::Punct('<') {
                                let gc = find_matching_angles(toks, k, end);
                                self.inspect_generic_params("bare_float_field", ename, *eline, &toks[k + 1..gc], "public enum generic");
                                k = (gc + 1).min(end);
                            }
                            let body_start = scan_top_level(toks, k, end, &['{', ';'], false);
                            if k < body_start && matches!(&toks[k].kind, TokKind::Ident(w) if w == "where") {
                                self.record_slot_checks("bare_float_field", ename, &[ename], "where", &["where"], *eline, &toks[k + 1..body_start], "public enum where");
                            }
                            i = if body_start < end && toks[body_start].kind == TokKind::Punct('{') {
                                self.inspect_enum_body(toks, ename, body_start, end)
                            } else {
                                (body_start + 1).min(end)
                            };
                            continue;
                        }
                    }
                    TokKind::Ident(kw) if kw == "trait" => {
                        if let Some(Tok { kind: TokKind::Ident(tname), line: tline, .. }) = toks.get(j + 1) {
                            let mut k = j + 2;
                            if k < end && toks[k].kind == TokKind::Punct('<') {
                                let gc = find_matching_angles(toks, k, end);
                                self.inspect_generic_params("bare_float_signature", tname, *tline, &toks[k + 1..gc], "public trait generic");
                                k = (gc + 1).min(end);
                            }
                            let body_start = scan_top_level(toks, k, end, &['{', ';'], false);
                            if k < body_start {
                                self.record_slot_checks("bare_float_signature", tname, &[tname], "where", &["where"], *tline, &toks[k..body_start], "public trait bound");
                            }
                            i = if body_start < end && toks[body_start].kind == TokKind::Punct('{') {
                                self.inspect_trait_or_impl_members(toks, body_start, end, "public trait member")
                            } else {
                                (body_start + 1).min(end)
                            };
                            continue;
                        }
                    }
                    TokKind::Ident(kw) if kw == "const" || kw == "static" => {
                        let name_idx = if kw == "static"
                            && toks.get(j + 1).is_some_and(|t| matches!(&t.kind, TokKind::Ident(m) if m == "mut"))
                        {
                            j + 2
                        } else {
                            j + 1
                        };
                        if let Some(Tok { kind: TokKind::Ident(cname), line: cline, .. }) = toks.get(name_idx)
                            && toks.get(name_idx + 1).is_some_and(|t| t.kind == TokKind::Punct(':'))
                        {
                            let ty_end = scan_top_level(toks, name_idx + 2, end, &['=', ';'], false);
                            self.record_slot_checks(
                                "bare_float_const",
                                cname,
                                &[cname],
                                "const",
                                &["const", "value", cname.as_str()],
                                *cline,
                                &toks[name_idx + 2..ty_end],
                                "public const/static",
                            );
                            let semi = if ty_end < end && toks[ty_end].kind == TokKind::Punct('=') {
                                let s = scan_top_level(toks, ty_end + 1, end, &[';'], false);
                                self.scan_body_for_float_casts(toks, ty_end + 1, s, cname);
                                s
                            } else {
                                ty_end
                            };
                            i = (semi + 1).min(end);
                            continue;
                        }
                    }
                    _ => {}
                }
            }

            // `impl` block (both inherent and public trait impls, including `unsafe impl`).
            if matches!(&toks[i].kind, TokKind::Ident(id) if id == "impl") {
                let impl_line = toks[i].line;
                let mut k = i + 1;
                let mut gen_range: Option<(usize, usize)> = None;
                if k < end && toks[k].kind == TokKind::Punct('<') {
                    let gc = find_matching_angles(toks, k, end);
                    gen_range = Some((k + 1, gc));
                    k = (gc + 1).min(end);
                }
                let body_start = scan_top_level(toks, k, end, &['{', ';'], false);
                // Locate top-level `for` (before `where`) and top-level `where`.
                let (mut for_idx, mut where_idx) = (None, body_start);
                let (mut dp, mut db, mut dc, mut da) = (0usize, 0usize, 0usize, 0usize);
                let mut scan_k = k;
                while scan_k < body_start {
                    match &toks[scan_k].kind {
                        TokKind::Punct('(') => dp += 1,
                        TokKind::Punct(')') => dp = dp.saturating_sub(1),
                        TokKind::Punct('[') => db += 1,
                        TokKind::Punct(']') => db = db.saturating_sub(1),
                        TokKind::Punct('{') => dc += 1,
                        TokKind::Punct('}') => dc = dc.saturating_sub(1),
                        TokKind::Punct('<') if dp == 0 && db == 0 && dc == 0 => da += 1,
                        TokKind::Punct('>') if dp == 0 && db == 0 && dc == 0 => da = da.saturating_sub(1),
                        TokKind::Ident(w) if w == "where" && dp == 0 && db == 0 && dc == 0 && da == 0 => {
                            where_idx = scan_k;
                            break;
                        }
                        TokKind::Ident(f)
                            if f == "for"
                                && dp == 0 && db == 0 && dc == 0 && da == 0
                                && for_idx.is_none()
                                && toks.get(scan_k + 1).is_none_or(|n| n.kind != TokKind::Punct('<')) =>
                        {
                            for_idx = Some(scan_k);
                        }
                        _ => {}
                    }
                    scan_k += 1;
                }

                if body_start < end && toks[body_start].kind == TokKind::Punct('{') {
                    let close = find_matching(toks, body_start, '{', '}').min(end.saturating_sub(1));
                    if let Some(fi) = for_idx {
                        // Trait impl: inspect generics, trait args (`From<f64>`/`Into<f64>`), where bounds,
                        // AND every member (`fn`, `type Target = f64;`, `const`) inside the impl body!
                        let trait_name = extract_head_type_ident(&toks[k..fi]);
                        let target_name = extract_head_type_ident(&toks[fi + 1..where_idx]);
                        let sym = format!("impl {trait_name} for {target_name}");
                        if let Some((gs, ge)) = gen_range {
                            self.inspect_generic_params("bare_float_trait_impl", &sym, impl_line, &toks[gs..ge], "public trait impl generic");
                        }
                        self.record_slot_checks(
                            "bare_float_trait_impl",
                            &sym,
                            &[sym.as_str(), trait_name.as_str(), target_name.as_str()],
                            "trait",
                            &["trait", "impl", trait_name.as_str()],
                            impl_line,
                            &toks[k..fi],
                            "public trait impl",
                        );
                        // F7.5(1): also inspect the `for Target` side (e.g. `impl HydroMetric for f64`).
                        self.record_slot_checks(
                            "bare_float_trait_impl",
                            &sym,
                            &[sym.as_str(), trait_name.as_str(), target_name.as_str()],
                            "target",
                            &["target", target_name.as_str()],
                            impl_line,
                            &toks[fi + 1..where_idx],
                            "public trait impl target",
                        );
                        if where_idx < body_start {
                            self.record_slot_checks(
                                "bare_float_trait_impl",
                                &sym,
                                &[sym.as_str(), trait_name.as_str(), target_name.as_str()],
                                "where",
                                &["where"],
                                impl_line,
                                &toks[where_idx + 1..body_start],
                                "public trait impl where",
                            );
                        }
                        self.inspect_trait_or_impl_members(toks, body_start, end, "public trait impl member");
                    } else {
                        // Inherent impl: check generics/where if it exposes any `pub` item, then inspect body.
                        let has_pub = (body_start + 1..close).any(|idx| is_bare_pub(toks, idx));
                        if has_pub {
                            let target_name = extract_head_type_ident(&toks[k..where_idx]);
                            if let Some((gs, ge)) = gen_range {
                                self.inspect_generic_params("bare_float_signature", &target_name, impl_line, &toks[gs..ge], "public impl generic");
                            }
                            if where_idx < body_start {
                                self.record_slot_checks(
                                    "bare_float_signature",
                                    &target_name,
                                    &[target_name.as_str()],
                                    "where",
                                    &["where"],
                                    impl_line,
                                    &toks[where_idx + 1..body_start],
                                    "public impl where",
                                );
                            }
                        }
                        self.inspect_items(toks, body_start + 1, close);
                    }
                    i = (close + 1).min(end);
                    continue;
                }
            }

            // Private `const`/`static` initializer: scan initializer expression for `as f64`/`as f32` casts.
            if matches!(&toks[i].kind, TokKind::Ident(kw) if kw == "const" || kw == "static") {
                let name_idx = if matches!(&toks[i].kind, TokKind::Ident(kw) if kw == "static")
                    && toks.get(i + 1).is_some_and(|t| matches!(&t.kind, TokKind::Ident(m) if m == "mut"))
                {
                    i + 2
                } else {
                    i + 1
                };
                if let Some(Tok { kind: TokKind::Ident(cname), .. }) = toks.get(name_idx)
                    && toks.get(name_idx + 1).is_some_and(|t| t.kind == TokKind::Punct(':'))
                {
                    let eq_or_semi = scan_top_level(toks, name_idx + 2, end, &['=', ';'], false);
                    let semi = if eq_or_semi < end && toks[eq_or_semi].kind == TokKind::Punct('=') {
                        let s = scan_top_level(toks, eq_or_semi + 1, end, &[';'], false);
                        self.scan_body_for_float_casts(toks, eq_or_semi + 1, s, cname);
                        s
                    } else {
                        eq_or_semi
                    };
                    i = (semi + 1).min(end);
                    continue;
                }
            }

            // Private `fn`: skip signature for public boundary checks, but scan body for `as f64`/`as f32` casts.
            if matches!(&toks[i].kind, TokKind::Ident(id) if id == "fn") {
                let fname = match toks.get(i + 1) {
                    Some(Tok { kind: TokKind::Ident(n), .. }) => n.as_str(),
                    _ => "<fn>",
                };
                let body_start = scan_top_level(toks, i + 1, end, &['{', ';'], false);
                i = if body_start < end && toks[body_start].kind == TokKind::Punct('{') {
                    let close = find_matching(toks, body_start, '{', '}').min(end.saturating_sub(1));
                    self.scan_body_for_float_casts(toks, body_start + 1, close, fname);
                    (close + 1).min(end)
                } else {
                    (body_start + 1).min(end)
                };
                continue;
            }
            i += 1;
        }
    }
}

/// Scans a single K/E crate's `(file_label, source_text)` entries for bare float boundaries and
/// `as f64`/`as f32` casts, stripping `cfg(test)` items via the shared `rust_scan` analyzer (F7.4).
#[cfg(test)]
fn scan_crate_sources_for_claims(
    crate_name: &str,
    layer: Layer,
    files: &[(String, String)],
) -> (Vec<ClaimViolation>, Vec<ClaimExemption>) {
    scan_claims_with_reviews(crate_name, layer, files, &[], &BTreeSet::new())
}

fn scan_claims_with_reviews(
    crate_name: &str,
    layer: Layer,
    files: &[(String, String)],
    reviews: &[&ReviewedCast],
    inherited: &BTreeSet<String>,
) -> (Vec<ClaimViolation>, Vec<ClaimExemption>) {
    if !matches!(layer, Layer::K | Layer::E) {
        return (Vec::new(), Vec::new());
    }
    let tokenized: Vec<_> = files
        .iter()
        .map(|(label, src)| {
            let stripped = strip_cfg_test_preserving_lines(src);
            let tokens = lex_rust(&stripped);
            let exemptions = parse_exemptions_from_src(&stripped);
            let sites = reviewed_cast_sites(crate_name, label, &stripped, &tokens, reviews);
            (label.as_str(), tokens, exemptions, sites)
        })
        .collect();

    let mut aliases = BTreeMap::new();
    let mut public = BTreeSet::new();
    for (file, toks, _, _) in &tokenized {
        collect_type_aliases(toks, &source_module(file), &mut aliases, &mut public);
    }
    let tainted = compute_tainted_types(&aliases, inherited);

    let (mut violations, mut exemptions) = (Vec::new(), Vec::new());
    for (file_label, toks, ex_src, sites) in tokenized {
        let mut ctx = ScanCtx {
            crate_name,
            layer: layer.as_str(),
            file: file_label,
            module: source_module(file_label),
            tainted: &tainted,
            exemptions_src: &ex_src,
            reviewed_casts: sites,
            violations: Vec::new(),
            active_exemptions: Vec::new(),
        };
        ctx.inspect_items(&toks, 0, toks.len());
        violations.extend(ctx.violations);
        exemptions.extend(ctx.active_exemptions);
    }
    violations.sort();
    violations.dedup();
    exemptions.sort();
    exemptions.dedup();
    (violations, exemptions)
}

/// Cargo's local-package dependencies bound the alias search. Keep private
/// aliases while resolving each package, then propagate only public aliases.
fn workspace_float_aliases(root: &Path) -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    if !root.join("Cargo.toml").try_exists().map_err(|e| e.to_string())? {
        return Ok(BTreeMap::new());
    }
    let catalog = load_locked_workspace_metadata(root)?;
    let mut dependencies = BTreeMap::new();
    let mut aliases = BTreeMap::new();
    for name in catalog.package_names() {
        let pkg = catalog.package(name).expect("workspace member");
        let deps = pkg.get("dependencies").and_then(Json::as_array).into_iter()
            .flatten().filter(|dep| matches!(dep.get("kind"), None | Some(Json::Null)))
            .filter(|dep| dep.get("path").and_then(Json::as_str).is_some())
            .filter_map(|dep| {
                let package = dep.get("name").and_then(Json::as_str)?;
                catalog.package(package)?;
                let binding = dep.get("rename").and_then(Json::as_str).unwrap_or(package).replace('-', "_");
                Some((binding, package.to_owned()))
            }).collect::<BTreeMap<_, _>>();
        dependencies.insert(name.clone(), deps);
        let manifest = pkg.get("manifest_path").and_then(Json::as_str)
            .ok_or_else(|| format!("workspace package {name} lacks its manifest path"))?;
        let manifest = resolve_contained_path(root, Path::new(manifest))?;
        let dir = manifest.parent().ok_or_else(|| format!("invalid manifest path for {name}"))?;
        let mut definitions = BTreeMap::new();
        let mut public = BTreeSet::new();
        for (file, source) in collect_crate_non_test_sources(dir)? {
            let module = source_module(&file.strip_prefix(dir).unwrap_or(&file).to_string_lossy());
            collect_type_aliases(&lex_rust(&source), &module, &mut definitions, &mut public);
        }
        aliases.insert(name.clone(), (definitions, public));
    }
    let mut exports = BTreeMap::<String, BTreeSet<String>>::new();
    loop {
        let mut changed = false;
        for (name, deps) in &dependencies {
            let inherited = dependency_float_paths(deps, &exports);
            let (definitions, public) = &aliases[name];
            let tainted = compute_tainted_types(definitions, &inherited);
            let own_exports: BTreeSet<_> = public.intersection(&tainted).cloned().collect();
            if exports.get(name) != Some(&own_exports) {
                exports.insert(name.clone(), own_exports);
                changed = true;
            }
        }
        if !changed { break; }
    }
    Ok(dependencies.into_iter().map(|(name, deps)| (name, dependency_float_paths(&deps, &exports))).collect())
}

fn dependency_float_paths(
    dependencies: &BTreeMap<String, String>, exports: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeSet<String> {
    dependencies.iter().flat_map(|(binding, package)| {
        exports.get(package).into_iter().flatten().filter_map(move |path| {
            path.strip_prefix("crate::").map(|relative| format!("{binding}::{relative}"))
        })
    }).collect()
}

pub fn check_workspace_claims(
    root: &Path,
    budgets_path: &Path,
    extra_crates: &[(String, PathBuf)],
) -> Result<ClaimsReport, String> {
    let reviews = load_cast_exemptions(root)?;
    let verified_helpers = reviews.verified_helpers(root)?;
    let eligible_reviews = reviews.eligible(&verified_helpers);
    let budgets_bytes = fs::read(budgets_path)
        .map_err(|e| format!("failed to read `{}`: {e}", budgets_path.display()))?;
    let budgets_digest = blake3_digest(&budgets_bytes);
    let registry = load_budgets_from_path(budgets_path, None).map_err(|errs| {
        errs.into_iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; ")
    })?;
    let layer_map = crate_layer_map(&registry);
    let registered_ke_crates = crates_in_layers(&registry, &[Layer::K, Layer::E]);
    let ke_set: BTreeSet<String> = registered_ke_crates.iter().cloned().collect();
    let inherited_aliases = workspace_float_aliases(root)?;
    let no_aliases = BTreeSet::new();

    let mut targets = discover_crate_roots(root)?;
    for (name, dir) in extra_crates {
        targets.push((name.clone(), dir.clone()));
    }
    targets.sort();
    targets.dedup();

    let mut scanned_ke_crates = Vec::new();
    let mut scanned_files = 0usize;
    let mut violations = Vec::new();
    let mut exemptions = Vec::new();

    for (crate_name, crate_root) in &targets {
        if !ke_set.contains(crate_name) { continue; }
        let Some(&layer) = layer_map.get(crate_name) else { continue };
        let non_test_sources = collect_crate_non_test_sources(crate_root)?;
        let mut file_pairs = Vec::with_capacity(non_test_sources.len());
        for (rs, stripped_src) in non_test_sources {
            let rel = rs.strip_prefix(root).unwrap_or(&rs).display().to_string();
            file_pairs.push((rel, stripped_src));
            scanned_files += 1;
        }
        scanned_ke_crates.push(crate_name.clone());
        let inherited = inherited_aliases.get(crate_name).unwrap_or(&no_aliases);
        let (v, ex) = scan_claims_with_reviews(crate_name, layer, &file_pairs, &eligible_reviews, inherited);
        violations.extend(v);
        exemptions.extend(ex);
    }
    violations.sort();
    exemptions.sort();

    Ok(ClaimsReport {
        budgets_digest,
        registered_ke_crates,
        scanned_ke_crates,
        scanned_files,
        violations,
        exemptions,
    })
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut budgets_path: Option<PathBuf> = None;
    let mut extra_crates: Vec<(String, PathBuf)> = Vec::new();
    let mut json_out = false;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let next = |i: &mut usize, flag: &str| -> Result<String, ExitCode> {
            *i += 1;
            args.get(*i).cloned().ok_or_else(|| { eprintln!("check-claims: {flag} requires a value"); ExitCode::from(2) })
        };
        match arg {
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-claims [--root <d>] [--budgets <p>] [--crate-dir <name>=<d>] [--json]");
                return ExitCode::SUCCESS;
            }
            "--root" => match next(&mut i, "--root") { Ok(v) => root = PathBuf::from(v), Err(c) => return c },
            "--budgets" => match next(&mut i, "--budgets") { Ok(v) => budgets_path = Some(PathBuf::from(v)), Err(c) => return c },
            "--crate-dir" => match next(&mut i, "--crate-dir") {
                Ok(v) => match v.split_once('=') {
                    Some((n, p)) if !n.is_empty() && !p.is_empty() => extra_crates.push((n.to_owned(), PathBuf::from(p))),
                    _ => { eprintln!("check-claims: --crate-dir requires `<name>=<path>`"); return ExitCode::from(2); }
                },
                Err(c) => return c,
            },
            "--json" => json_out = true,
            other => { eprintln!("check-claims: unknown argument `{other}`"); return ExitCode::from(2); }
        }
        i += 1;
    }

    let budgets = budgets_path.unwrap_or_else(|| root.join("registries/budgets.toml"));
    let report = match check_workspace_claims(&root, &budgets, &extra_crates) {
        Ok(r) => r,
        Err(e) => { eprintln!("FAIL check-claims: {e}"); return ExitCode::from(1); }
    };
    if json_out {
        println!("{}", report.to_json_value().to_canonical_json());
    } else if report.passed() {
        println!(
            "PASS check-claims: ke_registered={} scanned_crates={} files={} exemptions={} violations=0",
            report.registered_ke_crates.len(), report.scanned_ke_crates.len(),
            report.scanned_files, report.exemptions.len()
        );
    } else {
        eprintln!("FAIL check-claims: files={} violations={} exemptions={}", report.scanned_files, report.violations.len(), report.exemptions.len());
        for v in &report.violations {
            eprintln!("  - [{}] {}[{}] ({}:{}:{}): {}", v.code, v.crate_name, v.layer, v.file, v.line, v.col, v.detail);
        }
    }
    if report.passed() { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

// ============================================================================
// Tests: Unit, Boundary, Exemption, F7.4 cfg(test), F7.5 Shapes, Seeded Fixtures
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toml_lite::{self, Value as TomlValue};

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask under repo root").to_path_buf()
    }

    #[test]
    fn live_cast_reviews_admit_the_six_ratebase_sites() {
        let root = repo_root();
        let report = check_workspace_claims(&root, &root.join("registries/budgets.toml"), &[]).unwrap();
        assert!(report.passed(), "{:?}", report.violations);
        let observed: BTreeSet<_> = report.exemptions.iter().filter_map(|review| {
            let site = review.cast.as_ref()?;
            assert_eq!(review.crate_name, "fpline-ratebase");
            assert_eq!(site.owner_bead, "BD-076");
            assert!(site.helpers.iter().any(|id| id == "canonical-f64-new"));
            assert_eq!(site.helpers.iter().any(|id| id == "ratebase-finite"), review.item.starts_with("crate::kahn::"));
            Some((review.item.as_str(), site.cast_index, review.line, site.col))
        }).collect();
        assert_eq!(observed, BTreeSet::from([
            ("crate::comparison::compare_workpaper", 1, 213, 61),
            ("crate::kahn::mean", 1, 605, 92),
            ("crate::kahn::growth_factor_float", 1, 631, 48),
            ("crate::kahn::growth_factor_float", 2, 631, 69),
            ("crate::kahn::rational_float", 1, 644, 33),
            ("crate::kahn::rational_float", 2, 644, 62),
        ]));
    }

    #[test]
    fn helper_export_invalidates_dependent_casts_only() {
        let repo = repo_root();
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("fpline-claims-helpers-{}-{unique}", std::process::id()));
        for (crate_name, modules) in [("fpline-core", "pub mod numeric;"),
            ("fpline-ratebase", "pub mod comparison; pub mod kahn;")]
        {
            let crate_root = root.join("crates").join(crate_name);
            fs::create_dir_all(crate_root.join("src")).unwrap();
            fs::write(crate_root.join("Cargo.toml"), format!("[package]\nname = \"{crate_name}\"\nversion = \"0.0.1\"\nedition = \"2024\"\n")).unwrap();
            fs::write(crate_root.join("src/lib.rs"), modules).unwrap();
        }
        fs::create_dir_all(root.join("registries")).unwrap();
        const KAHN: &str = "crates/fpline-ratebase/src/kahn.rs";
        const NUMERIC: &str = "crates/fpline-core/src/numeric.rs";
        for path in [CAST_EXEMPTION_REGISTRY, KAHN, NUMERIC, "crates/fpline-ratebase/src/comparison.rs"] {
            fs::copy(repo.join(path), root.join(path)).unwrap();
        }
        let check = || check_workspace_claims(&root, &repo.join("registries/budgets.toml"), &[]).unwrap();
        let assert_cast_denials = |report: &ClaimsReport, violations, exemptions| {
            assert_eq!(report.exemptions.len(), exemptions, "{:?}", report.exemptions);
            assert_eq!(report.violations.len(), violations, "{:?}", report.violations);
            assert!(report.violations.iter().all(|v| v.code == "bare_float_cast"));
        };
        let baseline = check();
        assert!(baseline.passed());
        assert_cast_denials(&baseline, 0, 6);

        let kahn = fs::read_to_string(root.join(KAHN)).unwrap();
        fs::write(root.join(KAHN), format!("{kahn}\nfn unrelated() -> u32 {{ 1 }}\n")).unwrap();
        let unrelated = check();
        assert!(unrelated.passed());
        assert_eq!(baseline.exemptions, unrelated.exemptions);

        let finite = "fn finite(value: f64) -> Result<CanonicalF64, KahnError> {";
        assert_eq!(kahn.matches(finite).count(), 1);
        fs::write(root.join(KAHN), kahn.replacen(finite, &format!("{finite}\n    println!(\"{{value}}\");"), 1)).unwrap();
        let finite_changed = check();
        assert!(!finite_changed.passed());
        assert_cast_denials(&finite_changed, 5, 1);
        assert_eq!(finite_changed.exemptions[0].item, "crate::comparison::compare_workpaper");

        fs::write(root.join(KAHN), kahn).unwrap();
        let numeric = fs::read_to_string(root.join(NUMERIC)).unwrap();
        let constructor = "pub fn new(value: f64) -> Result<Self, NumericError> {";
        assert_eq!(numeric.matches(constructor).count(), 1);
        fs::write(root.join(NUMERIC), numeric.replacen(constructor, &format!("{constructor}\n        println!(\"{{value}}\");"), 1)).unwrap();
        let constructor_changed = check();
        assert!(!constructor_changed.passed());
        assert_cast_denials(&constructor_changed, 6, 0);
    }

    #[test]
    fn cast_review_is_bound_to_one_operand_in_one_item() {
        let source = "pub fn reviewed(a: u64, b: u64) -> CanonicalF64 {\n    let value = a as f64 / b as f64;\n    CanonicalF64::new(value).unwrap()\n}";
        let file = "crates/fpline-ratebase/src/kahn.rs";
        let registry = format!(r#"
schema = 2
owner_bead = "BD-076"

[[cast]]
crate = "fpline-ratebase"
file = "{file}"
item = "crate::kahn::reviewed"
expression = "let value = a as f64 / b as f64;"
cast_index = 1
item_digest = "{}"
helpers = []
reason = "Converts one operand only for a locally validated arithmetic ratio."
"#, blake3_digest(source.as_bytes()));
        let reviews = parse_cast_exemptions(&registry).unwrap();
        let reviews = reviews.eligible(&BTreeSet::new());
        let scan = |label: &str, text: &str| {
            scan_claims_with_reviews("fpline-ratebase", Layer::K, &[(label.to_owned(), text.to_owned())], &reviews, &BTreeSet::new())
        };
        let (violations, admitted) = scan(file, source);
        assert_eq!(admitted.len(), 1, "{admitted:?}");
        assert_eq!(admitted[0].cast.as_ref().unwrap().cast_index, 1);
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(violations[0].col > admitted[0].cast.as_ref().unwrap().col);
        assert_eq!(violations[0].code, "bare_float_cast");

        for (label, changed) in [
            (file, source.replace("let value", "let sibling = a as f64; let value")),
            (file, source.replace("a as f64", "(a + 1) as f64")),
            (file, source.replace("/ b as f64;", "/ b as f64 + a as f64;")),
            (file, source.replace("fn reviewed", "fn copied")),
            (file, format!("mod nested {{ {source} }}")),
            ("crates/fpline-ratebase/src/copied.rs", source.to_owned()),
            (file, source.replace("-> CanonicalF64", "-> f64").replace("CanonicalF64::new(value).unwrap()", "value")),
            (file, source.replace("CanonicalF64::new(value)", "write_raw_export(value); CanonicalF64::new(value)")),
        ] {
            let (violations, admitted) = scan(label, &changed);
            assert!(admitted.is_empty(), "{label}: {changed}: {admitted:?}");
            assert!(violations.iter().filter(|v| v.code == "bare_float_cast").count() >= 2,
                "{label}: {changed}: {violations:?}");
        }

        let item_wide = format!("// fpline-claims-exempt(item = \"reviewed\", params = [\"cast\"], reason = \"A comment cannot review every cast in the item\")\n{source}");
        let (violations, admitted) = scan_crate_sources_for_claims(
            "fpline-ratebase", Layer::K, &[(file.to_owned(), item_wide)],
        );
        assert!(admitted.is_empty());
        assert_eq!(violations.iter().filter(|v| v.code == "bare_float_cast").count(), 2);
    }

    #[test]
    fn claim_boundary_f64() {
        let src = "pub fn line_pack(p: f64) -> f64 { p * 1.0 }".to_owned();
        let (v, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), src)]);
        // Must report BOTH the parameter `p: f64` AND the return `-> f64` (F7.5 multi-float).
        assert_eq!(v.len(), 2, "expected violations for both param and return: {v:?}");
        assert!(v.iter().all(|d| d.code == "bare_float_signature" && d.symbol == "line_pack" && d.float_ref == "f64"), "{v:?}");
    }

    #[test]
    fn claim_boundary_typed() {
        let src = "pub fn split(q: ExactQty) -> Claim<ExactQty> { Claim::from(q) }".to_owned();
        let (v, ex) = scan_crate_sources_for_claims("fpline-ratebase", Layer::K, &[("src/lib.rs".to_owned(), src)]);
        assert!(v.is_empty() && ex.is_empty(), "typed signature must pass cleanly: {v:?}");
    }

    #[test]
    fn claim_private_f64() {
        let src = r#"
fn helper(x: f64) -> f64 { x * 2.0 }
pub(crate) fn crate_local(y: f32) -> f64 { f64::from(y) }
pub struct Internal { raw: f64 }
"#;
        let (v, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), src.to_owned())]);
        assert!(v.is_empty(), "private / pub(crate) f64 items must pass: {v:?}");
    }

    #[test]
    fn claim_alias_f64() {
        let src = "pub type Psi = f64;\npub fn f(p: Psi) -> Psi { p }\n".to_owned();
        let (v, _) = scan_crate_sources_for_claims("fpline-ratebase", Layer::K, &[("src/lib.rs".to_owned(), src)]);
        assert!(v.iter().any(|d| d.code == "bare_float_type_alias" && d.symbol == "Psi"), "{v:?}");
        assert!(v.iter().any(|d| d.code == "bare_float_signature" && d.symbol == "f" && d.float_ref == "Psi"), "{v:?}");

        // Private alias chained into a public fn must also be caught!
        let chained = "type Raw = f64;\ntype Wrap = Option<Raw>;\npub fn g(x: Wrap) {}\n".to_owned();
        let (vc, _) = scan_crate_sources_for_claims("fpline-claim", Layer::K, &[("src/lib.rs".to_owned(), chained)]);
        assert!(vc.iter().any(|d| d.code == "bare_float_signature" && d.symbol == "g" && d.float_ref == "Wrap"), "{vc:?}");
    }

    #[test]
    fn claim_wrapped_f64() {
        let src = r#"
pub struct ProfileBand {
    pub bounds: (f64, f64),
}
pub fn g(v: &[f64]) -> Option<f64> {
    v.first().copied()
}
"#;
        let (v, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), src.to_owned())]);
        assert_eq!(v.iter().filter(|d| d.code == "bare_float_field" && d.symbol == "bounds").count(), 2, "{v:?}");
        assert_eq!(v.iter().filter(|d| d.code == "bare_float_signature" && d.symbol == "g").count(), 2, "{v:?}");
    }

    #[test]
    fn claim_exempt_ratio() {
        let src = r#"
// fpline-claims-exempt(item = "compression_ratio", params = ["return"], reason = "dimensionless ratio: outlet pressure over inlet pressure")
pub fn compression_ratio(p_out: ExactQty, p_in: ExactQty) -> f64 {
    p_out.ratio(&p_in)
}
"#;
        let (v, ex) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), src.to_owned())]);
        assert!(v.is_empty(), "exempt dimensionless ratio must pass: {v:?}");
        assert_eq!(ex.len(), 1);
        assert_eq!(ex[0].item, "compression_ratio");
        assert_eq!(ex[0].params, vec!["return".to_owned()]);
        assert!(ex[0].reason.contains("dimensionless ratio"));

        // Block comment exemption also accepted when valid.
        let blk = r#"
/* fpline-claims-exempt(item = "friction_factor", params = ["reynolds", "return"], reason = "dimensionless Darcy friction factor over Reynolds number") */
pub fn friction_factor(reynolds: f64) -> f64 { reynolds }
"#;
        let (vb, exb) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), blk.to_owned())]);
        assert!(vb.is_empty(), "valid block-comment exemption must pass: {vb:?}");
        assert_eq!(exb.len(), 1);

        // Exemption naming a different item must NOT exempt `other_fn`.
        let mismatch = r#"
// fpline-claims-exempt(item = "wrong_name", params = ["x", "return"], reason = "dimensionless ratio: mismatched item name")
pub fn other_fn(x: f64) -> f64 { x }
"#;
        let (vm, exm) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), mismatch.to_owned())]);
        assert_eq!(vm.len(), 2, "mismatched exemption item must report both x and return: {vm:?}");
        assert!(exm.is_empty());
    }

    #[test]
    fn f7_4_shared_cfg_test_stripping_negatives() {
        // 1. Nested `#![cfg(test)]` inside `mod tests` must NOT blank the rest of the file!
        let nested_inner = r#"
mod tests {
    #![cfg(test)]
    pub fn test_only(x: f64) -> f64 { x }
}
pub fn prod_leak(psi: f64) -> ExactQty { ExactQty::from_bits(psi.to_bits()) }
"#;
        let (v1, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), nested_inner.to_owned())]);
        assert_eq!(v1.len(), 1, "nested #![cfg(test)] must keep prod_leak and skip test_only: {v1:?}");
        assert_eq!(v1[0].symbol, "prod_leak");

        // 2. `#[cfg(any(test, all()))]` is live in non-test builds and MUST NOT be stripped!
        let cfg_any = r#"
#[cfg(any(test, all()))]
pub fn live_leak(psi: f64) {}
"#;
        let (v2, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), cfg_any.to_owned())]);
        assert!(v2.iter().any(|d| d.symbol == "live_leak"), "cfg(any(test, all())) must be scanned: {v2:?}");

        // 3. Comma-separated `#[cfg(test)]` struct field must NOT eat the next live pub field!
        let comma_field = r#"
pub struct Meter {
    #[cfg(test)]
    pub debug_f64: f64,
    pub real_psi: f64,
}
"#;
        let (v3, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), comma_field.to_owned())]);
        assert_eq!(v3.len(), 1, "comma-separated #[cfg(test)] field must leave real_psi intact: {v3:?}");
        assert_eq!(v3[0].symbol, "real_psi");

        // 4. `#[cfg(not(test))]` is live and MUST be scanned.
        let cfg_not = "#[cfg(not(test))]\npub fn prod_only(p: f64) {}\n";
        let (v4, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), cfg_not.to_owned())]);
        assert!(v4.iter().any(|d| d.symbol == "prod_only"), "{v4:?}");

        // 5. `#[cfg(test)] pub fn(...)` function-pointer tuple field MUST NOT swallow the next live tuple field!
        let tuple_fn_ptr = r#"
pub struct TupleFn(
    #[cfg(test)] pub fn(u32) -> f64,
    pub f64,
);
pub struct TupleFnExtern(
    #[cfg(test)] pub unsafe extern "C" fn(u32),
    pub f64,
);
"#;
        let (v5, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), tuple_fn_ptr.to_owned())]);
        assert!(v5.iter().any(|d| d.code == "bare_float_field" && d.symbol == "TupleFn.0"), "live tuple field after #[cfg(test)] pub fn(...) must be caught: {v5:?}");
        assert!(v5.iter().any(|d| d.code == "bare_float_field" && d.symbol == "TupleFnExtern.0"), "live tuple field after #[cfg(test)] pub unsafe extern \"C\" fn(...) must be caught: {v5:?}");
        assert_eq!(v5.len(), 2, "only the two live tuple fields should fire: {v5:?}");
    }

    #[test]
    fn f7_5_every_bare_float_shape_negative() {
        // Every shape listed in REVIEW-falsepass-9 F7.5 must fail cleanly:
        let cases: &[(&str, &str, &str, &str)] = &[
            (
                "array_semi_in_return",
                "pub fn f() -> ([u8; 4], f64) { ([0; 4], 1.0) }",
                "bare_float_signature",
                "f",
            ),
            (
                "array_semi_in_type_alias",
                "pub type Row = ([u8; 4], f64);",
                "bare_float_type_alias",
                "Row",
            ),
            (
                "array_semi_in_const",
                "pub const ROW: ([u8; 4], f64) = ([0; 4], 1.0);",
                "bare_float_const",
                "ROW",
            ),
            (
                "array_semi_in_trait_const",
                "pub trait T { const K: ([u8; 4], f64); }",
                "bare_float_const",
                "K",
            ),
            (
                "generic_bound_into_f64",
                "pub fn ingest<T: Into<f64>>(x: T) {}",
                "bare_float_signature",
                "ingest",
            ),
            (
                "generic_bound_fn_f64",
                "pub fn map_flow<F: Fn(f64) -> f64>(f: F) {}",
                "bare_float_signature",
                "map_flow",
            ),
            (
                "pub_use_f64_as_psi",
                "pub use f64 as Psi;\npub fn gauge(p: Psi) {}",
                "bare_float_type_alias",
                "Psi",
            ),
            (
                "trait_impl_from_f64",
                "pub struct Pressure(ExactQty);\nimpl From<f64> for Pressure { fn from(_v: f64) -> Self { loop {} } }",
                "bare_float_trait_impl",
                "impl From for Pressure",
            ),
            (
                "trait_impl_into_f64",
                "pub struct Pressure(ExactQty);\nimpl Into<f64> for Pressure { fn into(self) -> f64 { 0.0 } }",
                "bare_float_trait_impl",
                "impl Into for Pressure",
            ),
            (
                "trait_impl_deref_target_f64",
                "pub struct Pressure(f64);\nimpl core::ops::Deref for Pressure { type Target = f64; fn deref(&self) -> &Self::Target { &self.0 } }",
                "bare_float_type_alias",
                "Target",
            ),
            (
                "trait_impl_for_f64_target",
                "pub trait HydroMetric { fn score(&self) -> u64; }\nimpl HydroMetric for f64 { fn score(&self) -> u64 { 0 } }",
                "bare_float_trait_impl",
                "impl HydroMetric for f64",
            ),
            (
                "trait_impl_for_option_f64_target",
                "pub trait HydroMetric { fn score(&self) -> u64; }\nimpl HydroMetric for Option<f64> { fn score(&self) -> u64 { 0 } }",
                "bare_float_trait_impl",
                "impl HydroMetric for Option",
            ),
            (
                "trait_associated_type_default_f64",
                "pub trait Engine { type Reading = f64; }",
                "bare_float_type_alias",
                "Reading",
            ),
            (
                "trait_associated_type_bound_f64",
                "pub trait Engine { type Reading: Into<f64>; }",
                "bare_float_type_alias",
                "Reading",
            ),
            (
                "cast_as_f64_in_pub_body",
                "pub fn compute(n: u64) -> u64 { (n as f64).to_bits() }",
                "bare_float_cast",
                "compute",
            ),
            (
                "cast_as_f32_in_private_body",
                "fn helper(n: u32) -> u32 { (n as f32).to_bits() }",
                "bare_float_cast",
                "helper",
            ),
            (
                "attributed_tuple_struct_field",
                "pub struct Pressure(#[doc = \"psi\"] pub f64);",
                "bare_float_field",
                "Pressure.0",
            ),
            (
                "pub_tuple_of_floats_field",
                "pub struct Band(pub (f64, u32));",
                "bare_float_field",
                "Band.0",
            ),
            (
                "fn_bounded_struct_generic",
                "pub struct Flow<F: Fn(u32)> { pub p: f64, f: F }",
                "bare_float_field",
                "p",
            ),
            (
                "fn_bounded_struct_where",
                "pub struct Flow<F> where F: Fn(u32) { pub p: f64, f: F }",
                "bare_float_field",
                "p",
            ),
        ];

        for (label, src, want_code, want_sym) in cases {
            let (v, _) = scan_crate_sources_for_claims(
                "fpline-hydro",
                Layer::E,
                &[("src/lib.rs".to_owned(), (*src).to_owned())],
            );
            assert!(
                v.iter().any(|d| d.code == *want_code && d.symbol == *want_sym),
                "F7.5 case `{label}` must fail with ({want_code}, {want_sym}); got {v:?}"
            );
        }

        // Also confirm `pub use f64 as Psi; pub fn gauge(p: Psi)` flags BOTH Psi and gauge!
        let (vu, _) = scan_crate_sources_for_claims(
            "fpline-ratebase",
            Layer::K,
            &[("src/lib.rs".to_owned(), "pub use f64 as Psi;\npub fn gauge(p: Psi) {}".to_owned())],
        );
        assert!(vu.iter().any(|d| d.code == "bare_float_type_alias" && d.symbol == "Psi"), "{vu:?}");
        assert!(vu.iter().any(|d| d.code == "bare_float_signature" && d.symbol == "gauge" && d.float_ref == "Psi"), "{vu:?}");
    }

    #[test]
    fn f7_5_exemption_spoofing_and_partial_param_negatives() {
        // 1. Directive inside a string literal is NOT a comment -> rejected.
        let in_string = r#"
const SPOOF: &str = "// fpline-claims-exempt(item = \"leak\", params = [\"return\"], reason = \"dimensionless ratio smuggled inside a string literal\")";
pub fn leak() -> f64 { 1.0 }
"#;
        let (v1, e1) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), in_string.to_owned())]);
        assert!(!v1.is_empty() && e1.is_empty(), "string-literal exemption must be ignored: v={v1:?} e={e1:?}");

        // 2. Directive inside `#[doc = "..."]` attribute is NOT a comment -> rejected.
        let in_attr = r#"
#[doc = "fpline-claims-exempt(item = \"leak\", params = [\"return\"], reason = \"dimensionless ratio smuggled inside doc attribute\")"]
pub fn leak() -> f64 { 1.0 }
"#;
        let (v2, e2) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), in_attr.to_owned())]);
        assert!(!v2.is_empty() && e2.is_empty(), "attribute-string exemption must be ignored: v={v2:?} e={e2:?}");

        // 3. Reason shorter than 20 chars -> rejected.
        let short_reason = r#"
// fpline-claims-exempt(item = "ratio", params = ["return"], reason = "short ratio")
pub fn ratio() -> f64 { 1.0 }
"#;
        let (v3, e3) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), short_reason.to_owned())]);
        assert!(!v3.is_empty() && e3.is_empty(), "reason < 20 chars must be ignored: v={v3:?} e={e3:?}");

        // 4. Degenerate repeated-char 20-char reason -> rejected.
        let repeated = r#"
// fpline-claims-exempt(item = "ratio", params = ["return"], reason = "aaaaaaaaaaaaaaaaaaaa")
pub fn ratio() -> f64 { 1.0 }
"#;
        let (v4, e4) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), repeated.to_owned())]);
        assert!(!v4.is_empty() && e4.is_empty(), "repeated-char reason must be ignored: v={v4:?} e={e4:?}");

        // 5. Missing `params = [...]` -> rejected.
        let no_params = r#"
// fpline-claims-exempt(item = "ratio", reason = "dimensionless ratio missing required params list")
pub fn ratio() -> f64 { 1.0 }
"#;
        let (v5, e5) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), no_params.to_owned())]);
        assert!(!v5.is_empty() && e5.is_empty(), "exemption without params must be ignored: v={v5:?} e={e5:?}");

        // 6. Partial-param exemption (`params = ["ratio"]`) MUST still fail on unexempted `pressure_psi` AND `return`!
        let partial = r#"
// fpline-claims-exempt(item = "mixed", params = ["ratio"], reason = "dimensionless ratio: outlet over inlet pressure")
pub fn mixed(ratio: f64, pressure_psi: f64) -> f64 { ratio * pressure_psi }
"#;
        let (v6, e6) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), partial.to_owned())]);
        assert_eq!(e6.len(), 1, "exempted `ratio` slot should be recorded: {e6:?}");
        assert_eq!(v6.len(), 2, "unexempted `pressure_psi` and `return` must BOTH fail: {v6:?}");
        assert!(v6.iter().any(|d| d.detail.contains("pressure_psi")), "{v6:?}");
        assert!(v6.iter().any(|d| d.detail.contains("(return)")), "{v6:?}");

        // 7. F7.5(2): `"field"` wildcard MUST NOT exempt struct or tuple fields; each field must be named explicitly!
        let wildcard_struct_field = r#"
pub struct Meter {
    // fpline-claims-exempt(item = "Meter", params = ["field"], reason = "dimensionless ratio: outlet over inlet pressure")
    pub ratio: f64,
    pub pressure_psi: f64,
}
"#;
        let (v7, e7) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), wildcard_struct_field.to_owned())]);
        assert!(e7.is_empty(), "wildcard `params = [\"field\"]` must NOT exempt named struct fields: {e7:?}");
        assert_eq!(v7.len(), 2, "both named fields must fail when wildcard `field` is used: {v7:?}");

        let explicit_struct_field = r#"
pub struct Meter {
    // fpline-claims-exempt(item = "Meter", params = ["ratio"], reason = "dimensionless ratio: outlet over inlet pressure")
    pub ratio: f64,
    pub pressure_psi: f64,
}
"#;
        let (v7b, e7b) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), explicit_struct_field.to_owned())]);
        assert_eq!(e7b.len(), 1, "explicit `params = [\"ratio\"]` exempts only `ratio`: {e7b:?}");
        assert_eq!(v7b.len(), 1, "unexempted `pressure_psi` must still fail: {v7b:?}");
        assert_eq!(v7b[0].symbol, "pressure_psi");

        let wildcard_tuple_field = r#"
// fpline-claims-exempt(item = "Band", params = ["field"], reason = "dimensionless ratio: lower and upper factor")
pub struct Band(pub f64, pub f64);
"#;
        let (v8, e8) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), wildcard_tuple_field.to_owned())]);
        assert!(e8.is_empty(), "wildcard `params = [\"field\"]` must NOT exempt tuple struct fields: {e8:?}");
        assert_eq!(v8.len(), 2, "both tuple fields must fail when wildcard `field` is used: {v8:?}");

        let explicit_tuple_field = r#"
// fpline-claims-exempt(item = "Band", params = ["0"], reason = "dimensionless ratio: lower compression factor")
pub struct Band(pub f64, pub f64);
"#;
        let (v8b, e8b) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), explicit_tuple_field.to_owned())]);
        assert_eq!(e8b.len(), 1, "explicit `params = [\"0\"]` exempts only tuple field 0: {e8b:?}");
        assert_eq!(v8b.len(), 1, "tuple field 1 must still fail: {v8b:?}");
        assert_eq!(v8b[0].symbol, "Band.1");

        // 8. F7.5(2): `"generic"` wildcard MUST NOT exempt generic bounds; each generic param must be named explicitly!
        let wildcard_generic = r#"
// fpline-claims-exempt(item = "ingest", params = ["generic"], reason = "dimensionless ratio: generic numeric factor bound")
pub fn ingest<T: Into<f64>, U: Into<f64>>(t: T, u: U) {}
"#;
        let (v9, e9) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), wildcard_generic.to_owned())]);
        assert!(e9.is_empty(), "wildcard `params = [\"generic\"]` must NOT exempt generic bounds: {e9:?}");
        assert_eq!(v9.len(), 2, "both T and U generic bounds must fail when wildcard `generic` is used: {v9:?}");

        let explicit_generic = r#"
// fpline-claims-exempt(item = "ingest", params = ["T"], reason = "dimensionless ratio: generic numeric factor bound")
pub fn ingest<T: Into<f64>, U: Into<f64>>(t: T, u: U) {}
"#;
        let (v9b, e9b) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), explicit_generic.to_owned())]);
        assert_eq!(e9b.len(), 1, "explicit `params = [\"T\"]` exempts only T: {e9b:?}");
        assert_eq!(v9b.len(), 1, "unexempted U generic bound must still fail: {v9b:?}");
        assert!(v9b[0].detail.contains("generic:U"), "{v9b:?}");
    }

    #[test]
    fn ke_layer_scoping_and_seeded_claim_fixtures() {
        let root = repo_root();
        let reg = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("budgets");
        let layer_map = crate_layer_map(&reg);
        let ke = crates_in_layers(&reg, &[Layer::K, Layer::E]);
        assert_eq!(ke.len(), 44);
        assert!(ke.contains(&"fpline-hydro".to_owned()) && ke.contains(&"fpline-ratebase".to_owned()));
        assert!(!ke.contains(&"xtask".to_owned()) && !ke.contains(&"fpline-envelope".to_owned()));

        // Non-K/E crate (e.g. S0) is skipped.
        let (vs0, _) = scan_crate_sources_for_claims("fpline-units", Layer::S0, &[("src/lib.rs".to_owned(), "pub fn raw(x: f64) -> f64 { x }".to_owned())]);
        assert!(vs0.is_empty());

        // `pub trait` method and `pub enum` variant in K/E are rejected.
        let trait_src = "pub trait Solver { fn step(&self, dt: f64) -> f64; }\npub enum Reading { Raw(f64) }\n".to_owned();
        let (vt, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), trait_src)]);
        assert_eq!(vt.iter().filter(|d| d.code == "bare_float_signature" && d.symbol == "step").count(), 2, "{vt:?}");
        assert!(vt.iter().any(|d| d.code == "bare_float_field" && d.symbol == "Reading::Raw"), "{vt:?}");

        // Verify all `check-claims` fixtures in manifest.toml.
        let manifest_text = fs::read_to_string(root.join("data/fixtures/bd-007/seeded/manifest.toml")).expect("manifest");
        let doc = toml_lite::parse(&manifest_text).expect("parse manifest");
        for item in doc.root.get("fixture").and_then(TomlValue::as_array).expect("[[fixture]]") {
            let tbl = item.as_table().expect("table");
            if tbl.get("check").and_then(TomlValue::as_str) != Some("check-claims") { continue; }
            let file = tbl.get("file").and_then(TomlValue::as_str).expect("file");
            let crate_name = tbl.get("crate").and_then(TomlValue::as_str).expect("crate");
            let expect = tbl.get("expect").and_then(TomlValue::as_str).expect("expect");
            let layer = *layer_map.get(crate_name).expect("crate in budgets.toml");
            let src = fs::read_to_string(root.join("data/fixtures/bd-007/seeded").join(file)).expect("read fixture");
            let (v, ex) = scan_crate_sources_for_claims(crate_name, layer, &[(file.to_owned(), src)]);
            if expect == "PASS" {
                assert!(v.is_empty(), "expected PASS for {file}: {v:?}");
                assert!(ex.iter().any(|e| e.item == "load_factor"), "expected load_factor exemption listed: {ex:?}");
            } else {
                let want_code = tbl.get("expected_code").and_then(TomlValue::as_str).expect("expected_code");
                let want_sym = tbl.get("expected_symbol").and_then(TomlValue::as_str).expect("expected_symbol");
                assert!(
                    v.iter().any(|d| d.code == want_code && d.symbol == want_sym),
                    "fixture {file} must fail with ({want_code}, {want_sym}): {v:?}"
                );
            }
        }
    }
}
