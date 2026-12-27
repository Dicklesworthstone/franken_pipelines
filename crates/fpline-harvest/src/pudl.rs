//! BD-054: Release-pinned `ferc.pudl` staging adapter.
//!
//! PUDL publishes versioned SQLite/Parquet extracts of FERC Form 2 (`ferc2_xbrl`,
//! `ferc2_dbf`) and Form 6 (`ferc6_xbrl`) under CC-BY-4.0 (licence class L1).
//! This module enforces strict release-tag pinning (refusing nightly/latest URLs),
//! schema-fingerprint and byte-drift quarantine (`FPLINE-REF-242`), vintage
//! disambiguation (`FPLINE-REF-221`), L1 attribution preservation, and full-key
//! equivalence verification against official filings.
//!
//! Structural invariant (B7 FINAL D-11): a PUDL staged row is ALWAYS
//! `ReportedStagingOnly`, NEVER mints a `FilingFact` (`ff_`) on its own, and
//! NEVER qualifies as a `KA-RB-01R` or `KA-RB-05` oracle.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_claim::SourceSha256;
use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash, sha256_bytes};
use fpline_time::Instant;

use crate::{bounded, nonzero};

pub const PUDL_SOURCE_KEY: &str = "ferc.pudl";
pub const PUDL_LICENCE_CLASS: &str = "L1";
pub const PUDL_LICENCE_ID: &str = "CC-BY-4.0";
pub const PUDL_PARSER_ID: &str = "ferc.pudl-staging@1";
pub const MAX_PUDL_ARTIFACTS: usize = 64;
pub const MAX_PUDL_COLUMNS: usize = 256;
pub const MAX_PUDL_ROWS: usize = 65_536;

/// Typed errors for `ferc.pudl` release pinning, staging, and equivalence checks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PudlError {
    /// `FPLINE-REF-242`: artifact bytes or table schema changed under the same release tag.
    SchemaDrift {
        release_tag: String,
        target: String,
        reason: &'static str,
    },
    /// `FPLINE-REF-246`: missing provenance pin (zero digest or unverified official hash).
    NoProvenanceChain(&'static str),
    /// `FPLINE-REF-247`: re-parse or byte verification mismatch.
    ReparseMismatch(&'static str),
    /// `FPLINE-REF-221`: query spans multiple vintages without an explicit vintage policy.
    VintageUnspecified {
        respondent: String,
        vintage_count: usize,
    },
    /// `FPLINE-REF-340`: missing or invalid `SourceCard`/`AccessTerms` CC-BY-4.0 attribution.
    TermsUnresolved(&'static str),
    /// `FPLINE-REF-345`: host request budget exceeded.
    HostBudgetExceeded,
    /// Unpinned release tag or mutable nightly/latest artifact URL refused for gate staging.
    UnpinnedRelease(&'static str),
    /// B7 FINAL D-11: PUDL staged data may never act as an independent gate oracle.
    OracleSubstituted { gate_id: String },
    /// Structural validation failure on caller-supplied input.
    Invalid { field: &'static str, reason: &'static str },
}

impl PudlError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SchemaDrift { .. } => Some(242),
            Self::NoProvenanceChain(_) => Some(246),
            Self::ReparseMismatch(_) => Some(247),
            Self::VintageUnspecified { .. } => Some(221),
            Self::TermsUnresolved(_) => Some(340),
            Self::HostBudgetExceeded => Some(345),
            Self::OracleSubstituted { .. } => Some(270),
            Self::UnpinnedRelease(_) => Some(340),
            Self::Invalid { .. } => None,
        }
    }

    pub const fn refusal_title(&self) -> Option<&'static str> {
        match self {
            Self::SchemaDrift { .. } => Some("SchemaDrift"),
            Self::NoProvenanceChain(_) => Some("NoProvenanceChain"),
            Self::ReparseMismatch(_) => Some("ReparseMismatch"),
            Self::VintageUnspecified { .. } => Some("VintageUnspecified"),
            Self::TermsUnresolved(_) | Self::UnpinnedRelease(_) => Some("TermsUnresolved"),
            Self::HostBudgetExceeded => Some("HostBudgetExceeded"),
            Self::OracleSubstituted { .. } => Some("IndependentReceiptRequired"),
            Self::Invalid { .. } => None,
        }
    }
}

impl fmt::Display for PudlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SchemaDrift { release_tag, target, reason } => write!(
                f,
                "FPLINE-REF-242 SchemaDrift on ferc.pudl release `{release_tag}` `{target}`: {reason}"
            ),
            Self::NoProvenanceChain(msg) => write!(f, "FPLINE-REF-246 NoProvenanceChain: {msg}"),
            Self::ReparseMismatch(msg) => write!(f, "FPLINE-REF-247 ReparseMismatch: {msg}"),
            Self::VintageUnspecified { respondent, vintage_count } => write!(
                f,
                "FPLINE-REF-221 VintageUnspecified: respondent `{respondent}` spans {vintage_count} vintages without explicit policy"
            ),
            Self::TermsUnresolved(msg) => write!(f, "FPLINE-REF-340 TermsUnresolved: {msg}"),
            Self::HostBudgetExceeded => write!(f, "FPLINE-REF-345 HostBudgetExceeded"),
            Self::UnpinnedRelease(msg) => write!(f, "unpinned ferc.pudl release refused: {msg}"),
            Self::OracleSubstituted { gate_id } => write!(
                f,
                "FPLINE-REF-270 IndependentReceiptRequired: ferc.pudl staging may never substitute as oracle for `{gate_id}`"
            ),
            Self::Invalid { field, reason } => write!(f, "invalid ferc.pudl {field}: {reason}"),
        }
    }
}

impl std::error::Error for PudlError {}

/// CC-BY-4.0 L1 attribution and `AccessTerms` witness carried onto every staged artifact and row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PudlAttribution {
    pub source_key: String,
    pub licence_class: String,
    pub licence_id: String,
    pub attribution_text: String,
    pub terms_witness: Digest,
}

