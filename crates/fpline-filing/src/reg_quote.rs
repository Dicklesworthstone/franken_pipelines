//! eCFR quote and edition verifier, `ws-collapse-v1` canonicalization, and `reg show`/`reg diff`/`reg list`
//! core engine (`BD-066`, `IW-08`, `GATE-REG-01`, §22.10, §39.8, §52.3).
//!
//! Governing comparison rule (`ws-collapse-v1`):
//! - Operates on XML-decoded text content (entities decoded, markup/comments stripped via `crate::ecfr`).
//! - Collapses each run of Unicode `White_Space` characters (including spaces, tabs, line breaks,
//!   and U+00A0 no-break space) into one ASCII `U+0020` space, and trims leading/trailing whitespace.
//! - Preserves letters, case, digits, punctuation, hyphens (`-`) vs en/em dashes (`–`/`—`),
//!   straight (`"`) vs curly (`“”`) quotation marks, and section signs (`§`) verbatim.
//! - Records the `raw_exact` result alongside the governing `ws-collapse-v1` result as an
//!   independent diagnostic while preserving raw XML bytes, SHA-256 digests, and `EcfrLocator`s.
//!
//! Refusal codes (lead ruling on IW-08 / P7 OPEN-SAFE-5):
//! - `206` (`Stale`): operative decision using a superseded edition at its effective/compliance dates
//!   (404 `StaleAsCurrent` is NEVER substituted for 206).
//! - `221` (`VintageUnspecified`): missing required `--as-of` / `--from` / `--to` edition vintage.
//! - `406` (`RegimePendingUnbannered`): pending NPRM rule used without bannering / outside floor rules.
//! - `247` (`DigestMismatch`): pinned XML bytes disagree with `source_sha256`.
//! - `270` (`MissingSection` / `UnknownCitation`): citation/section/edition absent from pinned registry.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::Path;

use fpline_time::CivilDate;
use fpline_xbrl::sha256::sha256_bytes;

use crate::ecfr::{EcfrDocument, EcfrError, EcfrLocator, EcfrSource, decode_ecfr};

/// Canonicalization identifier governed by §22.10, §39.8, and §52.3 `GATE-REG-01`.
pub const CANONICALIZATION_ID: &str = "ws-collapse-v1";

/// Collapse runs of Unicode `White_Space` characters to a single ASCII space (`U+0020`) and trim.
///
/// Strictly preserves case, hyphens vs dashes, straight vs curly quotation marks, `§`, and all
/// non-whitespace characters verbatim.
#[must_use]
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

/// Format a 32-byte digest as `sha256:<64 lower hex>`.
#[must_use]
pub fn format_sha256(bytes: [u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(71);
    out.push_str("sha256:");
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Parse `sha256:<64 lower hex>` into a 32-byte digest.
pub fn parse_sha256_prefixed(s: &str) -> Result<[u8; 32], RegQuoteError> {
    let hex = s.strip_prefix("sha256:").ok_or_else(|| {
        RegQuoteError::ParseError(format!("expected sha256:<64hex> digest, got `{s}`"))
    })?;
    if hex.len() != 64 {
        return Err(RegQuoteError::ParseError(format!(
            "expected 64 hex chars after sha256:, got {}",
            hex.len()
        )));
    }
    let mut out = [0u8; 32];
    let bytes = hex.as_bytes();
    for (idx, slot) in out.iter_mut().enumerate() {
        let hi = decode_hex_nibble(bytes[idx * 2])?;
        let lo = decode_hex_nibble(bytes[idx * 2 + 1])?;
        *slot = (hi << 4) | lo;
    }
    Ok(out)
}

fn decode_hex_nibble(b: u8) -> Result<u8, RegQuoteError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        _ => Err(RegQuoteError::ParseError(format!(
            "expected lowercase hex character in sha256 digest, got byte 0x{b:02x}"
        ))),
    }
}

/// CELL-REG `LegalFact` status for a `RegulationText` row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RegulationStatus {
    InForce,
    Amended {
        superseded_on: CivilDate,
    },
    PendingNprm {
        docket: String,
        fr_cite: String,
        comments_close: CivilDate,
    },
}

impl RegulationStatus {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::InForce => "in_force",
            Self::Amended { .. } => "amended",
            Self::PendingNprm { .. } => "pending_nprm",
        }
    }
}

/// CELL-REG `LegalFact` kind representing a pinned regulatory paragraph/section text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegulationText {
    pub issuer: String,
    pub title: u16,
    pub part: String,
    pub section: String,
    pub paragraph: String,
    pub ecfr_edition: CivilDate,
    pub text_sha256: [u8; 32],
    pub raw_sha256: [u8; 32],
    pub status: RegulationStatus,
    pub regime_pending: bool,
    pub locator: EcfrLocator,
    pub text: String,
}

/// Decision binder binding a rule and pinned edition (`RegulatoryBasis{rule, edition}`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegulatoryBasis {
    pub rule: String,
    pub title: u16,
    pub part: String,
    pub section: String,
    pub edition: CivilDate,
    /// Set true when the caller explicitly carries the `regime_pending` banner on a pending rule.
    pub regime_pending_bannered: bool,
    /// Set true only if the caller attempts to treat a pending NPRM as the operative rule.
    pub invoking_pending_rule: bool,
}

/// Pinned eCFR versioner XML part edition row from `registries/reg_citations.toml`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegPartPin {
    pub title: u16,
    pub part: String,
    pub edition: CivilDate,
    pub effective_from: CivilDate,
    pub superseded_on: Option<CivilDate>,
    pub source_fixture: String,
    pub source_sha256: [u8; 32],
    pub provenance: String,
}

/// Citation row from `registries/reg_citations.toml`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegCitationRow {
    pub id: String,
    pub cite: String,
    pub title: u16,
    pub part: String,
    pub section: String,
    pub paragraph: String,
    pub edition: CivilDate,
    pub owning_row: String,
    pub quoted_span: String,
    pub status: RegulationStatus,
    pub regime_pending: bool,
}

/// Result of comparing one registered quote span against its pinned eCFR versioner XML.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuoteComparison {
    pub citation_id: String,
    pub cite: String,
    pub edition: CivilDate,
    pub canonicalization_id: &'static str,
    pub span_sha256: [u8; 32],
    pub governing_match: bool,
    pub raw_exact_match: bool,
    pub matched_paragraph_ordinal: Option<usize>,
    pub matched_locator: Option<EcfrLocator>,
    pub matched_raw_sha256: Option<[u8; 32]>,
    pub matched_text_sha256: Option<[u8; 32]>,
    pub source_sha256: [u8; 32],
}

