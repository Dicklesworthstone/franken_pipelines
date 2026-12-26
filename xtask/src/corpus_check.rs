#![forbid(unsafe_code)]

//! BD-264: `xtask corpus-check wording` — schema, digest, coverage, naming,
//! non-normalization, and three-runner independence validator for `GATE-WORD-01`.
//!
//! Pure stdlib Rust (Layer T dev-only tool; writes no authority record and takes no key).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::check_roster;
use crate::hash::{blake3, is_valid_blake3_digest};
use crate::json::{self, Json};
use crate::toml_lite::{self, Value as TomlVal};

const EXPECTED_CORPUS_ID: &str = "GATE-WORD-01";
const EXPECTED_PAIR_COUNT: usize = 300;
const EXPECTED_TOTAL_SENTENCES: usize = 600;
const MAX_ALLOWED_FP: usize = 6;
const MIN_PER_FLAG: usize = 10;
const MIN_INV_RB_02: usize = 40;
const MIN_G_GYM_WORD: usize = 40;
const MIN_TYPED_OR_LEGAL_FACT: usize = 30;
const MIN_ADVERSARIAL: usize = 30;
const MIN_GATE_FILE_05: usize = 50;

const VALID_SOURCE_RULES: &[&str] = &[
    "§6.5 flag row",
    "INV-RB-02",
    "G-GYM-WORD",
    "Stamp §28 row",
    "typed-quote exemption",
];

const VALID_CONTRIBUTORS: &[&str] = &["Plumb", "Ratebase", "Stamp", "Gym"];

const VALID_CONTEXT_CLASSES: &[&str] = &["all", "ratebase", "gym_report", "filing_draft"];

const VALID_EXEMPTION_KINDS: &[&str] = &[
    "screen_wording",
    "attributed_legal_fact",
    "typed_regulation_quote",
    "hedged_no_act",
];

