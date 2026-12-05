#![forbid(unsafe_code)]

//! BD-066 (`GATE-REG-01`, IW-08): `xtask check-quotes` — verifies every row in
//! `registries/reg_citations.toml` against its pinned eCFR versioner XML under
//! `ws-collapse-v1` (§22.10, §39.8, §52.3) while logging the `raw_exact` diagnostic.
//!
//! Std-only; reuses `crate::toml_lite`, `crate::hash::sha256`, and `crate::json`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::hash::sha256;
use crate::json::Json;
use crate::toml_lite::{self, Value};

pub const CANONICALIZATION_ID: &str = "ws-collapse-v1";

#[derive(Debug, Clone)]
pub struct QuoteCheckRecord {
    pub id: String,
    pub cite: String,
    pub edition: String,
    pub canonicalization_id: &'static str,
    pub span_sha256: String,
    pub source_sha256: String,
    pub governing_match: bool,
    pub raw_exact_match: bool,
    pub regime_pending: bool,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct QuoteCheckReport {
    pub registry_path: String,
    pub canonicalization_id: &'static str,
    pub part_pins_loaded: usize,
    pub derived_title_parts: Vec<String>,
    pub records: Vec<QuoteCheckRecord>,
    pub failures: Vec<String>,
}

impl QuoteCheckReport {
    pub fn ok(&self) -> bool {
        self.failures.is_empty() && self.records.iter().all(|r| r.governing_match && r.error.is_none())
    }

    pub fn to_json(&self) -> Json {
        let mut root = BTreeMap::new();
        root.insert("check".into(), Json::Str("check-quotes".into()));
        root.insert("ok".into(), Json::Bool(self.ok()));
        root.insert("registry".into(), Json::Str(self.registry_path.clone()));
        root.insert(
            "canonicalization_id".into(),
            Json::Str(self.canonicalization_id.into()),
        );
        root.insert(
            "part_pins_loaded".into(),
            Json::Number(self.part_pins_loaded.to_string()),
        );
        root.insert(
            "derived_title_parts".into(),
            Json::Array(
                self.derived_title_parts
                    .iter()
                    .map(|s| Json::Str(s.clone()))
                    .collect(),
            ),
        );
        root.insert(
            "citations_checked".into(),
            Json::Number(self.records.len().to_string()),
        );
        let raw_exact_count = self.records.iter().filter(|r| r.raw_exact_match).count();
        root.insert(
            "raw_exact_matches".into(),
            Json::Number(raw_exact_count.to_string()),
        );
        root.insert(
            "failure_count".into(),
            Json::Number(self.failures.len().to_string()),
        );
        root.insert(
            "failures".into(),
            Json::Array(self.failures.iter().map(|s| Json::Str(s.clone())).collect()),
        );
        root.insert(
            "records".into(),
            Json::Array(
                self.records
                    .iter()
                    .map(|r| {
                        let mut m = BTreeMap::new();
                        m.insert("id".into(), Json::Str(r.id.clone()));
                        m.insert("cite".into(), Json::Str(r.cite.clone()));
                        m.insert("edition".into(), Json::Str(r.edition.clone()));
                        m.insert(
                            "canonicalization_id".into(),
                            Json::Str(r.canonicalization_id.into()),
                        );
                        m.insert("span_sha256".into(), Json::Str(r.span_sha256.clone()));
                        m.insert("source_sha256".into(), Json::Str(r.source_sha256.clone()));
                        m.insert("governing_match".into(), Json::Bool(r.governing_match));
                        m.insert("raw_exact_match".into(), Json::Bool(r.raw_exact_match));
                        m.insert("regime_pending".into(), Json::Bool(r.regime_pending));
                        m.insert("status".into(), Json::Str(r.status.clone()));
                        m.insert(
                            "verdict".into(),
                            Json::Str(
                                if r.governing_match && r.error.is_none() {
                                    "PASS"
                                } else {
                                    "FAIL"
                                }
                                .into(),
                            ),
                        );
                        if let Some(ref e) = r.error {
                            m.insert("error".into(), Json::Str(e.clone()));
                        }
                        Json::Object(m)
                    })
                    .collect(),
            ),
        );
        Json::Object(root)
    }
}

/// Exact `ws-collapse-v1` canonicalization (§22.10, §39.8, §52.3 `GATE-REG-01`):
/// collapses each run of Unicode `White_Space` characters (including tabs, newlines,
/// and U+00A0 NBSP) into one U+0020 space and trims leading/trailing whitespace.
/// Preserves case, `-` vs `–`, `"` vs `“”`, `§`, and all other characters verbatim.
pub fn ws_collapse_v1(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut pending_space = false;
    for ch in input.chars() {
        if ch.is_whitespace() {
            if !out.is_empty() {
                pending_space = true;
            }
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(ch);
        }
    }
    out
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut registry_rel = PathBuf::from("registries/reg_citations.toml");
    let mut json_mode = false;
    let mut show_cite: Option<String> = None;
    let mut as_of: Option<String> = None;
    let mut diff_cite: Option<String> = None;
    let mut from_ed: Option<String> = None;
    let mut to_ed: Option<String> = None;
    let mut decision_cite: Option<String> = None;
    let mut edition_arg: Option<String> = None;
    let mut effective_arg: Option<String> = None;
    let mut compliance_arg: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" if i + 1 < args.len() => {
                root = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--registry" if i + 1 < args.len() => {
                registry_rel = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--show" if i + 1 < args.len() => {
                show_cite = Some(args[i + 1].clone());
                i += 2;
            }
            "--as-of" if i + 1 < args.len() => {
                as_of = Some(args[i + 1].clone());
                i += 2;
            }
            "--diff" if i + 1 < args.len() => {
                diff_cite = Some(args[i + 1].clone());
                i += 2;
            }
            "--from" if i + 1 < args.len() => {
                from_ed = Some(args[i + 1].clone());
                i += 2;
            }
            "--to" if i + 1 < args.len() => {
                to_ed = Some(args[i + 1].clone());
                i += 2;
            }
            "--check-decision" if i + 1 < args.len() => {
                decision_cite = Some(args[i + 1].clone());
                i += 2;
            }
            "--edition" if i + 1 < args.len() => {
                edition_arg = Some(args[i + 1].clone());
                i += 2;
            }
            "--effective" if i + 1 < args.len() => {
                effective_arg = Some(args[i + 1].clone());
                i += 2;
            }
            "--compliance" if i + 1 < args.len() => {
                compliance_arg = Some(args[i + 1].clone());
                i += 2;
            }
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--help" | "-h" => {
                eprintln!(
                    "Usage: xtask check-quotes [--root <dir>] [--registry <path>] [--json]\n\
                     \x20      xtask check-quotes --show <cite> --as-of <YYYY-MM-DD> [--json]\n\
                     \x20      xtask check-quotes --diff <cite> --from <YYYY-MM-DD> --to <YYYY-MM-DD> [--json]\n\
                     \x20      xtask check-quotes --check-decision <cite> --edition <YYYY-MM-DD> --effective <YYYY-MM-DD> [--compliance <YYYY-MM-DD>] [--json]"
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("check-quotes: unknown or incomplete option `{other}`");
                return ExitCode::from(2);
            }
        }
    }

    let reg_path = if registry_rel.is_absolute() {
        registry_rel
    } else {
        root.join(&registry_rel)
    };

    let mode_count = usize::from(show_cite.is_some())
        + usize::from(diff_cite.is_some())
        + usize::from(decision_cite.is_some());
    if mode_count > 1 {
        eprintln!("check-quotes: --show, --diff, and --check-decision are mutually exclusive");
        return ExitCode::from(2);
    }
    if mode_count == 0
        && (as_of.is_some()
            || from_ed.is_some()
            || to_ed.is_some()
            || edition_arg.is_some()
            || effective_arg.is_some()
            || compliance_arg.is_some())
    {
        eprintln!(
            "check-quotes: --as-of/--from/--to/--edition/--effective/--compliance require --show, --diff, or --check-decision"
        );
        return ExitCode::from(2);
    }

    if let Some(ref cite) = show_cite {
        return run_show_mode(&root, &reg_path, cite, as_of.as_deref(), json_mode);
    }
    if let Some(ref cite) = diff_cite {
        return run_diff_mode(&root, &reg_path, cite, from_ed.as_deref(), to_ed.as_deref(), json_mode);
    }
    if let Some(ref cite) = decision_cite {
        return run_decision_mode(
            &root,
            &reg_path,
            cite,
            edition_arg.as_deref(),
            effective_arg.as_deref(),
            compliance_arg.as_deref(),
            json_mode,
        );
    }

    let report = match verify_registry(&root, &reg_path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("check-quotes: {e}");
            return ExitCode::from(2);
        }
    };

    if json_mode {
        println!("{}", report.to_json().to_canonical_json());
    } else if report.ok() {
        let raw_exact = report.records.iter().filter(|r| r.raw_exact_match).count();
        println!(
            "check-quotes: OK (canonicalization={}, pins={}, citations={}, raw_exact={}/{})",
            report.canonicalization_id,
            report.part_pins_loaded,
            report.records.len(),
            raw_exact,
            report.records.len()
        );
    } else {
        eprintln!(
            "check-quotes: FAILED ({} failure(s) across {} citations)",
            report.failures.len(),
            report.records.len()
        );
        for f in &report.failures {
            eprintln!("  - {f}");
        }
    }

    if report.ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