/// Result of `fpline reg show <cite> --as-of <date>`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegShowResult {
    pub cite: String,
    pub title: u16,
    pub part: String,
    pub section: String,
    pub as_of: CivilDate,
    pub edition: CivilDate,
    pub effective_from: CivilDate,
    pub superseded_on: Option<CivilDate>,
    pub source_fixture: String,
    pub source_sha256: [u8; 32],
    pub provenance: String,
    pub heading: Option<String>,
    pub paragraphs: Vec<RegulationText>,
    pub regime_pending: bool,
    pub pending_notices: Vec<PendingNotice>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNotice {
    pub citation_id: String,
    pub docket: String,
    pub fr_cite: String,
    pub comments_close: CivilDate,
}

/// One paragraph-level diff entry in `fpline reg diff`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegDiffEntry {
    pub ordinal: usize,
    pub change: &'static str,
    pub from_text: Option<String>,
    pub to_text: Option<String>,
    pub from_raw_sha256: Option<[u8; 32]>,
    pub to_raw_sha256: Option<[u8; 32]>,
    pub from_text_sha256: Option<[u8; 32]>,
    pub to_text_sha256: Option<[u8; 32]>,
    pub from_locator: Option<EcfrLocator>,
    pub to_locator: Option<EcfrLocator>,
}

/// Result of `fpline reg diff <cite> --from <edition> --to <edition>`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegDiffResult {
    pub cite: String,
    pub title: u16,
    pub part: String,
    pub section: String,
    pub from_edition: CivilDate,
    pub to_edition: CivilDate,
    pub from_source_sha256: [u8; 32],
    pub to_source_sha256: [u8; 32],
    pub entries: Vec<RegDiffEntry>,
    pub changed_count: usize,
}

/// Verdict returned by `check_decision_edition` when an edition is valid for operative dates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecisionEditionVerdict {
    pub rule: String,
    pub edition: CivilDate,
    pub effective_from: CivilDate,
    pub regime_pending: bool,
    pub floor_in_force_edition: CivilDate,
}

/// Typed errors with exact canonical refusal codes (`206`, `221`, `406`, `247`, `270`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RegQuoteError {
    /// `FPLINE-REF-221` (`VintageUnspecified`)
    VintageUnspecified { detail: String },
    /// `FPLINE-REF-206` (`Stale`) — superseded edition at operative effective/compliance dates.
    StaleEdition {
        rule: String,
        cited_edition: CivilDate,
        superseded_on: CivilDate,
        operative_date: CivilDate,
        in_force_edition: Option<CivilDate>,
    },
    /// `FPLINE-REF-406` (`RegimePendingUnbannered`)
    RegimePendingUnbannered { rule: String, docket: String },
    /// Future effective date cannot replace current duties before it takes effect.
    FutureEditionNotEffective {
        rule: String,
        cited_edition: CivilDate,
        effective_from: CivilDate,
        operative_date: CivilDate,
    },
    /// Missing required CFR edition on a citation row.
    MissingEdition { citation_id: String },
    /// Citation references a `(title, part, edition)` without a pinned eCFR XML part.
    MissingPartPin {
        title: u16,
        part: String,
        edition: CivilDate,
    },
    /// Unknown citation, section, or edition.
    UnknownCitation { detail: String },
    /// Quoted span could not be located in the pinned edition under `ws-collapse-v1`.
    QuoteNotFound {
        citation_id: String,
        cite: String,
        edition: CivilDate,
    },
    /// Underlying eCFR XML decode or SHA-256 verification failure.
    Ecfr(EcfrError),
    /// Registry TOML parse or schema error.
    ParseError(String),
    /// I/O error reading registry or pinned XML fixture.
    IoError(String),
}

impl RegQuoteError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::VintageUnspecified { .. } => 221,
            Self::StaleEdition { .. } | Self::FutureEditionNotEffective { .. } => 206,
            Self::RegimePendingUnbannered { .. } => 406,
            Self::Ecfr(e) => match e.refusal_code() {
                Some(code) => code,
                None => 242,
            },
            Self::UnknownCitation { .. } | Self::MissingPartPin { .. } => 270,
            Self::MissingEdition { .. }
            | Self::QuoteNotFound { .. }
            | Self::ParseError(_)
            | Self::IoError(_) => 201,
        }
    }

    #[must_use]
    pub const fn refusal_name(&self) -> &'static str {
        match self {
            Self::VintageUnspecified { .. } => "VintageUnspecified",
            Self::StaleEdition { .. } | Self::FutureEditionNotEffective { .. } => "Stale",
            Self::RegimePendingUnbannered { .. } => "RegimePendingUnbannered",
            Self::Ecfr(e) => match e.refusal_code() {
                Some(247) => "DigestMismatch",
                Some(270) => "MissingSection",
                Some(207) => "AmbiguousSection",
                _ => "SchemaDrift",
            },
            Self::UnknownCitation { .. } | Self::MissingPartPin { .. } => "MissingSection",
            Self::MissingEdition { .. } => "MissingEdition",
            Self::QuoteNotFound { .. } => "QuoteNotFound",
            Self::ParseError(_) => "ParseError",
            Self::IoError(_) => "IoError",
        }
    }
}

impl fmt::Display for RegQuoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VintageUnspecified { detail } => write!(f, "FPLINE-REF-221 VintageUnspecified: {detail}"),
            Self::StaleEdition {
                rule,
                cited_edition,
                superseded_on,
                operative_date,
                in_force_edition,
            } => write!(
                f,
                "FPLINE-REF-206 Stale: decision for `{rule}` cites edition {cited_edition}, superseded on {superseded_on} (operative date {operative_date}; in-force edition: {})",
                in_force_edition.map_or_else(|| "none".into(), |d| d.to_string())
            ),
            Self::RegimePendingUnbannered { rule, docket } => write!(
                f,
                "FPLINE-REF-406 RegimePendingUnbannered: `{rule}` invokes pending docket `{docket}` without regime_pending banner"
            ),
            Self::FutureEditionNotEffective {
                rule,
                cited_edition,
                effective_from,
                operative_date,
            } => write!(
                f,
                "FPLINE-REF-206 Stale: edition {cited_edition} for `{rule}` is not effective until {effective_from} (operative date {operative_date})"
            ),
            Self::MissingEdition { citation_id } => {
                write!(f, "citation `{citation_id}` is missing a pinned CFR edition date")
            }
            Self::MissingPartPin { title, part, edition } => write!(
                f,
                "no pinned eCFR XML part for {title} CFR Part {part} at edition {edition}"
            ),
            Self::UnknownCitation { detail } => write!(f, "unknown citation: {detail}"),
            Self::QuoteNotFound {
                citation_id,
                cite,
                edition,
            } => write!(
                f,
                "quoted span for `{citation_id}` ({cite} @ {edition}) not found under {CANONICALIZATION_ID} (hand review required)"
            ),
            Self::Ecfr(e) => write!(f, "eCFR XML verification failed: {e}"),
            Self::ParseError(s) => write!(f, "reg_citations parse error: {s}"),
            Self::IoError(s) => write!(f, "reg_citations I/O error: {s}"),
        }
    }
}

