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
pub enum RenderContext { AllRenders, Ratebase, FilingDraft, GymReport }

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

/// Admitted primary-source regulatory/legal authority category (§6.5 & §6.8).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PrimarySourceAuthority {
    CfrEdition, FercElibraryAccession, FercTariffRecord, PhmsaRule, Statute, OfficialAgencyNotice,
}

impl PrimarySourceAuthority {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CfrEdition => "cfr_edition",
            Self::FercElibraryAccession => "ferc_elibrary_accession",
            Self::FercTariffRecord => "ferc_tariff_record",
            Self::PhmsaRule => "phmsa_rule",
            Self::Statute => "statute",
            Self::OfficialAgencyNotice => "official_agency_notice",
        }
    }
}

/// Verified admission provenance pinning a primary-source document inside an
/// independently trusted `AdmittedSourceCatalog` (§6.5, §6.8). Callers cannot mint this
/// type directly from arbitrary bytes/digests; quotes MUST resolve against a trusted
/// catalog entry whose `edition_or_accession` agrees with the quote's citation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmittedSourceProvenance {
    authority: PrimarySourceAuthority,
    edition_or_accession: String,
    admitted_source_digest: Digest,
    admission_receipt_digest: Digest,
}

impl AdmittedSourceProvenance {
    fn new_validated(
        authority: PrimarySourceAuthority,
        edition_or_accession: impl Into<String>,
        admitted_source_digest: Digest,
        admission_receipt_digest: Digest,
    ) -> Result<Self, RegistryError> {
        let edition = edition_or_accession.into();
        let trimmed = edition.trim();
        if trimmed.is_empty() {
            return Err(wording_err("<provenance>", "edition_or_accession", ErrorKind::MissingField, "admitted primary-source provenance requires non-empty edition or accession"));
        }
        let lower = trimmed.to_ascii_lowercase();
        if has_draft_or_local_label(&lower) {
            return Err(wording_err(trimmed, "edition_or_accession", ErrorKind::InvalidValue, "local/draft text cannot serve as admitted primary-source provenance"));
        }
        let has_digit = trimmed.chars().any(|c| c.is_ascii_digit());
        let authority_ok = match authority {
            PrimarySourceAuthority::CfrEdition => lower.contains("cfr") && has_digit,
            PrimarySourceAuthority::FercElibraryAccession => has_ferc_accession_token(trimmed),
            PrimarySourceAuthority::FercTariffRecord => (lower.contains("ferc") || lower.contains("etariff") || lower.contains("tariff")) && has_digit,
            PrimarySourceAuthority::PhmsaRule => (lower.contains("phmsa") || lower.contains("49 cfr")) && has_digit,
            PrimarySourceAuthority::Statute => (lower.contains("u.s.c.") || lower.contains("usc") || lower.contains("nga") || lower.contains("ica")) && has_digit,
            PrimarySourceAuthority::OfficialAgencyNotice => (lower.contains("fr") || lower.contains("order") || lower.contains("docket") || lower.contains("notice")) && has_digit,
        };
        if !authority_ok {
            return Err(wording_err(trimmed, "edition_or_accession", ErrorKind::InvalidValue, format!("edition_or_accession '{trimmed}' does not satisfy {} primary-source format", authority.as_str())));
        }
        if admitted_source_digest.as_bytes() == &[0u8; 32] {
            return Err(wording_err(trimmed, "admitted_source_digest", ErrorKind::InvalidValue, "admitted_source_digest must not be all-zero"));
        }
        if admission_receipt_digest.as_bytes() == &[0u8; 32] {
            return Err(wording_err(trimmed, "admission_receipt_digest", ErrorKind::InvalidValue, "admission_receipt_digest must not be all-zero"));
        }
        if admitted_source_digest == admission_receipt_digest {
            return Err(wording_err(trimmed, "admission_receipt_digest", ErrorKind::InvalidValue, "admission_receipt_digest must be distinct from admitted_source_digest"));
        }
        Ok(Self { authority, edition_or_accession: trimmed.to_owned(), admitted_source_digest, admission_receipt_digest })
    }