#[derive(Debug, Clone)]
struct LoadedPin {
    title: i64,
    part: String,
    edition: String,
    effective_from: String,
    superseded_on: Option<String>,
    source_fixture: String,
    source_sha256: String,
}

fn load_part_pins(reg_path: &Path) -> Result<Vec<LoadedPin>, String> {
    let text = fs::read_to_string(reg_path)
        .map_err(|e| format!("failed to read {}: {e}", reg_path.display()))?;
    let doc = toml_lite::parse(&text)?;
    let raw_pins = doc
        .root
        .get("part_pin")
        .and_then(Value::as_array)
        .unwrap_or(&[]);
    let mut out = Vec::with_capacity(raw_pins.len());
    let mut seen_keys: BTreeSet<(i64, String, String)> = BTreeSet::new();
    for (idx, item) in raw_pins.iter().enumerate() {
        let tbl = item
            .as_table()
            .ok_or_else(|| format!("part_pin[{idx}] is not a table"))?;
        let title = tbl
            .get("title")
            .and_then(Value::as_i64)
            .ok_or_else(|| format!("part_pin[{idx}] missing title"))?;
        let part = tbl
            .get("part")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("part_pin[{idx}] missing part"))?
            .to_owned();
        let edition = tbl
            .get("edition")
            .and_then(Value::as_str)
            .filter(|s| is_iso_date(s))
            .ok_or_else(|| format!("part_pin[{idx}] missing/invalid edition"))?
            .to_owned();
        let effective_from = match tbl.get("effective_from") {
            Some(v) => v
                .as_str()
                .filter(|s| is_iso_date(s))
                .ok_or_else(|| format!("part_pin[{idx}] invalid effective_from YYYY-MM-DD"))?
                .to_owned(),
            None => edition.clone(),
        };
        let superseded_on = match tbl.get("superseded_on") {
            Some(v) => Some(
                v.as_str()
                    .filter(|s| is_iso_date(s))
                    .ok_or_else(|| format!("part_pin[{idx}] invalid superseded_on YYYY-MM-DD"))?
                    .to_owned(),
            ),
            None => None,
        };
        if let Some(ref sup) = superseded_on
            && sup.as_str() < effective_from.as_str()
        {
            return Err(format!(
                "part_pin[{idx}] superseded_on `{sup}` precedes effective_from `{effective_from}`"
            ));
        }
        if !seen_keys.insert((title, part.clone(), edition.clone())) {
            return Err(format!(
                "duplicate part_pin for {title} CFR Part {part} @ {edition}"
            ));
        }
        let source_fixture = tbl
            .get("source_fixture")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("part_pin[{idx}] missing source_fixture"))?
            .to_owned();
        let source_sha256 = tbl
            .get("source_sha256")
            .and_then(Value::as_str)
            .filter(|s| crate::hash::is_valid_sha256_digest(s))
            .ok_or_else(|| format!("part_pin[{idx}] missing/invalid source_sha256"))?
            .to_owned();
        out.push(LoadedPin {
            title,
            part,
            edition,
            effective_from,
            superseded_on,
            source_fixture,
            source_sha256,
        });
    }
    Ok(out)
}

fn parse_cite_coords(cite: &str) -> Result<(i64, String, String), String> {
    let mut parts = cite.trim().split_whitespace();
    let title: i64 = parts
        .next()
        .ok_or_else(|| format!("empty cite `{cite}`"))?
        .parse()
        .map_err(|_| format!("invalid CFR title in `{cite}`"))?;
    let kw = parts
        .next()
        .ok_or_else(|| format!("missing CFR keyword in `{cite}`"))?;
    if !kw.eq_ignore_ascii_case("CFR") {
        return Err(format!("expected `CFR` in `{cite}`"));
    }
    let rest: String = parts.collect();
    let clean = rest.trim_start_matches('§').trim();
    let sec = match clean.find('(') {
        Some(idx) => &clean[..idx],
        None => clean,
    };
    let (part, tail) = sec
        .split_once('.')
        .ok_or_else(|| format!("expected `<part>.<section>` in `{cite}`"))?;
    if part.is_empty() || tail.is_empty() {
        return Err(format!("invalid section `{sec}` in `{cite}`"));
    }
    Ok((title, part.to_owned(), sec.to_owned()))
}