impl PudlAttribution {
    pub fn new(
        attribution_text: impl Into<String>,
        terms_witness: Digest,
    ) -> Result<Self, PudlError> {
        let text = attribution_text.into();
        if text.trim().is_empty() || text.len() > 1_024 || text.chars().any(char::is_control) {
            return Err(PudlError::TermsUnresolved(
                "CC-BY-4.0 attribution text must be bounded non-empty text",
            ));
        }
        if !nonzero(terms_witness) {
            return Err(PudlError::TermsUnresolved(
                "AccessTerms reading witness digest must be non-zero",
            ));
        }
        Ok(Self {
            source_key: PUDL_SOURCE_KEY.to_owned(),
            licence_class: PUDL_LICENCE_CLASS.to_owned(),
            licence_id: PUDL_LICENCE_ID.to_owned(),
            attribution_text: text,
            terms_witness,
        })
    }

    pub fn validate(&self) -> Result<(), PudlError> {
        if self.source_key != PUDL_SOURCE_KEY {
            return Err(PudlError::TermsUnresolved("source_key must be `ferc.pudl`"));
        }
        if self.licence_class != PUDL_LICENCE_CLASS || self.licence_id != PUDL_LICENCE_ID {
            return Err(PudlError::TermsUnresolved(
                "ferc.pudl requires L1 CC-BY-4.0 licence attribution",
            ));
        }
        if self.attribution_text.trim().is_empty()
            || self.attribution_text.len() > 1_024
            || self.attribution_text.chars().any(char::is_control)
        {
            return Err(PudlError::TermsUnresolved("missing or malformed CC-BY-4.0 attribution"));
        }
        if !nonzero(self.terms_witness) {
            return Err(PudlError::TermsUnresolved("missing AccessTerms witness digest"));
        }
        Ok(())
    }

    fn hash_into(&self, h: &mut Hasher) {
        put_str(h, &self.source_key);
        put_str(h, &self.licence_class);
        put_str(h, &self.licence_id);
        put_str(h, &self.attribution_text);
        h.update(self.terms_witness.as_bytes());
    }
}

fn put_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn is_forbidden_mutable_tag(tag_or_segment: &str) -> bool {
    let lower = tag_or_segment.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "nightly" | "latest" | "dev" | "develop" | "main" | "master" | "head" | "current"
            | "unstable" | "snapshot" | "canary"
    ) || lower.contains("nightly")
        || lower.contains("latest")
}

pub fn validate_release_tag(tag: &str) -> Result<(), PudlError> {
    if tag.is_empty() || tag.len() > 128 {
        return Err(PudlError::UnpinnedRelease("release tag must be 1..=128 chars"));
    }
    if is_forbidden_mutable_tag(tag) {
        return Err(PudlError::UnpinnedRelease(
            "nightly, latest, or mutable branch tags are refused for gate staging",
        ));
    }
    let valid_chars = tag
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    let starts_version = tag
        .as_bytes()
        .first()
        .is_some_and(|b| *b == b'v' || b.is_ascii_digit());
    let has_digit = tag.bytes().any(|b| b.is_ascii_digit());
    if !valid_chars || !starts_version || !has_digit {
        return Err(PudlError::UnpinnedRelease(
            "release tag must be a versioned release identifier (e.g. v2026.11.0)",
        ));
    }
    Ok(())
}

pub fn validate_pinned_artifact_url(url: &str, release_tag: &str) -> Result<(), PudlError> {
    if !url.starts_with("https://") || url.len() > 1_024 || url.chars().any(char::is_control) {
        return Err(PudlError::UnpinnedRelease("artifact URL must be bounded HTTPS"));
    }
    let after_scheme = &url["https://".len()..];
    let Some(path_idx) = after_scheme.find('/') else {
        return Err(PudlError::UnpinnedRelease("artifact URL missing path"));
    };
    let path_and_query = &after_scheme[path_idx..];
    let path_only = path_and_query.split(['?', '#']).next().unwrap_or("");
    for seg in path_only.split('/') {
        if seg == "." || seg == ".." {
            return Err(PudlError::UnpinnedRelease(
                "artifact URL path must not contain dot-segment traversal",
            ));
        }
    }
    for seg in path_and_query.split(['/', '?', '&', '=', '#']) {
        if !seg.is_empty() && is_forbidden_mutable_tag(seg) {
            return Err(PudlError::UnpinnedRelease(
                "artifact URL contains mutable nightly/latest segment",
            ));
        }
    }
    let tag_needle = format!("/{release_tag}/");
    if !path_only.contains(&tag_needle) {
        return Err(PudlError::UnpinnedRelease(
            "artifact URL path must explicitly pin the declared release tag",
        ));
    }
    Ok(())
}

/// One pinned artifact inside a `ferc.pudl` release.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PudlArtifactPin {
    pub artifact_name: String,
    pub url: String,
    pub sha256: SourceSha256,
    pub size_bytes: u64,
    pub retrieved_at: Instant,
    pub receipt_digest: Digest,
}

impl PudlArtifactPin {
    fn validate(&self, release_tag: &str) -> Result<(), PudlError> {
        bounded(&self.artifact_name, "artifact_name").map_err(|_| PudlError::Invalid {
            field: "artifact_name",
            reason: "artifact_name must be bounded non-empty text",
        })?;
        validate_pinned_artifact_url(&self.url, release_tag)?;
        if self.sha256.as_bytes() == &[0; 32] {
            return Err(PudlError::NoProvenanceChain("artifact sha256 must be non-zero"));
        }
        if self.size_bytes == 0 {
            return Err(PudlError::Invalid {
                field: "size_bytes",
                reason: "artifact size_bytes must be positive",
            });
        }
        if !nonzero(self.receipt_digest) {
            return Err(PudlError::NoProvenanceChain(
                "artifact HarvestRun receipt digest must be non-zero",
            ));
        }
        Ok(())
    }
}

/// Pinned `ferc.pudl` release plan (cadence: per release, never nightly/latest).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PudlReleasePin {
    release_tag: String,
    attribution: PudlAttribution,
    artifacts: BTreeMap<String, PudlArtifactPin>,
    digest: Digest,
}