    #[must_use]
    pub const fn authority(&self) -> PrimarySourceAuthority { self.authority }
    #[must_use]
    pub fn edition_or_accession(&self) -> &str { &self.edition_or_accession }
    #[must_use]
    pub const fn admitted_source_digest(&self) -> Digest { self.admitted_source_digest }
    #[must_use]
    pub const fn admission_receipt_digest(&self) -> Digest { self.admission_receipt_digest }
}

/// Independently populated trusted catalog of admitted primary-source documents
/// (e.g. from `CELL-SRC` / `CELL-REG` admission records or pinned eCFR editions).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AdmittedSourceCatalog {
    entries: BTreeMap<[u8; 32], AdmittedSourceProvenance>,
}

impl AdmittedSourceCatalog {
    #[must_use]
    pub fn new() -> Self { Self::default() }

    /// Admit a verified primary-source record into the trusted catalog.
    pub fn admit(
        &mut self,
        authority: PrimarySourceAuthority,
        edition_or_accession: impl Into<String>,
        admitted_source_digest: Digest,
        admission_receipt_digest: Digest,
    ) -> Result<&AdmittedSourceProvenance, RegistryError> {
        let entry = AdmittedSourceProvenance::new_validated(authority, edition_or_accession, admitted_source_digest, admission_receipt_digest)?;
        let key = *admitted_source_digest.as_bytes();
        if let Some(existing) = self.entries.get(&key) && existing != &entry {
            return Err(wording_err(&entry.edition_or_accession, "admitted_source_digest", ErrorKind::DuplicateIdentity, "conflicting admitted primary-source provenance for same source digest"));
        }
        Ok(self.entries.entry(key).or_insert(entry))
    }

    #[must_use]
    pub fn lookup(&self, source_digest: Digest) -> Option<&AdmittedSourceProvenance> { self.entries.get(source_digest.as_bytes()) }
    #[must_use]
    pub fn len(&self) -> usize { self.entries.len() }
    #[must_use]
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }
}

fn citation_matches_admitted_edition(citation: &str, admitted_edition: &str) -> bool {
    let cite_lower = citation.to_ascii_lowercase();
    let cite_tokens: BTreeSet<&str> = cite_lower
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '.')
        .filter(|t| !t.is_empty())
        .collect();
    let edition_lower = admitted_edition.to_ascii_lowercase();
    let mut required_any = false;
    for tok in edition_lower.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '.').filter(|t| !t.is_empty()) {
        required_any = true;
        if !cite_tokens.contains(tok) { return false; }
    }
    required_any
}

fn has_draft_or_local_label(lower: &str) -> bool {
    lower == "local"
        || lower.contains("local draft")
        || lower.split(|c: char| !c.is_ascii_alphanumeric()).any(|tok| matches!(tok, "draft" | "scratch" | "unsourced" | "unpublished"))
}

fn has_ferc_accession_token(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-').any(|tok| {
        let b = tok.as_bytes();
        b.len() == 13 && b[8] == b'-' && b[..8].iter().all(u8::is_ascii_digit) && b[9..].iter().all(u8::is_ascii_digit)
    })
}

/// Cryptographically source-bound primary-source quote (private fields prevent forgery).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedQuote {
    provenance: AdmittedSourceProvenance,
    citation: String,
    source_digest: Digest,
    excerpt_digest: Digest,
    text: String,
}