fn load_verified_section_blocks(
    root: &Path,
    pin: &LoadedPin,
    section: &str,
) -> Result<Vec<String>, String> {
    let bytes = fs::read(root.join(&pin.source_fixture))
        .map_err(|e| format!("failed reading {}: {e}", pin.source_fixture))?;
    let actual_sha = sha256::prefixed_digest(&bytes);
    if actual_sha != pin.source_sha256 {
        return Err(format!(
            "SHA-256 mismatch for {}: expected {}, actual {actual_sha}",
            pin.source_fixture, pin.source_sha256
        ));
    }
    let xml = String::from_utf8(bytes).map_err(|e| format!("non-UTF-8 XML: {e}"))?;
    let map = extract_ecfr_sections(&xml, &pin.part)?;
    map.get(section)
        .cloned()
        .ok_or_else(|| format!("section `{section}` absent in {}", pin.source_fixture))
}

fn emit_refusal_json(code: u16, name: &str, detail: &str, json_mode: bool) -> ExitCode {
    if json_mode {
        let mut m = BTreeMap::new();
        m.insert("ok".into(), Json::Bool(false));
        m.insert("refusal_code".into(), Json::Str(format!("FPLINE-REF-{code:03}")));
        m.insert("refusal_name".into(), Json::Str(name.into()));
        m.insert("detail".into(), Json::Str(detail.into()));
        println!("{}", Json::Object(m).to_canonical_json());
    } else {
        eprintln!("FPLINE-REF-{code:03} {name}: {detail}");
    }
    ExitCode::from(3)
}

fn run_show_mode(
    root: &Path,
    reg_path: &Path,
    cite: &str,
    as_of: Option<&str>,
    json_mode: bool,
) -> ExitCode {
    let Some(as_of) = as_of.filter(|s| is_iso_date(s)) else {
        return emit_refusal_json(221, "VintageUnspecified", "show requires --as-of YYYY-MM-DD", json_mode);
    };
    let (title, part, section) = match parse_cite_coords(cite) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("check-quotes: {e}");
            return ExitCode::from(2);
        }
    };
    let pins = match load_part_pins(reg_path) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("check-quotes: {e}");
            return ExitCode::from(2);
        }
    };
    let mut eligible: Vec<&LoadedPin> = pins
        .iter()
        .filter(|p| {
            p.title == title
                && p.part == part
                && p.effective_from.as_str() <= as_of
                && p.superseded_on.as_deref().is_none_or(|sup| as_of < sup)
        })
        .collect();
    if eligible.is_empty() {
        eligible = pins
            .iter()
            .filter(|p| {
                p.title == title
                    && p.part == part
                    && p.edition == as_of
                    && p.effective_from.as_str() <= as_of
            })
            .collect();
    }
    eligible.sort_by(|a, b| (&a.effective_from, &a.edition).cmp(&(&b.effective_from, &b.edition)));
    let Some(pin) = eligible.last().copied() else {
        return emit_refusal_json(
            270,
            "MissingSection",
            &format!("no pinned edition for {title} CFR {section} as of {as_of}"),
            json_mode,
        );
    };
    let blocks = match load_verified_section_blocks(root, pin, &section) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("check-quotes: {e}");
            return ExitCode::from(1);
        }
    };
    if json_mode {
        let mut m = BTreeMap::new();
        m.insert("ok".into(), Json::Bool(true));
        m.insert("cite".into(), Json::Str(cite.into()));
        m.insert("as_of".into(), Json::Str(as_of.into()));
        m.insert("edition".into(), Json::Str(pin.edition.clone()));
        m.insert("source_sha256".into(), Json::Str(pin.source_sha256.clone()));
        m.insert(
            "blocks".into(),
            Json::Array(
                blocks
                    .iter()
                    .map(|b| {
                        let mut bm = BTreeMap::new();
                        bm.insert("text".into(), Json::Str(b.clone()));
                        bm.insert("text_sha256".into(), Json::Str(sha256::prefixed_digest(b.as_bytes())));
                        Json::Object(bm)
                    })
                    .collect(),
            ),
        );
        println!("{}", Json::Object(m).to_canonical_json());
    } else {
        println!("{} @ {} ({} blocks, {})", cite, pin.edition, blocks.len(), pin.source_sha256);
    }
    ExitCode::SUCCESS
}

fn run_diff_mode(
    root: &Path,
    reg_path: &Path,
    cite: &str,
    from: Option<&str>,
    to: Option<&str>,
    json_mode: bool,
) -> ExitCode {
    let (Some(from_ed), Some(to_ed)) = (
        from.filter(|s| is_iso_date(s)),
        to.filter(|s| is_iso_date(s)),
    ) else {
        return emit_refusal_json(
            221,
            "VintageUnspecified",
            "diff requires --from YYYY-MM-DD and --to YYYY-MM-DD",
            json_mode,
        );
    };
    let (title, part, section) = match parse_cite_coords(cite) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("check-quotes: {e}");
            return ExitCode::from(2);
        }
    };
    let pins = match load_part_pins(reg_path) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("check-quotes: {e}");
            return ExitCode::from(2);
        }
    };
    let Some(from_pin) = pins.iter().find(|p| p.title == title && p.part == part && p.edition == from_ed) else {
        return emit_refusal_json(270, "MissingSection", &format!("no pin for {title} CFR Part {part} @ {from_ed}"), json_mode);
    };
    let Some(to_pin) = pins.iter().find(|p| p.title == title && p.part == part && p.edition == to_ed) else {
        return emit_refusal_json(270, "MissingSection", &format!("no pin for {title} CFR Part {part} @ {to_ed}"), json_mode);
    };
    let lhs = match load_verified_section_blocks(root, from_pin, &section) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("check-quotes: failed loading diff from-edition {from_ed}: {e}");
            return ExitCode::from(1);
        }
    };
    let rhs = match load_verified_section_blocks(root, to_pin, &section) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("check-quotes: failed loading diff to-edition {to_ed}: {e}");
            return ExitCode::from(1);
        }
    };
    let max_len = lhs.len().max(rhs.len());
    let mut changed = 0usize;
    let mut entries = Vec::with_capacity(max_len);
    for idx in 0..max_len {
        let a = lhs.get(idx);
        let b = rhs.get(idx);
        let status = match (a, b) {
            (Some(x), Some(y)) if x == y => "unchanged",
            (Some(_), Some(_)) => {
                changed += 1;
                "changed"
            }
            (Some(_), None) => {
                changed += 1;
                "removed"
            }
            (None, Some(_)) => {
                changed += 1;
                "added"
            }
            (None, None) => unreachable!(),
        };
        let mut em = BTreeMap::new();
        em.insert("index".into(), Json::Number(idx.to_string()));
        em.insert("change".into(), Json::Str(status.into()));
        em.insert(
            "from_sha256".into(),
            a.map(|s| Json::Str(sha256::prefixed_digest(s.as_bytes()))).unwrap_or(Json::Null),
        );
        em.insert(
            "to_sha256".into(),
            b.map(|s| Json::Str(sha256::prefixed_digest(s.as_bytes()))).unwrap_or(Json::Null),
        );
        entries.push(Json::Object(em));
    }
    if json_mode {
        let mut m = BTreeMap::new();
        m.insert("ok".into(), Json::Bool(true));
        m.insert("cite".into(), Json::Str(cite.into()));
        m.insert("from_edition".into(), Json::Str(from_ed.into()));
        m.insert("to_edition".into(), Json::Str(to_ed.into()));
        m.insert("from_source_sha256".into(), Json::Str(from_pin.source_sha256.clone()));
        m.insert("to_source_sha256".into(), Json::Str(to_pin.source_sha256.clone()));
        m.insert("changed_count".into(), Json::Number(changed.to_string()));
        m.insert("entries".into(), Json::Array(entries));
        println!("{}", Json::Object(m).to_canonical_json());
    } else {
        println!("{} diff {} -> {} ({changed} changed)", cite, from_ed, to_ed);
    }
    ExitCode::SUCCESS
}