impl std::error::Error for RegQuoteError {}

impl From<EcfrError> for RegQuoteError {
    fn from(value: EcfrError) -> Self {
        Self::Ecfr(value)
    }
}

/// Compare one quoted span against an already-decoded, SHA-256-verified `EcfrDocument` section.
///
/// Always stamps `canonicalization_id = "ws-collapse-v1"` and records BOTH the governing
/// `ws-collapse-v1` match AND the independent `raw_exact_match` diagnostic.
pub fn verify_quote_against_ecfr(
    doc: &EcfrDocument<'_>,
    citation_id: &str,
    cite: &str,
    section_number: &str,
    quoted_span: &str,
) -> Result<QuoteComparison, RegQuoteError> {
    let section = doc.section(section_number)?;
    let norm_quote = ws_collapse_v1(quoted_span);
    if norm_quote.is_empty() {
        return Err(RegQuoteError::ParseError(format!(
            "citation `{citation_id}` has empty quoted_span"
        )));
    }
    let span_sha256 = sha256_bytes(quoted_span.as_bytes());

    // Search paragraphs in source order (then heading), preferring raw_exact_match == true over
    // a ws-collapse-v1-only match so an earlier non-exact paragraph never shadows an exact match.
    let mut best: Option<QuoteComparison> = None;
    for (idx, para) in section.paragraphs().iter().enumerate() {
        let norm_para = ws_collapse_v1(para.text());
        if norm_para.contains(&norm_quote) {
            let raw_exact_match = para.text().contains(quoted_span);
            let candidate = QuoteComparison {
                citation_id: citation_id.to_owned(),
                cite: cite.to_owned(),
                edition: doc.identity().edition,
                canonicalization_id: CANONICALIZATION_ID,
                span_sha256,
                governing_match: true,
                raw_exact_match,
                matched_paragraph_ordinal: Some(idx + 1),
                matched_locator: Some(para.locator().clone()),
                matched_raw_sha256: Some(para.raw_sha256()),
                matched_text_sha256: Some(para.text_sha256()),
                source_sha256: doc.source_sha256(),
            };
            if raw_exact_match {
                return Ok(candidate);
            }
            if best.is_none() {
                best = Some(candidate);
            }
        }
    }
    if let Some(heading) = section.heading()
        && ws_collapse_v1(heading.text()).contains(&norm_quote)
    {
        let raw_exact_match = heading.text().contains(quoted_span);
        let candidate = QuoteComparison {
            citation_id: citation_id.to_owned(),
            cite: cite.to_owned(),
            edition: doc.identity().edition,
            canonicalization_id: CANONICALIZATION_ID,
            span_sha256,
            governing_match: true,
            raw_exact_match,
            matched_paragraph_ordinal: Some(0),
            matched_locator: Some(heading.locator().clone()),
            matched_raw_sha256: Some(heading.raw_sha256()),
            matched_text_sha256: Some(heading.text_sha256()),
            source_sha256: doc.source_sha256(),
        };
        if raw_exact_match || best.is_none() {
            return Ok(candidate);
        }
    }
    if let Some(found) = best {
        return Ok(found);
    }

    Ok(QuoteComparison {
        citation_id: citation_id.to_owned(),
        cite: cite.to_owned(),
        edition: doc.identity().edition,
        canonicalization_id: CANONICALIZATION_ID,
        span_sha256,
        governing_match: false,
        raw_exact_match: false,
        matched_paragraph_ordinal: None,
        matched_locator: None,
        matched_raw_sha256: None,
        matched_text_sha256: None,
        source_sha256: doc.source_sha256(),
    })
}

/// Parse a CFR citation string such as `"18 CFR 284.13(d)(1)"`, `"18 CFR 342.3"`, or `"49 CFR 192.933(b)"`
/// into `(title, part, section, optional_paragraph)`.
pub fn parse_cfr_cite(cite: &str) -> Result<(u16, String, String, Option<String>), RegQuoteError> {
    let trimmed = cite.trim();
    let mut parts = trimmed.split_whitespace();
    let title_str = parts.next().ok_or_else(|| RegQuoteError::UnknownCitation {
        detail: format!("empty citation `{cite}`"),
    })?;
    let cfr_kw = parts.next().ok_or_else(|| RegQuoteError::UnknownCitation {
        detail: format!("expected `<title> CFR <section>`, got `{cite}`"),
    })?;
    if !cfr_kw.eq_ignore_ascii_case("CFR") {
        return Err(RegQuoteError::UnknownCitation {
            detail: format!("expected `CFR` token in `{cite}`"),
        });
    }
    let rest = parts.collect::<Vec<_>>().join("");
    if rest.is_empty() {
        return Err(RegQuoteError::UnknownCitation {
            detail: format!("missing section in `{cite}`"),
        });
    }
    let title: u16 = title_str.parse().map_err(|_| RegQuoteError::UnknownCitation {
        detail: format!("invalid CFR title `{title_str}` in `{cite}`"),
    })?;
    let clean_rest = rest.trim_start_matches('§').trim();
    let (section, paragraph) = match clean_rest.find('(') {
        Some(idx) => (&clean_rest[..idx], Some(clean_rest[idx..].to_owned())),
        None => (clean_rest, None),
    };
    let (part, sec_tail) = section.split_once('.').ok_or_else(|| RegQuoteError::UnknownCitation {
        detail: format!("expected `<part>.<section>` in `{cite}`"),
    })?;
    if part.is_empty() || sec_tail.is_empty() {
        return Err(RegQuoteError::UnknownCitation {
            detail: format!("invalid section `{section}` in `{cite}`"),
        });
    }
    Ok((title, part.to_owned(), section.to_owned(), paragraph))
}

/// In-memory catalog of pinned `registries/reg_citations.toml` part editions, XML payloads, and citations.
#[derive(Clone, Debug)]
pub struct RegCitationCatalog {
    part_pins: Vec<RegPartPin>,
    citations: Vec<RegCitationRow>,
    xml_by_pin: BTreeMap<(u16, String, CivilDate), Vec<u8>>,
}

const EMBED_REG_CITATIONS_TOML: &str = include_str!("../../../registries/reg_citations.toml");
const EMBED_FIXTURES: &[(&str, &[u8])] = &[
    (
        "data/fixtures/bd-066/title-18-part-284-2026-11-27.xml",
        include_bytes!("../../../data/fixtures/bd-066/title-18-part-284-2026-11-27.xml"),
    ),
    (
        "data/fixtures/bd-066/title-18-part-342-2025-07-01.xml",
        include_bytes!("../../../data/fixtures/bd-066/title-18-part-342-2025-07-01.xml"),
    ),
    (
        "data/fixtures/bd-066/title-18-part-342-2026-11-25.xml",
        include_bytes!("../../../data/fixtures/bd-066/title-18-part-342-2026-11-25.xml"),
    ),
    (
        "data/fixtures/bd-066/title-49-part-192-2026-11-27.xml",
        include_bytes!("../../../data/fixtures/bd-066/title-49-part-192-2026-11-27.xml"),
    ),
];

