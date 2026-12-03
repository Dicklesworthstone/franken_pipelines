//! Unified wording lint (BD-019, IW-12): shared across Ratebase, Stamp, CLI, and Gym renderers.
//!
//! Rules are loaded dynamically from `registries/wording.toml` so no protected
//! flag name appears in product source code (`xtask check-flags` invariant).
//! Validated source quotes are exempted strictly by type (`TextSegment::ValidatedQuote`),
//! never by string heuristics, and failing text is refused with replacement guidance
//! rather than silently rewritten.

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::Digest;
use fpline_core::hash::hash;

use crate::toml::{self, Value};
use crate::{ErrorKind, RegistryError};

/// Rendering context class enforced by the unified wording lint.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RenderContext {
    AllRenders,
    Ratebase,
    FilingDraft,
    GymReport,
}

impl RenderContext {
    pub fn parse(token: &str) -> Option<Self> {
        match token {
            "all" => Some(Self::AllRenders),
            "ratebase" => Some(Self::Ratebase),
            "filing_draft" => Some(Self::FilingDraft),
            "gym_report" => Some(Self::GymReport),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AllRenders => "all",
            Self::Ratebase => "ratebase",
            Self::FilingDraft => "filing_draft",
            Self::GymReport => "gym_report",
        }
    }
}

/// One typed rule row loaded from `registries/wording.toml`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordingRule {
    pub id: String,
    pub pattern: String,
    pub contexts: BTreeSet<RenderContext>,
    pub flag_id: Option<String>,
    pub refusal_code: u16,
    pub replacement: String,
    pub source_rule: String,
    pub gate_tags: BTreeSet<String>,
}

/// Typed document segment separating authored prose (linted) from validated primary-source quotes (exempt).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TextSegment {
    Authored(String),
    ValidatedQuote {
        citation: String,
        source_digest: Digest,
        text: String,
    },
}

/// One deterministic wording lint hit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordingFinding {
    pub rule_id: String,
    pub refusal_code: u16,
    pub exit_code: u8,
    pub flag_id: Option<String>,
    pub matched_pattern: String,
    pub replacement: String,
    pub source_rule: String,
    pub segment_index: usize,
    pub gate_tags: Vec<String>,
}

/// Verdict returned by `WordingLint::check_segments`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordingVerdict {
    pub context: RenderContext,
    pub passed: bool,
    pub findings: Vec<WordingFinding>,
    pub authored_segments_checked: usize,
    pub validated_quotes_exempted: usize,
    pub ruleset_digest: Digest,
}

/// One labelled evaluation pair for `GATE-WORD-01` / `GATE-FILE-05`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CorpusSentence {
    pub id: String,
    pub context: RenderContext,
    pub should_reject: bool,
    pub expected_flag_id: Option<String>,
    pub subset_tags: Vec<String>,
    pub segments: Vec<TextSegment>,
}

/// Measured corpus evaluation counts (never silently drops repeated classifications).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CorpusScorecard {
    pub banned_denominator: usize,
    pub allowed_denominator: usize,
    pub false_negatives: usize,
    pub false_positives: usize,
    pub per_flag_banned: BTreeMap<String, usize>,
    pub per_flag_fn: BTreeMap<String, usize>,
    pub subset_counts: BTreeMap<String, (usize, usize, usize, usize)>,
}

impl CorpusScorecard {
    /// GATE-WORD-01 / GATE-FILE-05 threshold: non-empty denominators, zero FN, and FP <= 2% (<= 6 of 300).
    #[must_use]
    pub fn meets_threshold(&self) -> bool {
        self.banned_denominator > 0
            && self.allowed_denominator > 0
            && self.false_negatives == 0
            && self.false_positives.saturating_mul(100)
                <= self.allowed_denominator.saturating_mul(2)
    }
}

/// Loaded unified wording lint ruleset.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordingLint {
    pub schema_version: u64,
    pub epoch: u64,
    rules: Vec<WordingRule>,
    digest: Digest,
}