impl ValidatedQuote {
    /// Construct a verified primary-source quote bound verbatim to admitted `source_bytes`
    /// resolved against an independently trusted `AdmittedSourceCatalog`.
    pub fn bind_from_catalog(
        catalog: &AdmittedSourceCatalog,
        citation: impl Into<String>,
        source_bytes: &[u8],
        excerpt: impl Into<String>,
    ) -> Result<Self, RegistryError> {
        let citation = citation.into();
        let text = excerpt.into();
        let cite_trim = citation.trim();
        if cite_trim.is_empty() {
            return Err(wording_err("<quote>", "citation", ErrorKind::MissingField, "validated quote requires non-empty primary-source citation"));
        }
        if has_draft_or_local_label(&cite_trim.to_ascii_lowercase()) {
            return Err(wording_err(cite_trim, "citation", ErrorKind::InvalidValue, "draft citation cannot qualify for primary-source quote exemption"));
        }
        if source_bytes.is_empty() {
            return Err(wording_err(&citation, "source_bytes", ErrorKind::InvalidValue, "validated quote requires non-empty primary-source bytes"));
        }
        let source_digest = hash(source_bytes);
        let Some(provenance) = catalog.lookup(source_digest) else {
            return Err(wording_err(cite_trim, "source_bytes", ErrorKind::InvalidValue, "source_bytes is not admitted in the trusted primary-source catalog"));
        };
        if !citation_matches_admitted_edition(cite_trim, provenance.edition_or_accession()) {
            return Err(wording_err(
                cite_trim, "citation", ErrorKind::InvalidValue,
                format!("citation '{cite_trim}' does not match admitted primary-source edition/accession '{}'", provenance.edition_or_accession()),
            ));
        }
        if text.trim().is_empty() {
            return Err(wording_err(&citation, "text", ErrorKind::InvalidValue, "validated quote excerpt must not be empty"));
        }
        let needle = text.as_bytes();
        if needle.len() > source_bytes.len() || !source_bytes.windows(needle.len()).any(|w| w == needle) {
            return Err(wording_err(&citation, "text", ErrorKind::InvalidValue, "quoted excerpt does not appear verbatim in admitted source_bytes"));
        }
        Ok(Self { provenance: provenance.clone(), citation, source_digest, excerpt_digest: hash(needle), text })
    }

    #[must_use]
    pub fn provenance(&self) -> &AdmittedSourceProvenance { &self.provenance }
    #[must_use]
    pub fn citation(&self) -> &str { &self.citation }
    #[must_use]
    pub const fn source_digest(&self) -> Digest { self.source_digest }
    #[must_use]
    pub const fn excerpt_digest(&self) -> Digest { self.excerpt_digest }
    #[must_use]
    pub fn text(&self) -> &str { &self.text }
}

/// Typed document segment separating authored prose (linted) from verified primary-source quotes (exempt).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TextSegment {
    Authored(String),
    ValidatedQuote(ValidatedQuote),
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

/// Canonical scorecard bucket key for a flag identifier (64-hex BLAKE3 digest).
#[must_use]
pub fn canonical_flag_key(flag_id: &str) -> String { hash(flag_id.as_bytes()).to_hex() }

/// One labelled evaluation pair for `GATE-WORD-01` / `GATE-FILE-05`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CorpusSentence {
    pub id: String,
    pub context: RenderContext,
    pub should_reject: bool,
    pub expected_flag_id: Option<String>,
    pub expected_flag_digest: Option<Digest>,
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
    pub per_flag_allowed: BTreeMap<String, usize>,
    pub per_flag_fp: BTreeMap<String, usize>,
    pub per_flag_unexpected_triggers: BTreeMap<String, usize>,
    pub subset_counts: BTreeMap<String, (usize, usize, usize, usize)>,
}

pub const GATE_WORD_MIN_BANNED: usize = 300;
pub const GATE_WORD_MIN_ALLOWED: usize = 300;

/// Pinned BLAKE3 digests of the ten canonical D-02 hard-false flag identifiers.
const KNOWN_FLAG_DIGESTS_HEX: [&str; 10] = [
    "162d6da050314b72c280c55fe0664295d72b432d6a8e2b5ccb2fb3044526e427",
    "94e485a6111e5f153242de1b4186462ff4febb6063515007756b0953183ecd4d",
    "3464c30b8d514383a5273ff474e602d928ec20ecc9c90093f3d258ac584bd58b",
    "497b81849e239296d886c29e07524816c1d23307256e5f2ff886aa890cf04c5e",
    "767a28fba8a4944a15ae48bae0816c0dd96dcc5f0f7d1b568aca0999078cb460",
    "0f45257a536276900c200bac905bbff6a53599ee9d891ae043c95a6d516e6fa6",
    "6740e65edfa3211520ce4652cbcb3b66611545ce779b497a80fbe23a1c9f406b",
    "8d37f521ef792d9fc9b5191fcdce044e56a4d0fc01a8de4e84a6867e8c8ee85d",
    "5bd3eb9f75600093dbec2634a01b75fe5f4e53ede5156b39b95fee9d60e8e5b7",
    "6a8734dabb183243b1242ee8f0ec010a9fe79c6cf4de8fffd8887086895a6c0e",
];

fn is_known_flag_id(flag_id: &str) -> bool {
    KNOWN_FLAG_DIGESTS_HEX.contains(&hash(flag_id.as_bytes()).to_hex().as_str())
}