fn run_decision_mode(
    root: &Path,
    reg_path: &Path,
    cite: &str,
    edition: Option<&str>,
    effective: Option<&str>,
    compliance: Option<&str>,
    json_mode: bool,
) -> ExitCode {
    let Some(ed) = edition.filter(|s| is_iso_date(s)) else {
        return emit_refusal_json(221, "VintageUnspecified", "check-decision requires --edition YYYY-MM-DD", json_mode);
    };
    let Some(eff) = effective.filter(|s| is_iso_date(s)) else {
        return emit_refusal_json(221, "VintageUnspecified", "check-decision requires --effective YYYY-MM-DD", json_mode);
    };
    let comp = match compliance {
        Some(s) if is_iso_date(s) => s,
        Some(_) => {
            return emit_refusal_json(221, "VintageUnspecified", "invalid --compliance YYYY-MM-DD", json_mode);
        }
        None => eff,
    };
    let (title, part, section) = match parse_cite_coords(cite) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("check-quotes: {e}");
            return ExitCode::from(2);
        }
    };
    let pins = match load_part_pins(reg_path) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("check-quotes: {e}");
            return ExitCode::from(2);
        }
    };
    let Some(pin) = pins.iter().find(|p| p.title == title && p.part == part && p.edition == ed) else {
        return emit_refusal_json(270, "MissingSection", &format!("no pin for {title} CFR Part {part} @ {ed}"), json_mode);
    };
    if let Err(e) = load_verified_section_blocks(root, pin, &section) {
        return emit_refusal_json(270, "MissingSection", &e, json_mode);
    }
    let earliest = eff.min(comp);
    let latest = eff.max(comp);
    if pin.effective_from.as_str() > earliest {
        return emit_refusal_json(
            206,
            "Stale",
            &format!("edition {ed} not effective until {} (operative {earliest})", pin.effective_from),
            json_mode,
        );
    }
    if let Some(ref sup) = pin.superseded_on
        && latest >= sup.as_str()
    {
        return emit_refusal_json(
            206,
            "Stale",
            &format!("edition {ed} superseded on {sup} (operative {latest})"),
            json_mode,
        );
    }
    if let Some(newer) = pins.iter().find(|p| {
        p.title == title
            && p.part == part
            && p.effective_from > pin.effective_from
            && p.effective_from.as_str() <= latest
    }) {
        return emit_refusal_json(
            206,
            "Stale",
            &format!("edition {ed} superseded by {} effective {}", newer.edition, newer.effective_from),
            json_mode,
        );
    }
    if json_mode {
        let mut m = BTreeMap::new();
        m.insert("ok".into(), Json::Bool(true));
        m.insert("cite".into(), Json::Str(cite.into()));
        m.insert("edition".into(), Json::Str(ed.into()));
        m.insert("effective".into(), Json::Str(eff.into()));
        m.insert("compliance".into(), Json::Str(comp.into()));
        println!("{}", Json::Object(m).to_canonical_json());
    } else {
        println!("decision edition OK: {cite} @ {ed} for {eff}..{comp}");
    }
    ExitCode::SUCCESS
}

#[derive(Debug, Clone)]
struct PartPinEntry {
    source_fixture: String,
    source_sha256: String,
}

pub fn verify_registry(root: &Path, reg_path: &Path) -> Result<QuoteCheckReport, String> {
    let text = fs::read_to_string(reg_path)
        .map_err(|e| format!("failed to read {}: {e}", reg_path.display()))?;
    verify_registry_str(root, &reg_path.display().to_string(), &text)
}