impl WordingLint {
    /// Load and validate `registries/wording.toml` using the crate's strict TOML parser.
    pub fn load(text: &str) -> Result<Self, RegistryError> {
        let doc = toml::parse(text).map_err(|e| RegistryError {
            registry: "wording".into(),
            row: "<document>".into(),
            field: "<syntax>".into(),
            kind: ErrorKind::Syntax,
            message: e,
        })?;
        let schema_version = req_uint(&doc, "<document>", "schema_version")?;
        if schema_version != 1 {
            return Err(RegistryError {
                registry: "wording".into(),
                row: "<document>".into(),
                field: "schema_version".into(),
                kind: ErrorKind::UnsupportedSchema,
                message: "only schema_version = 1 is supported".into(),
            });
        }
        let epoch = req_uint(&doc, "<document>", "epoch")?;
        if epoch == 0 {
            return Err(RegistryError {
                registry: "wording".into(),
                row: "<document>".into(),
                field: "epoch".into(),
                kind: ErrorKind::InvalidValue,
                message: "epoch must be positive".into(),
            });
        }
        let Some(Value::Array(raw_rules)) = doc.get("rules") else {
            return Err(RegistryError {
                registry: "wording".into(),
                row: "<document>".into(),
                field: "rules".into(),
                kind: ErrorKind::MissingField,
                message: "missing [[rules]] array".into(),
            });
        };

        let mut seen_ids = BTreeSet::new();
        let mut rules = Vec::with_capacity(raw_rules.len());
        for (idx, item) in raw_rules.iter().enumerate() {
            let row_label = format!("rules[{idx}]");
            let Value::Table(tbl) = item else {
                return Err(RegistryError {
                    registry: "wording".into(),
                    row: row_label,
                    field: "<row>".into(),
                    kind: ErrorKind::WrongType,
                    message: "rule entry must be a table".into(),
                });
            };
            let id = req_nonempty_str(tbl, &row_label, "id")?;
            if !seen_ids.insert(id.clone()) {
                return Err(RegistryError {
                    registry: "wording".into(),
                    row: id,
                    field: "id".into(),
                    kind: ErrorKind::DuplicateIdentity,
                    message: "duplicate wording rule id".into(),
                });
            }
            let pattern = req_nonempty_str(tbl, &id, "pattern")?.to_ascii_lowercase();
            if normalize_prose(&pattern).is_empty() {
                return Err(RegistryError {
                    registry: "wording".into(),
                    row: id,
                    field: "pattern".into(),
                    kind: ErrorKind::InvalidValue,
                    message: "pattern must contain at least one ASCII alphanumeric token".into(),
                });
            }
            let replacement = req_nonempty_str(tbl, &id, "replacement")?;
            let source_rule = req_nonempty_str(tbl, &id, "source_rule")?;
            let raw_flag = req_str(tbl, &id, "flag_id")?;
            let flag_id = if raw_flag.is_empty() {
                None
            } else {
                Some(raw_flag)
            };
            let code_u64 = req_uint(tbl, &id, "refusal_code")?;
            let refusal_code = u16::try_from(code_u64).map_err(|_| RegistryError {
                registry: "wording".into(),
                row: id.clone(),
                field: "refusal_code".into(),
                kind: ErrorKind::InvalidValue,
                message: "refusal_code out of u16 range".into(),
            })?;
            // §19.8.4 / BD-019: flag-content hits must yield 307; non-flag banned phrases yield 618.
            let expected_code = if flag_id.is_some() { 307 } else { 618 };
            if refusal_code != expected_code {
                return Err(RegistryError {
                    registry: "wording".into(),
                    row: id.clone(),
                    field: "refusal_code".into(),
                    kind: ErrorKind::InvalidValue,
                    message: format!("expected refusal_code {expected_code}, got {refusal_code}"),
                });
            }
            let contexts_vec = req_str_array(tbl, &id, "contexts")?;
            if contexts_vec.is_empty() {
                return Err(RegistryError {
                    registry: "wording".into(),
                    row: id.clone(),
                    field: "contexts".into(),
                    kind: ErrorKind::InvalidValue,
                    message: "contexts must not be empty".into(),
                });
            }
            let mut contexts = BTreeSet::new();
            for tok in contexts_vec {
                let ctx = RenderContext::parse(&tok).ok_or_else(|| RegistryError {
                    registry: "wording".into(),
                    row: id.clone(),
                    field: "contexts".into(),
                    kind: ErrorKind::InvalidValue,
                    message: format!("unknown render context '{tok}'"),
                })?;
                contexts.insert(ctx);
            }
            let gate_tags: BTreeSet<String> = req_str_array(tbl, &id, "gate_tags")?
                .into_iter()
                .collect();
            rules.push(WordingRule {
                id,
                pattern,
                contexts,
                flag_id,
                refusal_code,
                replacement,
                source_rule,
                gate_tags,
            });
        }
        rules.sort_by(|a, b| a.id.cmp(&b.id));

        let canonical_bytes = toml::canonical(&doc);
        let mut domain_bytes = b"fpline.registry.wording.v1\0".to_vec();
        domain_bytes.extend_from_slice(canonical_bytes.as_bytes());
        let digest = hash(&domain_bytes);
        Ok(Self {
            schema_version,
            epoch,
            rules,
            digest,
        })
    }

