//! BD-001 standalone, std-only `xtask check-roster` scaffold check (L7-05, §54.2 OPEN-001).
//!
//! Loads `docs/delivery/roster.toml` (or a specified fixture), rejects forbidden permission
//! prose or credential patterns without echoing them, validates every `[[runner]]` and
//! `[[decision]]` row, and checks that every covered assignment resolves to exactly one
//! OPEN-001 question `b` decision covering the runner's operator, model family, and scope.
//!
//! Pre-product CI diagnostic check only: never emits `FPLINE-REF-*` product refusal codes.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use crate::hash::{blake3, is_valid_blake3_digest};
use crate::json::{escape_str as json_str, str_array as json_str_array};
use crate::toml_lite;

const MAX_ROSTER_STRING_LEN: usize = 256;

const CREDENTIAL_PREFIX_MARKERS: &[&str] = &[
    "sk-ant-",
    "sk-proj-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "xoxr-",
    "glpat-",
    "-----begin ",
    "private key-----",
];

const CREDENTIAL_KEYWORD_MARKERS: &[&str] = &[
    "bearer ",
    "api_key",
    "apikey",
    "api-key",
    "secret_key",
    "secret-key",
    "access_token",
    "auth_token",
    "client_secret",
    "password",
    "passwd",
    "private_key",
];