impl PudlReleasePin {
    pub fn new(
        release_tag: impl Into<String>,
        attribution: PudlAttribution,
        artifacts: Vec<PudlArtifactPin>,
    ) -> Result<Self, PudlError> {
        let release_tag = release_tag.into();
        validate_release_tag(&release_tag)?;
        attribution.validate()?;
        if artifacts.is_empty() || artifacts.len() > MAX_PUDL_ARTIFACTS {
            return Err(PudlError::Invalid {
                field: "artifacts",
                reason: "release must declare 1..=64 pinned artifacts",
            });
        }
        let mut by_name = BTreeMap::new();
        for art in artifacts {
            art.validate(&release_tag)?;
            if by_name.insert(art.artifact_name.clone(), art).is_some() {
                return Err(PudlError::Invalid {
                    field: "artifacts",
                    reason: "duplicate artifact_name in release pin",
                });
            }
        }
        let mut h = Hasher::new();
        h.update(b"fpline.harvest.pudl.release_pin.v1\0");
        put_str(&mut h, &release_tag);
        attribution.hash_into(&mut h);
        for art in by_name.values() {
            put_str(&mut h, &art.artifact_name);
            put_str(&mut h, &art.url);
            h.update(art.sha256.as_bytes());
            h.update(&art.size_bytes.to_le_bytes());
            h.update(&art.retrieved_at.unix_seconds().to_le_bytes());
            h.update(art.receipt_digest.as_bytes());
        }
        Ok(Self {
            release_tag,
            attribution,
            artifacts: by_name,
            digest: h.finalize(),
        })
    }

    pub fn release_tag(&self) -> &str {
        &self.release_tag
    }

    pub fn attribution(&self) -> &PudlAttribution {
        &self.attribution
    }

    pub fn artifact(&self, name: &str) -> Option<&PudlArtifactPin> {
        self.artifacts.get(name)
    }

    pub fn artifacts(&self) -> &BTreeMap<String, PudlArtifactPin> {
        &self.artifacts
    }

    pub fn digest(&self) -> Digest {
        self.digest
    }
}

/// Verified `RawObject`-equivalent admission record for a pinned PUDL artifact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmittedPudlArtifact {
    pub release_tag: String,
    pub artifact_name: String,
    pub url: String,
    pub sha256: SourceSha256,
    pub cas_blake3: Digest,
    pub size_bytes: u64,
    pub retrieved_at: Instant,
    pub receipt_digest: Digest,
    pub attribution: PudlAttribution,
}

/// Column definition inside a PUDL SQLite/Parquet table schema.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PudlColumnDef {
    pub name: String,
    pub declared_type: String,
    pub nullable: bool,
}

/// Fingerprinted PUDL table schema bound to a parser revision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PudlTableSchema {
    pub table_name: String,
    pub parser_revision: String,
    pub columns: Vec<PudlColumnDef>,
    fingerprint: Digest,
}

impl PudlTableSchema {
    pub fn new(
        table_name: impl Into<String>,
        parser_revision: impl Into<String>,
        columns: Vec<PudlColumnDef>,
    ) -> Result<Self, PudlError> {
        let table_name = table_name.into();
        let parser_revision = parser_revision.into();
        bounded(&table_name, "table_name").map_err(|_| PudlError::Invalid {
            field: "table_name",
            reason: "table_name must be bounded non-empty text",
        })?;
        bounded(&parser_revision, "parser_revision").map_err(|_| PudlError::Invalid {
            field: "parser_revision",
            reason: "parser_revision must be bounded non-empty text",
        })?;
        if columns.is_empty() || columns.len() > MAX_PUDL_COLUMNS {
            return Err(PudlError::Invalid {
                field: "columns",
                reason: "table schema requires 1..=256 columns",
            });
        }
        let mut seen = BTreeSet::new();
        let mut h = Hasher::new();
        h.update(b"fpline.harvest.pudl.table_schema.v1\0");
        put_str(&mut h, &table_name);
        put_str(&mut h, &parser_revision);
        for col in &columns {
            bounded(&col.name, "column.name").map_err(|_| PudlError::Invalid {
                field: "columns",
                reason: "column name must be bounded non-empty text",
            })?;
            bounded(&col.declared_type, "column.declared_type").map_err(|_| PudlError::Invalid {
                field: "columns",
                reason: "column type must be bounded non-empty text",
            })?;
            if !seen.insert(col.name.as_str()) {
                return Err(PudlError::Invalid {
                    field: "columns",
                    reason: "duplicate column name in table schema",
                });
            }
            put_str(&mut h, &col.name);
            put_str(&mut h, &col.declared_type);
            h.update(&[u8::from(col.nullable)]);
        }
        Ok(Self {
            table_name,
            parser_revision,
            columns,
            fingerprint: h.finalize(),
        })
    }

    pub fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
}

/// Append-only quarantine record emitted whenever bytes or schemas drift under an existing release tag.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuarantineRecord {
    pub release_tag: String,
    pub target: String,
    pub expected_digest: Digest,
    pub observed_digest: Digest,
    pub reason: &'static str,
}

/// Stateful release/schema registry enforcing INV-DATA-08 (no silent overwrite; drift quarantines with 242).
#[derive(Clone, Debug, Default)]
pub struct PudlReleaseStore {
    artifacts: BTreeMap<(String, String), AdmittedPudlArtifact>,
    schemas: BTreeMap<(String, String), PudlTableSchema>,
    quarantine: Vec<QuarantineRecord>,
}