    #[must_use]
    pub fn rules(&self) -> &[WordingRule] {
        &self.rules
    }

    #[must_use]
    pub fn digest(&self) -> Digest {
        self.digest
    }

    /// Lint a single authored text string in `context`.
    #[must_use]
    pub fn check_text(&self, context: RenderContext, text: &str) -> WordingVerdict {
        self.check_segments(context, &[TextSegment::Authored(text.to_owned())])
    }

    /// Lint typed segments in `context`. `TextSegment::ValidatedQuote` segments are exempt by type.
    #[must_use]
    pub fn check_segments(&self, context: RenderContext, segments: &[TextSegment]) -> WordingVerdict {
        let mut findings = Vec::new();
        let mut authored_checked = 0usize;
        let mut quotes_exempted = 0usize;

        for (seg_idx, segment) in segments.iter().enumerate() {
            match segment {
                TextSegment::ValidatedQuote { .. } => {
                    quotes_exempted += 1;
                }
                TextSegment::Authored(raw) => {
                    authored_checked += 1;
                    let normalized = normalize_prose(raw);
                    for rule in &self.rules {
                        if !rule.contexts.contains(&context)
                            && !rule.contexts.contains(&RenderContext::AllRenders)
                        {
                            continue;
                        }
                        if contains_phrase_boundary(&normalized, &rule.pattern) {
                            // Both 307 (3xx authorization/flag) and 618 (6xx gym/wording) exit 7 (§44.2).
                            let exit_code = 7;
                            findings.push(WordingFinding {
                                rule_id: rule.id.clone(),
                                refusal_code: rule.refusal_code,
                                exit_code,
                                flag_id: rule.flag_id.clone(),
                                matched_pattern: rule.pattern.clone(),
                                replacement: rule.replacement.clone(),
                                source_rule: rule.source_rule.clone(),
                                segment_index: seg_idx,
                                gate_tags: rule.gate_tags.iter().cloned().collect(),
                            });
                        }
                    }
                }
            }
        }

        WordingVerdict {
            context,
            passed: findings.is_empty(),
            findings,
            authored_segments_checked: authored_checked,
            validated_quotes_exempted: quotes_exempted,
            ruleset_digest: self.digest,
        }
    }

    /// Evaluate a frozen labelled corpus and return exact overall, per-flag, and subset counts.
    #[must_use]
    pub fn evaluate_corpus(&self, corpus: &[CorpusSentence]) -> CorpusScorecard {
        let mut banned_denominator = 0usize;
        let mut allowed_denominator = 0usize;
        let mut false_negatives = 0usize;
        let mut false_positives = 0usize;
        let mut per_flag_banned: BTreeMap<String, usize> = BTreeMap::new();
        let mut per_flag_fn: BTreeMap<String, usize> = BTreeMap::new();
        let mut subset_counts: BTreeMap<String, (usize, usize, usize, usize)> = BTreeMap::new();

        for item in corpus {
            let verdict = self.check_segments(item.context, &item.segments);
            let rejected = !verdict.passed;
            if item.should_reject {
                banned_denominator += 1;
                let matched_expected = match item.expected_flag_id.as_deref() {
                    Some(expected_flag) => verdict
                        .findings
                        .iter()
                        .any(|f| f.flag_id.as_deref() == Some(expected_flag)),
                    None => rejected,
                };
                let is_fn = !matched_expected;
                if is_fn {
                    false_negatives += 1;
                }
                if let Some(ref flag) = item.expected_flag_id {
                    *per_flag_banned.entry(flag.clone()).or_insert(0) += 1;
                    if is_fn {
                        *per_flag_fn.entry(flag.clone()).or_insert(0) += 1;
                    }
                }
                for tag in &item.subset_tags {
                    let entry = subset_counts.entry(tag.clone()).or_insert((0, 0, 0, 0));
                    entry.0 += 1;
                    if is_fn {
                        entry.2 += 1;
                    }
                }
            } else {
                allowed_denominator += 1;
                let is_fp = rejected;
                if is_fp {
                    false_positives += 1;
                }
                for tag in &item.subset_tags {
                    let entry = subset_counts.entry(tag.clone()).or_insert((0, 0, 0, 0));
                    entry.1 += 1;
                    if is_fp {
                        entry.3 += 1;
                    }
                }
            }
        }

        CorpusScorecard {
            banned_denominator,
            allowed_denominator,
            false_negatives,
            false_positives,
            per_flag_banned,
            per_flag_fn,
            subset_counts,
        }
    }
}