const PERMISSION_PROSE_MARKERS: &[&str] = &[
    "additional rider",
    "restricted parties",
    "restricted party",
    "express prior written permission",
    "notwithstanding any other provision",
    "purported license",
    "derivative works",
    "openai, l.l.c.",
    "anthropic, pbc",
    "hereby grants",
    "permission is hereby",
    "permissions granted by this license",
    "written permission granted",
    "begin pgp",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunnerRow {
    pub(crate) runner_id: String,
    pub(crate) operator: String,
    pub(crate) model_family: String,
    pub(crate) assigned_scope: Vec<String>,
    pub(crate) covered: bool,
    pub(crate) owner_decision_ref: Option<String>,
    pub(crate) recorded_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DecisionRow {
    pub(crate) decision_id: String,
    pub(crate) question: String,
    pub(crate) covered_operators: Vec<String>,
    pub(crate) covered_model_families: Vec<String>,
    pub(crate) covered_scope: Vec<String>,
    pub(crate) recorded_at: String,
    pub(crate) record_digest: String,
    pub(crate) transcriber: Option<String>,
    pub(crate) reviewer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Roster {
    pub(crate) schema: i64,
    pub(crate) runners: Vec<RunnerRow>,
    pub(crate) decisions: Vec<DecisionRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RejectionReason {
    MissingDecisionRef,
    UnknownDecision {
        decision_ref: String,
    },
    AmbiguousDecision {
        decision_ref: String,
        matches: usize,
    },
    WrongQuestion {
        decision_ref: String,
        question: String,
    },
    ExcludedOperator {
        decision_ref: String,
        operator: String,
    },
    ExcludedModelFamily {
        decision_ref: String,
        model_family: String,
    },
    ScopeOutsideDecision {
        decision_ref: String,
        uncovered_scope: Vec<String>,
    },
}

impl RejectionReason {
    pub(crate) fn code(&self) -> &'static str {
        match self {
            Self::MissingDecisionRef => "missing_decision_ref",
            Self::UnknownDecision { .. } => "unknown_decision",
            Self::AmbiguousDecision { .. } => "ambiguous_decision",
            Self::WrongQuestion { .. } => "wrong_question",
            Self::ExcludedOperator { .. } => "excluded_operator",
            Self::ExcludedModelFamily { .. } => "excluded_model_family",
            Self::ScopeOutsideDecision { .. } => "scope_outside_decision",
        }
    }

    pub(crate) fn describe(&self, runner_id: &str) -> String {
        match self {
            Self::MissingDecisionRef => format!(
                "roster_missing_ref: covered runner `{runner_id}` has no `owner_decision_ref`; BD-001 waits under L2-02"
            ),
            Self::UnknownDecision { decision_ref } => format!(
                "roster_unknown_decision: covered runner `{runner_id}` cites `owner_decision_ref = \"{decision_ref}\"` with no matching [[decision]] row"
            ),
            Self::AmbiguousDecision {
                decision_ref,
                matches,
            } => format!(
                "roster_ambiguous_decision: covered runner `{runner_id}` cites `{decision_ref}` matching {matches} [[decision]] rows (expected exactly 1)"
            ),
            Self::WrongQuestion {
                decision_ref,
                question,
            } => format!(
                "roster_wrong_question: covered runner `{runner_id}` cites `{decision_ref}` with question `{question}` (expected question `b` for development/test/CI assignments)"
            ),
            Self::ExcludedOperator {
                decision_ref,
                operator,
            } => format!(
                "roster_excluded_operator: decision `{decision_ref}` does not cover operator `{operator}` for runner `{runner_id}`; BD-001 waits under L2-02"
            ),
            Self::ExcludedModelFamily {
                decision_ref,
                model_family,
            } => format!(
                "roster_excluded_family: decision `{decision_ref}` does not cover model_family `{model_family}` for runner `{runner_id}`; BD-001 waits under L2-02"
            ),
            Self::ScopeOutsideDecision {
                decision_ref,
                uncovered_scope,
            } => format!(
                "roster_scope_outside: decision `{decision_ref}` omits assigned scope {uncovered_scope:?} for runner `{runner_id}`"
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RunnerVerdict {
    AdmittedUncovered,
    AdmittedCovered {
        decision_id: String,
        record_digest: String,
    },
    Rejected(RejectionReason),
}

impl RunnerVerdict {
    pub(crate) fn is_admitted(&self) -> bool {
        matches!(self, Self::AdmittedUncovered | Self::AdmittedCovered { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RosterEvaluation {
    pub(crate) verdicts: BTreeMap<String, RunnerVerdict>,
    pub(crate) admitted: bool,
    pub(crate) diagnostics: Vec<String>,
}

/// Scans raw roster text (including comments, keys, and values) for credentials or licence/permission
/// prose BEFORE parsing. Never echoes offending text or line contents.
pub(crate) fn scan_forbidden_content(raw: &str, file_label: &str) -> Result<(), String> {
    for (idx, line) in raw.lines().enumerate() {
        let line_no = idx + 1;
        let lower = line.to_ascii_lowercase();

        for marker in CREDENTIAL_PREFIX_MARKERS {
            if lower.contains(marker) {
                return Err(format!(
                    "roster_forbidden_content ({file_label}, line {line_no}): credential or key pattern detected (content redacted)"
                ));
            }
        }
        // Check `sk-` followed by >= 16 token-like ASCII characters (API key heuristic).
        if has_sk_token_pattern(&lower) || has_cloud_key_pattern(line) {
            return Err(format!(
                "roster_forbidden_content ({file_label}, line {line_no}): secret token pattern detected (content redacted)"
            ));
        }
        for marker in CREDENTIAL_KEYWORD_MARKERS {
            if lower.contains(marker) {
                return Err(format!(
                    "roster_forbidden_content ({file_label}, line {line_no}): credential keyword detected (content redacted)"
                ));
            }
        }
        for marker in PERMISSION_PROSE_MARKERS {
            if lower.contains(marker) {
                return Err(format!(
                    "roster_forbidden_content ({file_label}, line {line_no}): licence or permission prose detected; permission text must stay outside the roster (content redacted)"
                ));
            }
        }
    }
    Ok(())
}

fn has_sk_token_pattern(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        if &bytes[i..i + 3] == b"sk-" {
            let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            if prev_ok {
                let mut run = 0usize;
                let mut j = i + 3;
                while j < bytes.len()
                    && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'-' || bytes[j] == b'_')
                {
                    run += 1;
                    j += 1;
                }
                if run >= 16 {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

/// Detects cloud API key shapes on the original-case line without false-positiving on
/// ordinary words like `asia-ops` or `eurasia-1`:
/// - AWS access keys: `AKIA` or `ASIA` followed by 16 `[A-Z0-9]` chars
/// - Google API keys: `AIza` followed by 35 `[A-Za-z0-9_-]` chars
fn has_cloud_key_pattern(line: &str) -> bool {
    let b = line.as_bytes();
    let is_word = |c: u8| c.is_ascii_alphanumeric();

    let mut i = 0;
    while i + 4 <= b.len() {
        let prev_ok = i == 0 || !is_word(b[i - 1]);
        if prev_ok {
            if (&b[i..i + 4] == b"AKIA" || &b[i..i + 4] == b"ASIA") && i + 20 <= b.len() {
                let tail_ok = b[i + 4..i + 20]
                    .iter()
                    .all(|&c| c.is_ascii_uppercase() || c.is_ascii_digit());
                let next_ok = i + 20 == b.len() || !is_word(b[i + 20]);
                if tail_ok && next_ok {
                    return true;
                }
            }
            if &b[i..i + 4] == b"AIza" && i + 39 <= b.len() {
                let tail_ok = b[i + 4..i + 39]
                    .iter()
                    .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-');
                let next_ok = i + 39 == b.len() || !is_word(b[i + 39]);
                if tail_ok && next_ok {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn days_in_month(year: u32, month: u32) -> u32 {
    let is_leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if is_leap { 29 } else { 28 },
        _ => 0,
    }
}

/// Validates RFC 3339 UTC timestamp string (`YYYY-MM-DDTHH:MM:SSZ` or fractional seconds ending in `Z`),
/// enforcing exact Gregorian month lengths and leap years.
fn is_valid_utc_rfc3339(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 20 || !s.ends_with('Z') {
        return false;
    }
    if b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return false;
    }
    let digit_positions = [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18];
    if !digit_positions.iter().all(|&p| b[p].is_ascii_digit()) {
        return false;
    }
    let year: u32 = s[0..4].parse().unwrap_or(0);
    let month: u32 = s[5..7].parse().unwrap_or(0);
    let day: u32 = s[8..10].parse().unwrap_or(0);
    let hour: u32 = s[11..13].parse().unwrap_or(99);
    let min: u32 = s[14..16].parse().unwrap_or(99);
    let sec: u32 = s[17..19].parse().unwrap_or(99);
    let max_day = days_in_month(year, month);
    if !(1..=12).contains(&month)
        || max_day == 0
        || !(1..=max_day).contains(&day)
        || hour > 23
        || min > 59
        || sec > 60
    {
        return false;
    }
    let tail = &s[19..s.len() - 1];
    if tail.is_empty() {
        true
    } else if let Some(frac) = tail.strip_prefix('.') {
        !frac.is_empty() && frac.len() <= 9 && frac.bytes().all(|c| c.is_ascii_digit())
    } else {
        false
    }
}

fn check_string_field_bounds(s: &str, field: &str, file_label: &str) -> Result<(), String> {
    if s.len() > MAX_ROSTER_STRING_LEN {
        return Err(format!(
            "roster_forbidden_content ({file_label}): field `{field}` exceeds {MAX_ROSTER_STRING_LEN} bytes; permission prose must stay outside the roster (content redacted)"
        ));
    }
    if s.contains('\n') || s.contains('\r') {
        return Err(format!(
            "roster_forbidden_content ({file_label}): field `{field}` contains newline characters (content redacted)"
        ));
    }
    Ok(())
}

fn get_required_nonempty_str(
    tbl: &BTreeMap<String, toml_lite::Value>,
    key: &str,
    row_kind: &str,
    file_label: &str,
) -> Result<String, String> {
    let Some(val) = tbl.get(key) else {
        return Err(format!(
            "roster_schema_error ({file_label}): {row_kind} missing required field `{key}`"
        ));
    };
    let Some(s) = val.as_str() else {
        return Err(format!(
            "roster_schema_error ({file_label}): {row_kind} field `{key}` must be a string"
        ));
    };
    check_string_field_bounds(s, key, file_label)?;
    if s.trim().is_empty() {
        return Err(format!(
            "roster_schema_error ({file_label}): {row_kind} field `{key}` must be non-empty"
        ));
    }
    Ok(s.to_owned())
}

fn get_required_str_array(
    tbl: &BTreeMap<String, toml_lite::Value>,
    key: &str,
    row_kind: &str,
    file_label: &str,
    require_non_empty: bool,
) -> Result<Vec<String>, String> {
    let Some(val) = tbl.get(key) else {
        return Err(format!(
            "roster_schema_error ({file_label}): {row_kind} missing required array `{key}`"
        ));
    };
    let Some(arr) = val.as_array() else {
        return Err(format!(
            "roster_schema_error ({file_label}): {row_kind} field `{key}` must be an array of strings"
        ));
    };
    if require_non_empty && arr.is_empty() {
        return Err(format!(
            "roster_schema_error ({file_label}): {row_kind} array `{key}` must be non-empty"
        ));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(s) = item.as_str() else {
            return Err(format!(
                "roster_schema_error ({file_label}): {row_kind} array `{key}` must contain only strings"
            ));
        };
        check_string_field_bounds(s, key, file_label)?;
        if s.trim().is_empty() {
            return Err(format!(
                "roster_schema_error ({file_label}): {row_kind} array `{key}` contains empty string"
            ));
        }
        out.push(s.to_owned());
    }
    Ok(out)
}

pub(crate) fn parse_roster_str(raw: &str, file_label: &str) -> Result<Roster, String> {
    // 1. Scan raw content FIRST so secrets/permission prose are rejected without echoing.
    scan_forbidden_content(raw, file_label)?;

    // 2. Parse TOML (parser errors never echo raw values).
    let doc = toml_lite::parse(raw)
        .map_err(|e| format!("roster_parse_error ({file_label}): {e}"))?;

    if doc.had_multiline_string {
        return Err(format!(
            "roster_forbidden_content ({file_label}): multiline string literals are forbidden in roster; permission text must stay outside the roster (content redacted)"
        ));
    }

    for key in doc.root.keys() {
        if !matches!(key.as_str(), "schema" | "runner" | "decision") {
            return Err(format!(
                "roster_schema_error ({file_label}): unexpected top-level key `{key}`"
            ));
        }
    }

    let schema = match doc.root.get("schema") {
        None => 1,
        Some(v) => {
            let Some(n) = v.as_i64() else {
                return Err(format!(
                    "roster_schema_error ({file_label}): `schema` must be integer 1"
                ));
            };
            if n != 1 {
                return Err(format!(
                    "roster_schema_error ({file_label}): unsupported `schema = {n}` (expected 1)"
                ));
            }
            n
        }
    };

    // Parse [[decision]] rows.
    let mut decisions = Vec::new();
    let mut seen_decision_ids = BTreeSet::new();
    if let Some(dec_val) = doc.root.get("decision") {
        let Some(dec_arr) = dec_val.as_array() else {
            return Err(format!(
                "roster_schema_error ({file_label}): `decision` must be an array of tables (`[[decision]]`)"
            ));
        };
        for item in dec_arr {
            let Some(tbl) = item.as_table() else {
                return Err(format!(
                    "roster_schema_error ({file_label}): `[[decision]]` entry must be a table"
                ));
            };
            for key in tbl.keys() {
                if !matches!(
                    key.as_str(),
                    "decision_id"
                        | "question"
                        | "covered_operators"
                        | "covered_model_families"
                        | "covered_scope"
                        | "recorded_at"
                        | "record_digest"
                        | "transcriber"
                        | "reviewer"
                ) {
                    return Err(format!(
                        "roster_schema_error ({file_label}): unexpected key `{key}` in `[[decision]]`"
                    ));
                }
            }

            let decision_id =
                get_required_nonempty_str(tbl, "decision_id", "[[decision]]", file_label)?;
            if !seen_decision_ids.insert(decision_id.clone()) {
                return Err(format!(
                    "roster_duplicate_decision ({file_label}): duplicate `decision_id` `{decision_id}`"
                ));
            }
            let question = get_required_nonempty_str(tbl, "question", "[[decision]]", file_label)?;
            if !matches!(question.as_str(), "a" | "b" | "c") {
                return Err(format!(
                    "roster_schema_error ({file_label}): [[decision]] `{decision_id}` has invalid `question = \"{question}\"` (expected `a`, `b`, or `c`)"
                ));
            }
            let covered_operators = get_required_str_array(
                tbl,
                "covered_operators",
                "[[decision]]",
                file_label,
                false,
            )?;
            let covered_model_families = get_required_str_array(
                tbl,
                "covered_model_families",
                "[[decision]]",
                file_label,
                false,
            )?;
            let covered_scope =
                get_required_str_array(tbl, "covered_scope", "[[decision]]", file_label, false)?;
            let recorded_at =
                get_required_nonempty_str(tbl, "recorded_at", "[[decision]]", file_label)?;
            if !is_valid_utc_rfc3339(&recorded_at) {
                return Err(format!(
                    "roster_schema_error ({file_label}): [[decision]] `{decision_id}` `recorded_at` must be UTC RFC 3339 (`...Z`)"
                ));
            }
            let record_digest =
                get_required_nonempty_str(tbl, "record_digest", "[[decision]]", file_label)?;
            if !is_valid_blake3_digest(&record_digest) {
                return Err(format!(
                    "roster_schema_error ({file_label}): [[decision]] `{decision_id}` `record_digest` must be `blake3:<64 lowercase hex>`"
                ));
            }

            let transcriber = match tbl.get("transcriber") {
                None => None,
                Some(v) => {
                    let Some(s) = v.as_str() else {
                        return Err(format!(
                            "roster_schema_error ({file_label}): [[decision]] `{decision_id}` `transcriber` must be a string"
                        ));
                    };
                    check_string_field_bounds(s, "transcriber", file_label)?;
                    if s.trim().is_empty() {
                        return Err(format!(
                            "roster_schema_error ({file_label}): [[decision]] `{decision_id}` `transcriber` must be non-empty"
                        ));
                    }
                    Some(s.to_owned())
                }
            };
            let reviewer = match tbl.get("reviewer") {
                None => None,
                Some(v) => {
                    let Some(s) = v.as_str() else {
                        return Err(format!(
                            "roster_schema_error ({file_label}): [[decision]] `{decision_id}` `reviewer` must be a string"
                        ));
                    };
                    check_string_field_bounds(s, "reviewer", file_label)?;
                    if s.trim().is_empty() {
                        return Err(format!(
                            "roster_schema_error ({file_label}): [[decision]] `{decision_id}` `reviewer` must be non-empty"
                        ));
                    }
                    Some(s.to_owned())
                }
            };
            if let (Some(t), Some(r)) = (&transcriber, &reviewer)
                && t == r
            {
                return Err(format!(
                    "roster_reviewer_not_independent ({file_label}): [[decision]] `{decision_id}` reviewer must differ from transcriber"
                ));
            }

            decisions.push(DecisionRow {
                decision_id,
                question,
                covered_operators,
                covered_model_families,
                covered_scope,
                recorded_at,
                record_digest,
                transcriber,
                reviewer,
            });
        }
    }

    // Parse [[runner]] rows.
    let Some(runner_val) = doc.root.get("runner") else {
        return Err(format!(
            "roster_empty ({file_label}): roster must contain at least one `[[runner]]` row"
        ));
    };
    let Some(runner_arr) = runner_val.as_array() else {
        return Err(format!(
            "roster_schema_error ({file_label}): `runner` must be an array of tables (`[[runner]]`)"
        ));
    };
    if runner_arr.is_empty() {
        return Err(format!(
            "roster_empty ({file_label}): roster must contain at least one `[[runner]]` row"
        ));
    }

    let mut runners = Vec::with_capacity(runner_arr.len());
    let mut seen_runner_ids = BTreeSet::new();
    for item in runner_arr {
        let Some(tbl) = item.as_table() else {
            return Err(format!(
                "roster_schema_error ({file_label}): `[[runner]]` entry must be a table"
            ));
        };
        for key in tbl.keys() {
            if !matches!(
                key.as_str(),
                "runner_id"
                    | "operator"
                    | "model_family"
                    | "assigned_scope"
                    | "covered"
                    | "owner_decision_ref"
                    | "recorded_at"
            ) {
                return Err(format!(
                    "roster_schema_error ({file_label}): unexpected key `{key}` in `[[runner]]`"
                ));
            }
        }

        let runner_id = get_required_nonempty_str(tbl, "runner_id", "[[runner]]", file_label)?;
        if !seen_runner_ids.insert(runner_id.clone()) {
            return Err(format!(
                "roster_duplicate_runner ({file_label}): duplicate `runner_id` `{runner_id}`"
            ));
        }
        let operator = get_required_nonempty_str(tbl, "operator", "[[runner]]", file_label)?;
        let model_family =
            get_required_nonempty_str(tbl, "model_family", "[[runner]]", file_label)?;
        let assigned_scope =
            get_required_str_array(tbl, "assigned_scope", "[[runner]]", file_label, true)?;
        let Some(covered) = tbl.get("covered").and_then(toml_lite::Value::as_bool) else {
            return Err(format!(
                "roster_schema_error ({file_label}): [[runner]] `{runner_id}` missing boolean `covered`"
            ));
        };
        let owner_decision_ref = match tbl.get("owner_decision_ref") {
            None => None,
            Some(v) => {
                let Some(s) = v.as_str() else {
                    return Err(format!(
                        "roster_schema_error ({file_label}): [[runner]] `{runner_id}` `owner_decision_ref` must be a string"
                    ));
                };
                check_string_field_bounds(s, "owner_decision_ref", file_label)?;
                if s.trim().is_empty() {
                    return Err(format!(
                        "roster_schema_error ({file_label}): [[runner]] `{runner_id}` `owner_decision_ref` must be non-empty when present"
                    ));
                }
                Some(s.to_owned())
            }
        };
        let recorded_at =
            get_required_nonempty_str(tbl, "recorded_at", "[[runner]]", file_label)?;
        if !is_valid_utc_rfc3339(&recorded_at) {
            return Err(format!(
                "roster_schema_error ({file_label}): [[runner]] `{runner_id}` `recorded_at` must be UTC RFC 3339 (`...Z`)"
            ));
        }

        runners.push(RunnerRow {
            runner_id,
            operator,
            model_family,
            assigned_scope,
            covered,
            owner_decision_ref,
            recorded_at,
        });
    }

    Ok(Roster {
        schema,
        runners,
        decisions,
    })
}

/// Pure, stateless, order-independent per-runner coverage check.
/// Always recomputes fresh from `(runner, decisions)` with no verdict caching.
pub(crate) fn evaluate_runner(runner: &RunnerRow, decisions: &[DecisionRow]) -> RunnerVerdict {
    if !runner.covered {
        return RunnerVerdict::AdmittedUncovered;
    }

    let Some(ref_id) = runner
        .owner_decision_ref
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    else {
        return RunnerVerdict::Rejected(RejectionReason::MissingDecisionRef);
    };

    let matching: Vec<&DecisionRow> = decisions
        .iter()
        .filter(|d| d.decision_id == ref_id)
        .collect();

    if matching.is_empty() {
        return RunnerVerdict::Rejected(RejectionReason::UnknownDecision {
            decision_ref: ref_id.to_owned(),
        });
    }
    if matching.len() > 1 {
        return RunnerVerdict::Rejected(RejectionReason::AmbiguousDecision {
            decision_ref: ref_id.to_owned(),
            matches: matching.len(),
        });
    }

    let decision = matching[0];

    if decision.question != "b" {
        return RunnerVerdict::Rejected(RejectionReason::WrongQuestion {
            decision_ref: decision.decision_id.clone(),
            question: decision.question.clone(),
        });
    }

    if !decision
        .covered_operators
        .iter()
        .any(|op| op == &runner.operator)
    {
        return RunnerVerdict::Rejected(RejectionReason::ExcludedOperator {
            decision_ref: decision.decision_id.clone(),
            operator: runner.operator.clone(),
        });
    }

    if !decision
        .covered_model_families
        .iter()
        .any(|fam| fam == &runner.model_family)
    {
        return RunnerVerdict::Rejected(RejectionReason::ExcludedModelFamily {
            decision_ref: decision.decision_id.clone(),
            model_family: runner.model_family.clone(),
        });
    }

    let mut uncovered_scope: Vec<String> = runner
        .assigned_scope
        .iter()
        .filter(|scope| !decision.covered_scope.iter().any(|ds| ds == *scope))
        .cloned()
        .collect();
    uncovered_scope.sort();
    uncovered_scope.dedup();
    if !uncovered_scope.is_empty() {
        return RunnerVerdict::Rejected(RejectionReason::ScopeOutsideDecision {
            decision_ref: decision.decision_id.clone(),
            uncovered_scope,
        });
    }

    RunnerVerdict::AdmittedCovered {
        decision_id: decision.decision_id.clone(),
        record_digest: decision.record_digest.clone(),
    }
}

/// Evaluates every runner in a parsed roster independently and deterministically.
/// Verdicts are keyed by `runner_id` in a `BTreeMap`, so row ordering never alters verdicts.
pub(crate) fn evaluate_roster(roster: &Roster) -> RosterEvaluation {
    let mut verdicts = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let mut admitted = true;

    for runner in &roster.runners {
        let verdict = evaluate_runner(runner, &roster.decisions);
        if !verdict.is_admitted() {
            admitted = false;
            if let RunnerVerdict::Rejected(ref reason) = verdict {
                diagnostics.push(reason.describe(&runner.runner_id));
            }
        }
        verdicts.insert(runner.runner_id.clone(), verdict);
    }

    // Sort diagnostics by message for deterministic output independent of row order.
    diagnostics.sort();

    RosterEvaluation {
        verdicts,
        admitted,
        diagnostics,
    }
}

/// Renders a deterministic JSON receipt suitable for CELL-DEC (BD-026) import, preserving
/// `owner_decision_ref` and `[[decision]]` rows verbatim.
pub(crate) fn render_receipt_json(
    roster: &Roster,
    eval: &RosterEvaluation,
    roster_digest: &str,
) -> String {
    let mut decisions_sorted: Vec<&DecisionRow> = roster.decisions.iter().collect();
    decisions_sorted.sort_by(|a, b| a.decision_id.cmp(&b.decision_id));

    let mut runners_sorted: Vec<&RunnerRow> = roster.runners.iter().collect();
    runners_sorted.sort_by(|a, b| a.runner_id.cmp(&b.runner_id));

    let decisions_json: Vec<String> = decisions_sorted
        .iter()
        .map(|d| {
            format!(
                "{{\"decision_id\":{},\"question\":{},\"covered_operators\":{},\"covered_model_families\":{},\"covered_scope\":{},\"recorded_at\":{},\"record_digest\":{}}}",
                json_str(&d.decision_id),
                json_str(&d.question),
                json_str_array(&d.covered_operators),
                json_str_array(&d.covered_model_families),
                json_str_array(&d.covered_scope),
                json_str(&d.recorded_at),
                json_str(&d.record_digest),
            )
        })
        .collect();

    let runners_json: Vec<String> = runners_sorted
        .iter()
        .map(|r| {
            let verdict_str = match eval.verdicts.get(&r.runner_id) {
                Some(RunnerVerdict::AdmittedUncovered) => "admitted_uncovered".to_owned(),
                Some(RunnerVerdict::AdmittedCovered { .. }) => "admitted_covered".to_owned(),
                Some(RunnerVerdict::Rejected(reason)) => format!("rejected:{}", reason.code()),
                None => "rejected:missing".to_owned(),
            };
            let odr_json = match &r.owner_decision_ref {
                Some(v) => json_str(v),
                None => "null".to_owned(),
            };
            format!(
                "{{\"runner_id\":{},\"operator\":{},\"model_family\":{},\"assigned_scope\":{},\"covered\":{},\"owner_decision_ref\":{},\"recorded_at\":{},\"verdict\":{}}}",
                json_str(&r.runner_id),
                json_str(&r.operator),
                json_str(&r.model_family),
                json_str_array(&r.assigned_scope),
                r.covered,
                odr_json,
                json_str(&r.recorded_at),
                json_str(&verdict_str),
            )
        })
        .collect();

    let diag_json: Vec<String> = eval.diagnostics.iter().map(|d| json_str(d)).collect();

    format!(
        "{{\"schema\":{},\"status\":{},\"roster_digest\":{},\"decisions\":[{}],\"runners\":[{}],\"diagnostics\":[{}]}}",
        roster.schema,
        json_str(if eval.admitted { "admitted" } else { "rejected" }),
        json_str(roster_digest),
        decisions_json.join(","),
        runners_json.join(","),
        diag_json.join(","),
    )
}

pub fn run(args: &[String]) -> ExitCode {
    let mut roster_path = PathBuf::from("docs/delivery/roster.toml");
    let mut positional_seen = false;
    let mut json_out = false;
    let mut export_cell_dec: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-roster [path] [--json] [--export-cell-dec <path>]");
                eprintln!();
                eprintln!("Checks `docs/delivery/roster.toml` (or [path]) under OPEN-001 (b) / L2-02.");
                eprintln!("Emits CI diagnostics only (no FPLINE-REF product refusal codes).");
                return ExitCode::SUCCESS;
            }
            "--json" => {
                json_out = true;
            }
            "--export-cell-dec" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    eprintln!("check-roster: --export-cell-dec requires a file path");
                    return ExitCode::from(2);
                };
                export_cell_dec = Some(PathBuf::from(p));
            }
            arg if arg.starts_with('-') => {
                eprintln!("check-roster: unknown option `{arg}`");
                return ExitCode::from(2);
            }
            path_arg => {
                if positional_seen {
                    eprintln!("check-roster: unexpected extra positional argument `{path_arg}`");
                    return ExitCode::from(2);
                }
                roster_path = PathBuf::from(path_arg);
                positional_seen = true;
            }
        }
        i += 1;
    }

    let label = roster_path.display().to_string();
    let raw_bytes = match fs::read(&roster_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("check-roster: FAIL: cannot read `{label}`: {e}");
            return ExitCode::FAILURE;
        }
    };
    let roster_digest = blake3::prefixed_digest(&raw_bytes);
    let raw_str = match std::str::from_utf8(&raw_bytes) {
        Ok(s) => s,
        Err(_) => {
            eprintln!("check-roster: FAIL: roster `{label}` is not valid UTF-8");
            return ExitCode::FAILURE;
        }
    };

    let roster = match parse_roster_str(raw_str, &label) {
        Ok(r) => r,
        Err(err) => {
            if json_out {
                println!(
                    "{{\"status\":\"rejected\",\"roster_digest\":{},\"diagnostics\":[{}]}}",
                    json_str(&roster_digest),
                    json_str(&err)
                );
            }
            eprintln!("check-roster: FAIL: {err}");
            return ExitCode::FAILURE;
        }
    };

    let eval = evaluate_roster(&roster);
    let receipt_json = render_receipt_json(&roster, &eval, &roster_digest);

    if let Some(export_path) = export_cell_dec {
        if let Some(parent) = export_path.parent()
            && !parent.as_os_str().is_empty()
            && let Err(e) = fs::create_dir_all(parent)
        {
            eprintln!(
                "check-roster: FAIL: cannot create export directory {}: {e}",
                parent.display()
            );
            return ExitCode::FAILURE;
        }
        if let Err(e) = fs::write(&export_path, format!("{receipt_json}\n")) {
            eprintln!(
                "check-roster: FAIL: cannot write CELL-DEC export {}: {e}",
                export_path.display()
            );
            return ExitCode::FAILURE;
        }
    }

    if json_out {
        println!("{receipt_json}");
    } else if eval.admitted {
        let covered_count = roster.runners.iter().filter(|r| r.covered).count();
        let uncovered_count = roster.runners.len() - covered_count;
        println!(
            "check-roster: ADMITTED ({label}, digest={roster_digest}, runners={} [covered={covered_count}, uncovered={uncovered_count}], decisions={})",
            roster.runners.len(),
            roster.decisions.len()
        );
    } else {
        for d in &eval.diagnostics {
            eprintln!("check-roster: REJECTED: {d}");
        }
    }

    if eval.admitted {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const SAMPLE_DIGEST: &str =
        "blake3:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn fixture_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits under workspace root")
            .join("data/fixtures/bd-001")
            .join(name)
    }

    fn load_fixture(name: &str) -> Roster {
        let p = fixture_path(name);
        let raw = fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        parse_roster_str(&raw, &p.display().to_string())
            .unwrap_or_else(|e| panic!("parse {}: {e}", p.display()))
    }

    fn assert_no_product_refusal_code(eval: &RosterEvaluation) {
        for d in &eval.diagnostics {
            assert!(
                !d.contains("FPLINE-REF-"),
                "BD-001 roster diagnostic must not emit product refusal code: {d}"
            );
        }
    }

    // ------------------------------------------------------------------------
    // Required BD-001 unit tests
    // ------------------------------------------------------------------------

    #[test]
    fn roster_covered_ok() {
        let roster = load_fixture("roster-covered.toml");
        let eval = evaluate_roster(&roster);
        assert!(eval.admitted, "expected admitted, got {:?}", eval.diagnostics);
        assert!(eval.diagnostics.is_empty());
        assert_eq!(
            eval.verdicts.get("claude-pane-3"),
            Some(&RunnerVerdict::AdmittedCovered {
                decision_id: "odr_open_001_b_fixture_01".to_owned(),
                record_digest:
                    "blake3:1111111111111111111111111111111111111111111111111111111111111111"
                        .to_owned(),
            })
        );
    }

    #[test]
    fn roster_missing_ref() {
        let roster = load_fixture("roster-uncovered.toml");
        let eval = evaluate_roster(&roster);
        assert!(!eval.admitted, "covered runner without owner_decision_ref must be rejected");
        assert_no_product_refusal_code(&eval);
        assert_eq!(
            eval.verdicts.get("claude-pane-uncovered"),
            Some(&RunnerVerdict::Rejected(RejectionReason::MissingDecisionRef))
        );
    }

    #[test]
    fn roster_excluded_family() {
        let roster = load_fixture("roster-excluded.toml");
        let eval = evaluate_roster(&roster);
        assert!(!eval.admitted, "claude runner under human-only decision must be rejected");
        assert_no_product_refusal_code(&eval);
        assert_eq!(
            eval.verdicts.get("claude-pane-excluded"),
            Some(&RunnerVerdict::Rejected(RejectionReason::ExcludedModelFamily {
                decision_ref: "odr_open_001_b_human_only".to_owned(),
                model_family: "claude".to_owned(),
            }))
        );
        assert!(eval.diagnostics.iter().any(|d| d.contains("L2-02")));
    }

    #[test]
    fn roster_unknown_decision() {
        let roster = load_fixture("roster-unknown-decision.toml");
        let eval = evaluate_roster(&roster);
        assert!(!eval.admitted, "unknown owner_decision_ref must be rejected");
        assert_no_product_refusal_code(&eval);
        assert_eq!(
            eval.verdicts.get("codex-pane-unknown"),
            Some(&RunnerVerdict::Rejected(RejectionReason::UnknownDecision {
                decision_ref: "odr_open_001_b_nonexistent".to_owned(),
            }))
        );
    }

    #[test]
    fn roster_wrong_question() {
        let roster = load_fixture("roster-wrong-question.toml");
        let eval = evaluate_roster(&roster);
        assert!(!eval.admitted, "question (a) decision must be rejected for development work");
        assert_no_product_refusal_code(&eval);
        assert_eq!(
            eval.verdicts.get("claude-pane-wrong-q"),
            Some(&RunnerVerdict::Rejected(RejectionReason::WrongQuestion {
                decision_ref: "odr_open_001_a_gym_eval".to_owned(),
                question: "a".to_owned(),
            }))
        );

        // Also explicitly verify question (c) is rejected.
        let mut q_c = roster;
        q_c.decisions[0].question = "c".to_owned();
        let eval_c = evaluate_roster(&q_c);
        assert!(!eval_c.admitted, "question (c) decision must be rejected for development work");
        assert_no_product_refusal_code(&eval_c);
        assert_eq!(
            eval_c.verdicts.get("claude-pane-wrong-q"),
            Some(&RunnerVerdict::Rejected(RejectionReason::WrongQuestion {
                decision_ref: "odr_open_001_a_gym_eval".to_owned(),
                question: "c".to_owned(),
            }))
        );
    }

    #[test]
    fn roster_scope_outside() {
        let roster = load_fixture("roster-scope-outside.toml");
        let eval = evaluate_roster(&roster);
        assert!(!eval.admitted, "assigned scope BD-022 outside decision must be rejected");
        assert_no_product_refusal_code(&eval);
        assert_eq!(
            eval.verdicts.get("claude-pane-scope"),
            Some(&RunnerVerdict::Rejected(RejectionReason::ScopeOutsideDecision {
                decision_ref: "odr_open_001_b_bd001_only".to_owned(),
                uncovered_scope: vec!["BD-022".to_owned()],
            }))
        );
    }

    // ------------------------------------------------------------------------
    // Negative tests (CI diagnostics only, zero secret/permission echo)
    // ------------------------------------------------------------------------

    #[test]
    fn neg_permission_text_and_credentials_not_echoed() {
        // Construct synthetic payloads dynamically so no raw credential literal sits in source.
        let fake_secret = ["sk-", "ant-", "api03-SYNTHETIC9876543210ABCDEF"].concat();
        let roster_with_secret = format!(
            r#"
schema = 1
# leaked token: {fake_secret}
[[runner]]
runner_id = "r1"
operator = "owner"
model_family = "gemini"
assigned_scope = ["BD-001"]
covered = false
recorded_at = "2026-11-29T19:45:00Z"
"#
        );
        let err_secret = parse_roster_str(&roster_with_secret, "secret.toml")
            .expect_err("pasted credential must be rejected");
        assert!(!err_secret.contains("FPLINE-REF-"));
        assert!(
            !err_secret.contains(&fake_secret),
            "diagnostic must NEVER echo pasted credential: {err_secret}"
        );
        assert!(err_secret.contains("content redacted"));
        assert!(
            err_secret.contains("credential or key pattern detected")
                || err_secret.contains("secret token pattern detected"),
            "expected credential/secret detector diagnostic, got: {err_secret}"
        );
        assert!(!err_secret.contains("licence or permission prose"));

        let fake_pem = ["-----BEGIN ", "RSA PRIVATE KEY-----"].concat();
        let roster_with_pem = format!(
            r#"
schema = 1
[[runner]]
runner_id = "r1"
operator = "{fake_pem}"
model_family = "gemini"
assigned_scope = ["BD-001"]
covered = false
recorded_at = "2026-11-29T19:45:00Z"
"#
        );
        let err_pem = parse_roster_str(&roster_with_pem, "pem.toml")
            .expect_err("pasted private key header must be rejected");
        assert!(err_pem.contains("credential or key pattern detected"), "got: {err_pem}");
        assert!(!err_pem.contains(&fake_pem));
        assert!(!err_pem.contains("FPLINE-REF-"));

        let permission_phrase =
            "express prior written permission granted to Restricted Parties for Derivative Works";
        let roster_with_perm = format!(
            r#"
schema = 1
[[runner]]
runner_id = "r1"
operator = "owner"
model_family = "claude"
assigned_scope = ["{permission_phrase}"]
covered = false
recorded_at = "2026-11-29T19:45:00Z"
"#
        );
        let err_perm = parse_roster_str(&roster_with_perm, "perm.toml")
            .expect_err("pasted permission text must be rejected");
        assert!(!err_perm.contains("FPLINE-REF-"));
        assert!(
            !err_perm.contains(permission_phrase),
            "diagnostic must NEVER echo pasted permission text: {err_perm}"
        );
        assert!(err_perm.contains("content redacted"));
        assert!(
            err_perm.contains("licence or permission prose detected"),
            "expected permission prose diagnostic, got: {err_perm}"
        );
        assert!(!err_perm.contains("credential or key pattern"));
        assert!(!err_perm.contains("secret token pattern"));

        // Multiline string blob must also be rejected without echoing.
        let unique_blob = "UNIQUE_MULTILINE_BLOB_NEVER_ECHO_7741";
        let roster_multiline = format!(
            "schema = 1\n[[runner]]\nrunner_id = \"r1\"\noperator = \"\"\"\n{unique_blob}\n\"\"\"\nmodel_family = \"human\"\nassigned_scope = [\"BD-001\"]\ncovered = false\nrecorded_at = \"2026-11-29T19:45:00Z\"\n"
        );
        let err_ml = parse_roster_str(&roster_multiline, "multiline.toml")
            .expect_err("multiline string must be rejected");
        assert!(!err_ml.contains(unique_blob));
        assert!(!err_ml.contains("FPLINE-REF-"));
    }

    #[test]
    fn roster_transcriber_reviewer_independence() {
        let same_person = format!(
            r#"
schema = 1
[[decision]]
decision_id = "odr_1"
question = "b"
covered_operators = ["owner"]
covered_model_families = ["claude"]
covered_scope = ["BD-022"]
recorded_at = "2026-11-29T19:45:00Z"
record_digest = "{SAMPLE_DIGEST}"
transcriber = "alice"
reviewer = "alice"

[[runner]]
runner_id = "r1"
operator = "owner"
model_family = "claude"
assigned_scope = ["BD-022"]
covered = true
owner_decision_ref = "odr_1"
recorded_at = "2026-11-29T19:45:00Z"
"#
        );
        let err = parse_roster_str(&same_person, "self-review.toml")
            .expect_err("same transcriber and reviewer must be rejected");
        assert!(err.contains("roster_reviewer_not_independent"));
        assert!(!err.contains("FPLINE-REF-"));
    }

    // ------------------------------------------------------------------------
    // Property & metamorphic invariants (BD-001)
    // ------------------------------------------------------------------------

    struct SplitMix64(u64);
    impl SplitMix64 {
        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        fn shuffle<T>(&mut self, slice: &mut [T]) {
            for i in (1..slice.len()).rev() {
                let j = (self.next_u64() as usize) % (i + 1);
                slice.swap(i, j);
            }
        }
    }

    fn synthetic_roster() -> Roster {
        Roster {
            schema: 1,
            decisions: vec![
                DecisionRow {
                    decision_id: "odr_b_full".to_owned(),
                    question: "b".to_owned(),
                    covered_operators: vec!["owner".to_owned(), "ci-bot".to_owned()],
                    covered_model_families: vec![
                        "claude".to_owned(),
                        "gemini".to_owned(),
                        "human".to_owned(),
                    ],
                    covered_scope: vec![
                        "BD-001".to_owned(),
                        "BD-022".to_owned(),
                        "BD-025".to_owned(),
                    ],
                    recorded_at: "2026-11-29T19:00:00Z".to_owned(),
                    record_digest: SAMPLE_DIGEST.to_owned(),
                    transcriber: Some("owner".to_owned()),
                    reviewer: Some("counsel".to_owned()),
                },
                DecisionRow {
                    decision_id: "odr_b_human".to_owned(),
                    question: "b".to_owned(),
                    covered_operators: vec!["owner".to_owned()],
                    covered_model_families: vec!["human".to_owned()],
                    covered_scope: vec!["BD-001".to_owned()],
                    recorded_at: "2026-11-29T19:00:00Z".to_owned(),
                    record_digest: SAMPLE_DIGEST.to_owned(),
                    transcriber: None,
                    reviewer: None,
                },
                DecisionRow {
                    decision_id: "odr_a_eval".to_owned(),
                    question: "a".to_owned(),
                    covered_operators: vec!["owner".to_owned()],
                    covered_model_families: vec!["claude".to_owned()],
                    covered_scope: vec!["BD-022".to_owned()],
                    recorded_at: "2026-11-29T19:00:00Z".to_owned(),
                    record_digest: SAMPLE_DIGEST.to_owned(),
                    transcriber: None,
                    reviewer: None,
                },
            ],
            runners: vec![
                RunnerRow {
                    runner_id: "r-ok-covered".to_owned(),
                    operator: "owner".to_owned(),
                    model_family: "claude".to_owned(),
                    assigned_scope: vec!["BD-022".to_owned()],
                    covered: true,
                    owner_decision_ref: Some("odr_b_full".to_owned()),
                    recorded_at: "2026-11-29T19:05:00Z".to_owned(),
                },
                RunnerRow {
                    runner_id: "r-ok-uncovered".to_owned(),
                    operator: "owner".to_owned(),
                    model_family: "gemini".to_owned(),
                    assigned_scope: vec!["BD-001".to_owned()],
                    covered: false,
                    owner_decision_ref: None,
                    recorded_at: "2026-11-29T19:05:00Z".to_owned(),
                },
                RunnerRow {
                    runner_id: "r-missing-ref".to_owned(),
                    operator: "owner".to_owned(),
                    model_family: "codex-gpt".to_owned(),
                    assigned_scope: vec!["BD-022".to_owned()],
                    covered: true,
                    owner_decision_ref: None,
                    recorded_at: "2026-11-29T19:05:00Z".to_owned(),
                },
                RunnerRow {
                    runner_id: "r-excluded-fam".to_owned(),
                    operator: "owner".to_owned(),
                    model_family: "claude".to_owned(),
                    assigned_scope: vec!["BD-001".to_owned()],
                    covered: true,
                    owner_decision_ref: Some("odr_b_human".to_owned()),
                    recorded_at: "2026-11-29T19:05:00Z".to_owned(),
                },
                RunnerRow {
                    runner_id: "r-wrong-q".to_owned(),
                    operator: "owner".to_owned(),
                    model_family: "claude".to_owned(),
                    assigned_scope: vec!["BD-022".to_owned()],
                    covered: true,
                    owner_decision_ref: Some("odr_a_eval".to_owned()),
                    recorded_at: "2026-11-29T19:05:00Z".to_owned(),
                },
                RunnerRow {
                    runner_id: "r-scope-out".to_owned(),
                    operator: "owner".to_owned(),
                    model_family: "human".to_owned(),
                    assigned_scope: vec!["BD-001".to_owned(), "BD-099".to_owned()],
                    covered: true,
                    owner_decision_ref: Some("odr_b_full".to_owned()),
                    recorded_at: "2026-11-29T19:05:00Z".to_owned(),
                },
                RunnerRow {
                    runner_id: "r-unknown".to_owned(),
                    operator: "owner".to_owned(),
                    model_family: "gemini".to_owned(),
                    assigned_scope: vec!["BD-022".to_owned()],
                    covered: true,
                    owner_decision_ref: Some("odr_missing".to_owned()),
                    recorded_at: "2026-11-29T19:05:00Z".to_owned(),
                },
            ],
        }
    }

    #[test]
    fn prop_roster_row_order_invariant() {
        let base = synthetic_roster();
        let base_eval = evaluate_roster(&base);
        let mut rng = SplitMix64(0xBD00_0001_0000_0001);

        for _ in 0..64 {
            let mut permuted = base.clone();
            rng.shuffle(&mut permuted.runners);
            rng.shuffle(&mut permuted.decisions);
            let perm_eval = evaluate_roster(&permuted);
            assert_eq!(perm_eval.verdicts, base_eval.verdicts);
            assert_eq!(perm_eval.admitted, base_eval.admitted);
            assert_eq!(perm_eval.diagnostics, base_eval.diagnostics);
        }
    }

    #[test]
    fn prop_roster_fresh_match_on_mutation() {
        let base = synthetic_roster();
        let decs = &base.decisions;
        let mut runner = base.runners[0].clone();

        // Initially admitted.
        assert!(evaluate_runner(&runner, decs).is_admitted());

        // Mutating model_family to an excluded family must be re-matched fresh (never cached).
        runner.model_family = "codex-gpt".to_owned();
        assert_eq!(
            evaluate_runner(&runner, decs),
            RunnerVerdict::Rejected(RejectionReason::ExcludedModelFamily {
                decision_ref: "odr_b_full".to_owned(),
                model_family: "codex-gpt".to_owned(),
            })
        );

        // Restoring model_family and mutating operator must re-match fresh.
        runner.model_family = "claude".to_owned();
        assert!(evaluate_runner(&runner, decs).is_admitted());
        runner.operator = "third-party".to_owned();
        assert_eq!(
            evaluate_runner(&runner, decs),
            RunnerVerdict::Rejected(RejectionReason::ExcludedOperator {
                decision_ref: "odr_b_full".to_owned(),
                operator: "third-party".to_owned(),
            })
        );

        // Restoring operator and mutating assigned_scope must re-match fresh.
        runner.operator = "owner".to_owned();
        assert!(evaluate_runner(&runner, decs).is_admitted());
        runner.assigned_scope.push("BD-099".to_owned());
        assert_eq!(
            evaluate_runner(&runner, decs),
            RunnerVerdict::Rejected(RejectionReason::ScopeOutsideDecision {
                decision_ref: "odr_b_full".to_owned(),
                uncovered_scope: vec!["BD-099".to_owned()],
            })
        );
    }

    #[test]
    fn prop_roster_adding_uncovered_runner_non_interference() {
        let base = synthetic_roster();
        let base_eval = evaluate_roster(&base);

        let mut extended = base.clone();
        for idx in 0..16 {
            extended.runners.push(RunnerRow {
                runner_id: format!("uncovered-extra-{idx}"),
                operator: if idx % 2 == 0 {
                    "owner".to_owned()
                } else {
                    "contractor".to_owned()
                },
                model_family: match idx % 4 {
                    0 => "gemini",
                    1 => "claude",
                    2 => "codex-gpt",
                    _ => "human",
                }
                .to_owned(),
                assigned_scope: vec![format!("uncovered-scope-{idx}")],
                covered: false,
                owner_decision_ref: None,
                recorded_at: "2026-11-29T19:10:00Z".to_owned(),
            });

            let ext_eval = evaluate_roster(&extended);
            for (runner_id, expected_verdict) in &base_eval.verdicts {
                assert_eq!(
                    ext_eval.verdicts.get(runner_id),
                    Some(expected_verdict),
                    "adding uncovered runner changed verdict for `{runner_id}`"
                );
            }
            assert_eq!(
                ext_eval.verdicts.get(&format!("uncovered-extra-{idx}")),
                Some(&RunnerVerdict::AdmittedUncovered)
            );
        }
    }

    #[test]
    fn prop_roster_narrowing_decision_monotone() {
        let base = synthetic_roster();
        let base_eval = evaluate_roster(&base);
        let mut rng = SplitMix64(0xBD00_0001_0000_0004);

        for _ in 0..128 {
            let mut narrowed = base.clone();
            for dec in &mut narrowed.decisions {
                if !dec.covered_operators.is_empty() && (rng.next_u64() & 1) == 0 {
                    let drop_idx = (rng.next_u64() as usize) % dec.covered_operators.len();
                    dec.covered_operators.remove(drop_idx);
                }
                if !dec.covered_model_families.is_empty() && (rng.next_u64() & 1) == 0 {
                    let drop_idx = (rng.next_u64() as usize) % dec.covered_model_families.len();
                    dec.covered_model_families.remove(drop_idx);
                }
                if !dec.covered_scope.is_empty() && (rng.next_u64() & 1) == 0 {
                    let drop_idx = (rng.next_u64() as usize) % dec.covered_scope.len();
                    dec.covered_scope.remove(drop_idx);
                }
            }

            let narrowed_eval = evaluate_roster(&narrowed);
            for (runner_id, before) in &base_eval.verdicts {
                let after = narrowed_eval
                    .verdicts
                    .get(runner_id)
                    .expect("runner present after narrowing");
                if !before.is_admitted() {
                    assert!(
                        !after.is_admitted(),
                        "narrowing a decision admitted previously rejected runner `{runner_id}`"
                    );
                }
            }
        }
    }

    #[test]
    fn cell_dec_export_preserves_decision_ref_verbatim() {
        let roster = load_fixture("roster-covered.toml");
        let eval = evaluate_roster(&roster);
        let json = render_receipt_json(&roster, &eval, SAMPLE_DIGEST);
        assert!(json.contains("\"owner_decision_ref\":\"odr_open_001_b_fixture_01\""));
        assert!(json.contains("\"decision_id\":\"odr_open_001_b_fixture_01\""));
        assert!(json.contains("\"status\":\"admitted\""));
    }

    #[test]
    fn live_delivery_roster_is_valid_and_honest() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits under workspace root");
        let live_path = repo_root.join("docs/delivery/roster.toml");
        let raw = fs::read_to_string(&live_path).expect("docs/delivery/roster.toml must exist");
        let roster = parse_roster_str(&raw, &live_path.display().to_string())
            .expect("docs/delivery/roster.toml must parse cleanly");
        let eval = evaluate_roster(&roster);
        assert!(
            eval.admitted,
            "live roster with uncovered runners must pass check-roster: {:?}",
            eval.diagnostics
        );
        // Verify every runner has operator and model_family, and no covered runner lacks a decision.
        assert!(roster.runners.len() >= 7);
        for runner in &roster.runners {
            assert!(!runner.operator.is_empty());
            assert!(!runner.model_family.is_empty());
            if runner.covered {
                assert!(runner.owner_decision_ref.is_some());
            }
        }
    }

    #[test]
    fn ordinary_asia_words_allowed_and_cloud_keys_redacted() {
        let benign = r#"
schema = 1
# Region note: Asia Pacific operations
[[runner]]
runner_id = "eurasia-1"
operator = "asia-ops"
model_family = "gemini"
assigned_scope = ["BD-001"]
covered = false
recorded_at = "2026-11-29T19:45:00Z"
"#;
        let parsed = parse_roster_str(benign, "asia.toml")
            .expect("ordinary words containing `asia` must not false-positive");
        assert!(evaluate_roster(&parsed).admitted);

        let fake_aws = ["AKIA", "0123456789ABCDEF"].concat();
        let aws_roster = format!(
            "schema = 1\n# {fake_aws}\n[[runner]]\nrunner_id = \"r1\"\noperator = \"owner\"\nmodel_family = \"gemini\"\nassigned_scope = [\"BD-001\"]\ncovered = false\nrecorded_at = \"2026-11-29T19:45:00Z\"\n"
        );
        let err_aws = parse_roster_str(&aws_roster, "aws.toml")
            .expect_err("AWS access key shape must be rejected");
        assert!(!err_aws.contains(&fake_aws));

        let fake_gcp = ["AIza", "SyA0123456789abcdef0123456789abcdeF"].concat();
        let gcp_roster = format!(
            "schema = 1\n# {fake_gcp}\n[[runner]]\nrunner_id = \"r1\"\noperator = \"owner\"\nmodel_family = \"gemini\"\nassigned_scope = [\"BD-001\"]\ncovered = false\nrecorded_at = \"2026-11-29T19:45:00Z\"\n"
        );
        let err_gcp = parse_roster_str(&gcp_roster, "gcp.toml")
            .expect_err("Google API key shape must be rejected");
        assert!(!err_gcp.contains(&fake_gcp));
    }

    #[test]
    fn invalid_calendar_dates_rejected() {
        for bad_ts in [
            "2026-02-29T00:00:00Z",
            "2026-02-31T00:00:00Z",
            "2026-04-31T00:00:00Z",
        ] {
            let raw = format!(
                "schema = 1\n[[runner]]\nrunner_id = \"r1\"\noperator = \"owner\"\nmodel_family = \"gemini\"\nassigned_scope = [\"BD-001\"]\ncovered = false\nrecorded_at = \"{bad_ts}\"\n"
            );
            assert!(
                parse_roster_str(&raw, "bad-date.toml").is_err(),
                "invalid calendar date `{bad_ts}` must be rejected"
            );
        }

        for leap_ok in [
            "schema = 1\n[[runner]]\nrunner_id = \"r1\"\noperator = \"owner\"\nmodel_family = \"gemini\"\nassigned_scope = [\"BD-001\"]\ncovered = false\nrecorded_at = \"2024-02-29T23:59:59Z\"\n",
            "schema = 1\n[[runner]]\nrunner_id = \"r1\"\noperator = \"owner\"\nmodel_family = \"gemini\"\nassigned_scope = [\"BD-001\"]\ncovered = false\nrecorded_at = \"2028-02-29T00:00:00Z\"\n",
        ] {
            assert!(
                parse_roster_str(leap_ok, "leap.toml").is_ok(),
                "valid leap-day timestamp must be accepted"
            );
        }
    }
}