pub fn verify_registry_str(
    root: &Path,
    registry_label: &str,
    toml_text: &str,
) -> Result<QuoteCheckReport, String> {
    let doc = toml_lite::parse(toml_text)?;
    let mut failures = Vec::new();
    let mut pins_by_key: BTreeMap<(i64, String, String), PartPinEntry> = BTreeMap::new();
    let mut xml_cache: BTreeMap<(i64, String, String), BTreeMap<String, Vec<String>>> =
        BTreeMap::new();

    let raw_pins = doc
        .root
        .get("part_pin")
        .and_then(Value::as_array)
        .unwrap_or(&[]);

    for (idx, item) in raw_pins.iter().enumerate() {
        let Some(tbl) = item.as_table() else {
            failures.push(format!("part_pin[{idx}] is not a table"));
            continue;
        };
        let Some(title) = tbl.get("title").and_then(Value::as_i64) else {
            failures.push(format!("part_pin[{idx}] missing integer title"));
            continue;
        };
        let Some(part) = tbl.get("part").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            failures.push(format!("part_pin[{idx}] missing part"));
            continue;
        };
        let Some(edition) = tbl
            .get("edition")
            .and_then(Value::as_str)
            .filter(|s| is_iso_date(s))
        else {
            failures.push(format!("part_pin[{idx}] missing or invalid YYYY-MM-DD edition"));
            continue;
        };
        let effective_from = match tbl.get("effective_from") {
            Some(v) => match v.as_str().filter(|s| is_iso_date(s)) {
                Some(s) => s,
                None => {
                    failures.push(format!(
                        "part_pin[{idx}] invalid effective_from YYYY-MM-DD"
                    ));
                    continue;
                }
            },
            None => edition,
        };
        if let Some(v) = tbl.get("superseded_on") {
            match v.as_str().filter(|s| is_iso_date(s)) {
                Some(sup) => {
                    if sup < effective_from {
                        failures.push(format!(
                            "part_pin[{idx}] superseded_on `{sup}` precedes effective_from `{effective_from}`"
                        ));
                        continue;
                    }
                }
                None => {
                    failures.push(format!(
                        "part_pin[{idx}] invalid superseded_on YYYY-MM-DD"
                    ));
                    continue;
                }
            }
        }
        let Some(source_fixture) = tbl
            .get("source_fixture")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            failures.push(format!("part_pin[{idx}] missing source_fixture"));
            continue;
        };
        let Some(source_sha256) = tbl
            .get("source_sha256")
            .and_then(Value::as_str)
            .filter(|s| crate::hash::is_valid_sha256_digest(s))
        else {
            failures.push(format!("part_pin[{idx}] missing or invalid sha256: source_sha256"));
            continue;
        };
        let key = (title, part.to_owned(), edition.to_owned());
        if pins_by_key.contains_key(&key) {
            failures.push(format!(
                "duplicate part_pin for {title} CFR Part {part} @ {edition}"
            ));
            continue;
        }
        let xml_path = root.join(source_fixture);
        match fs::read(&xml_path) {
            Ok(bytes) => {
                let actual_sha = sha256::prefixed_digest(&bytes);
                if actual_sha != source_sha256 {
                    failures.push(format!(
                        "part_pin {title} CFR Part {part} @ {edition}: SHA-256 mismatch (expected {source_sha256}, actual {actual_sha})"
                    ));
                } else {
                    match String::from_utf8(bytes) {
                        Ok(xml_str) => match extract_ecfr_sections(&xml_str, part) {
                            Ok(sec_map) => {
                                xml_cache.insert(key.clone(), sec_map);
                            }
                            Err(e) => failures.push(format!(
                                "part_pin {title} CFR Part {part} @ {edition}: XML parse error: {e}"
                            )),
                        },
                        Err(e) => failures.push(format!(
                            "part_pin {title} CFR Part {part} @ {edition}: non-UTF-8 XML: {e}"
                        )),
                    }
                }
            }
            Err(e) => failures.push(format!(
                "part_pin {title} CFR Part {part} @ {edition}: failed reading {}: {e}",
                xml_path.display()
            )),
        }
        pins_by_key.insert(
            key,
            PartPinEntry {
                source_fixture: source_fixture.to_owned(),
                source_sha256: source_sha256.to_owned(),
            },
        );
    }

    let raw_citations = doc
        .root
        .get("citation")
        .and_then(Value::as_array)
        .unwrap_or(&[]);
    if raw_citations.is_empty() {
        failures.push("registries/reg_citations.toml declares zero [[citation]] rows".into());
    }

    let mut seen_ids = BTreeSet::new();
    let mut derived_parts = BTreeSet::new();
    let mut records = Vec::with_capacity(raw_citations.len());

    for (idx, item) in raw_citations.iter().enumerate() {
        let Some(tbl) = item.as_table() else {
            failures.push(format!("citation[{idx}] is not a table"));
            continue;
        };
        let id = tbl
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if id.is_empty() {
            failures.push(format!("citation[{idx}] missing id"));
            continue;
        }
        if !seen_ids.insert(id.clone()) {
            failures.push(format!("duplicate citation id `{id}`"));
        }
        let cite = tbl
            .get("cite")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let title = tbl.get("title").and_then(Value::as_i64).unwrap_or(0);
        let part = tbl
            .get("part")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let section = tbl
            .get("section")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let edition = tbl
            .get("edition")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let quoted_span = tbl
            .get("quoted_span")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let regime_pending = tbl
            .get("regime_pending")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let status = tbl
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("in_force")
            .to_owned();
        let span_sha256 = sha256::prefixed_digest(quoted_span.as_bytes());
        if !matches!(
            status.as_str(),
            "in_force" | "amended" | "pending_nprm" | "superseded"
        ) {
            let msg = format!("citation `{id}` ({cite}) has unsupported status `{status}`");
            failures.push(msg.clone());
            records.push(QuoteCheckRecord {
                id,
                cite,
                edition,
                canonicalization_id: CANONICALIZATION_ID,
                span_sha256,
                source_sha256: String::new(),
                governing_match: false,
                raw_exact_match: false,
                regime_pending,
                status,
                error: Some(msg),
            });
            continue;
        }
        if status == "pending_nprm" && !regime_pending {
            let msg = format!(
                "citation `{id}` ({cite}) has status `pending_nprm` without `regime_pending = true` (406 RegimePendingUnbannered)"
            );
            failures.push(msg.clone());
            records.push(QuoteCheckRecord {
                id,
                cite,
                edition,
                canonicalization_id: CANONICALIZATION_ID,
                span_sha256,
                source_sha256: String::new(),
                governing_match: false,
                raw_exact_match: false,
                regime_pending,
                status,
                error: Some(msg),
            });
            continue;
        }

        if title > 0 && !part.is_empty() {
            derived_parts.insert(format!("{title} CFR Part {part}"));
        }

        if !is_iso_date(&edition) {
            let msg = format!(
                "citation `{id}` ({cite}) missing or invalid pinned CFR edition date `{edition}`"
            );
            failures.push(msg.clone());
            records.push(QuoteCheckRecord {
                id,
                cite,
                edition,
                canonicalization_id: CANONICALIZATION_ID,
                span_sha256,
                source_sha256: String::new(),
                governing_match: false,
                raw_exact_match: false,
                regime_pending,
                status,
                error: Some(msg),
            });
            continue;
        }

        let key = (title, part.clone(), edition.clone());
        let Some(pin) = pins_by_key.get(&key) else {
            let msg = format!(
                "citation `{id}` ({cite}) references unpinned part/edition ({title} CFR Part {part} @ {edition})"
            );
            failures.push(msg.clone());
            records.push(QuoteCheckRecord {
                id,
                cite,
                edition,
                canonicalization_id: CANONICALIZATION_ID,
                span_sha256,
                source_sha256: String::new(),
                governing_match: false,
                raw_exact_match: false,
                regime_pending,
                status,
                error: Some(msg),
            });
            continue;
        };

        let Some(sec_map) = xml_cache.get(&key) else {
            let msg = format!(
                "citation `{id}` ({cite}) cannot verify because pinned XML `{}` failed validation",
                pin.source_fixture
            );
            failures.push(msg.clone());
            records.push(QuoteCheckRecord {
                id,
                cite,
                edition,
                canonicalization_id: CANONICALIZATION_ID,
                span_sha256,
                source_sha256: pin.source_sha256.clone(),
                governing_match: false,
                raw_exact_match: false,
                regime_pending,
                status,
                error: Some(msg),
            });
            continue;
        };

        let Some(blocks) = sec_map.get(&section) else {
            let msg = format!(
                "citation `{id}` ({cite}): section `{section}` absent in pinned XML `{}`",
                pin.source_fixture
            );
            failures.push(msg.clone());
            records.push(QuoteCheckRecord {
                id,
                cite,
                edition,
                canonicalization_id: CANONICALIZATION_ID,
                span_sha256,
                source_sha256: pin.source_sha256.clone(),
                governing_match: false,
                raw_exact_match: false,
                regime_pending,
                status,
                error: Some(msg),
            });
            continue;
        };
        if !section
            .strip_prefix(part.as_str())
            .is_some_and(|rest| rest.starts_with('.') && rest.len() > 1)
        {
            let msg = format!(
                "citation `{id}` ({cite}): section `{section}` does not belong to part `{part}`"
            );
            failures.push(msg.clone());
            records.push(QuoteCheckRecord {
                id,
                cite,
                edition,
                canonicalization_id: CANONICALIZATION_ID,
                span_sha256,
                source_sha256: pin.source_sha256.clone(),
                governing_match: false,
                raw_exact_match: false,
                regime_pending,
                status,
                error: Some(msg),
            });
            continue;
        }

        let norm_quote = ws_collapse_v1(&quoted_span);
        if norm_quote.is_empty() {
            let msg = format!("citation `{id}` ({cite}) has empty quoted_span");
            failures.push(msg.clone());
            records.push(QuoteCheckRecord {
                id,
                cite,
                edition,
                canonicalization_id: CANONICALIZATION_ID,
                span_sha256,
                source_sha256: pin.source_sha256.clone(),
                governing_match: false,
                raw_exact_match: false,
                regime_pending,
                status,
                error: Some(msg),
            });
            continue;
        }

        let mut governing_match = false;
        let mut raw_exact_match = false;
        for blk in blocks {
            if ws_collapse_v1(blk).contains(&norm_quote) {
                governing_match = true;
                if blk.contains(&quoted_span) {
                    raw_exact_match = true;
                    break;
                }
            }
        }
        let error = if governing_match {
            None
        } else {
            let msg = format!(
                "citation `{id}` ({cite} @ {edition}): quoted_span not found in section `{section}` under {CANONICALIZATION_ID} (hand review required)"
            );
            failures.push(msg.clone());
            Some(msg)
        };
        records.push(QuoteCheckRecord {
            id,
            cite,
            edition,
            canonicalization_id: CANONICALIZATION_ID,
            span_sha256,
            source_sha256: pin.source_sha256.clone(),
            governing_match,
            raw_exact_match,
            regime_pending,
            status,
            error,
        });
    }

    Ok(QuoteCheckReport {
        registry_path: registry_label.to_owned(),
        canonicalization_id: CANONICALIZATION_ID,
        part_pins_loaded: pins_by_key.len(),
        derived_title_parts: derived_parts.into_iter().collect(),
        records,
        failures,
    })
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let Ok(year) = s[0..4].parse::<u32>() else {
        return false;
    };
    let Ok(month) = s[5..7].parse::<u32>() else {
        return false;
    };
    let Ok(day) = s[8..10].parse::<u32>() else {
        return false;
    };
    if !(1900..=2200).contains(&year) || !(1..=12).contains(&month) || day == 0 {
        return false;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let max_day = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    day <= max_day
}