impl PudlReleaseStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Admit or idempotently re-ingest raw bytes for a pinned release artifact.
    /// Changed bytes under the same tag are quarantined (`FPLINE-REF-242`) and never overwrite staging.
    pub fn ingest_artifact(
        &mut self,
        pin: &PudlReleasePin,
        artifact_name: &str,
        raw_bytes: &[u8],
    ) -> Result<AdmittedPudlArtifact, PudlError> {
        pin.attribution().validate()?;
        let spec = pin.artifact(artifact_name).ok_or(PudlError::Invalid {
            field: "artifact_name",
            reason: "artifact is not declared in this release pin",
        })?;
        let observed_sha = SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(raw_bytes)).to_hex())
            .map_err(|_| PudlError::NoProvenanceChain("computed artifact sha256 invalid"))?;
        let observed_blake3 = hash(raw_bytes);
        let key = (pin.release_tag().to_owned(), artifact_name.to_owned());

        if let Some(existing) = self.artifacts.get(&key) {
            if existing.sha256 == observed_sha
                && existing.cas_blake3 == observed_blake3
                && existing.size_bytes == raw_bytes.len() as u64
                && existing.sha256 == spec.sha256
                && existing.size_bytes == spec.size_bytes
            {
                return Ok(existing.clone());
            }
            let drift_obs = if existing.sha256 != observed_sha {
                Digest::from_bytes(*observed_sha.as_bytes())
            } else {
                Digest::from_bytes(*spec.sha256.as_bytes())
            };
            self.quarantine.push(QuarantineRecord {
                release_tag: pin.release_tag().to_owned(),
                target: artifact_name.to_owned(),
                expected_digest: Digest::from_bytes(*existing.sha256.as_bytes()),
                observed_digest: drift_obs,
                reason: "artifact bytes or pin changed under already-admitted release tag",
            });
            return Err(PudlError::SchemaDrift {
                release_tag: pin.release_tag().to_owned(),
                target: artifact_name.to_owned(),
                reason: "artifact bytes or pin changed under already-admitted release tag",
            });
        }

        if observed_sha != spec.sha256 || raw_bytes.len() as u64 != spec.size_bytes {
            self.quarantine.push(QuarantineRecord {
                release_tag: pin.release_tag().to_owned(),
                target: artifact_name.to_owned(),
                expected_digest: Digest::from_bytes(*spec.sha256.as_bytes()),
                observed_digest: Digest::from_bytes(*observed_sha.as_bytes()),
                reason: "artifact bytes disagree with pinned release sha256/size",
            });
            return Err(PudlError::SchemaDrift {
                release_tag: pin.release_tag().to_owned(),
                target: artifact_name.to_owned(),
                reason: "artifact bytes disagree with pinned release sha256/size",
            });
        }

        let admitted = AdmittedPudlArtifact {
            release_tag: pin.release_tag().to_owned(),
            artifact_name: spec.artifact_name.clone(),
            url: spec.url.clone(),
            sha256: observed_sha,
            cas_blake3: observed_blake3,
            size_bytes: spec.size_bytes,
            retrieved_at: spec.retrieved_at,
            receipt_digest: spec.receipt_digest,
            attribution: pin.attribution().clone(),
        };
        self.artifacts.insert(key, admitted.clone());
        Ok(admitted)
    }

    /// Register a table schema for a release tag; schema drift under the same tag quarantines (`242`).
    pub fn register_schema(
        &mut self,
        release_tag: &str,
        schema: PudlTableSchema,
    ) -> Result<Digest, PudlError> {
        validate_release_tag(release_tag)?;
        let key = (release_tag.to_owned(), schema.table_name.clone());
        if let Some(existing) = self.schemas.get(&key) {
            if existing.fingerprint() == schema.fingerprint() {
                return Ok(existing.fingerprint());
            }
            self.quarantine.push(QuarantineRecord {
                release_tag: release_tag.to_owned(),
                target: schema.table_name.clone(),
                expected_digest: existing.fingerprint(),
                observed_digest: schema.fingerprint(),
                reason: "table SchemaFingerprint changed under existing release tag",
            });
            return Err(PudlError::SchemaDrift {
                release_tag: release_tag.to_owned(),
                target: schema.table_name,
                reason: "table SchemaFingerprint changed under existing release tag",
            });
        }
        let fp = schema.fingerprint();
        self.schemas.insert(key, schema);
        Ok(fp)
    }

    pub fn artifact(&self, release_tag: &str, artifact_name: &str) -> Option<&AdmittedPudlArtifact> {
        self.artifacts
            .get(&(release_tag.to_owned(), artifact_name.to_owned()))
    }

    pub fn schema(&self, release_tag: &str, table_name: &str) -> Option<&PudlTableSchema> {
        self.schemas
            .get(&(release_tag.to_owned(), table_name.to_owned()))
    }

    pub fn quarantine_records(&self) -> &[QuarantineRecord] {
        &self.quarantine
    }
}

/// Structural marker: a PUDL staged row is `Reported` staging evidence only, never an official `FilingFact`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PudlEvidenceClass {
    ReportedStagingOnly,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PudlRespondentId {
    Cid(String),
    DbfRespondent(u32),
}

impl PudlRespondentId {
    pub fn display_key(&self) -> String {
        match self {
            Self::Cid(c) => c.clone(),
            Self::DbfRespondent(id) => format!("dbf:{id}"),
        }
    }