impl RegCitationCatalog {
    /// Load the compile-time embedded `registries/reg_citations.toml` and pinned M0 fixtures.
    pub fn embedded() -> Result<Self, RegQuoteError> {
        Self::from_toml_str_with_loader(EMBED_REG_CITATIONS_TOML, |rel| {
            EMBED_FIXTURES
                .iter()
                .find(|(path, _)| *path == rel)
                .map(|(_, bytes)| bytes.to_vec())
                .ok_or_else(|| {
                    RegQuoteError::IoError(format!("embedded fixture missing for `{rel}`"))
                })
        })
    }

    /// Load `registries/reg_citations.toml` and all referenced pinned XML files from `repo_root`.
    pub fn load_from_repo_root(repo_root: &Path) -> Result<Self, RegQuoteError> {
        use std::io::Read as _;
        use std::path::Component;
        const MAX_REG_TOML_BYTES: usize = 16 * 1024 * 1024;
        const MAX_REG_XML_BYTES: usize = 64 * 1024 * 1024;

        let check_real_dir = |p: &Path| -> Result<(), RegQuoteError> {
            let sm = fs::symlink_metadata(p)
                .map_err(|e| RegQuoteError::IoError(format!("stat {}: {e}", p.display())))?;
            if sm.file_type().is_symlink() || !sm.file_type().is_dir() {
                return Err(RegQuoteError::IoError(format!(
                    "refusing symlink or non-directory {}",
                    p.display()
                )));
            }
            Ok(())
        };
        let read_regular_bounded = |p: &Path, max_bytes: usize| -> Result<Vec<u8>, RegQuoteError> {
            let sm = fs::symlink_metadata(p)
                .map_err(|e| RegQuoteError::IoError(format!("stat {}: {e}", p.display())))?;
            if sm.file_type().is_symlink() || !sm.file_type().is_file() {
                return Err(RegQuoteError::IoError(format!(
                    "refusing symlink or non-regular file {}",
                    p.display()
                )));
            }
            let mut opts = fs::OpenOptions::new();
            opts.read(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.custom_flags(reg_unix_nofollow_nonblock_flags());
            }
            let file = opts
                .open(p)
                .map_err(|e| RegQuoteError::IoError(format!("open {}: {e}", p.display())))?;
            let fm = file
                .metadata()
                .map_err(|e| RegQuoteError::IoError(format!("fstat {}: {e}", p.display())))?;
            if !fm.file_type().is_file() {
                return Err(RegQuoteError::IoError(format!(
                    "refusing non-regular file {}",
                    p.display()
                )));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if (sm.dev(), sm.ino()) != (fm.dev(), fm.ino()) {
                    return Err(RegQuoteError::IoError(format!(
                        "file identity changed during open {}",
                        p.display()
                    )));
                }
            }
            if fm.len() > max_bytes as u64 {
                return Err(RegQuoteError::IoError(format!(
                    "file {} exceeds {max_bytes}-byte limit",
                    p.display()
                )));
            }
            let mut buf = Vec::new();
            let limit = (max_bytes as u64).saturating_add(1);
            file.take(limit)
                .read_to_end(&mut buf)
                .map_err(|e| RegQuoteError::IoError(format!("read {}: {e}", p.display())))?;
            if buf.len() > max_bytes {
                return Err(RegQuoteError::IoError(format!(
                    "file {} exceeds {max_bytes}-byte limit",
                    p.display()
                )));
            }
            Ok(buf)
        };
        if repo_root.as_os_str().is_empty()
            || repo_root
                .components()
                .any(|c| matches!(c, Component::ParentDir))
        {
            return Err(RegQuoteError::IoError(format!(
                "refusing empty or parent-traversal repo root {}",
                repo_root.display()
            )));
        }
        let norm_root: std::path::PathBuf = repo_root.components().collect();
        check_real_dir(&norm_root)?;
        check_real_dir(&norm_root.join("registries"))?;
        let reg_path = norm_root.join("registries").join("reg_citations.toml");
        let toml_bytes = read_regular_bounded(&reg_path, MAX_REG_TOML_BYTES)?;
        let toml_text = String::from_utf8(toml_bytes).map_err(|e| {
            RegQuoteError::IoError(format!("non-UTF-8 {}: {e}", reg_path.display()))
        })?;
        Self::from_toml_str_with_loader(&toml_text, |rel| {
            let has_bad_char = |c: char| {
                c.is_control()
                    || matches!(
                        c,
                        '\\' | ':'
                            | '\u{061c}'
                            | '\u{200b}'..='\u{200f}'
                            | '\u{2028}'..='\u{202e}'
                            | '\u{2060}'..='\u{2069}'
                            | '\u{feff}'
                    )
            };
            if rel.chars().any(has_bad_char)
                || rel.split('/').any(|s| {
                    s.is_empty() || s == "." || s == ".." || s != s.trim() || s.ends_with('.')
                })
            {
                return Err(RegQuoteError::IoError(format!(
                    "refusing non-canonical citation path `{rel}`"
                )));
            }
            let rel_path = Path::new(rel);
            let mut normals = Vec::new();
            for comp in rel_path.components() {
                match comp {
                    Component::Normal(seg) => normals.push(seg),
                    _ => {
                        return Err(RegQuoteError::IoError(format!(
                            "refusing non-relative or traversal citation path `{rel}`"
                        )));
                    }
                }
            }
            if normals.is_empty() {
                return Err(RegQuoteError::IoError(format!(
                    "refusing empty citation path `{rel}`"
                )));
            }
            let mut cur = norm_root.clone();
            for dir_seg in &normals[..normals.len() - 1] {
                cur.push(dir_seg);
                check_real_dir(&cur)?;
            }
            cur.push(normals[normals.len() - 1]);
            read_regular_bounded(&cur, MAX_REG_XML_BYTES)
        })
    }

    /// Construct a catalog from TOML text and a custom XML byte loader (useful for tests/CAS).
    pub fn from_toml_str_with_loader<F>(
        toml_text: &str,
        mut load_xml: F,
    ) -> Result<Self, RegQuoteError>
    where
        F: FnMut(&str) -> Result<Vec<u8>, RegQuoteError>,
    {
        let (part_pins, citations) = parse_reg_citations_toml(toml_text)?;
        let mut xml_by_pin = BTreeMap::new();
        for pin in &part_pins {
            let key = (pin.title, pin.part.clone(), pin.edition);
            if xml_by_pin.contains_key(&key) {
                return Err(RegQuoteError::ParseError(format!(
                    "duplicate [[part_pin]] for {} CFR Part {} @ {}",
                    pin.title, pin.part, pin.edition
                )));
            }
            let bytes = load_xml(&pin.source_fixture)?;
            xml_by_pin.insert(key, bytes);
        }
        Ok(Self {
            part_pins,
            citations,
            xml_by_pin,
        })
    }