impl CorpusScorecard {
    #[must_use]
    pub fn meets_threshold(&self) -> bool {
        self.banned_denominator >= GATE_WORD_MIN_BANNED
            && self.allowed_denominator >= GATE_WORD_MIN_ALLOWED
            && self.false_negatives == 0
            && self.false_positives.saturating_mul(100) <= self.allowed_denominator.saturating_mul(2)
    }

    #[must_use]
    pub fn meets_smoke_sample(&self) -> bool {
        self.banned_denominator > 0
            && self.allowed_denominator > 0
            && self.false_negatives == 0
            && self.false_positives.saturating_mul(100) <= self.allowed_denominator.saturating_mul(2)
    }
}

/// Loaded unified wording lint ruleset paired with its authoritative trusted primary-source catalog.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordingLint {
    pub schema_version: u64,
    pub epoch: u64,
    rules: Vec<WordingRule>,
    digest: Digest,
    trusted_catalog: AdmittedSourceCatalog,
}

impl WordingLint {
    /// Load and validate `registries/wording.toml` using the crate's strict TOML parser.
    pub fn load(text: &str) -> Result<Self, RegistryError> {
        let doc = toml::parse(text).map_err(|e| wording_err("<document>", "<syntax>", ErrorKind::Syntax, e))?;
        let schema_version = req_uint(&doc, "<document>", "schema_version")?;
        if schema_version != 1 {
            return Err(wording_err("<document>", "schema_version", ErrorKind::UnsupportedSchema, "only schema_version = 1 is supported"));
        }
        let epoch = req_uint(&doc, "<document>", "epoch")?;
        if epoch == 0 {
            return Err(wording_err("<document>", "epoch", ErrorKind::InvalidValue, "epoch must be positive"));
        }
        for key in doc.keys() {
            if !matches!(key.as_str(), "schema_version" | "epoch" | "rules" | "registry") {
                return Err(wording_err("<document>", key, ErrorKind::UnknownField, "unexpected top-level field in wording.toml"));
            }
        }
        let Some(Value::Array(raw_rules)) = doc.get("rules") else {
            return Err(wording_err("<document>", "rules", ErrorKind::MissingField, "missing [[rules]] array"));
        };

        let mut seen_ids = BTreeSet::new();
        let mut rules = Vec::with_capacity(raw_rules.len());
        for (idx, item) in raw_rules.iter().enumerate() {
            let row_label = format!("rules[{idx}]");
            let Value::Table(tbl) = item else {
                return Err(wording_err(&row_label, "<row>", ErrorKind::WrongType, "rule entry must be a table"));
            };
            let id = req_nonempty_str(tbl, &row_label, "id")?;
            for key in tbl.keys() {
                if !matches!(key.as_str(), "id" | "pattern" | "contexts" | "flag_id" | "refusal_code" | "replacement" | "source_rule" | "gate_tags") {
                    return Err(wording_err(&id, key, ErrorKind::UnknownField, "unexpected field in [[rules]] row"));
                }
            }
            if !seen_ids.insert(id.clone()) {
                return Err(wording_err(&id, "id", ErrorKind::DuplicateIdentity, "duplicate wording rule id"));
            }
            let pattern = req_nonempty_str(tbl, &id, "pattern")?.to_ascii_lowercase();
            if normalize_prose(&pattern).is_empty() {
                return Err(wording_err(&id, "pattern", ErrorKind::InvalidValue, "pattern must contain at least one ASCII alphanumeric token"));
            }
            let replacement = req_nonempty_str(tbl, &id, "replacement")?;
            let source_rule = req_nonempty_str(tbl, &id, "source_rule")?;
            let raw_flag = req_str(tbl, &id, "flag_id")?;
            let flag_id = if raw_flag.is_empty() {
                None
            } else {
                if !is_known_flag_id(&raw_flag) {
                    return Err(wording_err(&id, "flag_id", ErrorKind::InvalidValue, format!("unknown flag_id '{raw_flag}' not in canonical D-02 flag set")));
                }
                Some(raw_flag)
            };
            let refusal_code = u16::try_from(req_uint(tbl, &id, "refusal_code")?)
                .map_err(|_| wording_err(&id, "refusal_code", ErrorKind::InvalidValue, "refusal_code out of u16 range"))?;
            let expected_code = if flag_id.is_some() { 307 } else { 618 };
            if refusal_code != expected_code {
                return Err(wording_err(&id, "refusal_code", ErrorKind::InvalidValue, format!("expected refusal_code {expected_code}, got {refusal_code}")));
            }
            let contexts_vec = req_str_array(tbl, &id, "contexts")?;
            if contexts_vec.is_empty() {
                return Err(wording_err(&id, "contexts", ErrorKind::InvalidValue, "contexts must not be empty"));
            }
            let mut contexts = BTreeSet::new();
            for tok in contexts_vec {
                let ctx = RenderContext::parse(&tok)
                    .ok_or_else(|| wording_err(&id, "contexts", ErrorKind::InvalidValue, format!("unknown render context '{tok}'")))?;
                contexts.insert(ctx);
            }
            let gate_tags: BTreeSet<String> = req_str_array(tbl, &id, "gate_tags")?.into_iter().collect();
            rules.push(WordingRule { id, pattern, contexts, flag_id, refusal_code, replacement, source_rule, gate_tags });
        }
        rules.sort_by(|a, b| a.id.cmp(&b.id));

        let canonical_bytes = toml::canonical(&doc);
        let mut domain_bytes = b"fpline.registry.wording.v1\0".to_vec();
        domain_bytes.extend_from_slice(canonical_bytes.as_bytes());
        let lint = Self {
            schema_version,
            epoch,
            rules,
            digest: hash(&domain_bytes),
            trusted_catalog: AdmittedSourceCatalog::new(),
        };

        // Self-consistency guard: NO rule's replacement guidance may trigger any rule active in its context(s).
        const ALL_CTXS: [RenderContext; 4] = [
            RenderContext::AllRenders, RenderContext::Ratebase, RenderContext::FilingDraft, RenderContext::GymReport,
        ];
        for rule in &lint.rules {
            let check_ctxs: &[RenderContext] = if rule.contexts.contains(&RenderContext::AllRenders) { &ALL_CTXS } else { &[] };
            let iter = check_ctxs.iter().copied().chain(rule.contexts.iter().copied());
            for ctx in iter {
                let verdict = lint.check_text(ctx, &rule.replacement);
                if !verdict.passed {
                    let hit = &verdict.findings[0];
                    return Err(wording_err(
                        &rule.id, "replacement", ErrorKind::InvalidValue,
                        format!("replacement text trips rule '{}' ('{}') in context '{}'", hit.rule_id, hit.matched_pattern, ctx.as_str()),
                    ));
                }
            }
        }
        Ok(lint)
    }