    fn hash_into(&self, h: &mut Hasher) {
        match self {
            Self::Cid(c) => {
                h.update(&[1]);
                put_str(h, c);
            }
            Self::DbfRespondent(id) => {
                h.update(&[2]);
                h.update(&id.to_le_bytes());
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PudlVintage {
    Original,
    Amended { sequence: u16 },
    Resubmission { sequence: u16 },
}

impl PudlVintage {
    fn hash_into(self, h: &mut Hasher) {
        match self {
            Self::Original => {
                h.update(&[1, 0, 0]);
            }
            Self::Amended { sequence } => {
                h.update(&[2]);
                h.update(&sequence.to_le_bytes());
            }
            Self::Resubmission { sequence } => {
                h.update(&[3]);
                h.update(&sequence.to_le_bytes());
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PudlColumnPeriod {
    Current,
    Prior,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PudlPeriod {
    Duration { start_date: String, end_date: String },
    Instant { date: String },
}

fn validate_iso_date(date: &str) -> Result<i32, PudlError> {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(PudlError::Invalid {
            field: "period",
            reason: "date must be YYYY-MM-DD",
        });
    }
    let year: i32 = date[0..4].parse().map_err(|_| PudlError::Invalid {
        field: "period",
        reason: "invalid year",
    })?;
    let month: u32 = date[5..7].parse().map_err(|_| PudlError::Invalid {
        field: "period",
        reason: "invalid month",
    })?;
    let day: u32 = date[8..10].parse().map_err(|_| PudlError::Invalid {
        field: "period",
        reason: "invalid day",
    })?;
    if !(1900..=2200).contains(&year) || !(1..=12).contains(&month) {
        return Err(PudlError::Invalid {
            field: "period",
            reason: "calendar date out of bounds",
        });
    }
    let is_leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => 0,
    };
    if !(1..=max_day).contains(&day) {
        return Err(PudlError::Invalid {
            field: "period",
            reason: "calendar day invalid for month/year",
        });
    }
    Ok(year)
}

impl PudlPeriod {
    pub fn validate(&self) -> Result<(), PudlError> {
        match self {
            Self::Duration { start_date, end_date } => {
                validate_iso_date(start_date)?;
                validate_iso_date(end_date)?;
                if start_date > end_date {
                    return Err(PudlError::Invalid {
                        field: "period",
                        reason: "duration start_date exceeds end_date",
                    });
                }
                Ok(())
            }
            Self::Instant { date } => {
                validate_iso_date(date)?;
                Ok(())
            }
        }
    }

    pub fn same_calendar_year_duration(&self) -> Option<(i32, &str)> {
        match self {
            Self::Duration { start_date, end_date } => {
                let sy = validate_iso_date(start_date).ok()?;
                let ey = validate_iso_date(end_date).ok()?;
                (sy == ey).then_some((ey, end_date.as_str()))
            }
            Self::Instant { .. } => None,
        }
    }

    fn hash_into(&self, h: &mut Hasher) {
        match self {
            Self::Duration { start_date, end_date } => {
                h.update(&[1]);
                put_str(h, start_date);
                put_str(h, end_date);
            }
            Self::Instant { date } => {
                h.update(&[2]);
                put_str(h, date);
            }
        }
    }
}

/// Exact table/row provenance locator inside PUDL (both XBRL and pre-2021 VFP DBF).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PudlTableLocator {
    XbrlTable {
        table: String,
        row_id: u64,
    },
    LegacyDbf {
        table: String,
        respondent_id: u32,
        record_number: u64,
        row_number: Option<u32>,
        column_name: String,
    },
}

impl PudlTableLocator {
    fn validate(&self) -> Result<(), PudlError> {
        match self {
            Self::XbrlTable { table, .. } => {
                bounded(table, "locator.table").map_err(|_| PudlError::Invalid {
                    field: "locator",
                    reason: "table name must be bounded non-empty text",
                })
            }
            Self::LegacyDbf { table, column_name, .. } => {
                bounded(table, "locator.table").map_err(|_| PudlError::Invalid {
                    field: "locator",
                    reason: "dbf table name must be bounded non-empty text",
                })?;
                bounded(column_name, "locator.column_name").map_err(|_| PudlError::Invalid {
                    field: "locator",
                    reason: "dbf column name must be bounded non-empty text",
                })
            }
        }
    }

    fn hash_into(&self, h: &mut Hasher) {
        match self {
            Self::XbrlTable { table, row_id } => {
                h.update(&[1]);
                put_str(h, table);
                h.update(&row_id.to_le_bytes());
            }
            Self::LegacyDbf {
                table,
                respondent_id,
                record_number,
                row_number,
                column_name,
            } => {
                h.update(&[2]);
                put_str(h, table);
                h.update(&respondent_id.to_le_bytes());
                h.update(&record_number.to_le_bytes());
                match row_number {
                    Some(n) => {
                        h.update(&[1]);
                        h.update(&n.to_le_bytes());
                    }
                    None => {
                        h.update(&[0]);
                    }
                }
                put_str(h, column_name);
            }
        }
    }
}

/// Parse PUDL Form 2 ISO-8601 hour/day duration tokens (e.g. `PT8685H`, `P1DT2H`) into exact whole hours.
pub fn parse_iso8601_duration_hours(token: &str) -> Result<u64, PudlError> {
    let raw = token.trim();
    let Some(rest) = raw.strip_prefix('P') else {
        return Err(PudlError::Invalid {
            field: "raw_token",
            reason: "ISO-8601 duration must start with `P`",
        });
    };
    if rest.is_empty() {
        return Err(PudlError::Invalid {
            field: "raw_token",
            reason: "empty ISO-8601 duration",
        });
    }
    let (date_part, time_part) = match rest.split_once('T') {
        Some((d, t)) => (d, Some(t)),
        None => (rest, None),
    };
    let mut total_hours: u64 = 0;
    let mut saw_component = false;
    if !date_part.is_empty() {
        let Some(days_str) = date_part.strip_suffix('D') else {
            return Err(PudlError::Invalid {
                field: "raw_token",
                reason: "unsupported ISO-8601 date designator (only whole days `D` supported)",
            });
        };
        let days: u64 = days_str.parse().map_err(|_| PudlError::Invalid {
            field: "raw_token",
            reason: "invalid day count in ISO-8601 duration",
        })?;
        total_hours = days
            .checked_mul(24)
            .ok_or(PudlError::Invalid {
                field: "raw_token",
                reason: "ISO-8601 duration overflow",
            })?;
        saw_component = true;
    }
    if let Some(tp) = time_part {
        if tp.is_empty() {
            return Err(PudlError::Invalid {
                field: "raw_token",
                reason: "ISO-8601 duration `T` designator without time unit",
            });
        }
        let Some(hours_str) = tp.strip_suffix('H') else {
            return Err(PudlError::Invalid {
                field: "raw_token",
                reason: "unsupported ISO-8601 time designator (expected whole hours `H`)",
            });
        };
        let hours: u64 = hours_str.parse().map_err(|_| PudlError::Invalid {
            field: "raw_token",
            reason: "invalid hour count in ISO-8601 duration",
        })?;
        total_hours = total_hours.checked_add(hours).ok_or(PudlError::Invalid {
            field: "raw_token",
            reason: "ISO-8601 duration overflow",
        })?;
        saw_component = true;
    }
    if !saw_component {
        return Err(PudlError::Invalid {
            field: "raw_token",
            reason: "ISO-8601 duration contained no components",
        });
    }
    Ok(total_hours)
}

/// One staged row extracted from a pinned PUDL release (`ReportedStagingOnly`, never an oracle).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PudlStagedRow {
    pub release_tag: String,
    pub artifact_sha256: SourceSha256,
    pub respondent: PudlRespondentId,
    pub filing_id: String,
    pub filing_name: String,
    /// Publication time as stated by PUDL (labelled explicitly as PUDL's claim, not official proof).
    pub pudl_claimed_pub_time: Instant,
    pub period: PudlPeriod,
    pub vintage: PudlVintage,
    pub line_or_concept: String,
    pub context_id: String,
    /// Axes including `system_name_axis`, station identifiers, or total-row markers.
    pub dimensions: BTreeMap<String, String>,
    pub column: PudlColumnPeriod,
    pub unit: String,
    pub scale: i8,
    pub raw_token: String,
    pub locator: PudlTableLocator,
    pub attribution: PudlAttribution,
}

impl PudlStagedRow {
    pub fn validate(&self) -> Result<(), PudlError> {
        validate_release_tag(&self.release_tag)?;
        if self.artifact_sha256.as_bytes() == &[0; 32] {
            return Err(PudlError::NoProvenanceChain("staged row artifact_sha256 must be non-zero"));
        }
        if let PudlRespondentId::Cid(ref c) = self.respondent {
            bounded(c, "respondent").map_err(|_| PudlError::Invalid {
                field: "respondent",
                reason: "CID must be bounded non-empty text",
            })?;
        }
        for (field, val) in [
            ("filing_id", self.filing_id.as_str()),
            ("filing_name", self.filing_name.as_str()),
            ("line_or_concept", self.line_or_concept.as_str()),
            ("context_id", self.context_id.as_str()),
            ("unit", self.unit.as_str()),
            ("raw_token", self.raw_token.as_str()),
        ] {
            if val.trim().is_empty() || bounded(val, field).is_err() {
                return Err(PudlError::Invalid {
                    field,
                    reason: "staged row field must be bounded non-blank text",
                });
            }
        }
        if self.dimensions.len() > 64 {
            return Err(PudlError::Invalid {
                field: "dimensions",
                reason: "staged row exceeds 64 dimensions",
            });
        }
        for (k, v) in &self.dimensions {
            if k.trim().is_empty() || bounded(k, "dimensions").is_err() {
                return Err(PudlError::Invalid {
                    field: "dimensions",
                    reason: "dimension key must be bounded non-blank text",
                });
            }
            if v.trim().is_empty() || bounded(v, "dimensions").is_err() {
                return Err(PudlError::Invalid {
                    field: "dimensions",
                    reason: "dimension value must be bounded non-blank text",
                });
            }
        }
        self.period.validate()?;
        self.locator.validate()?;
        self.attribution.validate()?;
        Ok(())
    }

    pub const fn evidence_class(&self) -> PudlEvidenceClass {
        PudlEvidenceClass::ReportedStagingOnly
    }

    /// B7 FINAL D-11: a PUDL staged row is NEVER eligible to act as a known-answer oracle.
    pub const fn is_oracle_eligible(&self) -> bool {
        false
    }

    /// Explicit runtime guard refusing any attempt to cite a PUDL staged row as a gate oracle.
    pub fn forbid_oracle_use(&self, gate_id: &str) -> Result<(), PudlError> {
        Err(PudlError::OracleSubstituted {
            gate_id: gate_id.to_owned(),
        })
    }

    pub fn canonical_digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.harvest.pudl.staged_row.v1\0");
        put_str(&mut h, &self.release_tag);
        h.update(self.artifact_sha256.as_bytes());
        self.respondent.hash_into(&mut h);
        put_str(&mut h, &self.filing_id);
        put_str(&mut h, &self.filing_name);
        h.update(&self.pudl_claimed_pub_time.unix_seconds().to_le_bytes());
        self.period.hash_into(&mut h);
        self.vintage.hash_into(&mut h);
        put_str(&mut h, &self.line_or_concept);
        put_str(&mut h, &self.context_id);
        h.update(&(self.dimensions.len() as u64).to_le_bytes());
        for (k, v) in &self.dimensions {
            put_str(&mut h, k);
            put_str(&mut h, v);
        }
        h.update(&[match self.column {
            PudlColumnPeriod::Current => 1,
            PudlColumnPeriod::Prior => 2,
        }]);
        put_str(&mut h, &self.unit);
        h.update(&self.scale.to_le_bytes());
        put_str(&mut h, &self.raw_token);
        self.locator.hash_into(&mut h);
        self.attribution.hash_into(&mut h);
        h.finalize()
    }
}

/// Key projection of an official FERC filing fact (either from `fixture:pudl/official-keys`
/// or minted by BD-055 from official BD-052 bytes).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OfficialKeyProjection {
    pub respondent: PudlRespondentId,
    pub filing_id: String,
    pub filing_name: String,
    pub publication_time: Instant,
    pub period: PudlPeriod,
    pub vintage: PudlVintage,
    pub line_or_concept: String,
    pub context_id: String,
    pub dimensions: BTreeMap<String, String>,
    pub column: PudlColumnPeriod,
    pub unit: String,
    pub scale: i8,
    pub official_instance_sha256: SourceSha256,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum KeyMismatchField {
    Respondent,
    FilingId,
    FilingName,
    PublicationTime,
    Period,
    Vintage,
    LineOrConcept,
    ContextId,
    Dimensions,
    Column,
    Unit,
    Scale,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EquivalenceVerdict {
    Matched {
        stage_row_digest: Digest,
        official_instance_sha256: SourceSha256,
    },
    Mismatch {
        mismatched_fields: Vec<KeyMismatchField>,
    },
}

impl EquivalenceVerdict {
    pub const fn is_matched(&self) -> bool {
        matches!(self, Self::Matched { .. })
    }
}

/// Full-key equivalence check between a PUDL staged row and an official filing key projection.
///
/// Every single official identity field must match identically; a correct headline number
/// with even one mismatched key field (filing id, period, column, context, etc.) returns `Mismatch`.
pub fn staged_matches_official(
    stage_row: &PudlStagedRow,
    official: &OfficialKeyProjection,
) -> Result<EquivalenceVerdict, PudlError> {
    stage_row.validate()?;
    if official.official_instance_sha256.as_bytes() == &[0; 32] {
        return Err(PudlError::NoProvenanceChain(
            "official key projection must carry a non-zero official_instance_sha256",
        ));
    }
    official.period.validate()?;
    let mut diffs = Vec::new();
    if stage_row.respondent != official.respondent {
        diffs.push(KeyMismatchField::Respondent);
    }
    if stage_row.filing_id != official.filing_id {
        diffs.push(KeyMismatchField::FilingId);
    }
    if stage_row.filing_name != official.filing_name {
        diffs.push(KeyMismatchField::FilingName);
    }
    if stage_row.pudl_claimed_pub_time != official.publication_time {
        diffs.push(KeyMismatchField::PublicationTime);
    }
    if stage_row.period != official.period {
        diffs.push(KeyMismatchField::Period);
    }
    if stage_row.vintage != official.vintage {
        diffs.push(KeyMismatchField::Vintage);
    }
    if stage_row.line_or_concept != official.line_or_concept {
        diffs.push(KeyMismatchField::LineOrConcept);
    }
    if stage_row.context_id != official.context_id {
        diffs.push(KeyMismatchField::ContextId);
    }
    if stage_row.dimensions != official.dimensions {
        diffs.push(KeyMismatchField::Dimensions);
    }
    if stage_row.column != official.column {
        diffs.push(KeyMismatchField::Column);
    }
    if stage_row.unit != official.unit {
        diffs.push(KeyMismatchField::Unit);
    }
    if stage_row.scale != official.scale {
        diffs.push(KeyMismatchField::Scale);
    }
    if diffs.is_empty() {
        Ok(EquivalenceVerdict::Matched {
            stage_row_digest: stage_row.canonical_digest(),
            official_instance_sha256: official.official_instance_sha256,
        })
    } else {
        Ok(EquivalenceVerdict::Mismatch {
            mismatched_fields: diffs,
        })
    }
}

/// Explicit vintage selection policy required whenever staged rows span multiple vintages.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PudlVintagePolicy {
    AllVintages,
    OriginalOnly,
    LatestPublished,
}

/// Verified Page 700 duration-to-instant join pair for BD-075 COS staging.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700JoinedPair {
    pub respondent: PudlRespondentId,
    pub year: i32,
    pub filing_name: String,
    pub publication_time: Instant,
    pub end_date: String,
    pub duration_row_digest: Digest,
    pub instant_row_digest: Digest,
    pub duration_official_sha256: SourceSha256,
    pub instant_official_sha256: SourceSha256,
}

/// Pinned `ferc6_xbrl` binding consumed by BD-075's archived rerun (AC #4).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bd075BindingPin {
    pub release_tag: String,
    pub artifact_name: String,
    pub artifact_sha256: SourceSha256,
    pub artifact_cas_blake3: Digest,
    pub parser_revision: String,
    pub staging_index_digest: Digest,
    pub attribution: PudlAttribution,
}

/// Order-invariant staging index over pinned PUDL rows.
#[derive(Clone, Debug)]
pub struct PudlStagingIndex {
    release_tag: String,
    parser_revision: String,
    attribution: PudlAttribution,
    rows: BTreeMap<Digest, PudlStagedRow>,
}

impl PudlStagingIndex {
    pub fn new(
        release_tag: impl Into<String>,
        parser_revision: impl Into<String>,
        attribution: PudlAttribution,
    ) -> Result<Self, PudlError> {
        let release_tag = release_tag.into();
        let parser_revision = parser_revision.into();
        validate_release_tag(&release_tag)?;
        bounded(&parser_revision, "parser_revision").map_err(|_| PudlError::Invalid {
            field: "parser_revision",
            reason: "parser_revision must be bounded non-empty text",
        })?;
        attribution.validate()?;
        Ok(Self {
            release_tag,
            parser_revision,
            attribution,
            rows: BTreeMap::new(),
        })
    }

    pub fn insert(&mut self, row: PudlStagedRow) -> Result<Digest, PudlError> {
        row.validate()?;
        if row.release_tag != self.release_tag {
            return Err(PudlError::SchemaDrift {
                release_tag: self.release_tag.clone(),
                target: row.filing_id,
                reason: "staged row release_tag differs from staging index release_tag",
            });
        }
        let digest = row.canonical_digest();
        if !self.rows.contains_key(&digest) && self.rows.len() >= MAX_PUDL_ROWS {
            return Err(PudlError::Invalid {
                field: "rows",
                reason: "staging index row limit exceeded",
            });
        }
        self.rows.insert(digest, row);
        Ok(digest)
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Order-invariant canonical digest of all staged rows + release/parser/attribution binding.
    pub fn index_digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.harvest.pudl.staging_index.v1\0");
        put_str(&mut h, &self.release_tag);
        put_str(&mut h, &self.parser_revision);
        self.attribution.hash_into(&mut h);
        h.update(&(self.rows.len() as u64).to_le_bytes());
        for digest in self.rows.keys() {
            h.update(digest.as_bytes());
        }
        h.finalize()
    }

    /// Select rows for a respondent; refuses (`FPLINE-REF-221`) if rows span multiple vintages
    /// without an explicit `PudlVintagePolicy`.
    pub fn query_respondent(
        &self,
        respondent: &PudlRespondentId,
        policy: Option<PudlVintagePolicy>,
    ) -> Result<Vec<&PudlStagedRow>, PudlError> {
        let matched: Vec<&PudlStagedRow> = self
            .rows
            .values()
            .filter(|r| &r.respondent == respondent)
            .collect();
        let distinct_vintages: BTreeSet<PudlVintage> = matched.iter().map(|r| r.vintage).collect();
        if distinct_vintages.len() > 1 && policy.is_none() {
            return Err(PudlError::VintageUnspecified {
                respondent: respondent.display_key(),
                vintage_count: distinct_vintages.len(),
            });
        }
        match policy.unwrap_or(PudlVintagePolicy::AllVintages) {
            PudlVintagePolicy::AllVintages => Ok(matched),
            PudlVintagePolicy::OriginalOnly => Ok(matched
                .into_iter()
                .filter(|r| r.vintage == PudlVintage::Original)
                .collect()),
            PudlVintagePolicy::LatestPublished => {
                // Retain the latest published vintage per (period, line_or_concept, column, dimensions)
                // slice so multi-year staging indexes do not silently drop earlier reporting years.
                #[allow(clippy::type_complexity)]
                let mut best: BTreeMap<
                    (&PudlPeriod, &str, PudlColumnPeriod, &BTreeMap<String, String>),
                    (i64, &str),
                > = BTreeMap::new();
                for r in &matched {
                    let slice_key = (
                        &r.period,
                        r.line_or_concept.as_str(),
                        r.column,
                        &r.dimensions,
                    );
                    let rank = (r.pudl_claimed_pub_time.unix_seconds(), r.filing_name.as_str());
                    match best.get(&slice_key) {
                        Some(&cur) if cur >= rank => {}
                        _ => {
                            best.insert(slice_key, rank);
                        }
                    }
                }
                Ok(matched
                    .into_iter()
                    .filter(|r| {
                        let slice_key = (
                            &r.period,
                            r.line_or_concept.as_str(),
                            r.column,
                            &r.dimensions,
                        );
                        best.get(&slice_key)
                            == Some(&(r.pudl_claimed_pub_time.unix_seconds(), r.filing_name.as_str()))
                    })
                    .collect())
            }
        }
    }

    /// Join Page 700 duration rows to instant rows on `(respondent, filing_name, publication_time,
    /// end_date == instant_date)` with start & end in the same calendar year, ONLY after each
    /// side passes full official-key equivalence (`staged_matches_official`) and matches uniquely.
    /// Optional `duration_concept` and `instant_concept` scope the join to specific Page 700 concepts
    /// when a staging index holds multiple concepts per filing.
    pub fn join_page700_duration_to_instant(
        &self,
        official_keys: &[OfficialKeyProjection],
        duration_concept: Option<&str>,
        instant_concept: Option<&str>,
    ) -> Result<Vec<Page700JoinedPair>, PudlError> {
        let mut verified_durations: Vec<(&PudlStagedRow, Digest, SourceSha256, i32, &str)> =
            Vec::new();
        let mut verified_instants: Vec<(&PudlStagedRow, Digest, SourceSha256, &str)> = Vec::new();

        for row in self.rows.values() {
            let mut matched_official: Option<(Digest, SourceSha256)> = None;
            for official in official_keys {
                if let EquivalenceVerdict::Matched {
                    stage_row_digest,
                    official_instance_sha256,
                } = staged_matches_official(row, official)?
                {
                    matched_official = Some((stage_row_digest, official_instance_sha256));
                    break;
                }
            }
            let Some((row_digest, official_sha)) = matched_official else {
                continue;
            };
            match &row.period {
                PudlPeriod::Duration { .. } => {
                    if duration_concept.is_none_or(|c| row.line_or_concept == c)
                        && let Some((year, end_date)) = row.period.same_calendar_year_duration()
                    {
                        verified_durations.push((row, row_digest, official_sha, year, end_date));
                    }
                }
                PudlPeriod::Instant { date } => {
                    if instant_concept.is_none_or(|c| row.line_or_concept == c) {
                        verified_instants.push((row, row_digest, official_sha, date.as_str()));
                    }
                }
            }
        }

        let mut pairs = Vec::new();
        for (d_row, d_dig, d_sha, year, end_date) in verified_durations {
            let candidates: Vec<_> = verified_instants
                .iter()
                .filter(|(i_row, _, _, i_date)| {
                    i_row.respondent == d_row.respondent
                        && i_row.filing_id == d_row.filing_id
                        && i_row.filing_name == d_row.filing_name
                        && i_row.vintage == d_row.vintage
                        && i_row.column == d_row.column
                        && i_row.pudl_claimed_pub_time == d_row.pudl_claimed_pub_time
                        && *i_date == end_date
                })
                .collect();
            if candidates.len() > 1 {
                return Err(PudlError::ReparseMismatch(
                    "ambiguous Page 700 duration-to-instant join (>1 instant match)",
                ));
            }
            if let Some((_, i_dig, i_sha, _)) = candidates.first() {
                pairs.push(Page700JoinedPair {
                    respondent: d_row.respondent.clone(),
                    year,
                    filing_name: d_row.filing_name.clone(),
                    publication_time: d_row.pudl_claimed_pub_time,
                    end_date: end_date.to_owned(),
                    duration_row_digest: d_dig,
                    instant_row_digest: *i_dig,
                    duration_official_sha256: d_sha,
                    instant_official_sha256: *i_sha,
                });
            }
        }
        Ok(pairs)
    }

    /// Produce the pinned `ferc6_xbrl` binding record consumed by BD-075's archived rerun.
    pub fn bd075_binding(
        &self,
        store: &PudlReleaseStore,
        artifact_name: &str,
    ) -> Result<Bd075BindingPin, PudlError> {
        let art = store
            .artifact(&self.release_tag, artifact_name)
            .ok_or(PudlError::NoProvenanceChain(
                "pinned ferc6_xbrl artifact is not admitted in PudlReleaseStore",
            ))?;
        Ok(Bd075BindingPin {
            release_tag: self.release_tag.clone(),
            artifact_name: art.artifact_name.clone(),
            artifact_sha256: art.sha256,
            artifact_cas_blake3: art.cas_blake3,
            parser_revision: self.parser_revision.clone(),
            staging_index_digest: self.index_digest(),
            attribution: self.attribution.clone(),
        })
    }
}