    /// Build directly from structured components (useful for metamorphic / unit tests).
    pub fn from_parts(
        part_pins: Vec<RegPartPin>,
        citations: Vec<RegCitationRow>,
        xml_by_pin: BTreeMap<(u16, String, CivilDate), Vec<u8>>,
    ) -> Self {
        Self {
            part_pins,
            citations,
            xml_by_pin,
        }
    }

    /// Return a cloned catalog with an additional pinned edition added (metamorphic testing helper).
    #[must_use]
    pub fn with_added_pin(&self, pin: RegPartPin, xml_bytes: Vec<u8>) -> Self {
        let mut next = self.clone();
        next.xml_by_pin
            .insert((pin.title, pin.part.clone(), pin.edition), xml_bytes);
        next.part_pins.push(pin);
        next
    }

    #[must_use]
    pub fn part_pins(&self) -> &[RegPartPin] {
        &self.part_pins
    }

    #[must_use]
    pub fn citations(&self) -> &[RegCitationRow] {
        &self.citations
    }

    /// Derived `(title, part)` set named by `reg_citations.toml` (P6 §47.9; never hand-listed).
    #[must_use]
    pub fn derived_title_parts(&self) -> BTreeSet<(u16, String)> {
        self.citations
            .iter()
            .map(|c| (c.title, c.part.clone()))
            .collect()
    }

    /// Verify every citation row against its pinned eCFR versioner XML (`GATE-REG-01`).
    pub fn verify_all(&self) -> Result<Vec<QuoteComparison>, RegQuoteError> {
        let mut results = Vec::with_capacity(self.citations.len());
        for row in &self.citations {
            let cmp = self.verify_citation(row)?;
            results.push(cmp);
        }
        Ok(results)
    }

    /// Verify one citation row against its pinned eCFR XML; fails closed if pin/digest/span fails.
    pub fn verify_citation(&self, row: &RegCitationRow) -> Result<QuoteComparison, RegQuoteError> {
        let pin = self
            .find_pin(row.title, &row.part, row.edition)
            .ok_or_else(|| RegQuoteError::MissingPartPin {
                title: row.title,
                part: row.part.clone(),
                edition: row.edition,
            })?;
        let bytes = self
            .xml_by_pin
            .get(&(pin.title, pin.part.clone(), pin.edition))
            .ok_or_else(|| RegQuoteError::MissingPartPin {
                title: pin.title,
                part: pin.part.clone(),
                edition: pin.edition,
            })?;
        let source = EcfrSource {
            title: pin.title,
            part: pin.part.clone(),
            edition: pin.edition,
        };
        let doc = decode_ecfr(bytes, pin.source_sha256, &source)?;
        let cmp = verify_quote_against_ecfr(&doc, &row.id, &row.cite, &row.section, &row.quoted_span)?;
        if !cmp.governing_match {
            return Err(RegQuoteError::QuoteNotFound {
                citation_id: row.id.clone(),
                cite: row.cite.clone(),
                edition: row.edition,
            });
        }
        Ok(cmp)
    }

    /// `fpline reg show <cite> --as-of <date>`: replays the pinned edition in force on `as_of`.
    /// Refuses `221 VintageUnspecified` when `as_of` is `None`.
    pub fn show(&self, cite: &str, as_of: Option<CivilDate>) -> Result<RegShowResult, RegQuoteError> {
        let as_of = as_of.ok_or_else(|| RegQuoteError::VintageUnspecified {
            detail: format!("`fpline reg show {cite}` requires --as-of <YYYY-MM-DD>"),
        })?;
        let (title, part, section, _para_opt) = parse_cfr_cite(cite)?;

        // Select the latest pinned edition whose effective_from <= as_of (and not superseded before as_of).
        let mut eligible: Vec<&RegPartPin> = self
            .part_pins
            .iter()
            .filter(|p| {
                p.title == title
                    && p.part == part
                    && p.effective_from <= as_of
                    && p.superseded_on.is_none_or(|sup| as_of < sup)
            })
            .collect();
        // If caller passes an exact historical edition date that matches a pinned edition already
        // in effect on that date, allow exact historical replay even if superseded later.
        if eligible.is_empty() {
            eligible = self
                .part_pins
                .iter()
                .filter(|p| {
                    p.title == title
                        && p.part == part
                        && p.edition == as_of
                        && p.effective_from <= as_of
                })
                .collect();
        }
        eligible.sort_by_key(|p| (p.effective_from, p.edition));
        let pin = eligible.last().copied().ok_or_else(|| RegQuoteError::UnknownCitation {
            detail: format!("no pinned edition for {title} CFR {section} as of {as_of}"),
        })?;

        let bytes = self
            .xml_by_pin
            .get(&(pin.title, pin.part.clone(), pin.edition))
            .ok_or_else(|| RegQuoteError::MissingPartPin {
                title: pin.title,
                part: pin.part.clone(),
                edition: pin.edition,
            })?;
        let source = EcfrSource {
            title: pin.title,
            part: pin.part.clone(),
            edition: pin.edition,
        };
        let doc = decode_ecfr(bytes, pin.source_sha256, &source)?;
        let sec = doc.section(&section)?;

        let pending_notices: Vec<PendingNotice> = self
            .citations
            .iter()
            .filter(|c| c.title == title && c.part == part && c.section == section && c.regime_pending)
            .filter_map(|c| match &c.status {
                RegulationStatus::PendingNprm {
                    docket,
                    fr_cite,
                    comments_close,
                } => Some(PendingNotice {
                    citation_id: c.id.clone(),
                    docket: docket.clone(),
                    fr_cite: fr_cite.clone(),
                    comments_close: *comments_close,
                }),
                _ => None,
            })
            .collect();
        let regime_pending = !pending_notices.is_empty();
        let base_status = match pin.superseded_on {
            Some(sup) if sup <= as_of => RegulationStatus::Amended { superseded_on: sup },
            _ => RegulationStatus::InForce,
        };

        let paragraphs = sec
            .paragraphs()
            .iter()
            .enumerate()
            .map(|(i, p)| RegulationText {
                issuer: "eCFR".into(),
                title,
                part: part.clone(),
                section: section.clone(),
                paragraph: format!("#{}", i + 1),
                ecfr_edition: pin.edition,
                text_sha256: p.text_sha256(),
                raw_sha256: p.raw_sha256(),
                status: base_status.clone(),
                regime_pending,
                locator: p.locator().clone(),
                text: p.text().to_owned(),
            })
            .collect();

        Ok(RegShowResult {
            cite: cite.to_owned(),
            title,
            part,
            section,
            as_of,
            edition: pin.edition,
            effective_from: pin.effective_from,
            superseded_on: pin.superseded_on,
            source_fixture: pin.source_fixture.clone(),
            source_sha256: doc.source_sha256(),
            provenance: pin.provenance.clone(),
            heading: sec.heading().map(|h| h.text().to_owned()),
            paragraphs,
            regime_pending,
            pending_notices,
        })
    }