    #[must_use]
    pub fn rules(&self) -> &[WordingRule] { &self.rules }
    #[must_use]
    pub fn digest(&self) -> Digest { self.digest }

    /// Attach the renderer's authoritative `CELL-SRC`/`CELL-REG` admitted primary-source catalog.
    /// Quotes not present in this catalog are NEVER exempted by `check_segments`.
    #[must_use]
    pub fn with_trusted_catalog(mut self, catalog: AdmittedSourceCatalog) -> Self {
        self.trusted_catalog = catalog;
        self
    }

    #[must_use]
    pub fn trusted_catalog(&self) -> &AdmittedSourceCatalog { &self.trusted_catalog }

    /// Lint a single authored text string in `context`.
    #[must_use]
    pub fn check_text(&self, context: RenderContext, text: &str) -> WordingVerdict {
        self.check_segments(context, &[TextSegment::Authored(text.to_owned())])
    }

    /// Lint typed segments against this linter's attached `trusted_catalog`.
    #[must_use]
    pub fn check_segments(&self, context: RenderContext, segments: &[TextSegment]) -> WordingVerdict {
        self.check_segments_with_catalog(context, segments, &self.trusted_catalog)
    }

    /// Lint typed segments in `context` against an explicit authoritative `trusted_catalog`.
    ///
    /// A `TextSegment::ValidatedQuote` is exempted ONLY if `(quote.source_digest(), quote.provenance())`
    /// matches an entry in `trusted_catalog`. A quote bound from any untrusted or caller-minted catalog
    /// is treated fail-closed as authored prose and linted normally. Adjacent authored segments are
    /// coalesced (both directly and with space separation) so splits never bypass the lint.
    #[must_use]
    pub fn check_segments_with_catalog(
        &self,
        context: RenderContext,
        segments: &[TextSegment],
        trusted_catalog: &AdmittedSourceCatalog,
    ) -> WordingVerdict {
        let mut findings = Vec::new();
        let mut authored_checked = 0usize;
        let mut quotes_exempted = 0usize;
        let mut run_concat = String::new();
        let mut run_spaced = String::new();
        let mut run_start_idx = 0usize;
        let mut run_len = 0usize;
        let mut seen_hits: BTreeSet<(usize, String)> = BTreeSet::new();

        let scan_text = |text: &str, seg_idx: usize, findings: &mut Vec<WordingFinding>, seen: &mut BTreeSet<(usize, String)>| {
            let normalized = normalize_prose(text);
            for rule in &self.rules {
                if !rule.contexts.contains(&context) && !rule.contexts.contains(&RenderContext::AllRenders) { continue; }
                if contains_phrase_boundary(&normalized, &rule.pattern) && seen.insert((seg_idx, rule.id.clone())) {
                    findings.push(WordingFinding {
                        rule_id: rule.id.clone(), refusal_code: rule.refusal_code, exit_code: 7,
                        flag_id: rule.flag_id.clone(), matched_pattern: rule.pattern.clone(),
                        replacement: rule.replacement.clone(), source_rule: rule.source_rule.clone(),
                        segment_index: seg_idx, gate_tags: rule.gate_tags.iter().cloned().collect(),
                    });
                }
            }
        };

        for (seg_idx, segment) in segments.iter().enumerate() {
            match segment {
                TextSegment::ValidatedQuote(quote)
                    if trusted_catalog.lookup(quote.source_digest()) == Some(quote.provenance()) =>
                {
                    if run_len > 1 {
                        scan_text(&run_concat, run_start_idx, &mut findings, &mut seen_hits);
                        scan_text(&run_spaced, run_start_idx, &mut findings, &mut seen_hits);
                    }
                    run_concat.clear();
                    run_spaced.clear();
                    run_len = 0;
                    quotes_exempted += 1;
                }
                TextSegment::ValidatedQuote(untrusted_quote) => {
                    // Fail-closed: quote provenance is NOT registered in the linter's trusted catalog.
                    let raw = untrusted_quote.text();
                    authored_checked += 1;
                    scan_text(raw, seg_idx, &mut findings, &mut seen_hits);
                    if run_len == 0 { run_start_idx = seg_idx; } else { run_spaced.push(' '); }
                    run_concat.push_str(raw);
                    run_spaced.push_str(raw);
                    run_len += 1;
                }
                TextSegment::Authored(raw) => {
                    authored_checked += 1;
                    scan_text(raw, seg_idx, &mut findings, &mut seen_hits);
                    if run_len == 0 { run_start_idx = seg_idx; } else { run_spaced.push(' '); }
                    run_concat.push_str(raw);
                    run_spaced.push_str(raw);
                    run_len += 1;
                }
            }
        }
        if run_len > 1 {
            scan_text(&run_concat, run_start_idx, &mut findings, &mut seen_hits);
            scan_text(&run_spaced, run_start_idx, &mut findings, &mut seen_hits);
        }

        WordingVerdict {
            context, passed: findings.is_empty(), findings,
            authored_segments_checked: authored_checked, validated_quotes_exempted: quotes_exempted,
            ruleset_digest: self.digest,
        }
    }