/// Normalize whitespace and ASCII case while preserving single hyphens strictly inside words
/// (e.g. `over-earning`, `leak-free`), stripping leading/trailing/double hyphens so `--leak-free`
/// cannot bypass phrase-boundary matching.
fn normalize_prose(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;
    for (i, &ch) in chars.iter().enumerate() {
        let lower = ch.to_ascii_lowercase();
        let is_intra_hyphen = lower == '-'
            && i > 0
            && i + 1 < chars.len()
            && chars[i - 1].is_ascii_alphanumeric()
            && chars[i + 1].is_ascii_alphanumeric();
        if lower.is_ascii_alphanumeric() || is_intra_hyphen {
            out.push(lower);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Match `pattern` on whole token boundaries inside normalized prose.
fn contains_phrase_boundary(haystack: &str, pattern: &str) -> bool {
    let needle = normalize_prose(pattern);
    if needle.is_empty() {
        return false;
    }
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if nb.len() > hb.len() {
        return false;
    }
    let mut start = 0usize;
    while let Some(pos) = haystack[start..].find(&needle) {
        let abs = start + pos;
        let left_ok = abs == 0 || hb[abs - 1] == b' ';
        let right = abs + nb.len();
        let right_ok = right == hb.len() || hb[right] == b' ';
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn req_uint(tbl: &toml::Table, row: &str, field: &str) -> Result<u64, RegistryError> {
    match tbl.get(field) {
        Some(Value::Int(v)) if *v >= 0 => Ok(*v as u64),
        Some(_) => Err(RegistryError {
            registry: "wording".into(),
            row: row.into(),
            field: field.into(),
            kind: ErrorKind::WrongType,
            message: "expected non-negative integer".into(),
        }),
        None => Err(RegistryError {
            registry: "wording".into(),
            row: row.into(),
            field: field.into(),
            kind: ErrorKind::MissingField,
            message: "missing required integer field".into(),
        }),
    }
}

fn req_str(tbl: &toml::Table, row: &str, field: &str) -> Result<String, RegistryError> {
    match tbl.get(field) {
        Some(Value::Str(s)) => Ok(s.clone()),
        Some(_) => Err(RegistryError {
            registry: "wording".into(),
            row: row.into(),
            field: field.into(),
            kind: ErrorKind::WrongType,
            message: "expected string".into(),
        }),
        None => Err(RegistryError {
            registry: "wording".into(),
            row: row.into(),
            field: field.into(),
            kind: ErrorKind::MissingField,
            message: "missing required string field".into(),
        }),
    }
}

fn req_nonempty_str(tbl: &toml::Table, row: &str, field: &str) -> Result<String, RegistryError> {
    let s = req_str(tbl, row, field)?;
    if s.trim().is_empty() {
        return Err(RegistryError {
            registry: "wording".into(),
            row: row.into(),
            field: field.into(),
            kind: ErrorKind::InvalidValue,
            message: "field must not be empty".into(),
        });
    }
    Ok(s)
}

fn req_str_array(tbl: &toml::Table, row: &str, field: &str) -> Result<Vec<String>, RegistryError> {
    let Some(Value::Array(items)) = tbl.get(field) else {
        return Err(RegistryError {
            registry: "wording".into(),
            row: row.into(),
            field: field.into(),
            kind: ErrorKind::WrongType,
            message: "expected string array".into(),
        });
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Value::Str(s) = item else {
            return Err(RegistryError {
                registry: "wording".into(),
                row: row.into(),
                field: field.into(),
                kind: ErrorKind::WrongType,
                message: "array element must be string".into(),
            });
        };
        out.push(s.clone());
    }
    Ok(out)
}