    /// `fpline reg diff <cite> --from <edition> --to <edition>`: deterministic paragraph diff
    /// between two pinned editions preserving raw/text SHA-256s and locators.
    pub fn diff(
        &self,
        cite: &str,
        from: Option<CivilDate>,
        to: Option<CivilDate>,
    ) -> Result<RegDiffResult, RegQuoteError> {
        let from_ed = from.ok_or_else(|| RegQuoteError::VintageUnspecified {
            detail: format!("`fpline reg diff {cite}` requires --from <YYYY-MM-DD>"),
        })?;
        let to_ed = to.ok_or_else(|| RegQuoteError::VintageUnspecified {
            detail: format!("`fpline reg diff {cite}` requires --to <YYYY-MM-DD>"),
        })?;
        let (title, part, section, _) = parse_cfr_cite(cite)?;

        let from_pin = self
            .find_pin(title, &part, from_ed)
            .ok_or_else(|| RegQuoteError::MissingPartPin {
                title,
                part: part.clone(),
                edition: from_ed,
            })?;
        let to_pin = self
            .find_pin(title, &part, to_ed)
            .ok_or_else(|| RegQuoteError::MissingPartPin {
                title,
                part: part.clone(),
                edition: to_ed,
            })?;

        let from_bytes = self
            .xml_by_pin
            .get(&(title, part.clone(), from_ed))
            .ok_or_else(|| RegQuoteError::MissingPartPin {
                title,
                part: part.clone(),
                edition: from_ed,
            })?;
        let to_bytes = self
            .xml_by_pin
            .get(&(title, part.clone(), to_ed))
            .ok_or_else(|| RegQuoteError::MissingPartPin {
                title,
                part: part.clone(),
                edition: to_ed,
            })?;

        let from_doc = decode_ecfr(
            from_bytes,
            from_pin.source_sha256,
            &EcfrSource {
                title,
                part: part.clone(),
                edition: from_ed,
            },
        )?;
        let to_doc = decode_ecfr(
            to_bytes,
            to_pin.source_sha256,
            &EcfrSource {
                title,
                part: part.clone(),
                edition: to_ed,
            },
        )?;

        let from_sec = from_doc.section(&section)?;
        let to_sec = to_doc.section(&section)?;
        let max_len = from_sec.paragraphs().len().max(to_sec.paragraphs().len());
        let mut entries = Vec::with_capacity(max_len);
        let mut changed_count = 0usize;
        for idx in 0..max_len {
            let lhs = from_sec.paragraphs().get(idx);
            let rhs = to_sec.paragraphs().get(idx);
            let change = match (lhs, rhs) {
                (Some(a), Some(b)) if a.text_sha256() == b.text_sha256() => "unchanged",
                (Some(_), Some(_)) => {
                    changed_count += 1;
                    "changed"
                }
                (Some(_), None) => {
                    changed_count += 1;
                    "removed"
                }
                (None, Some(_)) => {
                    changed_count += 1;
                    "added"
                }
                (None, None) => unreachable!(),
            };
            entries.push(RegDiffEntry {
                ordinal: idx + 1,
                change,
                from_text: lhs.map(|p| p.text().to_owned()),
                to_text: rhs.map(|p| p.text().to_owned()),
                from_raw_sha256: lhs.map(|p| p.raw_sha256()),
                to_raw_sha256: rhs.map(|p| p.raw_sha256()),
                from_text_sha256: lhs.map(|p| p.text_sha256()),
                to_text_sha256: rhs.map(|p| p.text_sha256()),
                from_locator: lhs.map(|p| p.locator().clone()),
                to_locator: rhs.map(|p| p.locator().clone()),
            });
        }

        Ok(RegDiffResult {
            cite: cite.to_owned(),
            title,
            part,
            section,
            from_edition: from_ed,
            to_edition: to_ed,
            from_source_sha256: from_doc.source_sha256(),
            to_source_sha256: to_doc.source_sha256(),
            entries,
            changed_count,
        })
    }

    /// `fpline reg list [--pending]`: returns all registered citation rows (or only `regime_pending`).
    #[must_use]
    pub fn list(&self, pending_only: bool) -> Vec<&RegCitationRow> {
        self.citations
            .iter()
            .filter(|c| !pending_only || c.regime_pending)
            .collect()
    }

    /// Check whether a decision binding `basis` (`RegulatoryBasis{rule, edition}`) is current on
    /// `effective_date` and `compliance_date`.
    ///
    /// - Emits `206 Stale` (NEVER `404`) when the cited edition is superseded on either date.
    /// - Refuses a future effective-date edition from replacing current duties.
    /// - Emits `406 RegimePendingUnbannered` if invoking a pending NPRM without bannering.
    /// - Keeps the in-force edition as the operative floor when a pending NPRM exists (`OPEN-013`).
    pub fn check_decision_edition(
        &self,
        basis: &RegulatoryBasis,
        effective_date: CivilDate,
        compliance_date: CivilDate,
    ) -> Result<DecisionEditionVerdict, RegQuoteError> {
        let pin = self
            .find_pin(basis.title, &basis.part, basis.edition)
            .ok_or_else(|| RegQuoteError::MissingPartPin {
                title: basis.title,
                part: basis.part.clone(),
                edition: basis.edition,
            })?;
        // Verify pinned XML digest and confirm `basis.section` actually exists in the pinned edition.
        let bytes = self
            .xml_by_pin
            .get(&(pin.title, pin.part.clone(), pin.edition))
            .ok_or_else(|| RegQuoteError::MissingPartPin {
                title: pin.title,
                part: pin.part.clone(),
                edition: pin.edition,
            })?;
        let doc = decode_ecfr(
            bytes,
            pin.source_sha256,
            &EcfrSource {
                title: pin.title,
                part: pin.part.clone(),
                edition: pin.edition,
            },
        )?;
        let _ = doc.section(&basis.section)?;

        let operative_latest = effective_date.max(compliance_date);
        let operative_earliest = effective_date.min(compliance_date);

        // A future edition whose effective_from is after the operative dates cannot replace current duties.
        if pin.effective_from > operative_earliest {
            return Err(RegQuoteError::FutureEditionNotEffective {
                rule: basis.rule.clone(),
                cited_edition: basis.edition,
                effective_from: pin.effective_from,
                operative_date: operative_earliest,
            });
        }

        // Check explicit superseded_on OR a newer in-force pinned edition effective on or before operative_latest.
        let newer_in_force = self
            .part_pins
            .iter()
            .filter(|p| {
                p.title == basis.title
                    && p.part == basis.part
                    && p.effective_from > pin.effective_from
                    && p.effective_from <= operative_latest
            })
            .max_by_key(|p| (p.effective_from, p.edition));

        if let Some(sup) = pin.superseded_on
            && operative_latest >= sup
        {
            return Err(RegQuoteError::StaleEdition {
                rule: basis.rule.clone(),
                cited_edition: basis.edition,
                superseded_on: sup,
                operative_date: operative_latest,
                in_force_edition: newer_in_force.map(|p| p.edition),
            });
        }
        if let Some(newer) = newer_in_force {
            return Err(RegQuoteError::StaleEdition {
                rule: basis.rule.clone(),
                cited_edition: basis.edition,
                superseded_on: newer.effective_from,
                operative_date: operative_latest,
                in_force_edition: Some(newer.edition),
            });
        }

        // Check pending NPRM rows on this section: pending never replaces the in-force floor.
        let pending_docket = self
            .citations
            .iter()
            .find(|c| {
                c.title == basis.title
                    && c.part == basis.part
                    && c.section == basis.section
                    && c.regime_pending
            })
            .and_then(|c| match &c.status {
                RegulationStatus::PendingNprm { docket, .. } => Some(docket.clone()),
                _ => None,
            });

        if basis.invoking_pending_rule && !basis.regime_pending_bannered {
            return Err(RegQuoteError::RegimePendingUnbannered {
                rule: basis.rule.clone(),
                docket: pending_docket.unwrap_or_else(|| "pending_nprm".into()),
            });
        }

        Ok(DecisionEditionVerdict {
            rule: basis.rule.clone(),
            edition: pin.edition,
            effective_from: pin.effective_from,
            regime_pending: pending_docket.is_some(),
            floor_in_force_edition: pin.edition,
        })
    }