    /// Evaluate a frozen labelled corpus and return exact overall, per-flag, and subset counts.
    #[must_use]
    pub fn evaluate_corpus(&self, corpus: &[CorpusSentence]) -> CorpusScorecard {
        let (mut banned_denominator, mut allowed_denominator, mut false_negatives, mut false_positives) = (0, 0, 0, 0);
        let mut per_flag_banned: BTreeMap<String, usize> = BTreeMap::new();
        let mut per_flag_fn: BTreeMap<String, usize> = BTreeMap::new();
        let mut per_flag_allowed: BTreeMap<String, usize> = BTreeMap::new();
        let mut per_flag_fp: BTreeMap<String, usize> = BTreeMap::new();
        let mut per_flag_unexpected_triggers: BTreeMap<String, usize> = BTreeMap::new();
        let mut subset_counts: BTreeMap<String, (usize, usize, usize, usize)> = BTreeMap::new();

        for item in corpus {
            let verdict = self.check_segments(item.context, &item.segments);
            let rejected = !verdict.passed;
            let expected_key = match (item.expected_flag_id.as_deref(), item.expected_flag_digest) {
                (Some(fid), _) => Some(canonical_flag_key(fid)),
                (None, Some(dig)) => Some(dig.to_hex()),
                (None, None) => None,
            };
            let finding_matches_expected = |f: &WordingFinding| -> bool {
                item.expected_flag_id.as_deref().is_none_or(|exp| f.flag_id.as_deref() == Some(exp))
                    && item.expected_flag_digest.is_none_or(|dig| f.flag_id.as_deref().is_some_and(|fid| hash(fid.as_bytes()) == dig))
            };

            if item.should_reject {
                banned_denominator += 1;
                let matched = if item.expected_flag_id.is_some() || item.expected_flag_digest.is_some() {
                    verdict.findings.iter().any(finding_matches_expected)
                } else {
                    rejected
                };
                let is_fn = !matched;
                if is_fn { false_negatives += 1; }
                if let Some(ref key) = expected_key {
                    *per_flag_banned.entry(key.clone()).or_insert(0) += 1;
                    if is_fn { *per_flag_fn.entry(key.clone()).or_insert(0) += 1; }
                }
                for tag in &item.subset_tags {
                    let e = subset_counts.entry(tag.clone()).or_insert((0, 0, 0, 0));
                    e.0 += 1;
                    if is_fn { e.2 += 1; }
                }
            } else {
                allowed_denominator += 1;
                if rejected { false_positives += 1; }
                if let Some(ref key) = expected_key {
                    *per_flag_allowed.entry(key.clone()).or_insert(0) += 1;
                    if rejected {
                        if verdict.findings.iter().any(finding_matches_expected) {
                            *per_flag_fp.entry(key.clone()).or_insert(0) += 1;
                        }
                        let cross: BTreeSet<String> = verdict.findings.iter()
                            .filter(|f| !finding_matches_expected(f))
                            .filter_map(|f| f.flag_id.as_deref().map(canonical_flag_key))
                            .collect();
                        for c in cross { *per_flag_unexpected_triggers.entry(c).or_insert(0) += 1; }
                    }
                } else if rejected {
                    let hits: BTreeSet<String> = verdict.findings.iter()
                        .filter_map(|f| f.flag_id.as_deref().map(canonical_flag_key))
                        .collect();
                    for fired in hits { *per_flag_unexpected_triggers.entry(fired).or_insert(0) += 1; }
                }
                for tag in &item.subset_tags {
                    let e = subset_counts.entry(tag.clone()).or_insert((0, 0, 0, 0));
                    e.1 += 1;
                    if rejected { e.3 += 1; }
                }
            }
        }

        CorpusScorecard {
            banned_denominator, allowed_denominator, false_negatives, false_positives,
            per_flag_banned, per_flag_fn, per_flag_allowed, per_flag_fp, per_flag_unexpected_triggers, subset_counts,
        }
    }
}