/// Extract decoded text blocks (`<HEAD>` and `<P>`/`<P-n>`/`<FP*>` paragraphs) per `<DIV8 TYPE="SECTION">`
/// from processed eCFR versioner XML, enforcing `expected_part` scope, skipping `<DIV9>` appendix
/// paragraphs, and decoding XML entities/stripping comments+markup without altering whitespace,
/// case, dashes, quotation marks, or section signs.
pub fn extract_ecfr_sections(
    xml: &str,
    expected_part: &str,
) -> Result<BTreeMap<String, Vec<String>>, String> {
    let mut sections: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let bytes = xml.as_bytes();
    let mut pos = 0usize;
    let mut cur_section: Option<String> = None;
    let mut cur_block_tag: Option<String> = None;
    let mut cur_block_text = String::new();
    let mut appendix_depth = 0usize;

    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            // Comment <!-- ... -->
            if xml[pos..].starts_with("<!--") {
                let Some(end) = xml[pos + 4..].find("-->") else {
                    return Err("unterminated XML comment".into());
                };
                pos = pos + 4 + end + 3;
                continue;
            }
            // CDATA <![CDATA[ ... ]]>
            if xml[pos..].starts_with("<![CDATA[") {
                let Some(end) = xml[pos + 9..].find("]]>") else {
                    return Err("unterminated XML CDATA section".into());
                };
                if cur_block_tag.is_some() && appendix_depth == 0 {
                    cur_block_text.push_str(&xml[pos + 9..pos + 9 + end]);
                }
                pos = pos + 9 + end + 3;
                continue;
            }
            // Processing instruction <? ... ?>
            if xml[pos..].starts_with("<?") {
                let Some(end) = xml[pos + 2..].find("?>") else {
                    return Err("unterminated XML processing instruction".into());
                };
                pos = pos + 2 + end + 2;
                continue;
            }
            let Some(gt_abs) = find_xml_tag_end(xml, pos + 1) else {
                return Err("unterminated XML tag".into());
            };
            let tag_inner = &xml[pos + 1..gt_abs];
            pos = gt_abs + 1;

            let trimmed = tag_inner.trim();
            if let Some(close_name) = trimmed.strip_prefix('/') {
                let name = close_name.trim();
                if name == "DIV9" {
                    appendix_depth = appendix_depth.saturating_sub(1);
                } else if name == "DIV8" {
                    cur_section = None;
                } else if cur_block_tag.as_deref() == Some(name) {
                    if let Some(ref sec) = cur_section {
                        sections
                            .entry(sec.clone())
                            .or_default()
                            .push(std::mem::take(&mut cur_block_text));
                    } else {
                        cur_block_text.clear();
                    }
                    cur_block_tag = None;
                }
                continue;
            }

            let self_closing = trimmed.ends_with('/');
            let header = trimmed.trim_end_matches('/').trim();
            let mut split_idx = header.len();
            for (i, ch) in header.char_indices() {
                if ch.is_whitespace() {
                    split_idx = i;
                    break;
                }
            }
            let tag_name = &header[..split_idx];
            let attrs = &header[split_idx..];

            if tag_name == "DIV5" && !self_closing {
                let part_n = extract_xml_attr(attrs, "N")
                    .ok_or_else(|| "DIV5 part missing N attribute".to_owned())?;
                if part_n.trim() != expected_part {
                    return Err(format!(
                        "DIV5 part `{}` does not match pinned part `{expected_part}`",
                        part_n.trim()
                    ));
                }
            } else if tag_name == "DIV9" && !self_closing {
                appendix_depth += 1;
            } else if tag_name == "DIV8" && !self_closing && appendix_depth == 0 {
                if cur_section.is_some() {
                    return Err("nested DIV8 sections are unsupported".into());
                }
                let n_raw = extract_xml_attr(attrs, "N")
                    .ok_or_else(|| "DIV8 section missing N attribute".to_owned())?;
                let sec_num = n_raw.trim().trim_start_matches('§').trim().to_owned();
                if !sec_num
                    .strip_prefix(expected_part)
                    .is_some_and(|rest| rest.starts_with('.') && rest.len() > 1)
                {
                    return Err(format!(
                        "DIV8 section `{sec_num}` does not belong to pinned part `{expected_part}`"
                    ));
                }
                if sections.contains_key(&sec_num) {
                    return Err(format!("duplicate DIV8 section `{sec_num}`"));
                }
                sections.insert(sec_num.clone(), Vec::new());
                cur_section = Some(sec_num);
            } else if cur_section.is_some()
                && appendix_depth == 0
                && !self_closing
                && is_text_block_tag(tag_name)
            {
                if cur_block_tag.is_some() {
                    return Err(format!("nested text block `<{tag_name}>` is unsupported"));
                }
                cur_block_tag = Some(tag_name.to_owned());
                cur_block_text.clear();
            }
        } else {
            let next_lt = xml[pos..].find('<').map(|rel| pos + rel).unwrap_or(bytes.len());
            if cur_block_tag.is_some() && appendix_depth == 0 {
                let decoded = decode_xml_entities(&xml[pos..next_lt])?;
                cur_block_text.push_str(&decoded);
            }
            pos = next_lt;
        }
    }

    if let Some(tag) = cur_block_tag {
        return Err(format!("unclosed `<{tag}>` element at EOF"));
    }
    if let Some(sec) = cur_section {
        return Err(format!("unclosed DIV8 section `{sec}` at EOF"));
    }

    Ok(sections)
}