    fn find_pin(&self, title: u16, part: &str, edition: CivilDate) -> Option<&RegPartPin> {
        self.part_pins
            .iter()
            .find(|p| p.title == title && p.part == part && p.edition == edition)
    }
}

// ============================================================================
// Strict zero-dependency TOML subset parser for registries/reg_citations.toml
// ============================================================================

fn parse_reg_citations_toml(
    input: &str,
) -> Result<(Vec<RegPartPin>, Vec<RegCitationRow>), RegQuoteError> {
    enum Section {
        Header,
        PartPin(BTreeMap<String, String>),
        Citation(BTreeMap<String, String>),
    }

    let mut current = Section::Header;
    let mut raw_pins: Vec<BTreeMap<String, String>> = Vec::new();
    let mut raw_cites: Vec<BTreeMap<String, String>> = Vec::new();

    for (line_idx, raw_line) in input.lines().enumerate() {
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("[[") && line.ends_with("]]") {
            let name = line[2..line.len() - 2].trim();
            match std::mem::replace(&mut current, Section::Header) {
                Section::Header => {}
                Section::PartPin(m) => raw_pins.push(m),
                Section::Citation(m) => raw_cites.push(m),
            }
            current = match name {
                "part_pin" => Section::PartPin(BTreeMap::new()),
                "citation" => Section::Citation(BTreeMap::new()),
                other => {
                    return Err(RegQuoteError::ParseError(format!(
                        "line {}: unknown array table `[[{other}]]`",
                        line_idx + 1
                    )));
                }
            };
            continue;
        }
        let Some((k_raw, v_raw)) = line.split_once('=') else {
            return Err(RegQuoteError::ParseError(format!(
                "line {}: expected `key = value`",
                line_idx + 1
            )));
        };
        let key = k_raw.trim().to_owned();
        let val = parse_toml_scalar(v_raw.trim(), line_idx + 1)?;
        match &mut current {
            Section::Header => {}
            Section::PartPin(m) | Section::Citation(m) => {
                if m.insert(key.clone(), val).is_some() {
                    return Err(RegQuoteError::ParseError(format!(
                        "line {}: duplicate key `{key}`",
                        line_idx + 1
                    )));
                }
            }
        }
    }
    match current {
        Section::Header => {}
        Section::PartPin(m) => raw_pins.push(m),
        Section::Citation(m) => raw_cites.push(m),
    }

    let mut part_pins = Vec::with_capacity(raw_pins.len());
    for (idx, m) in raw_pins.iter().enumerate() {
        let title: u16 = req_field(m, "title", "part_pin", idx)?
            .parse()
            .map_err(|_| RegQuoteError::ParseError(format!("part_pin[{idx}] invalid title")))?;
        let part = req_field(m, "part", "part_pin", idx)?;
        let ed_str = req_field(m, "edition", "part_pin", idx)?;
        let edition: CivilDate = ed_str
            .parse()
            .map_err(|_| RegQuoteError::ParseError(format!("part_pin[{idx}] invalid edition `{ed_str}`")))?;
        let eff_str = m.get("effective_from").cloned().unwrap_or_else(|| ed_str.clone());
        let effective_from: CivilDate = eff_str
            .parse()
            .map_err(|_| RegQuoteError::ParseError(format!("part_pin[{idx}] invalid effective_from `{eff_str}`")))?;
        let superseded_on = match m.get("superseded_on") {
            Some(s) if !s.is_empty() => Some(s.parse().map_err(|_| {
                RegQuoteError::ParseError(format!("part_pin[{idx}] invalid superseded_on `{s}`"))
            })?),
            _ => None,
        };
        if let Some(sup) = superseded_on
            && sup < effective_from
        {
            return Err(RegQuoteError::ParseError(format!(
                "part_pin[{idx}] superseded_on ({sup}) precedes effective_from ({effective_from})"
            )));
        }
        let source_fixture = req_field(m, "source_fixture", "part_pin", idx)?;
        let sha_str = req_field(m, "source_sha256", "part_pin", idx)?;
        let source_sha256 = parse_sha256_prefixed(&sha_str)?;
        let provenance = m
            .get("provenance")
            .cloned()
            .unwrap_or_else(|| "unspecified".into());
        part_pins.push(RegPartPin {
            title,
            part,
            edition,
            effective_from,
            superseded_on,
            source_fixture,
            source_sha256,
            provenance,
        });
    }

    let mut citations = Vec::with_capacity(raw_cites.len());
    let mut seen_ids = BTreeSet::new();
    for (idx, m) in raw_cites.iter().enumerate() {
        let id = req_field(m, "id", "citation", idx)?;
        if !seen_ids.insert(id.clone()) {
            return Err(RegQuoteError::ParseError(format!(
                "duplicate citation id `{id}`"
            )));
        }
        let ed_str = match m.get("edition") {
            Some(s) if !s.trim().is_empty() => s.trim().to_owned(),
            _ => return Err(RegQuoteError::MissingEdition { citation_id: id }),
        };
        let edition: CivilDate = ed_str.parse().map_err(|_| {
            RegQuoteError::ParseError(format!("citation `{id}` invalid edition `{ed_str}`"))
        })?;
        let cite = req_field(m, "cite", "citation", idx)?;
        let title: u16 = req_field(m, "title", "citation", idx)?
            .parse()
            .map_err(|_| RegQuoteError::ParseError(format!("citation `{id}` invalid title")))?;
        let part = req_field(m, "part", "citation", idx)?;
        let section = req_field(m, "section", "citation", idx)?;
        if !section
            .strip_prefix(part.as_str())
            .is_some_and(|rest| rest.starts_with('.') && rest.len() > 1)
        {
            return Err(RegQuoteError::ParseError(format!(
                "citation `{id}` section `{section}` does not belong to part `{part}`"
            )));
        }
        let paragraph = m.get("paragraph").cloned().unwrap_or_default();
        let owning_row = req_field(m, "owning_row", "citation", idx)?;
        let quoted_span = req_field(m, "quoted_span", "citation", idx)?;
        let regime_pending = match m.get("regime_pending").map(String::as_str) {
            Some("true") => true,
            Some("false") | None => false,
            Some(other) => {
                return Err(RegQuoteError::ParseError(format!(
                    "citation `{id}` invalid regime_pending `{other}`"
                )));
            }
        };
        let status_str = m.get("status").map(String::as_str).unwrap_or("in_force");
        let status = match status_str {
            "in_force" => RegulationStatus::InForce,
            "amended" => {
                let sup = m
                    .get("superseded_on")
                    .and_then(|s| s.parse::<CivilDate>().ok())
                    .or_else(|| {
                        part_pins
                            .iter()
                            .find(|p| p.title == title && p.part == part && p.edition == edition)
                            .and_then(|p| p.superseded_on)
                    })
                    .unwrap_or(edition);
                RegulationStatus::Amended { superseded_on: sup }
            }
            "pending_nprm" => {
                if !regime_pending {
                    return Err(RegQuoteError::ParseError(format!(
                        "citation `{id}` has status = pending_nprm but regime_pending != true"
                    )));
                }
                let docket = req_field(m, "pending_docket", "citation", idx)?;
                let fr_cite = req_field(m, "pending_fr_cite", "citation", idx)?;
                let cc_str = req_field(m, "pending_comments_close", "citation", idx)?;
                let comments_close: CivilDate = cc_str.parse().map_err(|_| {
                    RegQuoteError::ParseError(format!(
                        "citation `{id}` invalid pending_comments_close `{cc_str}`"
                    ))
                })?;
                RegulationStatus::PendingNprm {
                    docket,
                    fr_cite,
                    comments_close,
                }
            }
            other => {
                return Err(RegQuoteError::ParseError(format!(
                    "citation `{id}` unknown status `{other}`"
                )));
            }
        };
        citations.push(RegCitationRow {
            id,
            cite,
            title,
            part,
            section,
            paragraph,
            edition,
            owning_row,
            quoted_span,
            status,
            regime_pending,
        });
    }

    Ok((part_pins, citations))
}