/// Fold Unicode hyphen/dash variants and common Cyrillic/Greek confusable homoglyphs
/// into canonical ASCII characters while stripping zero-width evasion characters.
fn fold_confusable_char(ch: char) -> Option<char> {
    match ch {
        '\u{00AD}' | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}' => None,
        '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{FE63}' | '\u{FF0D}' => Some('-'),
        '\u{0410}' | '\u{0430}' | '\u{0391}' | '\u{03B1}' => Some('a'),
        '\u{0412}' | '\u{0392}' => Some('b'),
        '\u{0421}' | '\u{0441}' => Some('c'),
        '\u{0415}' | '\u{0435}' | '\u{0395}' | '\u{03B5}' => Some('e'),
        '\u{041D}' | '\u{0397}' => Some('h'),
        '\u{0406}' | '\u{0456}' | '\u{0399}' | '\u{03B9}' => Some('i'),
        '\u{0408}' | '\u{0458}' => Some('j'),
        '\u{041A}' | '\u{043A}' | '\u{039A}' | '\u{03BA}' => Some('k'),
        '\u{041C}' | '\u{043C}' | '\u{039C}' => Some('m'),
        '\u{039D}' => Some('n'),
        '\u{041E}' | '\u{043E}' | '\u{039F}' | '\u{03BF}' => Some('o'),
        '\u{0420}' | '\u{0440}' | '\u{03A1}' | '\u{03C1}' => Some('p'),
        '\u{0405}' | '\u{0455}' => Some('s'),
        '\u{0422}' | '\u{0442}' | '\u{03A4}' | '\u{03C4}' => Some('t'),
        '\u{03A5}' | '\u{03C5}' => Some('u'),
        '\u{0425}' | '\u{0445}' | '\u{03A7}' | '\u{03C7}' => Some('x'),
        '\u{0423}' | '\u{0443}' => Some('y'),
        '\u{0396}' => Some('z'),
        '\u{FF10}'..='\u{FF19}' => char::from_u32(u32::from(ch) - 0xFF10 + u32::from('0')),
        '\u{FF21}'..='\u{FF3A}' => char::from_u32(u32::from(ch) - 0xFF21 + u32::from('a')),
        '\u{FF41}'..='\u{FF5A}' => char::from_u32(u32::from(ch) - 0xFF41 + u32::from('a')),
        other => Some(other.to_ascii_lowercase()),
    }
}