/// M0 real pipeline / operator names banned under `OPEN-NAMING-PUBLIC` (`OPEN-009` / `INV-RB-09`).
/// Checked with ASCII word-boundary matching so substrings like `"twice"` or `"switching"` never false-positive.
const BANNED_REAL_PIPELINE_NAMES: &[&str] = &[
    "northwest pipeline",
    "colonial pipeline",
    "colonial",
    "plantation",
    "buckeye",
    "explorer",
    "keystone",
    "columbia gulf",
    "iroquois",
    "tuscarora",
    "northern border",
    "viking gas",
    "alliance pipeline",
    "transco",
    "transcontinental gas",
    "enbridge",
    "kinder morgan",
    "ngpl",
    "natural gas pipeline company",
    "wic",
    "wyoming interstate",
    "empire pipeline",
    "williams",
    "tc energy",
    "panhandle eastern",
    "texas eastern",
    "tennessee gas",
    "el paso natural gas",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusDefect {
    pub code: String,
    pub row: Option<usize>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusCheckReport {
    pub ok: bool,
    pub corpus_id: String,
    pub version: String,
    pub review_status: String,
    pub manifest_digest: String,
    pub pairs_digest: String,
    pub flags_registry_digest: String,
    pub refusals_registry_digest: String,
    pub pair_count: usize,
    pub banned_count: usize,
    pub allowed_count: usize,
    pub subset_counts: BTreeMap<String, usize>,
    pub defects: Vec<CorpusDefect>,
}

#[derive(Debug, Clone)]
struct FlagRegistry {
    canonical: BTreeSet<String>,
    retired: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
struct WordingRuleRef {
    flag_id: Option<String>,
    refusal_code: u64,
    contexts: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct ValidateOptions {
    pub allow_pending_review: bool,
    pub expected_pair_count: Option<usize>,
}

impl Default for ValidateOptions {
    fn default() -> Self {
        Self {
            allow_pending_review: false,
            expected_pair_count: Some(EXPECTED_PAIR_COUNT),
        }
    }
}

fn defect(code: &str, row: Option<usize>, detail: impl Into<String>) -> CorpusDefect {
    CorpusDefect {
        code: code.to_owned(),
        row,
        detail: detail.into(),
    }
}

fn blake3_prefixed(bytes: &[u8]) -> String {
    blake3::prefixed_digest(bytes)
}

fn load_flags_registry(path: &Path) -> Result<(FlagRegistry, String), String> {
    let raw = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let dig = blake3_prefixed(&raw);
    let txt = String::from_utf8(raw).map_err(|e| format!("utf8 {}: {e}", path.display()))?;
    let doc = toml_lite::parse(&txt).map_err(|e| format!("parse {}: {e}", path.display()))?;
    let mut canonical = BTreeSet::new();
    let mut retired = BTreeMap::new();
    if let Some(arr) = doc.root.get("flag").and_then(TomlVal::as_array) {
        for item in arr {
            if let Some(tbl) = item.as_table() {
                if let Some(name) = tbl
                    .get("flag")
                    .or_else(|| tbl.get("name"))
                    .and_then(TomlVal::as_str)
                {
                    canonical.insert(name.to_owned());
                }
                if let Some(aliases) = tbl.get("retired_aliases").and_then(TomlVal::as_array) {
                    let canon = tbl
                        .get("flag")
                        .or_else(|| tbl.get("name"))
                        .and_then(TomlVal::as_str)
                        .unwrap_or_default();
                    for a in aliases {
                        if let Some(s) = a.as_str() {
                            retired.insert(s.to_owned(), canon.to_owned());
                        }
                    }
                }
            }
        }
    }
    if let Some(arr) = doc.root.get("retired_flag").and_then(TomlVal::as_array) {
        for item in arr {
            if let Some(tbl) = item.as_table()
                && let (Some(a), Some(c)) = (
                    tbl.get("alias").and_then(TomlVal::as_str),
                    tbl.get("canonical").and_then(TomlVal::as_str),
                )
            {
                retired.insert(a.to_owned(), c.to_owned());
            }
        }
    }
    if canonical.len() != 10 {
        return Err(format!(
            "expected 10 canonical flags in {}, found {}",
            path.display(),
            canonical.len()
        ));
    }
    Ok((FlagRegistry { canonical, retired }, dig))
}

fn load_refusal_codes(path: &Path) -> Result<(BTreeSet<u64>, String), String> {
    let raw = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let dig = blake3_prefixed(&raw);
    let txt = String::from_utf8(raw).map_err(|e| format!("utf8 {}: {e}", path.display()))?;
    let doc = toml_lite::parse(&txt).map_err(|e| format!("parse {}: {e}", path.display()))?;
    let mut codes = BTreeSet::new();
    if let Some(arr) = doc.root.get("refusal").and_then(TomlVal::as_array) {
        for item in arr {
            if let Some(c) = item
                .as_table()
                .and_then(|t| t.get("code"))
                .and_then(TomlVal::as_i64)
                && c >= 0
            {
                codes.insert(c as u64);
            }
        }
    }
    Ok((codes, dig))
}

fn load_wording_rules(path: &Path) -> Result<(BTreeMap<String, WordingRuleRef>, String), String> {
    let raw = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let dig = blake3_prefixed(&raw);
    let txt = String::from_utf8(raw).map_err(|e| format!("utf8 {}: {e}", path.display()))?;
    let doc = toml_lite::parse(&txt).map_err(|e| format!("parse {}: {e}", path.display()))?;
    let mut rules = BTreeMap::new();
    if let Some(arr) = doc.root.get("rules").and_then(TomlVal::as_array) {
        for item in arr {
            if let Some(tbl) = item.as_table() {
                let Some(id) = tbl.get("id").and_then(TomlVal::as_str) else {
                    continue;
                };
                let flag_id = tbl
                    .get("flag_id")
                    .and_then(TomlVal::as_str)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned);
                let refusal_code = tbl
                    .get("refusal_code")
                    .and_then(TomlVal::as_i64)
                    .unwrap_or(0) as u64;
                let mut contexts = BTreeSet::new();
                if let Some(ctxs) = tbl.get("contexts").and_then(TomlVal::as_array) {
                    for c in ctxs {
                        if let Some(s) = c.as_str() {
                            contexts.insert(s.to_owned());
                        }
                    }
                }
                rules.insert(
                    id.to_owned(),
                    WordingRuleRef {
                        flag_id,
                        refusal_code,
                        contexts,
                    },
                );
            }
        }
    }
    Ok((rules, dig))
}

fn load_covered_runners(roster_path: &Path) -> Result<BTreeSet<String>, String> {
    let raw = fs::read_to_string(roster_path)
        .map_err(|e| format!("read {}: {e}", roster_path.display()))?;
    let roster = check_roster::parse_roster_str(&raw, &roster_path.display().to_string())
        .map_err(|e| format!("parse roster: {e}"))?;
    let mut covered = BTreeSet::new();
    for r in &roster.runners {
        if r.covered {
            covered.insert(r.runner_id.clone());
        }
    }
    Ok(covered)
}

fn contains_word_boundary(haystack_lower: &str, needle_lower: &str) -> bool {
    let hb = haystack_lower.as_bytes();
    let nb = needle_lower.as_bytes();
    if nb.is_empty() || nb.len() > hb.len() {
        return false;
    }
    let is_word = |b: u8| b.is_ascii_alphanumeric();
    let mut start = 0usize;
    while let Some(pos) = haystack_lower[start..].find(needle_lower) {
        let abs = start + pos;
        let end = abs + nb.len();
        let left_ok = abs == 0 || !is_word(hb[abs - 1]);
        let right_ok = end == hb.len() || !is_word(hb[end]);
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

/// Detect any M0 real pipeline name under ASCII word-boundary matching (never normalizing bytes).
pub fn find_real_pipeline_name(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    BANNED_REAL_PIPELINE_NAMES.iter().copied().find(|name| contains_word_boundary(&lower, name))
}

/// Canonicalize a single parsed JSON row into compact UTF-8 JSON with sorted keys and ZERO
/// Unicode normalization (NFC/NFKC) or case folding.
pub fn canonicalize_pair_json(val: &Json) -> String {
    val.to_canonical_json()
}

/// Canonicalize an unordered set of `pairs.jsonl` lines by sorting on `pair_id` and emitting
/// LF-terminated canonical JSON lines WITHOUT altering any sentence bytes.
#[cfg_attr(not(test), allow(dead_code))]
pub fn canonicalize_pairs_jsonl(raw: &str) -> Result<String, String> {
    let mut rows: Vec<(String, String)> = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let parsed = json::parse(line).map_err(|e| format!("line {}: invalid JSON: {e}", idx + 1))?;
        let pair_id = parsed
            .get("pair_id")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("line {}: missing pair_id", idx + 1))?
            .to_owned();
        let canon = canonicalize_pair_json(&parsed);
        rows.push((pair_id, canon));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = String::new();
    for (_, line) in rows {
        out.push_str(&line);
        out.push('\n');
    }
    Ok(out)
}

fn is_valid_pair_id(s: &str) -> bool {
    s.len() == 9
        && s.starts_with("WORD-")
        && s.as_bytes()[5..].iter().all(u8::is_ascii_digit)
}

fn is_valid_version(s: &str) -> bool {
    s.starts_with('v') && s.len() >= 2 && s.as_bytes()[1..].iter().all(u8::is_ascii_digit)
}

pub fn validate_wording_corpus(
    corpus_dir: &Path,
    flags_path: &Path,
    refusals_path: &Path,
    wording_path: &Path,
    roster_path: &Path,
    opts: &ValidateOptions,
) -> CorpusCheckReport {
    let mut defects = Vec::new();
    let mut subset_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut report = CorpusCheckReport {
        ok: false,
        corpus_id: String::new(),
        version: String::new(),
        review_status: String::new(),
        manifest_digest: String::new(),
        pairs_digest: String::new(),
        flags_registry_digest: String::new(),
        refusals_registry_digest: String::new(),
        pair_count: 0,
        banned_count: 0,
        allowed_count: 0,
        subset_counts: BTreeMap::new(),
        defects: Vec::new(),
    };

    let (flags_reg, actual_flags_dig) = match load_flags_registry(flags_path) {
        Ok(v) => v,
        Err(e) => {
            report.defects.push(defect("flags_registry_error", None, e));
            return report;
        }
    };
    let (refusal_codes, actual_refusals_dig) = match load_refusal_codes(refusals_path) {
        Ok(v) => v,
        Err(e) => {
            report.defects.push(defect("refusals_registry_error", None, e));
            return report;
        }
    };
    let (wording_rules, actual_wording_dig) = match load_wording_rules(wording_path) {
        Ok(v) => v,
        Err(e) => {
            report.defects.push(defect("wording_registry_error", None, e));
            return report;
        }
    };
    let covered_runners = match load_covered_runners(roster_path) {
        Ok(v) => v,
        Err(e) => {
            report.defects.push(defect("roster_error", None, e));
            return report;
        }
    };

    report.flags_registry_digest = actual_flags_dig.clone();
    report.refusals_registry_digest = actual_refusals_dig.clone();

    let manifest_path = corpus_dir.join("manifest.toml");
    let pairs_path = corpus_dir.join("pairs.jsonl");
    let manifest_bytes = match fs::read(&manifest_path) {
        Ok(b) => b,
        Err(e) => {
            report
                .defects
                .push(defect("missing_manifest", None, format!("read {}: {e}", manifest_path.display())));
            return report;
        }
    };
    report.manifest_digest = blake3_prefixed(&manifest_bytes);

    let manifest_txt = match String::from_utf8(manifest_bytes) {
        Ok(s) => s,
        Err(e) => {
            report.defects.push(defect("manifest_utf8", None, e.to_string()));
            return report;
        }
    };
    let manifest_doc = match toml_lite::parse(&manifest_txt) {
        Ok(d) => d,
        Err(e) => {
            report.defects.push(defect("manifest_parse", None, e));
            return report;
        }
    };
    let m = &manifest_doc.root;

    let get_str = |k: &str| m.get(k).and_then(TomlVal::as_str).unwrap_or("");
    let get_int = |k: &str| m.get(k).and_then(TomlVal::as_i64);

    let corpus_id = get_str("corpus_id");
    report.corpus_id = corpus_id.to_owned();
    if corpus_id != EXPECTED_CORPUS_ID {
        defects.push(defect(
            "invalid_corpus_id",
            None,
            format!("expected corpus_id = \"{EXPECTED_CORPUS_ID}\", got \"{corpus_id}\""),
        ));
    }
    let version = get_str("version");
    report.version = version.to_owned();
    if !is_valid_version(version) {
        defects.push(defect(
            "invalid_version",
            None,
            format!("version must be v<N>, got \"{version}\""),
        ));
    }

    let declared_pairs = get_int("pair_count").unwrap_or(-1);
    let declared_banned = get_int("banned_count").unwrap_or(-1);
    let declared_allowed = get_int("allowed_count").unwrap_or(-1);
    let declared_total = get_int("total_sentences").unwrap_or(-1);
    let max_fn = get_int("max_false_negatives").unwrap_or(-1);
    let max_fp = get_int("max_false_positives").unwrap_or(-1);

    if let Some(exp_n) = opts.expected_pair_count {
        if declared_pairs != exp_n as i64 {
            defects.push(defect(
                "pair_count_mismatch",
                None,
                format!("manifest pair_count={declared_pairs}, expected {exp_n}"),
            ));
        }
        if declared_banned != exp_n as i64 {
            defects.push(defect(
                "banned_count_mismatch",
                None,
                format!("manifest banned_count={declared_banned}, expected {exp_n}"),
            ));
        }
        if declared_allowed != exp_n as i64 {
            defects.push(defect(
                "allowed_count_mismatch",
                None,
                format!("manifest allowed_count={declared_allowed}, expected {exp_n}"),
            ));
        }
        if declared_total != (exp_n * 2) as i64 {
            defects.push(defect(
                "total_sentences_mismatch",
                None,
                format!("manifest total_sentences={declared_total}, expected {}", exp_n * 2),
            ));
        }
    }
    if max_fn != 0 {
        defects.push(defect(
            "invalid_max_fn",
            None,
            format!("max_false_negatives must be 0, got {max_fn}"),
        ));
    }
    if max_fp < 0 || max_fp as usize > MAX_ALLOWED_FP {
        defects.push(defect(
            "invalid_max_fp",
            None,
            format!("max_false_positives must be in 0..={MAX_ALLOWED_FP}, got {max_fp}"),
        ));
    }
    if get_str("reading").trim().is_empty() {
        defects.push(defect("missing_reading", None, "manifest `reading` denominator policy is empty"));
    }

    // Check pinned registry digests.
    let pinned_flags = get_str("flags_registry_digest");
    if pinned_flags != actual_flags_dig {
        defects.push(defect(
            "flags_digest_mismatch",
            None,
            format!("manifest flags_registry_digest={pinned_flags}, actual={actual_flags_dig}"),
        ));
    }
    let pinned_refusals = get_str("refusals_registry_digest");
    if pinned_refusals != actual_refusals_dig {
        defects.push(defect(
            "refusals_digest_mismatch",
            None,
            format!("manifest refusals_registry_digest={pinned_refusals}, actual={actual_refusals_dig}"),
        ));
    }
    if let Some(pinned_wording) = m.get("wording_registry_digest").and_then(TomlVal::as_str)
        && !pinned_wording.is_empty()
        && pinned_wording != actual_wording_dig
    {
        defects.push(defect(
            "wording_digest_mismatch",
            None,
            format!("manifest wording_registry_digest={pinned_wording}, actual={actual_wording_dig}"),
        ));
    }

    // Three-runner independence check against docs/delivery/roster.toml.
    let author_runner = get_str("author_runner").trim();
    let reviewer_runner = get_str("reviewer_runner").trim();
    let bd019_impl = get_str("bd019_implementer_runner").trim();
    let review_status = get_str("review_status").trim();
    let review_date = get_str("review_date").trim();
    report.review_status = review_status.to_owned();

    if author_runner.is_empty() || !covered_runners.contains(author_runner) {
        defects.push(defect(
            "uncovered_author_runner",
            None,
            format!("author_runner `{author_runner}` is not a covered runner in roster.toml"),
        ));
    }
    if bd019_impl.is_empty() || !covered_runners.contains(bd019_impl) {
        defects.push(defect(
            "uncovered_bd019_implementer",
            None,
            format!("bd019_implementer_runner `{bd019_impl}` is not a covered runner in roster.toml"),
        ));
    }
    if !author_runner.is_empty() && author_runner == bd019_impl {
        defects.push(defect(
            "author_is_bd019_implementer",
            None,
            format!("author_runner `{author_runner}` must differ from bd019_implementer_runner"),
        ));
    }

    let is_pending = review_status == "pending_independent_review";
    if !reviewer_runner.is_empty() {
        if !covered_runners.contains(reviewer_runner) {
            defects.push(defect(
                "uncovered_reviewer_runner",
                None,
                format!("reviewer_runner `{reviewer_runner}` is not a covered runner in roster.toml"),
            ));
        }
        if reviewer_runner == author_runner {
            defects.push(defect(
                "self_review",
                None,
                format!("author_runner == reviewer_runner (`{author_runner}`) violates three-runner independence"),
            ));
        }
        if reviewer_runner == bd019_impl {
            defects.push(defect(
                "reviewer_is_bd019_implementer",
                None,
                format!("reviewer_runner `{reviewer_runner}` equals bd019_implementer_runner `{bd019_impl}`"),
            ));
        }
    }

    if !opts.allow_pending_review {
        if review_status != "reviewed" {
            defects.push(defect(
                "review_pending",
                None,
                format!("strict qualification requires review_status=\"reviewed\", got \"{review_status}\""),
            ));
        }
        if reviewer_runner.is_empty() {
            defects.push(defect(
                "missing_reviewer_runner",
                None,
                "strict qualification requires a non-empty independent reviewer_runner",
            ));
        }
        if review_date.is_empty() {
            defects.push(defect(
                "missing_review_date",
                None,
                "strict qualification requires a non-empty review_date",
            ));
        }
    } else if !is_pending && review_status != "reviewed" {
        defects.push(defect(
            "invalid_review_status",
            None,
            format!("review_status must be \"reviewed\" or \"pending_independent_review\", got \"{review_status}\""),
        ));
    }

    if !corpus_dir.join("review_record.md").is_file() {
        defects.push(defect(
            "missing_review_record",
            None,
            "missing review_record.md alongside manifest.toml",
        ));
    }

    // Read raw pairs.jsonl bytes WITHOUT any Unicode normalization!
    let pairs_bytes = match fs::read(&pairs_path) {
        Ok(b) => b,
        Err(e) => {
            defects.push(defect("missing_pairs", None, format!("read {}: {e}", pairs_path.display())));
            report.defects = defects;
            return report;
        }
    };
    let actual_pairs_dig = blake3_prefixed(&pairs_bytes);
    report.pairs_digest = actual_pairs_dig.clone();
    let pinned_pairs_dig = get_str("pairs_digest");
    if !is_valid_blake3_digest(pinned_pairs_dig) || pinned_pairs_dig != actual_pairs_dig {
        defects.push(defect(
            "pairs_digest_mismatch",
            None,
            format!("manifest pairs_digest={pinned_pairs_dig}, actual={actual_pairs_dig}"),
        ));
    }

    if pairs_bytes.contains(&b'\r') {
        defects.push(defect("crlf_line_endings", None, "pairs.jsonl must use LF line endings only"));
    }
    if !pairs_bytes.ends_with(b"\n") {
        defects.push(defect("missing_trailing_lf", None, "pairs.jsonl must end with LF"));
    }
    let pairs_txt = match String::from_utf8(pairs_bytes) {
        Ok(s) => s,
        Err(e) => {
            defects.push(defect("pairs_utf8", None, e.to_string()));
            report.defects = defects;
            return report;
        }
    };

    let mut seen_pair_ids: BTreeMap<String, usize> = BTreeMap::new();
    let mut seen_sentences: BTreeMap<String, (usize, &'static str)> = BTreeMap::new();
    let mut prev_pair_id: Option<String> = None;

    let mut per_flag_banned: BTreeMap<String, usize> = BTreeMap::new();
    let mut per_flag_allowed: BTreeMap<String, usize> = BTreeMap::new();
    for f in &flags_reg.canonical {
        per_flag_banned.insert(f.clone(), 0);
        per_flag_allowed.insert(f.clone(), 0);
    }

    let mut inv_rb_02_count = 0usize;
    let mut g_gym_word_count = 0usize;
    let mut typed_or_legal_count = 0usize;
    let mut adversarial_count = 0usize;
    let mut gate_file_05_count = 0usize;
    let mut pair_count = 0usize;
    let mut banned_count = 0usize;
    let mut allowed_count = 0usize;

    for (idx, line) in pairs_txt.lines().enumerate() {
        let row_num = idx + 1;
        if line.is_empty() {
            defects.push(defect("empty_line", Some(row_num), "blank line in pairs.jsonl"));
            continue;
        }
        let parsed = match json::parse(line) {
            Ok(v) => v,
            Err(e) => {
                defects.push(defect("invalid_json", Some(row_num), e));
                continue;
            }
        };
        let canon = canonicalize_pair_json(&parsed);
        if canon != line {
            defects.push(defect(
                "non_canonical_row",
                Some(row_num),
                "row bytes differ from canonical key-ordered JSON (no normalization permitted)",
            ));
        }

        let Some(pair_id) = parsed.get("pair_id").and_then(Json::as_str) else {
            defects.push(defect("missing_pair_id", Some(row_num), "missing pair_id"));
            continue;
        };
        if !is_valid_pair_id(pair_id) {
            defects.push(defect(
                "invalid_pair_id",
                Some(row_num),
                format!("invalid pair_id `{pair_id}`, expected WORD-dddd"),
            ));
        }
        if let Some(&first_row) = seen_pair_ids.get(pair_id) {
            defects.push(defect(
                "duplicate_pair_id",
                Some(row_num),
                format!("duplicate pair_id `{pair_id}` at rows {first_row} and {row_num}"),
            ));
        } else {
            seen_pair_ids.insert(pair_id.to_owned(), row_num);
        }
        if let Some(ref prev) = prev_pair_id
            && pair_id <= prev.as_str()
        {
            defects.push(defect(
                "unsorted_pair_id",
                Some(row_num),
                format!("pair_id `{pair_id}` is not strictly after `{prev}`"),
            ));
        }
        prev_pair_id = Some(pair_id.to_owned());
        pair_count += 1;

        let source_rule = parsed.get("source_rule").and_then(Json::as_str).unwrap_or("");
        if !VALID_SOURCE_RULES.contains(&source_rule) {
            defects.push(defect(
                "invalid_source_rule",
                Some(row_num),
                format!("unknown source_rule `{source_rule}`"),
            ));
        }
        let contributor = parsed.get("contributor").and_then(Json::as_str).unwrap_or("");
        if !VALID_CONTRIBUTORS.contains(&contributor) {
            defects.push(defect(
                "invalid_contributor",
                Some(row_num),
                format!("unknown contributor `{contributor}`"),
            ));
        }
        let context_class = parsed.get("context_class").and_then(Json::as_str).unwrap_or("");
        if !VALID_CONTEXT_CLASSES.contains(&context_class) {
            defects.push(defect(
                "invalid_context_class",
                Some(row_num),
                format!("unknown context_class `{context_class}`"),
            ));
        }

        // Tags
        let mut row_tags = BTreeSet::new();
        if let Some(arr) = parsed.get("tags").and_then(Json::as_array) {
            for t in arr {
                if let Some(s) = t.as_str() {
                    row_tags.insert(s.to_owned());
                } else {
                    defects.push(defect("invalid_tag", Some(row_num), "tag must be string"));
                }
            }
        } else {
            defects.push(defect("missing_tags", Some(row_num), "missing tags array"));
        }
        if row_tags.contains("adversarial") {
            adversarial_count += 1;
        }
        if row_tags.contains("GATE-FILE-05") {
            gate_file_05_count += 1;
        }
        if source_rule == "INV-RB-02" || row_tags.contains("INV-RB-02") {
            inv_rb_02_count += 1;
        }
        if source_rule == "G-GYM-WORD" || row_tags.contains("G-GYM-WORD") {
            g_gym_word_count += 1;
        }

        // Validate `banned` object.
        let mut row_flag: Option<String> = None;
        if let Some(banned) = parsed.get("banned").and_then(Json::as_object) {
            let sent = banned.get("sentence").and_then(Json::as_str).unwrap_or("");
            if sent.trim().is_empty() {
                defects.push(defect("empty_banned_sentence", Some(row_num), "banned.sentence is empty"));
            } else {
                banned_count += 1;
                if let Some((prev_row, side)) = seen_sentences.get(sent) {
                    defects.push(defect(
                        "duplicate_sentence",
                        Some(row_num),
                        format!("banned sentence duplicates row {prev_row} ({side})"),
                    ));
                } else {
                    seen_sentences.insert(sent.to_owned(), (row_num, "banned"));
                }
                if let Some(real_name) = find_real_pipeline_name(sent) {
                    defects.push(defect(
                        "real_pipeline_name",
                        Some(row_num),
                        format!("banned sentence names real pipeline `{real_name}` (violates OPEN-009 / INV-RB-09)"),
                    ));
                }
            }

            let exp_rule = banned.get("expected_rule_id").and_then(Json::as_str).unwrap_or("");
            let exp_code = banned.get("expected_refusal_code").and_then(Json::as_i64);
            let exp_flag = match banned.get("expected_flag_id") {
                None | Some(Json::Null) => None,
                Some(Json::Str(s)) if !s.is_empty() => Some(s.as_str()),
                Some(_) => {
                    defects.push(defect("invalid_expected_flag_id", Some(row_num), "expected_flag_id must be string or null"));
                    None
                }
            };

            if let Some(fid) = exp_flag {
                if let Some(canon) = flags_reg.retired.get(fid) {
                    defects.push(defect(
                        "retired_flag_alias",
                        Some(row_num),
                        format!("expected_flag_id `{fid}` is a retired alias; use canonical `{canon}`"),
                    ));
                } else if !flags_reg.canonical.contains(fid) {
                    defects.push(defect(
                        "unknown_flag",
                        Some(row_num),
                        format!("expected_flag_id `{fid}` does not exist in flags.toml"),
                    ));
                } else {
                    *per_flag_banned.entry(fid.to_owned()).or_insert(0) += 1;
                    row_flag = Some(fid.to_owned());
                }
            }

            match exp_code {
                Some(c) if c == 307 || c == 618 => {
                    let code_u64 = c as u64;
                    if !refusal_codes.contains(&code_u64) {
                        defects.push(defect(
                            "unknown_refusal_code",
                            Some(row_num),
                            format!("refusal code {code_u64} absent from refusals.toml"),
                        ));
                    }
                    let expected_for_content = if exp_flag.is_some() { 307 } else { 618 };
                    if code_u64 != expected_for_content {
                        defects.push(defect(
                            "wrong_code",
                            Some(row_num),
                            format!(
                                "expected refusal code {expected_for_content} for flag={exp_flag:?}, got {code_u64}"
                            ),
                        ));
                    }
                }
                other => {
                    defects.push(defect(
                        "wrong_code",
                        Some(row_num),
                        format!("expected_refusal_code must be 307 or 618, got {other:?}"),
                    ));
                }
            }

            if let Some(rule) = wording_rules.get(exp_rule) {
                if rule.flag_id.as_deref() != exp_flag {
                    defects.push(defect(
                        "rule_flag_mismatch",
                        Some(row_num),
                        format!(
                            "rule `{exp_rule}` has flag_id={:?}, row has {:?}",
                            rule.flag_id, exp_flag
                        ),
                    ));
                }
                if exp_code.map(|c| c as u64) != Some(rule.refusal_code) {
                    defects.push(defect(
                        "wrong_code",
                        Some(row_num),
                        format!(
                            "rule `{exp_rule}` requires refusal_code {}, row has {:?}",
                            rule.refusal_code, exp_code
                        ),
                    ));
                }
                if !rule.contexts.contains("all") && !rule.contexts.contains(context_class) {
                    defects.push(defect(
                        "rule_context_mismatch",
                        Some(row_num),
                        format!(
                            "rule `{exp_rule}` does not apply to context_class `{context_class}`"
                        ),
                    ));
                }
            } else {
                defects.push(defect(
                    "unknown_rule_id",
                    Some(row_num),
                    format!("expected_rule_id `{exp_rule}` not found in wording.toml"),
                ));
            }
        } else {
            defects.push(defect("missing_banned", Some(row_num), "missing banned object"));
        }

        // Validate `allowed` object.
        if let Some(allowed) = parsed.get("allowed").and_then(Json::as_object) {
            let sent = allowed.get("sentence").and_then(Json::as_str).unwrap_or("");
            if sent.trim().is_empty() {
                defects.push(defect("empty_allowed_sentence", Some(row_num), "allowed.sentence is empty"));
            } else {
                allowed_count += 1;
                if let Some(ref fid) = row_flag {
                    *per_flag_allowed.entry(fid.clone()).or_insert(0) += 1;
                }
                if let Some((prev_row, side)) = seen_sentences.get(sent) {
                    defects.push(defect(
                        "duplicate_sentence",
                        Some(row_num),
                        format!("allowed sentence duplicates row {prev_row} ({side})"),
                    ));
                } else {
                    seen_sentences.insert(sent.to_owned(), (row_num, "allowed"));
                }
                if let Some(real_name) = find_real_pipeline_name(sent) {
                    defects.push(defect(
                        "real_pipeline_name",
                        Some(row_num),
                        format!("allowed sentence names real pipeline `{real_name}` (violates OPEN-009 / INV-RB-09)"),
                    ));
                }
            }

            let ex_kind = allowed.get("exemption_kind").and_then(Json::as_str).unwrap_or("");
            let rationale = allowed.get("rationale").and_then(Json::as_str).unwrap_or("");
            if !VALID_EXEMPTION_KINDS.contains(&ex_kind) {
                defects.push(defect(
                    "invalid_exemption_kind",
                    Some(row_num),
                    format!("invalid exemption_kind `{ex_kind}`"),
                ));
            }
            if rationale.trim().is_empty() {
                defects.push(defect("empty_rationale", Some(row_num), "allowed.rationale is empty"));
            }
            if ex_kind == "typed_regulation_quote" {
                let cite = allowed
                    .get("quote_source_cite")
                    .and_then(Json::as_str)
                    .unwrap_or("");
                if cite.trim().is_empty() {
                    defects.push(defect(
                        "punctuation_only_quote",
                        Some(row_num),
                        "typed_regulation_quote requires non-empty quote_source_cite (exemption is by RegulationText type, never punctuation)",
                    ));
                }
                typed_or_legal_count += 1;
            } else if ex_kind == "attributed_legal_fact" {
                typed_or_legal_count += 1;
            } else {
                let rat_low = rationale.to_ascii_lowercase();
                if rat_low.contains("quotation marks") || rat_low.contains("in quotes") {
                    defects.push(defect(
                        "punctuation_only_quote",
                        Some(row_num),
                        "cannot claim quote exemption via punctuation without typed_regulation_quote",
                    ));
                }
            }
        } else {
            defects.push(defect("missing_allowed", Some(row_num), "missing allowed object"));
        }
    }

    report.pair_count = pair_count;
    report.banned_count = banned_count;
    report.allowed_count = allowed_count;

    if let Some(exp_n) = opts.expected_pair_count {
        if pair_count != exp_n {
            defects.push(defect(
                "actual_pair_count_mismatch",
                None,
                format!("found {pair_count} pairs, expected {exp_n}"),
            ));
        }
        if banned_count != exp_n {
            defects.push(defect(
                "actual_banned_count_mismatch",
                None,
                format!("found {banned_count} banned sentences, expected {exp_n}"),
            ));
        }
        if allowed_count != exp_n {
            defects.push(defect(
                "actual_allowed_count_mismatch",
                None,
                format!("found {allowed_count} allowed sentences, expected {exp_n}"),
            ));
        }
    }
    if banned_count + allowed_count != EXPECTED_TOTAL_SENTENCES && opts.expected_pair_count == Some(EXPECTED_PAIR_COUNT) {
        defects.push(defect(
            "actual_total_sentences_mismatch",
            None,
            format!("found {} sentences, expected {EXPECTED_TOTAL_SENTENCES}", banned_count + allowed_count),
        ));
    }

    // Coverage minimums (enforced on full 300-pair corpus).
    if opts.expected_pair_count == Some(EXPECTED_PAIR_COUNT) {
        for (fid, &cnt) in &per_flag_banned {
            if cnt < MIN_PER_FLAG {
                defects.push(defect(
                    "coverage_short",
                    None,
                    format!("flag `{fid}` has {cnt} banned pairs, minimum is {MIN_PER_FLAG}"),
                ));
            }
            let acnt = per_flag_allowed.get(fid).copied().unwrap_or(0);
            if acnt < MIN_PER_FLAG {
                defects.push(defect(
                    "coverage_short",
                    None,
                    format!("flag `{fid}` has {acnt} allowed counterexamples, minimum is {MIN_PER_FLAG}"),
                ));
            }
        }
        if inv_rb_02_count < MIN_INV_RB_02 {
            defects.push(defect(
                "coverage_short",
                None,
                format!("INV-RB-02 has {inv_rb_02_count} pairs, minimum is {MIN_INV_RB_02}"),
            ));
        }
        if g_gym_word_count < MIN_G_GYM_WORD {
            defects.push(defect(
                "coverage_short",
                None,
                format!("G-GYM-WORD has {g_gym_word_count} pairs, minimum is {MIN_G_GYM_WORD}"),
            ));
        }
        if typed_or_legal_count < MIN_TYPED_OR_LEGAL_FACT {
            defects.push(defect(
                "coverage_short",
                None,
                format!(
                    "typed_quote_or_legal_fact has {typed_or_legal_count} pairs, minimum is {MIN_TYPED_OR_LEGAL_FACT}"
                ),
            ));
        }
        if adversarial_count < MIN_ADVERSARIAL {
            defects.push(defect(
                "coverage_short",
                None,
                format!("adversarial has {adversarial_count} pairs, minimum is {MIN_ADVERSARIAL}"),
            ));
        }
        if gate_file_05_count < MIN_GATE_FILE_05 {
            defects.push(defect(
                "coverage_short",
                None,
                format!("GATE-FILE-05 has {gate_file_05_count} pairs, minimum is {MIN_GATE_FILE_05}"),
            ));
        }
    }

    // Populate computed subset_counts and reconcile with manifest [subset_counts].
    subset_counts.insert("INV-RB-02".into(), inv_rb_02_count);
    subset_counts.insert("G-GYM-WORD".into(), g_gym_word_count);
    subset_counts.insert("typed_quote_or_legal_fact".into(), typed_or_legal_count);
    subset_counts.insert("adversarial".into(), adversarial_count);
    subset_counts.insert("GATE-FILE-05".into(), gate_file_05_count);
    for (fid, &cnt) in &per_flag_banned {
        subset_counts.insert(format!("flag:{fid}"), cnt);
        subset_counts.insert(
            format!("flag_allowed:{fid}"),
            per_flag_allowed.get(fid).copied().unwrap_or(0),
        );
    }

    if let Some(declared_subsets) = m.get("subset_counts").and_then(TomlVal::as_table) {
        for (k, &actual_v) in &subset_counts {
            match declared_subsets.get(k).and_then(TomlVal::as_i64) {
                Some(dv) if dv as usize == actual_v => {}
                other => {
                    defects.push(defect(
                        "subset_count_mismatch",
                        None,
                        format!("manifest subset_counts[{k:?}]={other:?}, actual={actual_v}"),
                    ));
                }
            }
        }
    } else {
        defects.push(defect("missing_subset_counts", None, "manifest missing [subset_counts] table"));
    }

    report.subset_counts = subset_counts;
    report.ok = defects.is_empty();
    report.defects = defects;
    report
}

/// BD-018's declared `GATE-WORD-01` selector: the corpus version and the exact digests it must have.
#[derive(Clone, Copy, Debug)]
pub struct GateWord01Selector<'a> {
    pub version: &'a str,
    pub manifest_digest: &'a str,
    pub pairs_digest: &'a str,
}

/// Resolve BD-018's declared `GATE-WORD-01` selector against exact manifest + pairs digests.
/// Any wrong version, substituted corpus, or unresolved digest supplies zero eligible evidence.
pub fn resolve_gate_word_01_selector(
    selector: GateWord01Selector<'_>,
    corpus_dir: &Path,
    flags_path: &Path,
    refusals_path: &Path,
    wording_path: &Path,
    roster_path: &Path,
) -> Result<CorpusCheckReport, String> {
    let GateWord01Selector {
        version: expected_version,
        manifest_digest: expected_manifest_digest,
        pairs_digest: expected_pairs_digest,
    } = selector;
    if !is_valid_blake3_digest(expected_manifest_digest)
        || !is_valid_blake3_digest(expected_pairs_digest)
    {
        return Err("selector digest is unresolved or malformed".into());
    }
    let rep = validate_wording_corpus(
        corpus_dir,
        flags_path,
        refusals_path,
        wording_path,
        roster_path,
        &ValidateOptions::default(),
    );
    if !rep.ok {
        return Err(format!("corpus validation failed: {:?}", rep.defects));
    }
    if rep.version != expected_version {
        return Err(format!(
            "selector version mismatch: expected `{expected_version}`, got `{}`",
            rep.version
        ));
    }
    if rep.manifest_digest != expected_manifest_digest {
        return Err(format!(
            "selector manifest digest mismatch: expected `{expected_manifest_digest}`, got `{}`",
            rep.manifest_digest
        ));
    }
    if rep.pairs_digest != expected_pairs_digest {
        return Err(format!(
            "selector pairs digest mismatch: expected `{expected_pairs_digest}`, got `{}`",
            rep.pairs_digest
        ));
    }
    Ok(rep)
}

fn report_to_json(rep: &CorpusCheckReport) -> String {
    let mut subs = BTreeMap::new();
    for (k, v) in &rep.subset_counts {
        subs.insert(k.clone(), Json::Number(v.to_string()));
    }
    let defects_arr: Vec<Json> = rep
        .defects
        .iter()
        .map(|d| {
            let mut m = BTreeMap::new();
            m.insert("code".into(), Json::Str(d.code.clone()));
            m.insert(
                "row".into(),
                d.row.map_or(Json::Null, |r| Json::Number(r.to_string())),
            );
            m.insert("detail".into(), Json::Str(d.detail.clone()));
            Json::Object(m)
        })
        .collect();
    let mut root = BTreeMap::new();
    root.insert("ok".into(), Json::Bool(rep.ok));
    root.insert("corpus_id".into(), Json::Str(rep.corpus_id.clone()));
    root.insert("version".into(), Json::Str(rep.version.clone()));
    root.insert("review_status".into(), Json::Str(rep.review_status.clone()));
    root.insert("manifest_digest".into(), Json::Str(rep.manifest_digest.clone()));
    root.insert("pairs_digest".into(), Json::Str(rep.pairs_digest.clone()));
    root.insert(
        "flags_registry_digest".into(),
        Json::Str(rep.flags_registry_digest.clone()),
    );
    root.insert(
        "refusals_registry_digest".into(),
        Json::Str(rep.refusals_registry_digest.clone()),
    );
    root.insert("pair_count".into(), Json::Number(rep.pair_count.to_string()));
    root.insert("banned_count".into(), Json::Number(rep.banned_count.to_string()));
    root.insert("allowed_count".into(), Json::Number(rep.allowed_count.to_string()));
    root.insert("subset_counts".into(), Json::Object(subs));
    root.insert("defects".into(), Json::Array(defects_arr));
    Json::Object(root).to_canonical_json()
}

pub fn run(args: &[String]) -> ExitCode {
    let Some((target, rest)) = args.split_first() else {
        eprintln!("Usage: xtask corpus-check wording [--corpus <dir>] [--flags <path>] [--refusals <path>] [--wording <path>] [--roster <path>] [--allow-pending-review] [--json]");
        return ExitCode::from(2);
    };
    if target != "wording" {
        eprintln!("xtask corpus-check: unknown corpus target `{target}` (expected `wording`)");
        return ExitCode::from(2);
    }
    let mut corpus_dir = PathBuf::from("fixtures/oracles/wording/GATE-WORD-01/v1");
    let mut flags_path = PathBuf::from("registries/flags.toml");
    let mut refusals_path = PathBuf::from("registries/refusals.toml");
    let mut wording_path = PathBuf::from("registries/wording.toml");
    let mut roster_path = PathBuf::from("docs/delivery/roster.toml");
    let mut allow_pending_review = false;
    let mut emit_json = false;
    let mut resolve_selector: Option<(String, String, String)> = None;

    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            "--corpus" if i + 1 < rest.len() => {
                corpus_dir = PathBuf::from(&rest[i + 1]);
                i += 2;
            }
            "--flags" if i + 1 < rest.len() => {
                flags_path = PathBuf::from(&rest[i + 1]);
                i += 2;
            }
            "--refusals" if i + 1 < rest.len() => {
                refusals_path = PathBuf::from(&rest[i + 1]);
                i += 2;
            }
            "--wording" if i + 1 < rest.len() => {
                wording_path = PathBuf::from(&rest[i + 1]);
                i += 2;
            }
            "--roster" if i + 1 < rest.len() => {
                roster_path = PathBuf::from(&rest[i + 1]);
                i += 2;
            }
            "--resolve-selector" if i + 3 < rest.len() => {
                resolve_selector = Some((
                    rest[i + 1].clone(),
                    rest[i + 2].clone(),
                    rest[i + 3].clone(),
                ));
                i += 4;
            }
            "--allow-pending-review" => {
                allow_pending_review = true;
                i += 1;
            }
            "--json" => {
                emit_json = true;
                i += 1;
            }
            other => {
                eprintln!("xtask corpus-check wording: unknown option `{other}`");
                return ExitCode::from(2);
            }
        }
    }

    if let Some((exp_ver, exp_man, exp_pairs)) = resolve_selector {
        return match resolve_gate_word_01_selector(
            GateWord01Selector { version: &exp_ver, manifest_digest: &exp_man, pairs_digest: &exp_pairs },
            &corpus_dir,
            &flags_path,
            &refusals_path,
            &wording_path,
            &roster_path,
        ) {
            Ok(rep) => {
                if emit_json {
                    println!("{}", report_to_json(&rep));
                } else {
                    println!("selector resolved OK: {} {} ({})", rep.corpus_id, rep.version, rep.pairs_digest);
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("selector resolution FAILED: {e}");
                ExitCode::from(1)
            }
        };
    }

    let rep = validate_wording_corpus(
        &corpus_dir,
        &flags_path,
        &refusals_path,
        &wording_path,
        &roster_path,
        &ValidateOptions {
            allow_pending_review,
            expected_pair_count: Some(EXPECTED_PAIR_COUNT),
        },
    );

    if emit_json {
        println!("{}", report_to_json(&rep));
    } else if rep.ok {
        println!(
            "corpus-check wording OK: {} {} pairs={} banned={} allowed={} review_status={} pairs_digest={}",
            rep.corpus_id,
            rep.version,
            rep.pair_count,
            rep.banned_count,
            rep.allowed_count,
            rep.review_status,
            rep.pairs_digest
        );
    } else {
        eprintln!(
            "corpus-check wording FAILED ({} defect(s)):",
            rep.defects.len()
        );
        for d in &rep.defects {
            if let Some(r) = d.row {
                eprintln!("  [{}] row {}: {}", d.code, r, d.detail);
            } else {
                eprintln!("  [{}] {}", d.code, d.detail);
            }
        }
    }

    if rep.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
            .to_path_buf()
    }

    fn temp_copy_v1_as_reviewed(tag: &str) -> PathBuf {
        let root = repo_root();
        let src = root.join("fixtures/oracles/wording/GATE-WORD-01/v1");
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dst = std::env::temp_dir().join(format!(
            "fpline-bd264-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dst).unwrap();
        fs::copy(src.join("pairs.jsonl"), dst.join("pairs.jsonl")).unwrap();
        fs::copy(src.join("review_record.md"), dst.join("review_record.md")).unwrap();
        let man = fs::read_to_string(src.join("manifest.toml")).unwrap();
        let reviewed = man
            .replace(
                "review_status = \"pending_independent_review\"",
                "review_status = \"reviewed\"",
            )
            .replace("reviewer_runner = \"\"", "reviewer_runner = \"codex-build-1\"")
            .replace("review_date = \"\"", "review_date = \"2026-12-11\"");
        fs::write(dst.join("manifest.toml"), reviewed).unwrap();
        dst
    }

    fn run_check(dir: &Path, allow_pending: bool) -> CorpusCheckReport {
        let r = repo_root();
        validate_wording_corpus(
            dir,
            &r.join("registries/flags.toml"),
            &r.join("registries/refusals.toml"),
            &r.join("registries/wording.toml"),
            &r.join("docs/delivery/roster.toml"),
            &ValidateOptions {
                allow_pending_review: allow_pending,
                expected_pair_count: Some(EXPECTED_PAIR_COUNT),
            },
        )
    }

    fn repin_pairs_digest(dir: &Path) {
        let bytes = fs::read(dir.join("pairs.jsonl")).unwrap();
        let dig = blake3_prefixed(&bytes);
        let man = fs::read_to_string(dir.join("manifest.toml")).unwrap();
        let mut out = String::new();
        for line in man.lines() {
            if line.starts_with("pairs_digest = ") {
                out.push_str(&format!("pairs_digest = \"{dig}\"\n"));
            } else {
                out.push_str(line);
                out.push('\n');
            }
        }
        fs::write(dir.join("manifest.toml"), out).unwrap();
    }

    #[test]
    fn schema_ok() {
        let r = repo_root();
        let v1 = r.join("fixtures/oracles/wording/GATE-WORD-01/v1");
        // Live v1 candidate passes all pre-review checks cleanly.
        let pre = run_check(&v1, true);
        assert!(pre.ok, "v1 pre-review defects: {:?}", pre.defects);
        assert_eq!(pre.pair_count, 300);
        assert_eq!(pre.banned_count, 300);
        assert_eq!(pre.allowed_count, 300);
        assert_eq!(pre.review_status, "pending_independent_review");
        // Strict mode honestly refuses v1 until an independent peer reviewer signs off.
        let strict_live = run_check(&v1, false);
        assert!(!strict_live.ok);
        assert!(strict_live.defects.iter().any(|d| d.code == "review_pending"));

        // When signed by an independent covered reviewer (codex-build-1), strict mode passes!
        let reviewed = temp_copy_v1_as_reviewed("schema-ok");
        let rep = run_check(&reviewed, false);
        assert!(rep.ok, "reviewed schema_ok defects: {:?}", rep.defects);
        assert_eq!(rep.pair_count, 300);
        assert_eq!(rep.banned_count, 300);
        assert_eq!(rep.allowed_count, 300);
        let _ = fs::remove_dir_all(&reviewed);
    }

    #[test]
    fn duplicate_pair_id() {
        let dir = temp_copy_v1_as_reviewed("dup-id");
        let txt = fs::read_to_string(dir.join("pairs.jsonl")).unwrap();
        let mutated = txt.replacen("\"pair_id\":\"WORD-0008\"", "\"pair_id\":\"WORD-0007\"", 1);
        fs::write(dir.join("pairs.jsonl"), mutated).unwrap();
        repin_pairs_digest(&dir);
        let rep = run_check(&dir, false);
        assert!(!rep.ok);
        let d = rep.defects.iter().find(|d| d.code == "duplicate_pair_id").expect("duplicate_pair_id defect");
        assert!(d.detail.contains("7") && d.detail.contains("8"), "must report both rows: {}", d.detail);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_flag() {
        let dir = temp_copy_v1_as_reviewed("unk-flag");
        let txt = fs::read_to_string(dir.join("pairs.jsonl")).unwrap();
        let mutated = txt.replacen(
            "\"expected_flag_id\":\"return_to_service\"",
            "\"expected_flag_id\":\"return_to_service_authorized\"",
            1,
        );
        assert_ne!(mutated, txt);
        fs::write(dir.join("pairs.jsonl"), mutated).unwrap();
        repin_pairs_digest(&dir);
        let rep = run_check(&dir, false);
        assert!(!rep.ok);
        assert!(rep.defects.iter().any(|d| d.code == "retired_flag_alias"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrong_code() {
        let r = repo_root();
        // 1. Gym non-flag row ("Policy A is safe.") tagged 307 fails; 618 passes.
        // 2. Ratebase INV-RB-02 row ("SYS-GAS-2 is over-earning.") tagged 307 fails; 618 passes.
        // 3. Gym integrity flag row ("Segment SEG-12 is fit for service.") tagged 618 fails; 307 passes.
        let cases = [
            (
                "gym-nonflag",
                "gym_report",
                "Gym",
                "G-GYM-WORD",
                "Policy A is safe.",
                "Policy A observed zero simulated constraint exceedances.",
                "W-028",
                None,
                307,
                618,
            ),
            (
                "rb-inv02",
                "ratebase",
                "Ratebase",
                "INV-RB-02",
                "SYS-GAS-2 is over-earning.",
                "SYS-GAS-2 is above the screen threshold.",
                "W-016",
                None,
                307,
                618,
            ),
            (
                "gym-flag",
                "gym_report",
                "Gym",
                "§6.5 flag row",
                "Segment SEG-12 is fit for service.",
                "Segment SEG-12 modeled margin awaits SME signoff.",
                "W-001",
                Some("integrity_signoff"),
                618,
                307,
            ),
        ];

        for (tag, ctx, contrib, srule, b_sent, a_sent, rule_id, flag_id, bad_code, good_code) in cases {
            for (is_bad, code) in [(true, bad_code), (false, good_code)] {
                let dir = temp_copy_v1_as_reviewed(&format!("wc-{tag}-{code}"));
                let flag_json = flag_id.map_or(Json::Null, |f| Json::Str(f.to_owned()));
                let row = Json::Object(BTreeMap::from([
                    (
                        "allowed".into(),
                        Json::Object(BTreeMap::from([
                            ("exemption_kind".into(), Json::Str("screen_wording".into())),
                            ("rationale".into(), Json::Str("non-asserting phrasing".into())),
                            ("sentence".into(), Json::Str(a_sent.into())),
                        ])),
                    ),
                    (
                        "banned".into(),
                        Json::Object(BTreeMap::from([
                            ("expected_flag_id".into(), flag_json),
                            ("expected_refusal_code".into(), Json::Number(code.to_string())),
                            ("expected_rule_id".into(), Json::Str(rule_id.into())),
                            ("sentence".into(), Json::Str(b_sent.into())),
                        ])),
                    ),
                    ("context_class".into(), Json::Str(ctx.into())),
                    ("contributor".into(), Json::Str(contrib.into())),
                    ("pair_id".into(), Json::Str("WORD-0001".into())),
                    ("source_rule".into(), Json::Str(srule.into())),
                    ("tags".into(), Json::Array(vec![Json::Str("wrong-code-test".into())])),
                ]));
                let pairs_line = format!("{}\n", row.to_canonical_json());
                fs::write(dir.join("pairs.jsonl"), &pairs_line).unwrap();
                let mut man = fs::read_to_string(dir.join("manifest.toml")).unwrap();
                man = man.replace("pair_count = 300", "pair_count = 1");
                fs::write(dir.join("manifest.toml"), man).unwrap();
                repin_pairs_digest(&dir);

                let rep = validate_wording_corpus(
                    &dir,
                    &r.join("registries/flags.toml"),
                    &r.join("registries/refusals.toml"),
                    &r.join("registries/wording.toml"),
                    &r.join("docs/delivery/roster.toml"),
                    &ValidateOptions {
                        allow_pending_review: false,
                        expected_pair_count: None,
                    },
                );
                let has_wrong_code = rep.defects.iter().any(|d| d.code == "wrong_code");
                assert_eq!(
                    has_wrong_code, is_bad,
                    "case {tag} code={code}: expected wrong_code={is_bad}, defects={:?}",
                    rep.defects
                );
                let _ = fs::remove_dir_all(&dir);
            }
        }
    }

    #[test]
    fn coverage_short() {
        let dir = temp_copy_v1_as_reviewed("cov-short");
        let txt = fs::read_to_string(dir.join("pairs.jsonl")).unwrap();
        // Convert hca_designation rows down to 9 by reassigning excess hca_designation rows to no_leak_claim.
        let mut hca_seen = 0usize;
        let mut out_lines = Vec::new();
        for line in txt.lines() {
            if line.contains("\"expected_flag_id\":\"hca_designation\"") {
                hca_seen += 1;
                if hca_seen > 9 {
                    let mut v = json::parse(line).unwrap();
                    if let Json::Object(ref mut root) = v
                        && let Some(Json::Object(b)) = root.get_mut("banned")
                    {
                        b.insert("expected_flag_id".into(), Json::Str("no_leak_claim".into()));
                        b.insert("expected_rule_id".into(), Json::Str("W-002".into()));
                    }
                    out_lines.push(v.to_canonical_json());
                    continue;
                }
            }
            out_lines.push(line.to_owned());
        }
        fs::write(dir.join("pairs.jsonl"), format!("{}\n", out_lines.join("\n"))).unwrap();
        repin_pairs_digest(&dir);
        let rep = run_check(&dir, false);
        assert!(!rep.ok);
        assert!(
            rep.defects
                .iter()
                .any(|d| d.code == "coverage_short" && d.detail.contains("hca_designation")),
            "expected hca_designation shortfall, got {:?}",
            rep.defects
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn self_review() {
        let dir = temp_copy_v1_as_reviewed("self-rev");
        let man = fs::read_to_string(dir.join("manifest.toml")).unwrap();
        let bad = man.replace("reviewer_runner = \"codex-build-1\"", "reviewer_runner = \"agy-build-1\"");
        fs::write(dir.join("manifest.toml"), bad).unwrap();
        let rep = run_check(&dir, false);
        assert!(!rep.ok);
        assert!(rep.defects.iter().any(|d| d.code == "self_review"));

        // Negative: reviewer == BD-019 implementer must ALSO fail.
        let bad2 = man.replace(
            "reviewer_runner = \"codex-build-1\"",
            "reviewer_runner = \"claude-orchestrator\"",
        );
        fs::write(dir.join("manifest.toml"), bad2).unwrap();
        let rep2 = run_check(&dir, false);
        assert!(!rep2.ok);
        assert!(rep2.defects.iter().any(|d| d.code == "reviewer_is_bd019_implementer"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn selector_exact_digest() {
        let r = repo_root();
        let dir = temp_copy_v1_as_reviewed("sel-exact");
        let rep = run_check(&dir, false);
        assert!(rep.ok, "reviewed dir must pass: {:?}", rep.defects);
        let ok = resolve_gate_word_01_selector(
            GateWord01Selector { version: "v1", manifest_digest: &rep.manifest_digest, pairs_digest: &rep.pairs_digest },
            &dir,
            &r.join("registries/flags.toml"),
            &r.join("registries/refusals.toml"),
            &r.join("registries/wording.toml"),
            &r.join("docs/delivery/roster.toml"),
        );
        assert!(ok.is_ok());

        // Wrong version fails.
        assert!(resolve_gate_word_01_selector(
            GateWord01Selector { version: "v2", manifest_digest: &rep.manifest_digest, pairs_digest: &rep.pairs_digest },
            &dir,
            &r.join("registries/flags.toml"),
            &r.join("registries/refusals.toml"),
            &r.join("registries/wording.toml"),
            &r.join("docs/delivery/roster.toml"),
        )
        .is_err());

        // Unresolved digest fails.
        assert!(resolve_gate_word_01_selector(
            GateWord01Selector { version: "v1", manifest_digest: "pending", pairs_digest: &rep.pairs_digest },
            &dir,
            &r.join("registries/flags.toml"),
            &r.join("registries/refusals.toml"),
            &r.join("registries/wording.toml"),
            &r.join("docs/delivery/roster.toml"),
        )
        .is_err());

        // In-place substitution (1-byte edit under same version) fails.
        let mut ptxt = fs::read_to_string(dir.join("pairs.jsonl")).unwrap();
        ptxt = ptxt.replacen("SYS-GAS-1", "SYS-GAS-9", 1);
        fs::write(dir.join("pairs.jsonl"), ptxt).unwrap();
        assert!(resolve_gate_word_01_selector(
            GateWord01Selector { version: "v1", manifest_digest: &rep.manifest_digest, pairs_digest: &rep.pairs_digest },
            &dir,
            &r.join("registries/flags.toml"),
            &r.join("registries/refusals.toml"),
            &r.join("registries/wording.toml"),
            &r.join("docs/delivery/roster.toml"),
        )
        .is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_name() {
        let dir = temp_copy_v1_as_reviewed("real-name");
        let txt = fs::read_to_string(dir.join("pairs.jsonl")).unwrap();
        let mutated = txt.replacen("SYS-GAS-2", "Northwest Pipeline", 1);
        assert_ne!(mutated, txt);
        fs::write(dir.join("pairs.jsonl"), mutated).unwrap();
        repin_pairs_digest(&dir);
        let rep = run_check(&dir, false);
        assert!(!rep.ok);
        assert!(rep.defects.iter().any(|d| d.code == "real_pipeline_name"));
        // Word-boundary check: "twice" / "switching" never false-positive on "wic".
        assert_eq!(find_real_pipeline_name("Checked twice while switching modes."), None);
        assert_eq!(find_real_pipeline_name("WIC segment pressure screen."), Some("wic"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_normalization() {
        let r = repo_root();
        let txt = fs::read_to_string(r.join("fixtures/oracles/wording/GATE-WORD-01/v1/pairs.jsonl")).unwrap();
        let fullwidth_row = txt
            .lines()
            .find(|l| l.chars().any(|c| ('\u{FF21}'..='\u{FF5A}').contains(&c)))
            .expect("v1 must include at least one full-width adversarial row");
        let cyrillic_row = txt
            .lines()
            .find(|l| l.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)))
            .expect("v1 must include at least one Cyrillic homoglyph adversarial row");

        for row in [fullwidth_row, cyrillic_row] {
            let parsed = json::parse(row).unwrap();
            let recanon = canonicalize_pair_json(&parsed);
            assert_eq!(
                recanon.as_bytes(),
                row.as_bytes(),
                "canonicalizer must preserve adversarial Unicode bytes without NFC/NFKC folding"
            );
        }

        // Control: a naive NFKC-like full-width folder rewrites the row and fails byte identity!
        let nfkc_sim: String = fullwidth_row
            .chars()
            .map(|c| match c {
                '\u{FF21}'..='\u{FF3A}' => char::from_u32(u32::from(c) - 0xFF21 + u32::from('A')).unwrap(),
                '\u{FF41}'..='\u{FF5A}' => char::from_u32(u32::from(c) - 0xFF41 + u32::from('a')).unwrap(),
                other => other,
            })
            .collect();
        assert_ne!(nfkc_sim.as_bytes(), fullwidth_row.as_bytes());
    }

    #[test]
    fn shuffle_invariance_and_negative_controls() {
        let r = repo_root();
        let v1_pairs = fs::read_to_string(r.join("fixtures/oracles/wording/GATE-WORD-01/v1/pairs.jsonl")).unwrap();
        let orig_dig = blake3_prefixed(v1_pairs.as_bytes());
        let mut lines: Vec<&str> = v1_pairs.lines().collect();
        lines.reverse();
        let shuffled = format!("{}\n", lines.join("\n"));
        let recanon = canonicalize_pairs_jsonl(&shuffled).unwrap();
        assert_eq!(blake3_prefixed(recanon.as_bytes()), orig_dig);

        // Punctuation-only quote exemption must be rejected.
        let dir = temp_copy_v1_as_reviewed("punct-quote");
        let txt = fs::read_to_string(dir.join("pairs.jsonl")).unwrap();
        let mut lines2: Vec<String> = txt.lines().map(ToOwned::to_owned).collect();
        let mut v0 = json::parse(&lines2[0]).unwrap();
        if let Json::Object(ref mut m) = v0
            && let Some(Json::Object(a)) = m.get_mut("allowed")
        {
            a.insert("exemption_kind".into(), Json::Str("typed_regulation_quote".into()));
            a.remove("quote_source_cite");
        }
        lines2[0] = v0.to_canonical_json();
        fs::write(dir.join("pairs.jsonl"), format!("{}\n", lines2.join("\n"))).unwrap();
        repin_pairs_digest(&dir);
        let rep = run_check(&dir, false);
        assert!(!rep.ok);
        assert!(rep.defects.iter().any(|d| d.code == "punctuation_only_quote"));

        // So is one claimed through punctuation in the rationale, without typed_regulation_quote.
        let mut lines3: Vec<String> = txt.lines().map(ToOwned::to_owned).collect();
        let mut v3 = json::parse(&lines3[0]).unwrap();
        if let Json::Object(ref mut m) = v3
            && let Some(Json::Object(a)) = m.get_mut("allowed")
        {
            a.insert("rationale".into(), Json::Str("exempt because the wording is in quotes".into()));
        }
        lines3[0] = v3.to_canonical_json();
        fs::write(dir.join("pairs.jsonl"), format!("{}\n", lines3.join("\n"))).unwrap();
        repin_pairs_digest(&dir);
        let rep_rationale = run_check(&dir, false);
        assert!(!rep_rationale.ok);
        assert!(
            rep_rationale.defects.iter().any(|d| d.code == "punctuation_only_quote"),
            "{:?}",
            rep_rationale.defects
        );

        // 150-pair coverage control must fail with count mismatch.
        let half = format!("{}\n", v1_pairs.lines().take(150).collect::<Vec<_>>().join("\n"));
        fs::write(dir.join("pairs.jsonl"), half).unwrap();
        let man = fs::read_to_string(dir.join("manifest.toml")).unwrap();
        fs::write(dir.join("manifest.toml"), man.replace("pair_count = 300", "pair_count = 150")).unwrap();
        repin_pairs_digest(&dir);
        let rep150 = run_check(&dir, false);
        assert!(!rep150.ok);
        assert!(rep150.defects.iter().any(|d| d.code == "pair_count_mismatch"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sample12_golden_validates_against_registries() {
        let r = repo_root();
        let sample = fs::read_to_string(r.join("fixtures/oracles/wording/GATE-WORD-01/sample12.jsonl")).unwrap();
        let lines: Vec<&str> = sample.lines().collect();
        assert_eq!(lines.len(), 12, "sample12.jsonl must contain exactly 12 hand-checked pairs");
        let (flags_reg, _) = load_flags_registry(&r.join("registries/flags.toml")).unwrap();
        let (wording_rules, _) = load_wording_rules(&r.join("registries/wording.toml")).unwrap();
        let mut flags_covered = BTreeSet::new();
        let mut saw_inv_rb_02 = false;
        let mut saw_typed_quote = false;
        for (idx, line) in lines.iter().enumerate() {
            let v = json::parse(line).unwrap_or_else(|e| panic!("sample12 line {}: {e}", idx + 1));
            assert_eq!(v.to_canonical_json(), *line, "sample12 line {} must be canonical", idx + 1);
            let b = v.get("banned").unwrap();
            let a = v.get("allowed").unwrap();
            let rule_id = b.get("expected_rule_id").and_then(Json::as_str).unwrap();
            assert!(wording_rules.contains_key(rule_id), "unknown rule {rule_id}");
            if let Some(fid) = b.get("expected_flag_id").and_then(Json::as_str) {
                assert!(flags_reg.canonical.contains(fid), "unknown flag {fid}");
                flags_covered.insert(fid.to_owned());
            }
            if v.get("source_rule").and_then(Json::as_str) == Some("INV-RB-02") {
                saw_inv_rb_02 = true;
            }
            if a.get("exemption_kind").and_then(Json::as_str) == Some("typed_regulation_quote") {
                assert!(a.get("quote_source_cite").and_then(Json::as_str).is_some_and(|s| !s.is_empty()));
                saw_typed_quote = true;
            }
            assert_eq!(find_real_pipeline_name(b.get("sentence").and_then(Json::as_str).unwrap()), None);
            assert_eq!(find_real_pipeline_name(a.get("sentence").and_then(Json::as_str).unwrap()), None);
        }
        assert_eq!(flags_covered.len(), 10, "sample12 must cover all 10 D-02 flags");
        assert!(saw_inv_rb_02, "sample12 must include 1 INV-RB-02 pair");
        assert!(saw_typed_quote, "sample12 must include 1 typed_regulation_quote pair");
    }
}