fn req_field(
    map: &BTreeMap<String, String>,
    key: &str,
    table: &str,
    idx: usize,
) -> Result<String, RegQuoteError> {
    map.get(key)
        .filter(|s| !s.is_empty())
        .cloned()
        .ok_or_else(|| {
            RegQuoteError::ParseError(format!("{table}[{idx}] missing required field `{key}`"))
        })
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_double {
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
        } else if in_single {
            if ch == '\'' {
                in_single = false;
            }
        } else if ch == '"' {
            in_double = true;
        } else if ch == '\'' {
            in_single = true;
        } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

fn parse_toml_scalar(raw: &str, line_no: usize) -> Result<String, RegQuoteError> {
    if raw.starts_with('"') {
        if raw.len() < 2 || !raw.ends_with('"') {
            return Err(RegQuoteError::ParseError(format!(
                "line {line_no}: unterminated string literal"
            )));
        }
        let inner = &raw[1..raw.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => {
                        let hex: String = chars.by_ref().take(4).collect();
                        let code = u32::from_str_radix(&hex, 16).map_err(|_| {
                            RegQuoteError::ParseError(format!(
                                "line {line_no}: invalid \\u escape `{hex}`"
                            ))
                        })?;
                        let c = char::from_u32(code).ok_or_else(|| {
                            RegQuoteError::ParseError(format!(
                                "line {line_no}: invalid Unicode scalar 0x{code:x}"
                            ))
                        })?;
                        out.push(c);
                    }
                    other => {
                        return Err(RegQuoteError::ParseError(format!(
                            "line {line_no}: unsupported escape `\\{other:?}`"
                        )));
                    }
                }
            } else {
                out.push(ch);
            }
        }
        Ok(out)
    } else if raw.starts_with('\'') {
        if raw.len() < 2 || !raw.ends_with('\'') {
            return Err(RegQuoteError::ParseError(format!(
                "line {line_no}: unterminated literal string"
            )));
        }
        Ok(raw[1..raw.len() - 1].to_owned())
    } else {
        Ok(raw.to_owned())
    }
}

#[cfg(unix)]
const fn reg_unix_nofollow_nonblock_flags() -> i32 {
    #[cfg(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "tvos",
        target_os = "watchos",
        target_os = "visionos",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "dragonfly"
    ))]
    {
        0x0100 | 0x0004
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(
            target_arch = "x86_64",
            target_arch = "x86",
            target_arch = "riscv64",
            target_arch = "riscv32",
            target_arch = "loongarch64",
            target_arch = "s390x"
        )
    ))]
    {
        0o400000 | 0o4000
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "powerpc",
            target_arch = "powerpc64",
            target_arch = "m68k"
        )
    ))]
    {
        0o100000 | 0o4000
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(target_arch = "mips", target_arch = "mips64")
    ))]
    {
        0o400000 | 0o200
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(target_arch = "sparc", target_arch = "sparc64")
    ))]
    {
        0o400000 | 0x4000
    }
    #[cfg(any(target_os = "illumos", target_os = "solaris"))]
    {
        0x20000 | 0x80
    }
    #[cfg(not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "tvos",
        target_os = "watchos",
        target_os = "visionos",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "dragonfly",
        target_os = "illumos",
        target_os = "solaris",
        all(
            any(target_os = "linux", target_os = "android"),
            any(
                target_arch = "x86_64",
                target_arch = "x86",
                target_arch = "riscv64",
                target_arch = "riscv32",
                target_arch = "loongarch64",
                target_arch = "s390x",
                target_arch = "aarch64",
                target_arch = "arm",
                target_arch = "powerpc",
                target_arch = "powerpc64",
                target_arch = "m68k",
                target_arch = "mips",
                target_arch = "mips64",
                target_arch = "sparc",
                target_arch = "sparc64"
            )
        )
    )))]
    {
        compile_error!("unsupported Unix target for O_NOFOLLOW | O_NONBLOCK flags")
    }
}
