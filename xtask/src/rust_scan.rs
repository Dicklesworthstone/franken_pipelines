#![forbid(unsafe_code)]

//! Shared lexer-aware, depth-aware `cfg(test)` stripper, non-test Rust LOC counter, and
//! Cargo target / rustc module / `include!` / config-file walker for `xtask` (`check-scope`,
//! `check-flags`, `check-claims`). Single source of truth (REVIEW-falsepass-4 3.1,
//! REVIEW-falsepass-9 F7.4).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::check_flags::{Tok, TokKind, lex_rust};
use crate::toml_lite::{self, Value as TomlValue};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModDecl {
    pub name: String,
    paths: ModulePaths,
    inline_stack: Vec<(String, ModulePaths)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ModulePaths {
    explicit: Option<String>,
    conditional: Vec<(String, bool)>, // (path, test-only)
    unresolved: bool,
}

impl ModulePaths {
    fn candidates(&self, include_test_only: bool) -> impl Iterator<Item = &str> {
        self.explicit.iter().map(String::as_str).chain(self.conditional.iter()
            .filter(move |(_, test_only)| include_test_only || !test_only)
            .map(|(path, _)| path.as_str()))
    }
}

impl ModDecl {
    fn has_conditional_path(&self, include_test_only: bool) -> bool {
        std::iter::once(&self.paths).chain(self.inline_stack.iter().map(|(_, paths)| paths))
            .any(|paths| paths.conditional.iter().any(|(_, test_only)| include_test_only || !test_only))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludeDecl {
    pub path: String,
    pub from_manifest_dir: bool,
}

#[derive(Debug, Default)]
pub struct RustSourceScan {
    pub loc: u64,
    pub whole_file_cfg_test: bool,
    pub non_test_mods: Vec<ModDecl>,
    pub test_mods: Vec<ModDecl>,
    pub non_test_includes: Vec<IncludeDecl>,
    pub test_includes: Vec<IncludeDecl>,
    pub non_test_source: Option<String>,
    unresolved_production_module: Option<String>,
    unresolved_cfg: Option<(usize, usize)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DeclKind {
    Unknown,
    DeclSemiOnly,
    DeclBraceOrSemi,
    NonDecl,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SkipState {
    None,
    WholeFile,
    InInnerCfgBlock {
        target_brace_depth: usize,
        blank_closing_brace: bool,
    },
    AwaitingItem {
        rb: usize,
        rp: usize,
        rk: usize,
        ra: usize,
        kind: DeclKind,
        saw_const_modifier: bool,
    },
    InItemBraces {
        target_brace_depth: usize,
    },
    AfterBraceTrailer,
}

/// Counts Rust LOC excluding blanks, comments, test items and cfgs known to
/// be inactive in production. Returns `(non_test_loc, out_of_line_test_mod_names)`.
#[cfg(test)]
pub fn count_non_test_rust_loc_str(src: &str) -> (u64, Vec<String>) {
    let scan = analyze_rust_source_impl(src, false);
    let mut names: Vec<String> = scan.test_mods.into_iter().map(|m| m.name).collect();
    names.sort();
    names.dedup();
    (scan.loc, names)
}

/// Strips test items and cfgs known to be inactive in production, replacing
/// skipped bytes with ASCII spaces and preserving every `\n` (F7.4).
pub fn strip_cfg_test_preserving_lines(src: &str) -> String {
    analyze_rust_source_impl(src, true)
        .non_test_source
        .unwrap_or_default()
}

fn blank_range(buf: &mut Option<Vec<u8>>, start: usize, end: usize) {
    if let Some(out) = buf.as_mut() {
        let hi = end.min(out.len());
        for b in &mut out[start.min(hi)..hi] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    }
}

pub fn analyze_rust_source_impl(src: &str, capture_stripped: bool) -> RustSourceScan {
    analyze_rust_source(src, capture_stripped, None)
}

fn analyze_rust_source(src: &str, capture_stripped: bool, cfg: Option<UnitCfg<'_>>) -> RustSourceScan {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut scan = RustSourceScan::default();
    let mut stripped = capture_stripped.then(|| bytes.to_vec());
    let (mut i, mut line_code) = (0usize, false);
    let mut brace_depth = 0usize;
    let mut skip = SkipState::None;

    // Inline `mod` nesting stack: `(brace_depth_inside_mod, name, module_paths)`.
    let mut inline_mods: Vec<(usize, String, ModulePaths)> = Vec::new();
    // Block entry snapshots for rolling back `mod name {` when an inner `#![cfg(test)]`
    // appears directly inside the module before any non-attribute token:
    // `(brace_depth_inside_block, loc_before_header, byte_start_of_header, is_fresh_mod_header)`.
    let mut block_snapshots: Vec<(usize, u64, usize, bool)> = Vec::new();

    // Pending `mod` declaration state (used in both non-test and skipped contexts).
    let mut pending_paths = ModulePaths::default();
    let mut saw_mod = false;
    let mut mod_ident = String::new();
    let mut mod_header_loc_before = 0u64;
    let mut mod_header_byte_start = 0usize;
    let mut vis_byte_start: Option<usize> = None;
    let mut outer_attr_start = None;
    let mut unresolved_outer_cfg = None;

    let current_inline_stack = |stack: &[(usize, String, ModulePaths)]| -> Vec<(String, ModulePaths)> {
        stack.iter().map(|(_, n, p)| (n.clone(), p.clone())).collect()
    };

    while i < len {
        let b = bytes[i];
        if b == b'\n' {
            if line_code {
                scan.loc += 1;
            }
            line_code = false;
            i += 1;
            continue;
        }
        let whitespace_width = if b.is_ascii() {
            is_rust_whitespace(char::from(b)).then_some(1)
        } else {
            src.get(i..)
                .and_then(|rest| rest.chars().next())
                .filter(|&ch| is_rust_whitespace(ch))
                .map(char::len_utf8)
        };
        if let Some(width) = whitespace_width {
            i += width;
            continue;
        }

        // Line comment `//`
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            let start = i;
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            if skip != SkipState::None {
                blank_range(&mut stripped, start, i);
            }
            continue;
        }
        // Nested block comment `/* ... */`
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let start = i;
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'\n' {
                    if line_code {
                        scan.loc += 1;
                    }
                    line_code = false;
                    i += 1;
                } else if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if skip != SkipState::None {
                blank_range(&mut stripped, start, i);
            }
            continue;
        }

        // Optional `;` or `,` immediately after `}` of a `#[cfg(test)]` braced item.
        if skip == SkipState::AfterBraceTrailer {
            if matches!(b, b';' | b',') {
                blank_range(&mut stripped, i, i + 1);
                i += 1;
                skip = SkipState::None;
                continue;
            }
            skip = SkipState::None;
        }

        // Raw strings `r#"..."#`, `br#"..."#`, `cr#"..."#`
        if let Some(end) = try_skip_raw_string(bytes, i) {
            outer_attr_start = None;
            if skip == SkipState::None {
                mark_block_not_fresh(&mut block_snapshots, brace_depth);
                vis_byte_start = None;
                count_literal_lines(&bytes[i..end], &mut line_code, &mut scan.loc);
            } else {
                blank_range(&mut stripped, i, end);
            }
            i = end;
            continue;
        }
        // Quoted strings `"..."`, `b"..."`, `c"..."`
        if b == b'"' || (matches!(b, b'b' | b'c') && bytes.get(i + 1) == Some(&b'"')) {
            outer_attr_start = None;
            let start = i;
            i = skip_quoted_string(bytes, i);
            if skip == SkipState::None {
                mark_block_not_fresh(&mut block_snapshots, brace_depth);
                vis_byte_start = None;
                count_literal_lines(&bytes[start..i], &mut line_code, &mut scan.loc);
            } else {
                blank_range(&mut stripped, start, i);
            }
            continue;
        }
        // Single-scalar / escaped char literal (never mistakes `<'a, 'b>` lifetimes)
        if let Some(end) = try_skip_char_literal(bytes, i) {
            outer_attr_start = None;
            if skip == SkipState::None {
                mark_block_not_fresh(&mut block_snapshots, brace_depth);
                vis_byte_start = None;
                line_code = true;
            } else {
                blank_range(&mut stripped, i, end);
            }
            i = end;
            continue;
        }

        // Rust attribute openers may contain whitespace and non-doc comments.
        if b == b'#' && let Some(opener) = attribute_opener(src, i) {
            let open = opener.bracket;
            let end = scan_balanced_brackets(bytes, open);
            let attr = &src[open + 1..end.saturating_sub(1)];
            let activity = attr_activity(attr, cfg);
            if cfg.is_some() && skip == SkipState::None && activity == CfgTruth::Unknown {
                let unresolved = if opener.bang.is_some() { &mut scan.unresolved_cfg } else { &mut unresolved_outer_cfg };
                unresolved.get_or_insert((i, end));
            }

            if opener.bang.is_some() {
                outer_attr_start = None;
                if activity == CfgTruth::False {
                    if brace_depth == 0 {
                        scan.whole_file_cfg_test = true;
                        scan.loc = 0;
                        line_code = false;
                        blank_range(&mut stripped, 0, len);
                        skip = SkipState::WholeFile;
                        saw_mod = false;
                        mod_ident.clear();
                        pending_paths = ModulePaths::default();
                        vis_byte_start = None;
                    } else if skip == SkipState::None {
                        let mut blank_closing = false;
                        if let Some(&(bd, saved_loc, hdr_byte, fresh_mod)) = block_snapshots.last()
                            && bd == brace_depth
                            && fresh_mod
                        {
                            scan.loc = saved_loc;
                            blank_range(&mut stripped, hdr_byte, end);
                            blank_closing = true;
                        } else {
                            blank_range(&mut stripped, i, end);
                        }
                        line_code = false;
                        skip = SkipState::InInnerCfgBlock {
                            target_brace_depth: brace_depth - 1,
                            blank_closing_brace: blank_closing,
                        };
                        saw_mod = false;
                        mod_ident.clear();
                        pending_paths = ModulePaths::default();
                        vis_byte_start = None;
                    } else {
                        blank_range(&mut stripped, i, end);
                    }
                    i = end;
                    continue;
                }
                if skip == SkipState::None {
                    count_attribute_lines(bytes, i, opener, end, &mut line_code, &mut scan.loc);
                } else {
                    blank_range(&mut stripped, i, end);
                }
                i = end;
                continue;
            }

            // Outer attribute `#[...]`
            if skip == SkipState::None {
                outer_attr_start.get_or_insert(i);
            }
            match extract_path_attr(attr) {
                Ok(Some(path)) => pending_paths.explicit = Some(path),
                Ok(None) => collect_cfg_attr_paths(attr, &mut pending_paths, cfg),
                Err(()) => pending_paths.unresolved = true,
            }
            if activity == CfgTruth::False {
                blank_range(&mut stripped, outer_attr_start.take().unwrap_or(i), end);
                if skip == SkipState::None {
                    skip = SkipState::AwaitingItem {
                        rb: 0,
                        rp: 0,
                        rk: 0,
                        ra: 0,
                        kind: DeclKind::Unknown,
                        saw_const_modifier: false,
                    };
                    saw_mod = false;
                    mod_ident.clear();
                    vis_byte_start = None;
                }
                i = end;
                continue;
            }
            if skip == SkipState::None {
                mark_block_not_fresh(&mut block_snapshots, brace_depth);
                vis_byte_start = None;
                count_attribute_lines(bytes, i, opener, end, &mut line_code, &mut scan.loc);
            } else {
                blank_range(&mut stripped, i, end);
            }
            i = end;
            continue;
        }

        outer_attr_start = None;
        if let Some(unresolved) = unresolved_outer_cfg.take()
            && skip == SkipState::None
        {
            scan.unresolved_cfg.get_or_insert(unresolved);
        }
        let tok_start = i;
        match skip {
            SkipState::AwaitingItem {
                mut rb,
                mut rp,
                mut rk,
                mut ra,
                mut kind,
                mut saw_const_modifier,
            } => {
                if matches!((b, bytes.get(i + 1).copied()), (b'-', Some(b'>')) | (b'<', Some(b'=')) | (b'>', Some(b'='))) {
                    i += 2;
                    blank_range(&mut stripped, tok_start, i);
                    continue;
                }
                if b == b'=' && bytes.get(i + 1) == Some(&b'>') {
                    ra = 0;
                    skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    i += 2;
                    blank_range(&mut stripped, tok_start, i);
                    continue;
                }

                if b == b'(' {
                    rp += 1;
                    skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    i += 1;
                } else if b == b')' {
                    if rp > 0 {
                        rp -= 1;
                        if rp == 0 { ra = 0; }
                        skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                        i += 1;
                    } else if rb == 0 && rk == 0 {
                        // Enclosing `)` terminates a trailing `#[cfg(test)]` param/tuple elem;
                        // leave `)` unconsumed and unblanked for `SkipState::None`.
                        skip = SkipState::None;
                        saw_mod = false;
                        mod_ident.clear();
                        pending_paths = ModulePaths::default();
                        continue;
                    } else {
                        i += 1;
                    }
                } else if b == b'[' {
                    rk += 1;
                    skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    i += 1;
                } else if b == b']' {
                    if rk > 0 {
                        rk -= 1;
                        skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                        i += 1;
                    } else if rb == 0 && rp == 0 {
                        skip = SkipState::None;
                        saw_mod = false;
                        mod_ident.clear();
                        pending_paths = ModulePaths::default();
                        continue;
                    } else {
                        i += 1;
                    }
                } else if b == b'<' && rb == 0 && rp == 0 && rk == 0 {
                    let prev_ok = i > 0 && matches!(bytes[i - 1], b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'_' | b':');
                    let next_not_shift = bytes.get(i + 1) != Some(&b'<');
                    if prev_ok && next_not_shift {
                        ra += 1;
                        skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    }
                    i += 1;
                } else if b == b'>' && rb == 0 && rp == 0 && rk == 0 && ra > 0 {
                    ra -= 1;
                    skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    i += 1;
                } else if b == b',' && rb == 0 && rp == 0 && rk == 0 && ra == 0 && matches!(kind, DeclKind::NonDecl | DeclKind::Unknown) {
                    skip = SkipState::None;
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    i += 1;
                } else if b == b';' && rb == 0 && rp == 0 && rk == 0 {
                    if saw_mod && !mod_ident.is_empty() {
                        scan.test_mods.push(ModDecl {
                            name: mod_ident.clone(),
                            paths: std::mem::take(&mut pending_paths),
                            inline_stack: current_inline_stack(&inline_mods),
                        });
                    }
                    skip = SkipState::None;
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    i += 1;
                } else if b == b'{' {
                    brace_depth += 1;
                    if rb == 0 && rp == 0 && rk == 0 {
                        if kind == DeclKind::DeclSemiOnly {
                            rb = 1;
                            skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                        } else {
                            if saw_mod && !mod_ident.is_empty() {
                                inline_mods.push((brace_depth, mod_ident.clone(), std::mem::take(&mut pending_paths)));
                            }
                            skip = SkipState::InItemBraces {
                                target_brace_depth: brace_depth - 1,
                            };
                            saw_mod = false;
                            mod_ident.clear();
                            pending_paths = ModulePaths::default();
                        }
                    } else {
                        rb += 1;
                        skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    }
                    i += 1;
                } else if b == b'}' {
                    if rb > 0 {
                        brace_depth = brace_depth.saturating_sub(1);
                        pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                        rb -= 1;
                        skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                        i += 1;
                    } else if rp == 0 && rk == 0 {
                        skip = SkipState::None;
                        saw_mod = false;
                        mod_ident.clear();
                        pending_paths = ModulePaths::default();
                        continue;
                    } else {
                        brace_depth = brace_depth.saturating_sub(1);
                        pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                        i += 1;
                    }
                } else if is_ident_start(bytes, i) {
                    let (w, next_i) = read_ident(src, bytes, i);
                    if w == "include" && next_i < len && bytes[next_i] == b'!'
                        && let Some((inc, after_inc)) = parse_include_macro(src, bytes, next_i + 1)
                    {
                        scan.test_includes.push(inc);
                        i = after_inc;
                        blank_range(&mut stripped, tok_start, i);
                        continue;
                    }
                    if rb == 0 && rp == 0 && rk == 0 {
                        if kind == DeclKind::Unknown {
                            if matches!(w, "pub" | "unsafe" | "async" | "default" | "extern") {
                                // Visibility / qualifier modifier before declaration or field.
                            } else if w == "const" {
                                saw_const_modifier = true;
                            } else if w == "fn" {
                                // `fn(...)` is a function-pointer type (e.g. `#[cfg(test)] pub fn(u32),`
                                // inside a tuple struct), NOT a function declaration `fn name(...) { ... }`.
                                let mut peek_i = next_i;
                                while peek_i < len && matches!(bytes[peek_i], b' ' | b'\t' | b'\r' | b'\n') {
                                    peek_i += 1;
                                }
                                if bytes.get(peek_i) == Some(&b'(') {
                                    kind = DeclKind::NonDecl;
                                } else {
                                    kind = DeclKind::DeclBraceOrSemi;
                                }
                            } else if matches!(w, "struct" | "enum" | "union" | "trait" | "impl" | "mod" | "macro_rules") {
                                kind = DeclKind::DeclBraceOrSemi;
                                if w == "mod" {
                                    saw_mod = true;
                                    mod_ident.clear();
                                }
                            } else if matches!(w, "use" | "type" | "static") || saw_const_modifier {
                                kind = DeclKind::DeclSemiOnly;
                            } else {
                                kind = DeclKind::NonDecl;
                            }
                            skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                        } else if saw_mod && mod_ident.is_empty() {
                            mod_ident = w.to_string();
                        }
                    }
                    i = next_i;
                } else {
                    i += 1;
                }
                blank_range(&mut stripped, tok_start, i);
            }
            SkipState::InItemBraces { target_brace_depth } => {
                if b == b'{' {
                    brace_depth += 1;
                    if saw_mod && !mod_ident.is_empty() {
                        inline_mods.push((brace_depth, mod_ident.clone(), std::mem::take(&mut pending_paths)));
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    i += 1;
                } else if b == b'}' {
                    brace_depth = brace_depth.saturating_sub(1);
                    pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    if brace_depth == target_brace_depth {
                        skip = SkipState::AfterBraceTrailer;
                    }
                    i += 1;
                } else if b == b';' {
                    if saw_mod && !mod_ident.is_empty() {
                        scan.test_mods.push(ModDecl {
                            name: mod_ident.clone(),
                            paths: std::mem::take(&mut pending_paths),
                            inline_stack: current_inline_stack(&inline_mods),
                        });
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    i += 1;
                } else if is_ident_start(bytes, i) {
                    let (w, next_i) = read_ident(src, bytes, i);
                    if w == "include" && next_i < len && bytes[next_i] == b'!'
                        && let Some((inc, after_inc)) = parse_include_macro(src, bytes, next_i + 1)
                    {
                        scan.test_includes.push(inc);
                        i = after_inc;
                        blank_range(&mut stripped, tok_start, i);
                        continue;
                    }
                    if w == "mod" {
                        saw_mod = true;
                        mod_ident.clear();
                    } else if saw_mod && mod_ident.is_empty() {
                        mod_ident = w.to_string();
                    } else if saw_mod {
                        saw_mod = false;
                        mod_ident.clear();
                    }
                    i = next_i;
                } else {
                    i += 1;
                }
                blank_range(&mut stripped, tok_start, i);
            }
            SkipState::InInnerCfgBlock {
                target_brace_depth,
                blank_closing_brace,
            } => {
                let mut should_blank = true;
                if b == b'{' {
                    brace_depth += 1;
                    if saw_mod && !mod_ident.is_empty() {
                        inline_mods.push((brace_depth, mod_ident.clone(), std::mem::take(&mut pending_paths)));
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    i += 1;
                } else if b == b'}' {
                    brace_depth = brace_depth.saturating_sub(1);
                    pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    if brace_depth == target_brace_depth {
                        skip = SkipState::None;
                        should_blank = blank_closing_brace;
                    }
                    i += 1;
                } else if b == b';' {
                    if saw_mod && !mod_ident.is_empty() {
                        scan.test_mods.push(ModDecl {
                            name: mod_ident.clone(),
                            paths: std::mem::take(&mut pending_paths),
                            inline_stack: current_inline_stack(&inline_mods),
                        });
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    i += 1;
                } else if is_ident_start(bytes, i) {
                    let (w, next_i) = read_ident(src, bytes, i);
                    if w == "include" && next_i < len && bytes[next_i] == b'!'
                        && let Some((inc, after_inc)) = parse_include_macro(src, bytes, next_i + 1)
                    {
                        scan.test_includes.push(inc);
                        i = after_inc;
                        blank_range(&mut stripped, tok_start, i);
                        continue;
                    }
                    if w == "mod" {
                        saw_mod = true;
                        mod_ident.clear();
                    } else if saw_mod && mod_ident.is_empty() {
                        mod_ident = w.to_string();
                    } else if saw_mod {
                        saw_mod = false;
                        mod_ident.clear();
                    }
                    i = next_i;
                } else {
                    i += 1;
                }
                if should_blank {
                    blank_range(&mut stripped, tok_start, i);
                }
            }
            SkipState::WholeFile => {
                if b == b'{' {
                    brace_depth += 1;
                    if saw_mod && !mod_ident.is_empty() {
                        inline_mods.push((brace_depth, mod_ident.clone(), std::mem::take(&mut pending_paths)));
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    i += 1;
                } else if b == b'}' {
                    brace_depth = brace_depth.saturating_sub(1);
                    pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    i += 1;
                } else if b == b';' {
                    if saw_mod && !mod_ident.is_empty() {
                        scan.test_mods.push(ModDecl {
                            name: mod_ident.clone(),
                            paths: std::mem::take(&mut pending_paths),
                            inline_stack: current_inline_stack(&inline_mods),
                        });
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    i += 1;
                } else if is_ident_start(bytes, i) {
                    let (w, next_i) = read_ident(src, bytes, i);
                    if w == "include" && next_i < len && bytes[next_i] == b'!'
                        && let Some((inc, after_inc)) = parse_include_macro(src, bytes, next_i + 1)
                    {
                        scan.test_includes.push(inc);
                        i = after_inc;
                        continue;
                    }
                    if w == "mod" {
                        saw_mod = true;
                        mod_ident.clear();
                    } else if saw_mod && mod_ident.is_empty() {
                        mod_ident = w.to_string();
                    } else if saw_mod {
                        saw_mod = false;
                        mod_ident.clear();
                    }
                    i = next_i;
                } else {
                    i += 1;
                }
            }
            SkipState::AfterBraceTrailer => unreachable!("handled above"),
            SkipState::None => {
                mark_block_not_fresh(&mut block_snapshots, brace_depth);
                line_code = true;
                if b == b'{' {
                    brace_depth += 1;
                    let is_mod_open = saw_mod && !mod_ident.is_empty();
                    if is_mod_open {
                        if pending_paths.unresolved {
                            scan.unresolved_production_module.get_or_insert_with(|| mod_ident.clone());
                        }
                        inline_mods.push((brace_depth, mod_ident.clone(), std::mem::take(&mut pending_paths)));
                        block_snapshots.push((brace_depth, mod_header_loc_before, mod_header_byte_start, true));
                    } else {
                        block_snapshots.push((brace_depth, scan.loc, i, false));
                        pending_paths = ModulePaths::default();
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    vis_byte_start = None;
                    i += 1;
                } else if b == b'}' {
                    brace_depth = brace_depth.saturating_sub(1);
                    pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                    saw_mod = false;
                    mod_ident.clear();
                    pending_paths = ModulePaths::default();
                    vis_byte_start = None;
                    i += 1;
                } else if b == b';' {
                    if saw_mod && !mod_ident.is_empty() {
                        if pending_paths.unresolved {
                            scan.unresolved_production_module.get_or_insert_with(|| mod_ident.clone());
                        }
                        scan.non_test_mods.push(ModDecl {
                            name: mod_ident.clone(),
                            paths: std::mem::take(&mut pending_paths),
                            inline_stack: current_inline_stack(&inline_mods),
                        });
                    } else {
                        pending_paths = ModulePaths::default();
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    vis_byte_start = None;
                    i += 1;
                } else if is_ident_start(bytes, i) {
                    let (w, next_i) = read_ident(src, bytes, i);
                    if w == "include" && next_i < len && bytes[next_i] == b'!'
                        && let Some((inc, after_inc)) = parse_include_macro(src, bytes, next_i + 1)
                    {
                        scan.non_test_includes.push(inc);
                        count_literal_lines(&bytes[i..after_inc], &mut line_code, &mut scan.loc);
                        vis_byte_start = None;
                        i = after_inc;
                        continue;
                    }
                    if w == "mod" {
                        saw_mod = true;
                        mod_ident.clear();
                        mod_header_loc_before = scan.loc;
                        mod_header_byte_start = vis_byte_start.unwrap_or(i);
                    } else if saw_mod && mod_ident.is_empty() {
                        mod_ident = w.to_string();
                    } else if matches!(w, "pub" | "unsafe") {
                        if vis_byte_start.is_none() {
                            vis_byte_start = Some(i);
                        }
                    } else if matches!(w, "crate" | "super" | "self" | "in") {
                        // Part of `pub(crate)` / `pub(in ...)` visibility modifier.
                    } else {
                        saw_mod = false;
                        mod_ident.clear();
                        pending_paths = ModulePaths::default();
                        vis_byte_start = None;
                    }
                    i = next_i;
                } else {
                    if !matches!(b, b'(' | b')' | b':') {
                        vis_byte_start = None;
                    }
                    i += 1;
                }
            }
        }
    }
    if line_code {
        scan.loc += 1;
    }
    if let Some(buf) = stripped {
        scan.non_test_source = Some(String::from_utf8_lossy(&buf).into_owned());
    }
    scan
}

fn mark_block_not_fresh(snapshots: &mut [(usize, u64, usize, bool)], brace_depth: usize) {
    if let Some(last) = snapshots.last_mut()
        && last.0 == brace_depth
    {
        last.3 = false;
    }
}

fn pop_closed_scopes(
    inline_mods: &mut Vec<(usize, String, ModulePaths)>,
    block_snapshots: &mut Vec<(usize, u64, usize, bool)>,
    brace_depth: usize,
) {
    while inline_mods.last().is_some_and(|(d, _, _)| *d > brace_depth) {
        inline_mods.pop();
    }
    while block_snapshots.last().is_some_and(|(d, _, _, _)| *d > brace_depth) {
        block_snapshots.pop();
    }
}

fn is_ident_start(bytes: &[u8], i: usize) -> bool {
    let b = bytes[i];
    b.is_ascii_alphabetic() || b == b'_'
}

fn read_ident<'a>(src: &'a str, bytes: &[u8], start: usize) -> (&'a str, usize) {
    let mut i = start;
    if bytes[i] == b'r'
        && bytes.get(i + 1) == Some(&b'#')
        && bytes.get(i + 2).is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
    {
        i += 2;
        let id_start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        return (&src[id_start..i], i);
    }
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        i += 1;
    }
    (&src[start..i], i)
}

fn skip_quoted_string(bytes: &[u8], pos: usize) -> usize {
    let mut i = pos + if bytes[pos] == b'"' { 1 } else { 2 };
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i = (i + 2).min(bytes.len());
        } else if bytes[i] == b'"' {
            return i + 1;
        } else {
            i += 1;
        }
    }
    bytes.len()
}

fn count_literal_lines(slice: &[u8], line_code: &mut bool, loc: &mut u64) {
    for &b in slice {
        if b == b'\n' {
            if *line_code {
                *loc += 1;
            }
            *line_code = false;
        } else if !matches!(b, b'\r' | b' ' | b'\t') {
            *line_code = true;
        }
    }
}

fn try_skip_raw_string(bytes: &[u8], pos: usize) -> Option<usize> {
    let mut j = pos + usize::from(matches!(*bytes.get(pos)?, b'b' | b'c'));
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

fn skip_rust_comment(bytes: &[u8], mut i: usize) -> Option<usize> {
    match bytes.get(i..i + 2)? {
        b"//" => {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' { i += 1; }
        }
        b"/*" => {
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') { depth += 1; i += 2; }
                else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') { depth -= 1; i += 2; }
                else { i += 1; }
            }
        }
        _ => return None,
    }
    Some(i)
}

struct AttributeOpener {
    bracket: usize,
    bang: Option<usize>,
}

fn attribute_opener(src: &str, hash: usize) -> Option<AttributeOpener> {
    let after_hash = skip_attribute_trivia(src, hash + 1);
    let bang = (src.as_bytes().get(after_hash) == Some(&b'!')).then_some(after_hash);
    let bracket = if bang.is_some() {
        skip_attribute_trivia(src, after_hash + 1)
    } else {
        after_hash
    };
    (src.as_bytes().get(bracket) == Some(&b'[')).then_some(AttributeOpener { bracket, bang })
}

fn count_attribute_lines(
    bytes: &[u8],
    hash: usize,
    opener: AttributeOpener,
    end: usize,
    line_code: &mut bool,
    loc: &mut u64,
) {
    // Between opener tokens, only the line with the preceding token is code.
    let mut previous = hash;
    for token in opener.bang.into_iter().chain([opener.bracket]) {
        if bytes[previous + 1..token].contains(&b'\n') {
            *loc += 1;
        }
        previous = token;
    }
    *line_code = true;
    count_literal_lines(&bytes[opener.bracket..end], line_code, loc);
}

fn is_rust_whitespace(ch: char) -> bool {
    matches!(
        ch, '\u{0009}'..='\u{000d}' | ' ' | '\u{0085}' | '\u{200e}' | '\u{200f}'
            | '\u{2028}' | '\u{2029}'
    )
}

fn skip_attribute_trivia(src: &str, mut pos: usize) -> usize {
    loop {
        let rest = &src[pos..];
        let token = rest.trim_start_matches(is_rust_whitespace);
        pos += rest.len() - token.len();
        // Doc comments are attributes themselves. Four slashes, three or more
        // asterisks, and the empty /**/ are ordinary comments.
        let doc_comment = token.starts_with("//!") || token.starts_with("/*!")
            || (token.starts_with("///") && !token.starts_with("////"))
            || (token.starts_with("/**") && !token.starts_with("/***") && !token.starts_with("/**/"));
        if doc_comment {
            return pos;
        }
        let Some(end) = skip_rust_comment(src.as_bytes(), pos) else { return pos };
        pos = end;
    }
}

fn scan_balanced_brackets(bytes: &[u8], open: usize) -> usize {
    let (mut i, mut depth) = (open + 1, 1usize);
    while i < bytes.len() && depth > 0 {
        if let Some(end) = skip_rust_comment(bytes, i) { i = end; continue; }
        if let Some(end) = try_skip_raw_string(bytes, i) { i = end; continue; }
        if bytes[i] == b'"' || (matches!(bytes[i], b'b' | b'c') && bytes.get(i + 1) == Some(&b'"')) {
            i = skip_quoted_string(bytes, i);
            continue;
        }
        if let Some(end) = try_skip_char_literal(bytes, i) { i = end; continue; }
        match bytes[i] {
            b'[' => { depth += 1; i += 1; }
            b']' => { depth -= 1; i += 1; }
            _ => i += 1,
        }
    }
    i
}

fn trim_attr_start(mut text: &str) -> &str {
    loop {
        text = text.trim_start();
        let Some(end) = skip_rust_comment(text.as_bytes(), 0) else { return text };
        text = &text[end..];
    }
}

fn extract_path_attr(raw: &str) -> Result<Option<String>, ()> {
    let Some(rest) = trim_attr_start(raw).strip_prefix("path") else { return Ok(None) };
    if rest.starts_with(|c: char| c.is_alphanumeric() || c == '_') { return Ok(None); }
    let rest = trim_attr_start(rest);
    if rest.starts_with("::") { return Ok(None); }
    let value = trim_attr_start(rest.strip_prefix('=').ok_or(())?);
    let bytes = value.as_bytes();
    let end = if bytes.first() == Some(&b'"') {
        skip_quoted_string(bytes, 0)
    } else {
        try_skip_raw_string(bytes, 0).ok_or(())?
    };
    if !trim_attr_start(&value[end..]).is_empty() { return Err(()); }
    parse_rust_string_literal(&value[..end]).filter(|path| !path.contains('\0')).map(Some).ok_or(())
}

fn collect_cfg_attr_paths(raw: &str, paths: &mut ModulePaths, cfg: Option<UnitCfg<'_>>) {
    let mut pending = vec![(raw, CfgTruth::True)];
    while let Some((attr, mut condition)) = pending.pop() {
        let Some(args) = trim_attr_start(attr).strip_prefix("cfg_attr")
            .and_then(|rest| trim_attr_start(rest).strip_prefix('('))
        else { continue };
        let bytes = args.as_bytes();
        let (mut i, mut start, mut depth) = (0, 0, 0usize);
        let mut predicate = true;
        while i < bytes.len() {
            if depth == 0 && matches!(bytes[i], b',' | b')') {
                let arg = &args[start..i];
                if predicate {
                    let lexed = lex_rust(arg);
                    let mut tokens = lexed.as_slice();
                    let truth = production_cfg(&mut tokens, cfg, 0).filter(|_| tokens.is_empty()).unwrap_or(CfgTruth::Unknown);
                    condition = condition.and(truth);
                } else {
                    match extract_path_attr(arg) {
                        Ok(Some(path)) if cfg.is_some() && condition == CfgTruth::True => paths.explicit = Some(path),
                        Ok(Some(_)) if cfg.is_some() && condition == CfgTruth::Unknown => paths.unresolved = true,
                        Ok(Some(path)) => paths.conditional.push((path, condition == CfgTruth::False)),
                        Ok(None) if trim_attr_start(arg).starts_with("cfg_attr") => pending.push((arg, condition)),
                        Ok(None) => {}
                        Err(()) => paths.unresolved = true,
                    }
                }
                if bytes[i] == b')' { break; }
                predicate = false;
                start = i + 1;
            } else if let Some(end) = skip_rust_comment(bytes, i).or_else(|| try_skip_raw_string(bytes, i))
                .or_else(|| try_skip_char_literal(bytes, i))
            {
                i = end;
                continue;
            } else if bytes[i] == b'"' {
                i = skip_quoted_string(bytes, i);
                continue;
            } else {
                match bytes[i] {
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
            i += 1;
        }
    }
}

pub(crate) fn parse_rust_string_literal(s: &str) -> Option<String> {
    let t = s.trim();
    let normalized;
    let t = if t.contains("\r\n") {
        normalized = t.replace("\r\n", "\n");
        &normalized
    } else { t };
    if let Some(inner) = t.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars().peekable();
        while let Some(c) = chars.next() {
            out.push(match c {
                '"' | '\r' => return None,
                '\\' => match chars.next()? {
                    escaped @ ('\\' | '"' | '\'') => escaped,
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    '0' => '\0',
                    'x' => {
                        let high = chars.next()?.to_digit(8)?;
                        let low = chars.next()?.to_digit(16)?;
                        char::from_u32(high * 16 + low)?
                    }
                    'u' => decode_unicode_escape(&mut chars)?,
                    '\n' => {
                        while chars.next_if(|c| matches!(*c, ' ' | '\t' | '\n' | '\r')).is_some() {}
                        continue;
                    }
                    _ => return None,
                },
                other => other,
            });
        }
        return Some(out);
    }
    let rest = t.strip_prefix('r')?;
    let hashes = rest.bytes().take_while(|&b| b == b'#').count();
    let body = &rest[hashes..];
    let inner = body.strip_prefix('"')?;
    let end_marker = format!("\"{}", "#".repeat(hashes));
    inner.strip_suffix(&end_marker)
        .filter(|body| !body.contains('\r') && !body.contains(&end_marker))
        .map(ToOwned::to_owned)
}

fn decode_unicode_escape(chars: &mut impl Iterator<Item = char>) -> Option<char> {
    if chars.next()? != '{' { return None; }
    let mut value = chars.next()?.to_digit(16)?;
    let mut digits = 1;
    loop {
        match chars.next()? {
            '}' => return char::from_u32(value),
            '_' => {}
            digit if digits < 6 => {
                value = value * 16 + digit.to_digit(16)?;
                digits += 1;
            }
            _ => return None,
        }
    }
}

fn parse_include_macro(src: &str, bytes: &[u8], after_bang: usize) -> Option<(IncludeDecl, usize)> {
    let (inner, end) = include_argument_group(src, bytes, after_bang)?;
    if let Some(path) = parse_include_literal(inner) {
        return Some((IncludeDecl { path, from_manifest_dir: false }, end));
    }

    let (concat, rest) = named_include_group(inner, "concat")?;
    if !include_argument_end(rest) { return None; }
    let (env, rest) = named_include_group(concat, "env")?;
    if parse_include_literal(env)?.as_str() != "CARGO_MANIFEST_DIR" { return None; }
    let rest = &rest[skip_attribute_trivia(rest, 0)..];
    let path = parse_include_literal(rest.strip_prefix(',')?)?;
    // With no separator, concat! would append to the crate directory's name.
    if !path.starts_with('/') { return None; }
    Some((IncludeDecl { path, from_manifest_dir: true }, end))
}

fn named_include_group<'a>(src: &'a str, name: &str) -> Option<(&'a str, &'a str)> {
    let start = skip_attribute_trivia(src, 0);
    let rest = src[start..].strip_prefix("r#").unwrap_or(&src[start..]).strip_prefix(name)?;
    let bang = skip_attribute_trivia(src, src.len() - rest.len());
    if src.as_bytes().get(bang) != Some(&b'!') { return None; }
    let (inner, end) = include_argument_group(src, src.as_bytes(), bang + 1)?;
    Some((inner, &src[end..]))
}

fn include_argument_group<'a>(src: &'a str, bytes: &[u8], after_bang: usize) -> Option<(&'a str, usize)> {
    let mut i = skip_attribute_trivia(src, after_bang);
    let (open, close) = match bytes.get(i).copied()? {
        b'(' => (b'(', b')'),
        b'[' => (b'[', b']'),
        b'{' => (b'{', b'}'),
        _ => return None,
    };
    let start_inner = i + 1;
    let mut depth = 1usize;
    i += 1;
    while i < bytes.len() && depth > 0 {
        if let Some(end) = skip_include_literal_or_comment(bytes, i) {
            i = end;
            continue;
        }
        if bytes[i] == open { depth += 1; } else if bytes[i] == close { depth -= 1; }
        i += 1;
    }
    if depth != 0 { return None; }
    Some((&src[start_inner..i - 1], i))
}

fn skip_include_literal_or_comment(bytes: &[u8], i: usize) -> Option<usize> {
    if bytes[i] == b'"' || (matches!(bytes[i], b'b' | b'c') && bytes.get(i + 1) == Some(&b'"')) {
        return Some(skip_quoted_string(bytes, i));
    }
    skip_rust_comment(bytes, i)
        .or_else(|| try_skip_raw_string(bytes, i))
        .or_else(|| try_skip_char_literal(bytes, i))
}

fn parse_include_literal(src: &str) -> Option<String> {
    let src = &src[skip_attribute_trivia(src, 0)..];
    let bytes = src.as_bytes();
    let end = if bytes.first() == Some(&b'"') {
        skip_quoted_string(bytes, 0)
    } else {
        try_skip_raw_string(bytes, 0)?
    };
    if !include_argument_end(&src[end..]) { return None; }
    parse_rust_string_literal(&src[..end]).filter(|path| !path.contains('\0'))
}

fn include_argument_end(src: &str) -> bool {
    let rest = &src[skip_attribute_trivia(src, 0)..];
    let rest = rest.strip_prefix(',').unwrap_or(rest);
    skip_attribute_trivia(rest, 0) == rest.len()
}

fn attr_activity(raw: &str, cfg: Option<UnitCfg<'_>>) -> CfgTruth {
    let raw = trim_attr_start(raw).trim_end();
    if raw == "test" || raw.rsplit_once("::").is_some_and(|(_, suffix)| suffix.trim() == "test") {
        return CfgTruth::False;
    }
    if raw.starts_with("cfg") { cfg_attr_activity(&lex_rust(raw), cfg, 0) } else { CfgTruth::True }
}

pub(crate) fn cfg_attr_inactive(tokens: &[Tok], depth: usize) -> bool {
    cfg_attr_activity(tokens, None, depth) == CfgTruth::False
}

fn cfg_attr_activity(tokens: &[Tok], cfg: Option<UnitCfg<'_>>, depth: usize) -> CfgTruth {
    use CfgTruth::{False, True, Unknown};
    use TokKind::{Ident, Punct};

    if matches!(tokens,
        [Tok { kind: Ident(name), .. }]
        | [.., Tok { kind: Punct(':'), .. }, Tok { kind: Punct(':'), .. }, Tok { kind: Ident(name), .. }]
            if name == "test")
    {
        return False;
    }
    let [Tok { kind: Ident(name), .. }, rest @ ..] = tokens else { return True };
    if !matches!(name.as_str(), "cfg" | "cfg_attr") {
        return True;
    }
    let [Tok { kind: Punct('('), .. }, args @ .., Tok { kind: Punct(')'), .. }] = rest else { return Unknown };
    let mut args = args;
    let truth = production_cfg(&mut args, cfg, 0).unwrap_or(Unknown);
    if name == "cfg" {
        return if matches!(args, [] | [Tok { kind: Punct(','), .. }]) { truth } else { Unknown };
    }
    if truth != True || depth >= 64 {
        return if truth == False { True } else { Unknown };
    }
    let [Tok { kind: Punct(','), .. }, attrs @ ..] = args else { return Unknown };
    let (mut start, mut nesting) = (0, 0usize);
    let mut activity = True;
    for (index, token) in attrs.iter().enumerate() {
        match token.kind {
            Punct('(' | '[' | '{') => nesting += 1,
            Punct(')' | ']' | '}') => nesting = nesting.saturating_sub(1),
            Punct(',') if nesting == 0 => {
                activity = activity.and(cfg_attr_activity(&attrs[start..index], cfg, depth + 1));
                start = index + 1;
            }
            _ => {}
        }
    }
    activity.and(cfg_attr_activity(&attrs[start..], cfg, depth + 1))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CfgTruth {
    True,
    False,
    Unknown,
}

impl CfgTruth {
    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::False, _) | (_, Self::False) => Self::False,
            (Self::True, Self::True) => Self::True,
            _ => Self::Unknown,
        }
    }
}

pub(crate) struct TargetCfg(BTreeMap<String, BTreeSet<Option<String>>>);

impl TargetCfg {
    pub(crate) fn parse(source: &str) -> Result<Self, String> {
        use TokKind::{Ident, Punct, Str};

        let mut cfg = BTreeMap::<String, BTreeSet<_>>::new();
        for line in source.lines() {
            let (name, value) = match lex_rust(line).as_slice() {
                [Tok { kind: Ident(name), .. }] => (name.clone(), None),
                [Tok { kind: Ident(name), .. }, Tok { kind: Punct('='), .. }, Tok { kind: Str(value), .. }] =>
                    (name.clone(), Some(value.clone())),
                _ => return Err(format!("invalid Cargo target cfg row: {line:?}")),
            };
            cfg.entry(name).or_default().insert(value);
        }
        if !["target_arch", "target_os", "target_pointer_width"].iter()
            .all(|key| cfg.get(*key).is_some_and(|values| values.iter().any(Option::is_some)))
        {
            return Err("incomplete Cargo target cfg output".into());
        }
        Ok(Self(cfg))
    }

    fn activity(&self, name: &str, value: Option<&str>) -> CfgTruth {
        use CfgTruth::{False, True, Unknown};
        if self.0.get(name).is_some_and(|values| values.iter().any(|v| v.as_deref() == value)) {
            True
        } else if matches!(name,
            "unix" | "windows" | "target_abi" | "target_arch" | "target_endian" | "target_env"
            | "target_family" | "target_feature" | "target_has_atomic" | "target_has_atomic_equal_alignment"
            | "target_has_atomic_load_store" | "target_has_atomic_primitive_alignment" | "target_os"
            | "target_pointer_width" | "target_vendor")
        {
            False
        } else {
            Unknown
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct UnitCfg<'a> {
    pub(crate) features: &'a [String],
    pub(crate) target: &'a TargetCfg,
}

// Generic scans retain unresolved predicates. Production units supply both cfg inputs.
fn production_cfg(tokens: &mut &[Tok], cfg: Option<UnitCfg<'_>>, depth: usize) -> Option<CfgTruth> {
    use CfgTruth::{False, True, Unknown};
    use TokKind::{Ident, Punct, Str};

    if depth == 64 {
        return None;
    }
    let [Tok { kind: Ident(name), .. }, rest @ ..] = *tokens else { return None };
    *tokens = rest;
    match rest {
        [Tok { kind: Punct('='), .. }, Tok { kind: Str(value), .. }, rest @ ..] => {
            *tokens = rest;
            return Some(match cfg {
                Some(cfg) if name == "feature" => if cfg.features.contains(value) { True } else { False },
                Some(cfg) => cfg.target.activity(name, Some(value)),
                None => Unknown,
            });
        }
        [Tok { kind: Punct('('), .. }, rest @ ..] => *tokens = rest,
        _ => return Some(match name.as_str() {
            "test" | "false" => False,
            "true" => True,
            _ => cfg.map_or(Unknown, |cfg| cfg.target.activity(name, None)),
        }),
    }

    let (mut value, decisive) = match name.as_str() {
        "all" => (True, False),
        "any" => (False, True),
        "not" => (Unknown, Unknown),
        _ => return None,
    };
    let mut count = 0;
    loop {
        if let [Tok { kind: Punct(')'), .. }, rest @ ..] = *tokens {
            *tokens = rest;
            return if name == "not" {
                (count == 1).then_some(match value {
                    True => False,
                    False => True,
                    Unknown => Unknown,
                })
            } else {
                Some(value)
            };
        }
        let next = production_cfg(tokens, cfg, depth + 1)?;
        count += 1;
        if name == "not" || next == decisive {
            value = next;
        } else if value != decisive && next == Unknown {
            value = Unknown;
        }
        match *tokens {
            [Tok { kind: Punct(','), .. }, rest @ ..] => *tokens = rest,
            [Tok { kind: Punct(')'), .. }, ..] => {}
            _ => return None,
        }
    }
}

pub(crate) fn resolve_contained_path(root: &Path, path: &Path) -> Result<PathBuf, String> {
    // The containment check assumes the checked-in tree stays fixed for the duration of the scan.
    let root = root.canonicalize().map_err(|e| format!("failed to resolve root {}: {e}", root.display()))?;
    let resolved = path.canonicalize().map_err(|e| format!("failed to resolve {}: {e}", path.display()))?;
    if !resolved.starts_with(&root) {
        return Err(format!("{} resolves outside {}", path.display(), root.display()));
    }
    Ok(resolved)
}

pub fn clean_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else {
                    out.push(comp);
                }
            }
            other => out.push(other),
        }
    }
    out
}

pub fn discover_cargo_bin_names(
    crate_dir: &Path,
    doc: &toml_lite::Document,
) -> Result<Vec<String>, String> {
    let root = &doc.root;
    let mut pkg_name = String::new();
    let mut autobins = true;
    if let Some(pkg) = root.get("package").and_then(TomlValue::as_table) {
        if let Some(name) = pkg.get("name").and_then(TomlValue::as_str) {
            pkg_name = name.to_string();
        }
        if let Some(ab) = pkg.get("autobins").and_then(TomlValue::as_bool) {
            autobins = ab;
        }
    }

    let mut names = Vec::new();
    let mut seen_names = BTreeSet::new();
    let mut claimed_paths = BTreeSet::new();

    if let Some(bins) = root.get("bin").and_then(TomlValue::as_array) {
        for item in bins {
            let Some(bt) = item.as_table() else { continue };
            if let Some(bname) = bt.get("name").and_then(TomlValue::as_str) {
                if seen_names.insert(bname.to_string()) {
                    names.push(bname.to_string());
                }
                if let Some(bp) = bt.get("path").and_then(TomlValue::as_str) {
                    claimed_paths.insert(clean_path(&crate_dir.join(bp)));
                } else {
                    let c1 = clean_path(&crate_dir.join("src/bin").join(format!("{bname}.rs")));
                    let c2 = clean_path(&crate_dir.join("src/bin").join(bname).join("main.rs"));
                    let c3 = clean_path(&crate_dir.join("src/main.rs"));
                    if c1.is_file() {
                        claimed_paths.insert(c1);
                    } else if c2.is_file() {
                        claimed_paths.insert(c2);
                    } else if bname == pkg_name && c3.is_file() {
                        claimed_paths.insert(c3);
                    }
                }
            } else if let Some(bp) = bt.get("path").and_then(TomlValue::as_str) {
                claimed_paths.insert(clean_path(&crate_dir.join(bp)));
            }
        }
    }

    if autobins {
        let def_main = clean_path(&crate_dir.join("src/main.rs"));
        if def_main.is_file()
            && !claimed_paths.contains(&def_main)
            && !pkg_name.is_empty()
            && seen_names.insert(pkg_name.clone())
        {
            names.push(pkg_name);
        }
        let bin_dir = crate_dir.join("src/bin");
        if bin_dir.is_dir() {
            resolve_contained_path(crate_dir, &bin_dir)?;
            for p in read_sorted_dir_paths(&bin_dir)? {
                resolve_contained_path(crate_dir, &p)?;
                if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("rs") {
                    let cp = clean_path(&p);
                    if !claimed_paths.contains(&cp)
                        && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                        && seen_names.insert(stem.to_string())
                    {
                        names.push(stem.to_string());
                    }
                } else if p.is_dir() && p.join("main.rs").is_file() {
                    let cp = clean_path(&p.join("main.rs"));
                    if !claimed_paths.contains(&cp)
                        && let Some(stem) = p.file_name().and_then(|s| s.to_str())
                        && seen_names.insert(stem.to_string())
                    {
                        names.push(stem.to_string());
                    }
                }
            }
        }
    }

    Ok(names)
}

fn discover_cargo_target_roots(crate_dir: &Path, include_tests: bool) -> Result<BTreeSet<PathBuf>, String> {
    let mut roots = BTreeSet::new();
    let cargo_toml = crate_dir.join("Cargo.toml");
    let mut custom_lib = false;
    let mut autobins = true;
    let mut build_disabled = false;
    let mut custom_build = false;
    let mut pkg_name = String::new();

    if cargo_toml.is_file() {
        let checked_manifest = resolve_contained_path(crate_dir, &cargo_toml)?;
        let text = fs::read_to_string(checked_manifest)
            .map_err(|e| format!("failed to read {}: {e}", cargo_toml.display()))?;
        let doc = toml_lite::parse(&text)
            .map_err(|e| format!("failed to parse {}: {e}", cargo_toml.display()))?;
        let root = &doc.root;

        if let Some(pkg) = root.get("package").and_then(TomlValue::as_table) {
            if let Some(name) = pkg.get("name").and_then(TomlValue::as_str) { pkg_name = name.to_string(); }
            if let Some(ab) = pkg.get("autobins").and_then(TomlValue::as_bool) { autobins = ab; }
            if let Some(bval) = pkg.get("build") {
                if let Some(false) = bval.as_bool() { build_disabled = true; }
                else if let Some(bp) = bval.as_str() {
                    custom_build = true;
                    roots.insert(clean_path(&crate_dir.join(bp)));
                }
            }
        }
        if let Some(lib_tbl) = root.get("lib").and_then(TomlValue::as_table)
            && let Some(lp) = lib_tbl.get("path").and_then(TomlValue::as_str)
        {
            custom_lib = true;
            roots.insert(clean_path(&crate_dir.join(lp)));
        }
        if let Some(bins) = root.get("bin").and_then(TomlValue::as_array) {
            for item in bins {
                let Some(bt) = item.as_table() else { continue };
                if let Some(bp) = bt.get("path").and_then(TomlValue::as_str) {
                    roots.insert(clean_path(&crate_dir.join(bp)));
                } else if let Some(bname) = bt.get("name").and_then(TomlValue::as_str) {
                    let c1 = clean_path(&crate_dir.join("src/bin").join(format!("{bname}.rs")));
                    let c2 = clean_path(&crate_dir.join("src/bin").join(bname).join("main.rs"));
                    let c3 = clean_path(&crate_dir.join("src/main.rs"));
                    if c1.is_file() { roots.insert(c1); }
                    else if c2.is_file() { roots.insert(c2); }
                    else if bname == pkg_name && c3.is_file() { roots.insert(c3); }
                }
            }
        }
        if include_tests && let Some(tests) = root.get("test").and_then(TomlValue::as_array) {
            for test in tests.iter().filter_map(TomlValue::as_table) {
                if let Some(path) = test.get("path").and_then(TomlValue::as_str) {
                    roots.insert(clean_path(&crate_dir.join(path)));
                } else if let Some(name) = test.get("name").and_then(TomlValue::as_str) {
                    let tests_dir = crate_dir.join("tests");
                    let file = tests_dir.join(format!("{name}.rs"));
                    let directory = tests_dir.join(name).join("main.rs");
                    if file.is_file() { roots.insert(clean_path(&file)); }
                    else if directory.is_file() { roots.insert(clean_path(&directory)); }
                }
            }
        }
    }

    if !custom_lib {
        let def_lib = clean_path(&crate_dir.join("src/lib.rs"));
        if def_lib.is_file() { roots.insert(def_lib); }
    }
    if autobins {
        let def_main = clean_path(&crate_dir.join("src/main.rs"));
        if def_main.is_file() { roots.insert(def_main); }
        let bin_dir = crate_dir.join("src/bin");
        if bin_dir.is_dir() {
            resolve_contained_path(crate_dir, &bin_dir)?;
            for p in read_sorted_dir_paths(&bin_dir)? {
                resolve_contained_path(crate_dir, &p)?;
                if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("rs") {
                    roots.insert(clean_path(&p));
                } else if p.is_dir() && p.join("main.rs").is_file() {
                    roots.insert(clean_path(&p.join("main.rs")));
                }
            }
        }
    }
    if !build_disabled && !custom_build {
        let def_build = clean_path(&crate_dir.join("build.rs"));
        if def_build.is_file() { roots.insert(def_build); }
    }
    Ok(roots)
}

fn resolve_mod_decl(owner_file: &Path, is_root: bool, decl: &ModDecl, include_test_only: bool) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let parent = owner_file.parent().unwrap_or_else(|| Path::new("."));
    let fname = owner_file.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let is_root_or_mod_rs = is_root || matches!(fname, "lib.rs" | "main.rs" | "mod.rs");
    let dir = if is_root_or_mod_rs {
        parent.to_path_buf()
    } else {
        parent.join(owner_file.file_stem().and_then(|s| s.to_str()).unwrap_or(""))
    };
    let mut dirs = BTreeSet::from([dir]);
    for (idx, (inline_name, paths)) in decl.inline_stack.iter().enumerate() {
        let mut next_dirs = BTreeSet::new();
        for dir in dirs {
            if paths.explicit.is_none() {
                next_dirs.insert(clean_path(&dir.join(inline_name)));
            }
            let base = if idx == 0 { parent } else { dir.as_path() };
            next_dirs.extend(paths.candidates(include_test_only).map(|path| clean_path(&base.join(path))));
        }
        dirs = next_dirs;
    }
    let (mut files, mut subdirs) = (Vec::new(), Vec::new());
    for dir in dirs {
        if decl.paths.explicit.is_none() {
            files.push(clean_path(&dir.join(format!("{}.rs", decl.name))));
            let sub = clean_path(&dir.join(&decl.name));
            files.push(sub.join("mod.rs"));
            subdirs.push(sub);
        }
        let primary_base = if decl.inline_stack.is_empty() { parent } else { dir.as_path() };
        for path in decl.paths.candidates(include_test_only) {
            let primary = clean_path(&primary_base.join(path));
            let alternative = clean_path(&dir.join(path));
            if alternative != primary {
                files.push(primary);
            }
            files.push(alternative);
        }
    }
    (files, subdirs)
}

fn resolve_include_decl(owner_file: &Path, crate_dir: &Path, inc: &IncludeDecl) -> PathBuf {
    if inc.from_manifest_dir {
        clean_path(&crate_dir.join(inc.path.trim_start_matches('/')))
    } else {
        clean_path(&owner_file.parent().unwrap_or(crate_dir).join(&inc.path))
    }
}

/// Examines data includes in all source tokens, including attributes and test code.
pub(crate) fn data_include_targets(src: &str, owner_file: &Path, crate_dir: &Path) -> Vec<Result<PathBuf, String>> {
    if !src.contains("include_str") && !src.contains("include_bytes") {
        return Vec::new();
    }
    let bytes = src.as_bytes();
    let mut includes = Vec::new();
    let mut i = 0;
    while i < src.len() {
        if let Some(end) = skip_include_literal_or_comment(bytes, i) {
            i = end;
            continue;
        }
        let start = i;
        let token = &src[i..];
        let identifier = token.strip_prefix("r#").unwrap_or(token);
        // Outside literals, non-ASCII Rust tokens are identifiers or whitespace.
        let boundary = |ch: char| {
            !(ch.is_ascii_alphanumeric() || ch == '_' || !ch.is_ascii() && !is_rust_whitespace(ch))
        };
        let name = &identifier[..identifier.find(boundary).unwrap_or(identifier.len())];
        if name.is_empty() {
            i += token.chars().next().expect("nonempty source").len_utf8();
            continue;
        }
        i = src.len() - identifier.len() + name.len();
        if !matches!(name, "include_str" | "include_bytes") { continue; }
        let bang = skip_attribute_trivia(src, i);
        if bytes.get(bang) != Some(&b'!') || bytes.get(bang + 1) == Some(&b'=') { continue; }
        includes.push(match parse_include_macro(src, bytes, bang + 1) {
            Some((include, _)) => Ok(resolve_include_decl(owner_file, crate_dir, &include)),
            None => {
                let line = bytes[..start].iter().filter(|&&b| b == b'\n').count() + 1;
                Err(format!("{}:{line}: `{name}!` path cannot be resolved statically", owner_file.display()))
            }
        });
    }
    includes
}

pub(crate) const PARSER_REACHABILITY_UNKNOWN: &str = "parser_reachability_unknown";

fn read_rust_source_for_scan(
    root: &Path, path: &Path, capture_stripped: bool, cfg: Option<UnitCfg<'_>>,
) -> Result<RustSourceScan, String> {
    let checked = resolve_contained_path(root, path)?;
    let text = fs::read_to_string(checked)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let scan = analyze_rust_source(&text, capture_stripped, cfg);
    if let Some((start, end)) = scan.unresolved_cfg {
        let line = text.as_bytes()[..start].iter().filter(|&&b| b == b'\n').count() + 1;
        return Err(format!("{PARSER_REACHABILITY_UNKNOWN}: {}:{line}: {}", path.display(), &text[start..end]));
    }
    if let Some(module) = &scan.unresolved_production_module {
        let cause = if cfg.is_some() { "invalid or unproven conditional Rust path" } else { "invalid Rust path literal" };
        return Err(format!("{}: unresolved production module path for {module:?}: {cause}", path.display()));
    }
    Ok(scan)
}

fn walk_crate_non_test(
    crate_dir: &Path, capture_stripped: bool, unit: Option<(&Path, UnitCfg<'_>)>,
) -> Result<Vec<(PathBuf, RustSourceScan)>, String> {
    if crate_dir.is_file() {
        let p = clean_path(crate_dir);
        let parent = crate_dir.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        let scan = read_rust_source_for_scan(parent, &p, capture_stripped, None)?;
        return Ok(if scan.whole_file_cfg_test { Vec::new() } else { vec![(p, scan)] });
    }
    let target_roots = match unit {
        Some((source, _)) => BTreeSet::from([clean_path(source)]),
        None => discover_cargo_target_roots(crate_dir, false)?,
    };
    let mut visited: BTreeSet<PathBuf> = BTreeSet::new();
    let mut scans: BTreeMap<PathBuf, RustSourceScan> = BTreeMap::new();
    let mut excl_files: BTreeSet<PathBuf> = BTreeSet::new();
    let mut excl_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    let mut queue: VecDeque<PathBuf> = target_roots.iter().cloned().collect();

    let drain_queue = |queue: &mut VecDeque<PathBuf>,
                       visited: &mut BTreeSet<PathBuf>,
                       scans: &mut BTreeMap<PathBuf, RustSourceScan>,
                       excl_files: &mut BTreeSet<PathBuf>,
                       excl_dirs: &mut BTreeSet<PathBuf>|
     -> Result<(), String> {
        while let Some(p) = queue.pop_front() {
            let p = clean_path(&p);
            if !visited.insert(p.clone()) { continue; }
            let is_root = target_roots.contains(&p);
            let scan = read_rust_source_for_scan(crate_dir, &p, capture_stripped, unit.map(|(_, cfg)| cfg))?;

            for tm in &scan.test_mods {
                let (cands, dirs) = resolve_mod_decl(&p, is_root, tm, true);
                for cf in cands { excl_files.insert(cf); }
                for cd in dirs { excl_dirs.insert(cd); }
            }
            for ti in &scan.test_includes {
                excl_files.insert(resolve_include_decl(&p, crate_dir, ti));
            }
            if !scan.whole_file_cfg_test {
                for nm in &scan.non_test_mods {
                    let (cands, dirs) = resolve_mod_decl(&p, is_root, nm, false);
                    if nm.has_conditional_path(true) {
                        // Otherwise the fallback src scan would put test-only alternatives back.
                        let (all_cands, all_dirs) = resolve_mod_decl(&p, is_root, nm, true);
                        excl_files.extend(all_cands.into_iter().filter(|file| !cands.contains(file)));
                        excl_dirs.extend(all_dirs.into_iter().filter(|dir| !dirs.contains(dir)));
                    }
                    for cf in cands {
                        if cf.is_file() && !visited.contains(&cf) {
                            queue.push_back(cf);
                            if !nm.has_conditional_path(false) { break; }
                        }
                    }
                }
                for ni in &scan.non_test_includes {
                    let resolved = resolve_include_decl(&p, crate_dir, ni);
                    if resolved.is_file() && !visited.contains(&resolved) {
                        queue.push_back(resolved);
                    }
                }
            }
            scans.insert(p, scan);
        }
        Ok(())
    };

    drain_queue(&mut queue, &mut visited, &mut scans, &mut excl_files, &mut excl_dirs)?;
    // The first drain follows real Cargo targets and their non-test imports.
    // A later fallback exclusion cannot make those files test-only.
    let production_files = visited.clone();

    let src_dir = crate_dir.join("src");
    let fallback_dir = if unit.is_some() {
        None
    } else if src_dir.is_dir() {
        Some(src_dir)
    } else if !crate_dir.join("Cargo.toml").is_file() && crate_dir.is_dir() {
        Some(crate_dir.to_path_buf())
    } else {
        None
    };
    if let Some(scan_dir) = fallback_dir {
        let mut src_files = Vec::new();
        resolve_contained_path(crate_dir, &scan_dir)?;
        collect_rs_files_sorted(&scan_dir, &mut src_files)?;
        for sf in src_files {
            let clean = clean_path(&sf);
            if !visited.contains(&clean)
                && !excl_files.contains(&clean)
                && !excl_dirs.iter().any(|d| clean.starts_with(d))
            {
                queue.push_back(clean);
            }
        }
        drain_queue(&mut queue, &mut visited, &mut scans, &mut excl_files, &mut excl_dirs)?;
    }

    let mut out = Vec::new();
    for (p, scan) in scans {
        if scan.whole_file_cfg_test { continue; }
        if !production_files.contains(&p)
            && (excl_files.contains(&p) || excl_dirs.iter().any(|d| p.starts_with(d)))
        {
            continue;
        }
        out.push((p, scan));
    }
    Ok(out)
}

/// Counts non-test Rust LOC across a crate's real Cargo targets, reachable modules/includes,
/// and remaining non-excluded `src/**/*.rs` files (BD-003).
pub fn count_crate_non_test_loc(crate_dir: &Path) -> Result<(u64, Vec<PathBuf>), String> {
    let entries = walk_crate_non_test(crate_dir, false, None)?;
    let mut total = 0u64;
    let mut files = Vec::with_capacity(entries.len());
    for (p, scan) in entries {
        total += scan.loc;
        files.push(p);
    }
    Ok((total, files))
}

/// Collects non-test Rust sources for a crate, with test-only code blanked to spaces while
/// preserving line numbers (BD-007 `check-claims`, F7.4).
pub fn collect_crate_non_test_sources(crate_dir: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    collect_rust_sources(crate_dir, None)
}

/// Only the modules and includes reachable from the Cargo unit's actual source root.
pub(crate) fn collect_rust_sources(
    crate_dir: &Path, unit: Option<(&Path, UnitCfg<'_>)>,
) -> Result<Vec<(PathBuf, String)>, String> {
    let entries = walk_crate_non_test(crate_dir, true, unit)?;
    Ok(entries
        .into_iter()
        .map(|(p, scan)| (p, scan.non_test_source.unwrap_or_default()))
        .collect())
}

/// Collects ALL `.rs` files reachable from a crate (Cargo targets, `#[path]`, `include!`,
/// plus all `.rs` files under `crate_dir`, skipping `target/` and `.git/`) for F7.1/F7.2.
/// A crate may share Rust modules with other crates within `repo_root`.
pub fn collect_crate_all_rs_files(crate_dir: &Path, repo_root: &Path) -> Result<Vec<PathBuf>, String> {
    resolve_contained_path(repo_root, crate_dir)?;
    if crate_dir.is_file() {
        return Ok(if crate_dir.extension().and_then(|e| e.to_str()) == Some("rs") {
            let path = clean_path(crate_dir);
            read_rust_source_for_scan(repo_root, &path, false, None)?;
            vec![path]
        } else {
            Vec::new()
        });
    }
    let target_roots = discover_cargo_target_roots(crate_dir, true)?;
    let mut visited: BTreeSet<PathBuf> = BTreeSet::new();
    let mut queue: VecDeque<PathBuf> = target_roots.iter().cloned().collect();
    let mut disk_rs = Vec::new();
    collect_rs_files_sorted(crate_dir, &mut disk_rs)?;
    for p in disk_rs {
        queue.push_back(clean_path(&p));
    }
    while let Some(p) = queue.pop_front() {
        let p = clean_path(&p);
        if !p.is_file() || !visited.insert(p.clone()) { continue; }
        let is_root = target_roots.contains(&p);
        let scan = read_rust_source_for_scan(repo_root, &p, false, None)?;
        for decl in scan.non_test_mods.iter().chain(scan.test_mods.iter()) {
            let (cands, _) = resolve_mod_decl(&p, is_root, decl, true);
            for cf in cands {
                if cf.is_file() && !visited.contains(&cf) {
                    queue.push_back(cf);
                    if !decl.has_conditional_path(true) { break; }
                }
            }
        }
        for inc in scan.non_test_includes.iter().chain(scan.test_includes.iter()) {
            let resolved = resolve_include_decl(&p, crate_dir, inc);
            if resolved.is_file() && !visited.contains(&resolved) {
                queue.push_back(resolved);
            }
        }
    }
    Ok(visited.into_iter().collect())
}

/// Collects config files (`.toml`, `.json`, `.yaml`, `.yml`, `.env`, `.ini`, `.cfg`, `.conf`)
/// under `crate_dir` (skipping `target/`, `.git/`, `Cargo.lock`) for F7.1 config-route checks.
pub fn collect_crate_config_files(crate_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    if crate_dir.is_dir() {
        collect_contained_files(crate_dir, &mut out, ignore_source_entry, |p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            name != "Cargo.lock" && (name == ".env" || name.starts_with(".env.")
                || matches!(ext.as_str(), "toml" | "json" | "yaml" | "yml" | "env" | "ini" | "cfg" | "conf"))
        })?;
    }
    out.sort();
    out.dedup();
    Ok(out)
}

fn read_sorted_dir_paths(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("failed to read {}: {e}", dir.display()))?;
    sort_directory_entries(entries.map(|entry| entry.map(|entry| entry.path())))
        .map_err(|e| format!("failed to enumerate {}: {e}", dir.display()))
}

pub(crate) fn sort_directory_entries(
    entries: impl IntoIterator<Item = std::io::Result<PathBuf>>,
) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = entries.into_iter().collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    Ok(paths)
}