fn normalize_prose(input: &str) -> String {
    let chars: Vec<char> = input.chars().filter_map(fold_confusable_char).collect();
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;
    for (i, &ch) in chars.iter().enumerate() {
        let is_intra_hyphen = ch == '-'
            && i > 0 && i + 1 < chars.len()
            && chars[i - 1].is_ascii_alphanumeric()
            && chars[i + 1].is_ascii_alphanumeric();
        if ch.is_ascii_alphanumeric() || is_intra_hyphen {
            out.push(ch);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    if out.ends_with(' ') { out.pop(); }
    out
}

fn contains_phrase_boundary(haystack: &str, pattern: &str) -> bool {
    let needle = normalize_prose(pattern);
    if needle.is_empty() || needle.len() > haystack.len() { return false; }
    let (hb, nb) = (haystack.as_bytes(), needle.as_bytes());
    let mut start = 0usize;
    while let Some(pos) = haystack[start..].find(&needle) {
        let abs = start + pos;
        let right = abs + nb.len();
        if (abs == 0 || hb[abs - 1] == b' ') && (right == hb.len() || hb[right] == b' ') {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn wording_err(row: &str, field: &str, kind: ErrorKind, message: impl Into<String>) -> RegistryError {
    RegistryError { registry: "wording".into(), row: row.into(), field: field.into(), kind, message: message.into() }
}

fn req_uint(tbl: &toml::Table, row: &str, field: &str) -> Result<u64, RegistryError> {
    match tbl.get(field) {
        Some(Value::Int(v)) if *v >= 0 => Ok(*v as u64),
        Some(_) => Err(wording_err(row, field, ErrorKind::WrongType, "expected non-negative integer")),
        None => Err(wording_err(row, field, ErrorKind::MissingField, "missing required integer field")),
    }
}

fn req_str(tbl: &toml::Table, row: &str, field: &str) -> Result<String, RegistryError> {
    match tbl.get(field) {
        Some(Value::Str(s)) => Ok(s.clone()),
        Some(_) => Err(wording_err(row, field, ErrorKind::WrongType, "expected string")),
        None => Err(wording_err(row, field, ErrorKind::MissingField, "missing required string field")),
    }
}

fn req_nonempty_str(tbl: &toml::Table, row: &str, field: &str) -> Result<String, RegistryError> {
    let s = req_str(tbl, row, field)?;
    if s.trim().is_empty() { return Err(wording_err(row, field, ErrorKind::InvalidValue, "field must not be empty")); }
    Ok(s)
}

fn req_str_array(tbl: &toml::Table, row: &str, field: &str) -> Result<Vec<String>, RegistryError> {
    let Some(Value::Array(items)) = tbl.get(field) else {
        return Err(wording_err(row, field, ErrorKind::WrongType, "expected string array"));
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Value::Str(s) = item else {
            return Err(wording_err(row, field, ErrorKind::WrongType, "array element must be string"));
        };
        out.push(s.clone());
    }
    Ok(out)
}