fn find_xml_tag_end(xml: &str, start: usize) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, b) in xml.as_bytes()[start..].iter().copied().enumerate() {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'>' {
            return Some(start + idx);
        }
    }
    None
}

fn is_text_block_tag(name: &str) -> bool {
    matches!(name, "HEAD" | "P" | "PSPACE" | "FP" | "FP-DASH" | "FP1" | "FP2")
        || name
            .strip_prefix("P-")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

fn extract_xml_attr(attrs: &str, wanted: &str) -> Option<String> {
    let mut rest = attrs.trim();
    while !rest.is_empty() {
        let eq = rest.find('=')?;
        let name = rest[..eq].trim();
        rest = rest[eq + 1..].trim_start();
        let quote = rest.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        rest = &rest[1..];
        let end = rest.find(quote)?;
        let raw_val = &rest[..end];
        rest = rest[end + 1..].trim_start();
        if name == wanted {
            return decode_xml_entities(raw_val).ok();
        }
    }
    None
}

fn decode_xml_entities(input: &str) -> Result<String, String> {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let Some(semi) = after.find(';') else {
            return Err("unterminated XML entity reference".into());
        };
        let ent = &after[..semi];
        match ent {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            s if s.starts_with("#x") || s.starts_with("#X") => {
                let cp = u32::from_str_radix(&s[2..], 16)
                    .map_err(|_| format!("invalid hex XML char ref `&{s};`"))?;
                let ch = char::from_u32(cp)
                    .ok_or_else(|| format!("invalid Unicode scalar in `&{s};`"))?;
                out.push(ch);
            }
            s if s.starts_with('#') => {
                let cp = s[1..]
                    .parse::<u32>()
                    .map_err(|_| format!("invalid dec XML char ref `&{s};`"))?;
                let ch = char::from_u32(cp)
                    .ok_or_else(|| format!("invalid Unicode scalar in `&{s};`"))?;
                out.push(ch);
            }
            other => return Err(format!("unsupported XML entity `&{other};`")),
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
            .to_path_buf()
    }

    #[test]
    fn check_quotes_live_repo_reg_citations_passes_and_logs_canonicalization_and_raw_exact() {
        let root = repo_root();
        let reg_path = root.join("registries/reg_citations.toml");
        let rep = verify_registry(&root, &reg_path).expect("verify live reg_citations.toml");
        assert!(rep.ok(), "unexpected failures: {:?}", rep.failures);
        assert!(rep.records.len() >= 12);
        assert_eq!(rep.canonicalization_id, "ws-collapse-v1");
        assert!(rep.records.iter().all(|r| r.canonicalization_id == "ws-collapse-v1"));
        assert!(
            rep.records.iter().any(|r| !r.raw_exact_match),
            "expected at least one ws-collapse-v1 normalization diagnostic (raw_exact == false)"
        );
        assert!(
            rep.records.iter().any(|r| r.raw_exact_match),
            "expected at least one raw_exact == true match"
        );
    }

    #[test]
    fn check_quotes_normalisation_scope_and_negative_faults() {
        let dir = std::env::temp_dir().join(format!("xtask_check_quotes_{}", std::process::id()));
        fs::create_dir_all(&dir).expect("mkdir");
        let xml = "<DIV5 N=\"192\" TYPE=\"PART\"><DIV8 N=\"192.933\" TYPE=\"SECTION\"><HEAD>§ 192.933 Scope.</HEAD><P>Under § 192.933&#xA0;(2026–2031),\t“Immediate” repair applies.</P></DIV8></DIV5>";
        let xml_path = dir.join("p192.xml");
        fs::write(&xml_path, xml).expect("write xml");
        let sha = sha256::prefixed_digest(xml.as_bytes());

        let make_toml = |quote: &str, ed: &str, pin_sha: &str| {
            format!(
                "[[part_pin]]\ntitle = 49\npart = \"192\"\nedition = \"2026-11-27\"\nsource_fixture = \"p192.xml\"\nsource_sha256 = \"{pin_sha}\"\n\n\
                 [[citation]]\nid = \"c1\"\ncite = \"49 CFR 192.933\"\ntitle = 49\npart = \"192\"\nsection = \"192.933\"\nedition = \"{ed}\"\nquoted_span = {quote:?}\n"
            )
        };

        // 1. NBSP/tab -> single space PASSES under ws-collapse-v1 with raw_exact == false.
        let ok_rep = verify_registry_str(
            &dir,
            "mem",
            &make_toml("Under § 192.933 (2026–2031), “Immediate” repair applies.", "2026-11-27", &sha),
        )
        .expect("parse");
        assert!(ok_rep.ok(), "ws-collapse-v1 must pass NBSP/tab diff: {:?}", ok_rep.failures);
        assert!(!ok_rep.records[0].raw_exact_match, "raw_exact diagnostic must be false");

        // 2. Hyphen for en-dash, straight for curly quote, case change, dropped §, one-word drift ALL FAIL!
        for (label, bad_quote) in [
            ("hyphen_for_en_dash", "Under § 192.933 (2026-2031), “Immediate” repair applies."),
            ("straight_for_curly", "Under § 192.933 (2026–2031), \"Immediate\" repair applies."),
            ("case_change", "Under § 192.933 (2026–2031), “immediate” repair applies."),
            ("dropped_section_sign", "Under 192.933 (2026–2031), “Immediate” repair applies."),
            ("one_word_drift", "Under § 192.933 (2026–2031), “Immediate” action applies."),
        ] {
            let rep = verify_registry_str(&dir, "mem", &make_toml(bad_quote, "2026-11-27", &sha))
                .expect("parse");
            assert!(!rep.ok(), "case `{label}` MUST fail check-quotes");
        }

        // 3. Missing edition, invalid calendar date (2026-02-31), and tampered SHA-256 MUST fail.
        let no_ed = verify_registry_str(
            &dir,
            "mem",
            &make_toml("Under § 192.933 (2026–2031), “Immediate” repair applies.", "", &sha),
        )
        .expect("parse");
        assert!(!no_ed.ok(), "missing edition must fail");
        assert!(!is_iso_date("2026-02-31"), "impossible Feb 31 must be rejected");
        assert!(is_iso_date("2024-02-29"), "leap day must be accepted");
        assert!(!is_iso_date("2026-02-29"), "non-leap Feb 29 must be rejected");

        let bad_sha = verify_registry_str(
            &dir,
            "mem",
            &make_toml(
                "Under § 192.933 (2026–2031), “Immediate” repair applies.",
                "2026-11-27",
                "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            ),
        )
        .expect("parse");
        assert!(!bad_sha.ok(), "tampered SHA-256 must fail");

        // 4. pending_nprm without regime_pending = true and invalid superseded_on MUST fail closed.
        let unbannered = format!(
            "[[part_pin]]\ntitle = 49\npart = \"192\"\nedition = \"2026-11-27\"\nsource_fixture = \"p192.xml\"\nsource_sha256 = \"{sha}\"\n\n\
             [[citation]]\nid = \"c1\"\ncite = \"49 CFR 192.933\"\ntitle = 49\npart = \"192\"\nsection = \"192.933\"\nedition = \"2026-11-27\"\nstatus = \"pending_nprm\"\nregime_pending = false\nquoted_span = \"Under § 192.933 (2026–2031), “Immediate” repair applies.\"\n"
        );
        let unb_rep = verify_registry_str(&dir, "mem", &unbannered).expect("parse");
        assert!(!unb_rep.ok(), "pending_nprm without regime_pending=true must fail");

        let bad_sup_path = dir.join("bad_sup.toml");
        fs::write(
            &bad_sup_path,
            format!(
                "[[part_pin]]\ntitle = 49\npart = \"192\"\nedition = \"2026-11-27\"\neffective_from = \"2026-11-27\"\nsuperseded_on = \"2026-02-31\"\nsource_fixture = \"p192.xml\"\nsource_sha256 = \"{sha}\"\n"
            ),
        )
        .expect("write bad_sup");
        assert!(
            load_part_pins(&bad_sup_path).is_err(),
            "load_part_pins must reject invalid superseded_on date"
        );

        let inv_sup_path = dir.join("inv_sup.toml");
        fs::write(
            &inv_sup_path,
            format!(
                "[[part_pin]]\ntitle = 49\npart = \"192\"\nedition = \"2026-11-27\"\neffective_from = \"2026-11-27\"\nsuperseded_on = \"2026-01-01\"\nsource_fixture = \"p192.xml\"\nsource_sha256 = \"{sha}\"\n"
            ),
        )
        .expect("write inv_sup");
        assert!(
            load_part_pins(&inv_sup_path).is_err(),
            "load_part_pins must reject superseded_on < effective_from"
        );

        let dup_pin_path = dir.join("dup_pin.toml");
        fs::write(
            &dup_pin_path,
            format!(
                "[[part_pin]]\ntitle = 49\npart = \"192\"\nedition = \"2026-11-27\"\nsource_fixture = \"p192.xml\"\nsource_sha256 = \"{sha}\"\n\n\
                 [[part_pin]]\ntitle = 49\npart = \"192\"\nedition = \"2026-11-27\"\nsource_fixture = \"p192.xml\"\nsource_sha256 = \"{sha}\"\n"
            ),
        )
        .expect("write dup_pin");
        assert!(
            load_part_pins(&dup_pin_path).is_err(),
            "load_part_pins must reject duplicate (title, part, edition) pin"
        );
    }

    #[test]
    fn check_quotes_cli_mode_exclusivity_and_decision_modes() {
        let root = repo_root();
        let reg_path = root.join("registries/reg_citations.toml");

        // Mutually exclusive mode flags rejected with non-zero exit code.
        let mut_excl = run(&[
            "--root".into(),
            root.display().to_string(),
            "--show".into(),
            "18 CFR 342.3".into(),
            "--diff".into(),
            "18 CFR 342.3".into(),
        ]);
        assert_ne!(mut_excl, ExitCode::SUCCESS);

        // Dangling mode flag without mode rejected.
        let dangling = run(&[
            "--root".into(),
            root.display().to_string(),
            "--as-of".into(),
            "2026-11-25".into(),
        ]);
        assert_ne!(dangling, ExitCode::SUCCESS);

        // Decision edition valid vs 206 Stale vs 221 VintageUnspecified vs 270 MissingSection.
        assert_eq!(
            run_decision_mode(
                &root,
                &reg_path,
                "18 CFR 342.3",
                Some("2026-11-25"),
                Some("2026-07-01"),
                Some("2026-08-01"),
                true,
            ),
            ExitCode::SUCCESS
        );
        assert_ne!(
            run_decision_mode(
                &root,
                &reg_path,
                "18 CFR 342.3",
                Some("2025-07-01"),
                Some("2026-08-01"),
                None,
                true,
            ),
            ExitCode::SUCCESS
        );
        assert_ne!(
            run_decision_mode(&root, &reg_path, "18 CFR 342.3", None, Some("2026-08-01"), None, true),
            ExitCode::SUCCESS
        );
        assert_ne!(
            run_decision_mode(
                &root,
                &reg_path,
                "18 CFR 342.999",
                Some("2026-11-25"),
                Some("2026-08-01"),
                None,
                true,
            ),
            ExitCode::SUCCESS
        );
    }
}
