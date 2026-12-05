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
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--help" | "-h" => {
                eprintln!(
                    "Usage: xtask check-quotes [--root <dir>] [--registry <path>] [--json]"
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
            // Processing instruction <? ... ?>
            if xml[pos..].starts_with("<?") {
                let Some(end) = xml[pos + 2..].find("?>") else {
                    return Err("unterminated XML processing instruction".into());
                };
                pos = pos + 2 + end + 2;
                continue;
            }
            let Some(gt_rel) = xml[pos + 1..].find('>') else {
                return Err("unterminated XML tag".into());
            };
            let tag_inner = &xml[pos + 1..pos + 1 + gt_rel];
            pos = pos + 1 + gt_rel + 1;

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
                && cur_block_tag.is_none()
                && !self_closing
                && is_text_block_tag(tag_name)
            {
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

    Ok(sections)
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
    }
}