pub fn collect_rs_files_sorted(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    collect_contained_files(dir, out, ignore_source_entry, |p| p.extension().and_then(|e| e.to_str()) == Some("rs"))
}

fn ignore_source_entry(path: &Path) -> bool {
    matches!(path.file_name().and_then(|name| name.to_str()), Some("target" | ".git" | "node_modules"))
}

pub(crate) fn collect_contained_files(
    root: &Path, out: &mut Vec<PathBuf>, skip: impl Fn(&Path) -> bool, include: impl Fn(&Path) -> bool,
) -> Result<(), String> {
    let first = out.len();
    let canonical_root = root.canonicalize().map_err(|e| format!("failed to resolve root {}: {e}", root.display()))?;
    let mut dirs = vec![canonical_root.clone()];
    let mut seen = BTreeSet::new();
    while let Some(dir) = dirs.pop() {
        if !seen.insert(dir.clone()) { continue; }
        for entry in read_sorted_dir_paths(&dir)? {
            if skip(&entry) { continue; }
            let relative = entry.strip_prefix(&canonical_root)
                .map_err(|e| format!("failed to identify directory entry {}: {e}", entry.display()))?;
            let p = root.join(relative);
            let resolved = resolve_contained_path(&canonical_root, &entry)?;
            let metadata = fs::metadata(&resolved).map_err(|e| format!("failed to inspect {}: {e}", p.display()))?;
            if metadata.is_dir() {
                if !skip(&resolved) { dirs.push(resolved); }
            } else if metadata.is_file() && include(&p) {
                out.push(p);
            }
        }
    }
    out[first..].sort();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn shared_walks_read_in_tree_links_and_reject_outside_links() {
        use std::os::unix::fs::symlink;
        let tmp = std::env::temp_dir().join(format!("fpline-rust-scan-contained-{}", std::process::id()));
        let root = tmp.join("crate");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("local.rs"), "pub fn local() {}\n").unwrap();
        fs::write(tmp.join("outside.rs"), "pub fn outside() {}\n").unwrap();
        symlink(root.join("local.rs"), root.join("link-in.rs")).unwrap();
        let mut paths = Vec::new();
        collect_rs_files_sorted(&root, &mut paths).unwrap();
        assert!(paths.contains(&root.join("link-in.rs")));
        symlink(tmp.join("outside.rs"), root.join("link-out.rs")).unwrap();
        assert!(collect_rs_files_sorted(&root, &mut paths).unwrap_err().contains("outside"));
    }

    #[test]
    fn directory_iteration_preserves_errors_and_sort_order() {
        let path = PathBuf::from;
        let good = sort_directory_entries([Ok(path("b")), Ok(path("a"))]).unwrap();
        assert_eq!(good, [path("a"), path("b")]);
        let error = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert_eq!(sort_directory_entries([Ok(path("a")), Err(error)]).unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied);
    }

    #[cfg(unix)]
    #[test]
    fn all_source_scan_follows_a_registered_test_through_a_skipped_directory_alias() {
        use std::os::unix::fs::symlink;
        let root = std::env::temp_dir().join(format!("fpline-rust-scan-registered-test-{}", std::process::id()));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("target")).unwrap();
        fs::write(root.join("Cargo.toml"), concat!(
            "[package]\nname = \"scan-fixture\"\nversion = \"0.1.0\"\n",
            "[[test]]\nname = \"fixture\"\npath = \"checks/fixture.rs\"\n",
        )).unwrap();
        fs::write(root.join("src/lib.rs"), "pub fn live() {}\n").unwrap();
        fs::write(root.join("target/fixture.rs"), "mod helper;\n").unwrap();
        fs::write(root.join("target/helper.rs"), "fn helper() {}\n").unwrap();
        fs::write(root.join("target/unrelated.rs"), "fn generated() {}\n").unwrap();
        symlink("target", root.join("checks")).unwrap();

        let all = collect_crate_all_rs_files(&root, &root).unwrap();
        assert_eq!(all, [root.join("checks/fixture.rs"), root.join("checks/helper.rs"), root.join("src/lib.rs")]);
        let (_, production) = count_crate_non_test_loc(&root).unwrap();
        assert_eq!(production, [root.join("src/lib.rs")]);
    }

    #[test]
    fn production_reach_overrides_a_test_only_fallback_exclusion() {
        let root = std::env::temp_dir().join(format!("fpline-rust-scan-shared-cfg-{}", std::process::id()));
        let src = root.join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"scan-fixture\"\nversion = \"0.1.0\"\n").unwrap();
        fs::write(src.join("lib.rs"), "#[cfg(test)]\nmod shared;\n#[cfg(not(test))]\nmod shared;\n#[cfg(test)]\nmod test_only;\n").unwrap();
        fs::write(src.join("shared.rs"), "pub fn used() {}\n").unwrap();
        fs::write(src.join("test_only.rs"), "pub fn test_helper() {}\n").unwrap();

        let (_, files) = count_crate_non_test_loc(&root).unwrap();
        assert!(files.contains(&src.join("shared.rs")));
        assert!(!files.contains(&src.join("test_only.rs")));
        let sources = collect_crate_non_test_sources(&root).unwrap();
        assert!(sources.iter().any(|(path, text)| {
            path == &src.join("shared.rs") && text.contains("pub fn used")
        }));
    }

    #[test]
    fn cfg_attr_production_paths_override_test_only_fallback_exclusion() {
        let root = std::env::temp_dir().join(format!("fpline-rust-scan-cfg-attr-{}", std::process::id()));
        let src = root.join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"scan-fixture\"\nversion = \"0.1.0\"\n").unwrap();
        fs::write(src.join("lib.rs"), r##"
            #[cfg(not(test))]
            #[cfg_attr(not(test), path = "shared.rs")]
            mod production;
            #[cfg(test)]
            #[path = "shared.rs"]
            mod tests_view;
            #[cfg(test)]
            mod test_only;

            #[cfg_attr(all(unix, not(test)), allow(dead_code), cfg_attr(unix, /* path */ path = "unix.rs"))]
            #[cfg_attr(windows, path = r#"windows.rs"#)]
            mod platform;
            #[cfg(test)]
            #[path = "unix.rs"]
            mod unix_test_view;
            #[cfg(test)]
            #[path = "windows.rs"]
            mod windows_test_view;

            #[cfg_attr(unix, path = "unix_inline")]
            mod inline {
                mod small;
            }
            #[cfg(test)]
            #[path = "unix_inline/small.rs"]
            mod small_test_view;
        "##).unwrap();
        for name in ["shared", "platform", "unix", "windows", "test_only"] {
            fs::write(src.join(format!("{name}.rs")), format!("pub fn {name}_code() {{}}\n")).unwrap();
        }
        for subdir in ["inline", "unix_inline"] {
            fs::create_dir_all(src.join(subdir)).unwrap();
            fs::write(src.join(subdir).join("small.rs"), "pub fn small_code() {}\n").unwrap();
        }

        let (_, files) = count_crate_non_test_loc(&root).unwrap();
        let sources = collect_crate_non_test_sources(&root).unwrap();
        for name in ["shared", "platform", "unix", "windows"] {
            let path = src.join(format!("{name}.rs"));
            assert!(files.contains(&path), "missing production alternative {name}");
            assert!(sources.iter().any(|(file, text)| file == &path && text.contains(&format!("{name}_code"))));
        }
        assert!(files.contains(&src.join("unix_inline/small.rs")));
        assert!(!files.contains(&src.join("test_only.rs")));
    }

    #[test]
    fn test_only_cfg_attr_paths_stay_out_of_production_loc() {
        let root = std::env::temp_dir().join(format!("fpline-rust-scan-test-paths-{}", std::process::id()));
        let src = root.join("src");
        let tests = root.join("tests");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&tests).unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"scan-fixture\"\nversion = \"0.1.0\"\n").unwrap();
        fs::write(src.join("lib.rs"), r#"
            #[cfg_attr(test, path = "../tests/support.rs")]
            mod leaf;
            #[cfg_attr(test, cfg_attr(all(), path = "test_view.rs"))]
            mod other;
            #[cfg_attr(all(unix /*,test,*/), path = "unix.rs")]
            mod platform;
            #[cfg_attr(all(feature = "a,test,b"), path = "feature.rs")]
            mod with_feature;
        "#).unwrap();
        for path in [
            src.join("leaf.rs"), src.join("other.rs"), src.join("test_view.rs"), tests.join("support.rs"),
            src.join("platform.rs"), src.join("unix.rs"), src.join("with_feature.rs"), src.join("feature.rs"),
        ] {
            fs::write(path, "fn leaf_code() {}\n").unwrap();
        }

        let (_, production) = count_crate_non_test_loc(&root).unwrap();
        assert_eq!(production, [
            src.join("feature.rs"), src.join("leaf.rs"), src.join("lib.rs"), src.join("other.rs"),
            src.join("platform.rs"), src.join("unix.rs"), src.join("with_feature.rs"),
        ]);
        let all_sources = collect_crate_all_rs_files(&root, &root).unwrap();
        assert!(all_sources.contains(&tests.join("support.rs")));
        assert!(all_sources.contains(&src.join("test_view.rs")));
    }

    #[test]
    fn cooked_module_paths_resolve_and_undecodable_paths_fail_the_scan() {
        let root = std::env::temp_dir().join(format!("fpline-rust-scan-cooked-path-{}", std::process::id()));
        let src = root.join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"scan-fixture\"\nversion = \"0.1.0\"\n").unwrap();
        let lib = src.join("lib.rs");
        let shared = src.join("shared.rs");
        fs::write(&shared, "pub fn production_code() {}\n").unwrap();
        fs::write(&lib, r#"
            #[cfg(not(test))]
            #[cfg_attr(not(test), path = "shar\x65d.rs")]
            mod production;
            #[cfg(test)]
            #[path = "shared.rs"]
            mod test_view;
        "#).unwrap();
        assert!(count_crate_non_test_loc(&root).unwrap().1.contains(&shared));
        assert!(collect_crate_non_test_sources(&root).unwrap().iter()
            .any(|(path, text)| path == &shared && text.contains("pub fn production_code")));

        for source in [
            r#"#[path = "shar\xz5d.rs"] mod production;"#,
            r#"#[cfg_attr(not(test), cfg_attr(unix, path = "shar\u{d800}d.rs"))] mod production {}"#,
            "#[path =] mod production;",
            "#[cfg_attr(unix, path = )] mod production;",
        ] {
            fs::write(&lib, source).unwrap();
            for error in [
                count_crate_non_test_loc(&root).unwrap_err(),
                collect_crate_all_rs_files(&root, &root).unwrap_err(),
            ] {
                assert!(error.contains("unresolved production module path for \"production\""), "{error}");
            }
        }
    }

    #[test]
    fn rust_path_literals_decode_cooked_escapes_and_preserve_raw_text() {
        for (literal, expected) in [
            (r#""\x65\u{6_6_}""#, "ef"),
            (r#""\n\r\t\\\"\'\0""#, "\n\r\t\\\"'\0"),
            ("\"a\\\n    \t\nb\"", "ab"),
            ("\"a\\\r\n\tb\"", "ab"),
            (r##"r#"\x65\u{66}"#"##, r"\x65\u{66}"),
        ] {
            assert_eq!(parse_rust_string_literal(literal).as_deref(), Some(expected), "{literal}");
        }
        for invalid in [r#""\x80""#, r#""\x6""#, r#""\u{_a}""#, r#""\u{0000065}""#, r#""\q""#] {
            assert_eq!(parse_rust_string_literal(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn autobins_false_produces_no_binary_and_default_autobins_discovers_src_bin() {
        let base = std::env::temp_dir().join(format!(
            "fpline-rust-scan-autobins-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let crate_dir = base.join("fpline-registry");
        fs::create_dir_all(crate_dir.join("src/bin")).expect("mkdir src/bin");
        fs::write(
            crate_dir.join("src/lib.rs"),
            "#[path = \"bin/registry-check.rs\"]\nmod cli;\n",
        )
        .expect("write lib.rs");
        fs::write(
            crate_dir.join("src/bin/registry-check.rs"),
            "pub fn run_cli() -> i32 { 0 }\n",
        )
        .expect("write src/bin/registry-check.rs");

        // Negative: `autobins = false` + file under `src/bin/` produces NO binary target.
        let toml_disabled = "[package]\nname = \"fpline-registry\"\nversion = \"0.0.1\"\nedition = \"2024\"\npublish = false\nautobins = false\n";
        fs::write(crate_dir.join("Cargo.toml"), toml_disabled).expect("write Cargo.toml");
        let doc_disabled = toml_lite::parse(toml_disabled).expect("parse disabled toml");
        let bins_disabled = discover_cargo_bin_names(&crate_dir, &doc_disabled).expect("discover disabled");
        assert!(
            bins_disabled.is_empty(),
            "autobins = false must produce no binary targets, got {bins_disabled:?}"
        );
        let roots_disabled = discover_cargo_target_roots(&crate_dir, false).expect("roots disabled");
        assert!(
            roots_disabled.contains(&clean_path(&crate_dir.join("src/lib.rs"))),
            "lib.rs must still be a target root"
        );
        assert!(
            !roots_disabled.contains(&clean_path(&crate_dir.join("src/bin/registry-check.rs"))),
            "autobins = false must not add src/bin/registry-check.rs as a binary target root"
        );

        // Positive: default autobins (omitted) still discovers `src/bin/registry-check.rs`.
        let toml_default = "[package]\nname = \"fpline-registry\"\nversion = \"0.0.1\"\nedition = \"2024\"\npublish = false\n";
        fs::write(crate_dir.join("Cargo.toml"), toml_default).expect("write default Cargo.toml");
        let doc_default = toml_lite::parse(toml_default).expect("parse default toml");
        let bins_default = discover_cargo_bin_names(&crate_dir, &doc_default).expect("discover default");
        assert_eq!(
            bins_default,
            vec!["registry-check".to_string()],
            "default autobins must discover src/bin/registry-check.rs"
        );
        let roots_default = discover_cargo_target_roots(&crate_dir, false).expect("roots default");
        assert!(
            roots_default.contains(&clean_path(&crate_dir.join("src/bin/registry-check.rs"))),
            "default autobins must include src/bin/registry-check.rs as a target root"
        );

        // Negative: `autobins = false` alongside an explicit `[[bin]]` MUST still discover
        // the explicit binary (guarding against early-returning `Ok(vec![])` when `!autobins`)
        // while continuing to ignore unlisted `src/bin/*.rs` files.
        fs::write(crate_dir.join("src/bin/unlisted.rs"), "fn main() {}\n")
            .expect("write src/bin/unlisted.rs");
        let toml_explicit_disabled = "[package]\nname = \"fpline-registry\"\nversion = \"0.0.1\"\nedition = \"2024\"\npublish = false\nautobins = false\n\n[[bin]]\nname = \"registry-check\"\npath = \"src/bin/registry-check.rs\"\n";
        fs::write(crate_dir.join("Cargo.toml"), toml_explicit_disabled)
            .expect("write explicit bin Cargo.toml");
        let doc_explicit = toml_lite::parse(toml_explicit_disabled).expect("parse explicit toml");
        let bins_explicit =
            discover_cargo_bin_names(&crate_dir, &doc_explicit).expect("discover explicit");
        assert_eq!(
            bins_explicit,
            vec!["registry-check".to_string()],
            "autobins = false must still discover explicit [[bin]] targets while skipping unlisted src/bin/*.rs"
        );
        let roots_explicit = discover_cargo_target_roots(&crate_dir, false).expect("roots explicit");
        assert!(
            roots_explicit.contains(&clean_path(&crate_dir.join("src/bin/registry-check.rs"))),
            "autobins = false must still include explicit [[bin]] path as a target root"
        );
        assert!(
            !roots_explicit.contains(&clean_path(&crate_dir.join("src/bin/unlisted.rs"))),
            "autobins = false must not auto-discover unlisted src/bin/unlisted.rs"
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn spaced_attribute_openers_preserve_live_token_offsets() {
        let source = "# /* ordinary */\n [cfg(any(test))]\nfn hidden() {}\nfn visible() {}\n";
        let stripped = strip_cfg_test_preserving_lines(source);
        assert_eq!(stripped.len(), source.len());
        assert!(stripped[..source.find("fn visible").unwrap()].bytes().all(|b| b == b' ' || b == b'\n'));
        assert_eq!(stripped.find("fn visible"), source.find("fn visible"));
        assert!(stripped.match_indices('\n').eq(source.match_indices('\n')));
    }

    #[test]
    fn active_attribute_opener_counts_only_token_lines() {
        for (source, expected) in [
            ("#\n/* ordinary comment */\n[allow(dead_code)]\nfn live() {}\n", 3),
            ("#\n/* nested /* comment */ */\n!\n// ordinary comment\n[allow(dead_code)]\nfn live() {}\n", 4),
        ] {
            assert_eq!(count_non_test_rust_loc_str(source).0, expected, "{source}");
            assert_eq!(strip_cfg_test_preserving_lines(source), source);
        }
    }

    #[test]
    fn rust_whitespace_preserves_the_inactive_items_attribute_bundle() {
        for whitespace in ['\u{000b}', '\u{000c}', '\u{0085}', '\u{200e}', '\u{200f}', '\u{2028}', '\u{2029}'] {
            let source = format!("#[doc = \"fpline-fuzz-entry: hidden\"]\n{whitespace}# [cfg(any(test))]\nfn hidden() {{}}\nfn live() {{}}\n");
            let stripped = strip_cfg_test_preserving_lines(&source);
            let live = source.find("fn live").unwrap();
            assert!(stripped.as_bytes()[..live].iter().all(|&b| matches!(b, b' ' | b'\n')));
            assert_eq!(stripped[live..], source[live..]);
            assert!(stripped.match_indices('\n').eq(source.match_indices('\n')));
        }
    }

    #[test]
    fn cfg_test_fn_ptr_tuple_field_does_not_swallow_next_field() {
        let src = "pub struct S(\n    #[cfg(test)] pub fn(u32) -> f64,\n    pub f64,\n);\n";
        let stripped = strip_cfg_test_preserving_lines(src);
        assert!(
            !stripped.contains("fn(u32)"),
            "test-only fn-ptr tuple field must be stripped: {stripped:?}"
        );
        assert!(
            stripped.contains("pub f64"),
            "live tuple field after #[cfg(test)] pub fn(...) must remain intact: {stripped:?}"
        );
        let (loc, _) = count_non_test_rust_loc_str(src);
        assert_eq!(loc, 3, "only the 3 live lines (`pub struct S(`, `pub f64,`, `);`) should count");
    }
}
