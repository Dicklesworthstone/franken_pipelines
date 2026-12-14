//! BD-051: Versioned harvested series, restatement/amendment edges, `SchemaFingerprint`
//! quarantine (`FPLINE-REF-242`), freshness vs. transport health (§47.10), and dual
//! operational-vs-historical as-of reads (`KA-DATA-04`, `GATE-CORE-10` support).
//!
//! Pure deterministic Rust (`#![forbid(unsafe_code)]`, zero network or wall-clock I/O).
//!
//! Binding invariants enforced:
//! - Four §47.7 coordinates kept strictly separate: reporting interval (physical support),
//!   evidenced public availability window, raw acquisition `retrieved_at`, and parser/fact
//!   admission coordinate. Retrieval time never establishes availability or breaks revision order.
//! - `FPLINE-REF-207` `Conflicted`: unresolved revision order between eligible vintages.
//! - `FPLINE-REF-208` `AvailabilityLookahead`: forcing a vintage whose availability straddles
//!   or follows the cut, or whose admission lies outside the operational cut.
//! - `FPLINE-REF-221` `VintageUnspecified`: querying across restated vintages without a policy.
//! - `FPLINE-REF-241` `StaleSource`: decision-facing query on an overdue source (explicit
//!   historical vintage reads remain served).
//! - `FPLINE-REF-242` `SchemaDrift`: structure/taxonomy fingerprint change quarantines new facts
//!   without altering historical replay until goldens revalidate that exact fingerprint.
//! - `FPLINE-REF-245` `ScheduledAsMeasured`: EBB posting vintage used where `Measured` is required.
//! - `FPLINE-REF-246` `NoProvenanceChain`: fact missing raw SHA-256 / CAS / receipt / locator.
//! - `FPLINE-REF-247` `ReparseMismatch`: re-parse canonical digest disagrees with admitted fact.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use fpline_claim::SourceSha256;
use fpline_core::Digest;
use fpline_core::hash::Hasher;
use fpline_time::Instant;

use crate::{bounded, nonzero};

pub const MAX_VINTAGE_FACTS: usize = 500_000;
pub const MAX_AMENDMENT_EDGES: usize = 100_000;

fn put_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn check_bounded(s: &str, field: &'static str) -> Result<(), VintageError> {
    if s.trim().is_empty() || bounded(s, field).is_err() {
        return Err(VintageError::Invalid {
            field,
            reason: "expected bounded non-blank text without control characters",
        });
    }
    Ok(())
}

/// Typed refusal and validation errors for BD-051 harvested vintage chains.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum VintageError {
    Conflicted {
        series_key: String,
        vintages: Vec<String>,
    },
    AvailabilityLookahead {
        vintage_id: String,
        reason: &'static str,
    },
    VintageUnspecified {
        series_key: String,
        vintage_count: usize,
    },
    StaleSource {
        source_key: String,
        age_secs: i64,
        allowed_secs: i64,
    },
    SchemaDrift {
        source_key: String,
        fingerprint: Digest,
        reason: &'static str,
    },
    ScheduledAsMeasured {
        source_key: String,
        vintage_id: String,
    },
    NoProvenanceChain(&'static str),
    ReparseMismatch {
        expected: Digest,
        observed: Digest,
    },
    AmbiguousAmendment(&'static str),
    KaData04Failed(&'static str),
    Invalid {
        field: &'static str,
        reason: &'static str,
    },
}

impl VintageError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Conflicted { .. } => Some(207),
            Self::AvailabilityLookahead { .. } => Some(208),
            Self::VintageUnspecified { .. } => Some(221),
            Self::StaleSource { .. } => Some(241),
            Self::SchemaDrift { .. } => Some(242),
            Self::ScheduledAsMeasured { .. } => Some(245),
            Self::NoProvenanceChain(_) => Some(246),
            Self::ReparseMismatch { .. } => Some(247),
            Self::KaData04Failed(_) => Some(614),
            Self::AmbiguousAmendment(_) | Self::Invalid { .. } => None,
        }
    }

    pub const fn refusal_title(&self) -> Option<&'static str> {
        match self {
            Self::Conflicted { .. } => Some("Conflicted"),
            Self::AvailabilityLookahead { .. } => Some("AvailabilityLookahead"),
            Self::VintageUnspecified { .. } => Some("VintageUnspecified"),
            Self::StaleSource { .. } => Some("StaleSource"),
            Self::SchemaDrift { .. } => Some("SchemaDrift"),
            Self::ScheduledAsMeasured { .. } => Some("ScheduledAsMeasured"),
            Self::NoProvenanceChain(_) => Some("NoProvenanceChain"),
            Self::ReparseMismatch { .. } => Some("ReparseMismatch"),
            Self::KaData04Failed(_) => Some("ReplayMismatch"),
            Self::AmbiguousAmendment(_) | Self::Invalid { .. } => None,
        }
    }
}

impl fmt::Display for VintageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflicted { series_key, vintages } => write!(
                f,
                "FPLINE-REF-207 Conflicted: unresolved revision order on `{series_key}` among {vintages:?}"
            ),
            Self::AvailabilityLookahead { vintage_id, reason } => write!(
                f,
                "FPLINE-REF-208 AvailabilityLookahead on `{vintage_id}`: {reason}"
            ),
            Self::VintageUnspecified { series_key, vintage_count } => write!(
                f,
                "FPLINE-REF-221 VintageUnspecified: `{series_key}` has {vintage_count} vintages; specify a VintagePolicy"
            ),
            Self::StaleSource { source_key, age_secs, allowed_secs } => write!(
                f,
                "FPLINE-REF-241 StaleSource: `{source_key}` age {age_secs}s exceeds allowed {allowed_secs}s"
            ),
            Self::SchemaDrift { source_key, fingerprint, reason } => write!(
                f,
                "FPLINE-REF-242 SchemaDrift on `{source_key}` ({}): {reason}",
                fingerprint.to_hex()
            ),
            Self::ScheduledAsMeasured { source_key, vintage_id } => write!(
                f,
                "FPLINE-REF-245 ScheduledAsMeasured: EBB posting `{source_key}`/`{vintage_id}` cannot satisfy Measured evidence"
            ),
            Self::NoProvenanceChain(msg) => write!(f, "FPLINE-REF-246 NoProvenanceChain: {msg}"),
            Self::ReparseMismatch { expected, observed } => write!(
                f,
                "FPLINE-REF-247 ReparseMismatch: expected {}, observed {}",
                expected.to_hex(),
                observed.to_hex()
            ),
            Self::AmbiguousAmendment(msg) => write!(f, "ambiguous amendment overlay refused: {msg}"),
            Self::KaData04Failed(msg) => write!(f, "KA-DATA-04 failed; as-of reads refused: {msg}"),
            Self::Invalid { field, reason } => write!(f, "invalid `{field}`: {reason}"),
        }
    }
}

impl std::error::Error for VintageError {}

/// Canonical series identity (excluding vintage, which is part of each fact's version key).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct VintageSeriesKey {
    pub source_key: String,
    pub respondent_id: String,
    pub schedule: String,
    pub concept_or_line: String,
    pub period_key: String,
}

impl VintageSeriesKey {
    pub fn validate(&self) -> Result<(), VintageError> {
        check_bounded(&self.source_key, "source_key")?;
        check_bounded(&self.respondent_id, "respondent_id")?;
        check_bounded(&self.schedule, "schedule")?;
        check_bounded(&self.concept_or_line, "concept_or_line")?;
        check_bounded(&self.period_key, "period_key")?;
        Ok(())
    }

    pub fn display_key(&self) -> String {
        format!(
            "{}:{}:{}:{}:{}",
            self.source_key,
            self.respondent_id,
            self.schedule,
            self.concept_or_line,
            self.period_key
        )
    }

    fn hash_into(&self, h: &mut Hasher) {
        put_str(h, &self.source_key);
        put_str(h, &self.respondent_id);
        put_str(h, &self.schedule);
        put_str(h, &self.concept_or_line);
        put_str(h, &self.period_key);
    }
}

/// Physical support coordinate (§47.7): reporting period or gas day, separate from publication time.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ReportingInterval {
    pub start_unix_secs: i64,
    pub end_unix_secs: i64,
}

impl ReportingInterval {
    pub fn new(start_unix_secs: i64, end_unix_secs: i64) -> Result<Self, VintageError> {
        if start_unix_secs > end_unix_secs {
            return Err(VintageError::Invalid {
                field: "reporting_interval",
                reason: "start_unix_secs exceeds end_unix_secs",
            });
        }
        Ok(Self { start_unix_secs, end_unix_secs })
    }
}

/// Evidenced source-publication / availability uncertainty interval `[earliest, latest]`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct AvailabilityWindow {
    pub earliest_unix_secs: i64,
    pub latest_unix_secs: i64,
}

impl AvailabilityWindow {
    pub fn new(earliest_unix_secs: i64, latest_unix_secs: i64) -> Result<Self, VintageError> {
        if earliest_unix_secs > latest_unix_secs {
            return Err(VintageError::Invalid {
                field: "availability_window",
                reason: "earliest_unix_secs exceeds latest_unix_secs",
            });
        }
        Ok(Self { earliest_unix_secs, latest_unix_secs })
    }

    pub const fn exact(unix_secs: i64) -> Self {
        Self { earliest_unix_secs: unix_secs, latest_unix_secs: unix_secs }
    }

    /// True iff the entire uncertainty interval is at or before `t`.
    pub const fn definitely_available_at(self, t: Instant) -> bool {
        self.latest_unix_secs <= t.unix_seconds()
    }

    /// True iff `t` falls inside `[earliest, latest)` (clock/publication uncertainty spans the cut).
    pub const fn straddles(self, t: Instant) -> bool {
        self.earliest_unix_secs <= t.unix_seconds() && t.unix_seconds() < self.latest_unix_secs
    }
}

/// Parser & fact-admission coordinate (§47.7): distinct from source vintage and raw retrieval time.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct AdmissionCoordinate {
    pub parser_id: String,
    pub parser_version: String,
    pub admission_seq: u64,
    pub anchor_id: String,
    /// Evidenced availability to the deciding principal under the admission's
    /// observation/wall policy. Unknown delivery remains `None`; neither source
    /// publication, acquisition nor a reported receipt lag fills this field.
    /// Operational reads use the latest supported endpoint. Historical public
    /// reconstruction instead uses the fact's separate public availability.
    pub available_to_decider: Option<AvailabilityWindow>,
}

impl AdmissionCoordinate {
    pub fn validate(&self) -> Result<(), VintageError> {
        check_bounded(&self.parser_id, "parser_id")?;
        check_bounded(&self.parser_version, "parser_version")?;
        check_bounded(&self.anchor_id, "anchor_id")?;
        if self.admission_seq == 0 {
            return Err(VintageError::Invalid {
                field: "admission_seq",
                reason: "admission_seq must be >= 1",
            });
        }
        if self.available_to_decider.is_some_and(|window|
            window.earliest_unix_secs > window.latest_unix_secs)
        {
            return Err(VintageError::Invalid {
                field: "available_to_decider",
                reason: "earliest supported delivery exceeds latest",
            });
        }
        Ok(())
    }
}

/// Evidence class of a harvested fact (`INV-DATA-11`: EBB postings never become `Measured`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum HarvestEvidenceClass {
    OfficialFiling,
    PublishedSeries,
    Measured,
    ScheduledPosting,
    ReportedStagingOnly,
}

/// Fact state: explicit nils and withdrawals are first-class states, never deletions or silent reverts.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FactDisposition {
    Value {
        raw_token: String,
        unit: String,
        canonical_value: String,
    },
    ExplicitNil,
    Withdrawn {
        reason: String,
    },
}

impl FactDisposition {
    pub fn validate(&self) -> Result<(), VintageError> {
        match self {
            Self::Value { raw_token, unit, canonical_value } => {
                check_bounded(raw_token, "raw_token")?;
                check_bounded(unit, "unit")?;
                check_bounded(canonical_value, "canonical_value")?;
                Ok(())
            }
            Self::ExplicitNil => Ok(()),
            Self::Withdrawn { reason } => check_bounded(reason, "withdrawal_reason"),
        }
    }

    fn hash_into(&self, h: &mut Hasher) {
        match self {
            Self::Value { raw_token, unit, canonical_value } => {
                h.update(&[1]);
                put_str(h, raw_token);
                put_str(h, unit);
                put_str(h, canonical_value);
            }
            Self::ExplicitNil => {
                h.update(&[2]);
            }
            Self::Withdrawn { reason } => {
                h.update(&[3]);
                put_str(h, reason);
            }
        }
    }
}

/// Full per-fact provenance record (`INV-DATA-01`; missing or broken refuses 246).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ProvenanceChain {
    pub raw_sha256: SourceSha256,
    pub cas_blake3: Digest,
    pub harvest_receipt_digest: Digest,
    pub parser_id: String,
    pub parser_version: String,
    pub locator: String,
    pub raw_token: String,
    pub unit: String,
    pub transform_chain: Vec<String>,
}

impl ProvenanceChain {
    pub fn validate(&self) -> Result<(), VintageError> {
        if self.raw_sha256.as_bytes() == &[0; 32] {
            return Err(VintageError::NoProvenanceChain("raw_sha256 must be non-zero"));
        }
        if !nonzero(self.cas_blake3) {
            return Err(VintageError::NoProvenanceChain("cas_blake3 must be non-zero"));
        }
        if !nonzero(self.harvest_receipt_digest) {
            return Err(VintageError::NoProvenanceChain("harvest_receipt_digest must be non-zero"));
        }
        if bounded(&self.parser_id, "parser_id").is_err()
            || bounded(&self.parser_version, "parser_version").is_err()
            || bounded(&self.locator, "locator").is_err()
            || bounded(&self.raw_token, "raw_token").is_err()
            || bounded(&self.unit, "unit").is_err()
        {
            return Err(VintageError::NoProvenanceChain(
                "provenance chain requires bounded non-empty parser, locator, raw_token, and unit",
            ));
        }
        if self.transform_chain.len() > 64 {
            return Err(VintageError::NoProvenanceChain("transform_chain exceeds 64 entries"));
        }
        for step in &self.transform_chain {
            if bounded(step, "transform_chain").is_err() {
                return Err(VintageError::NoProvenanceChain("transform_chain entry invalid"));
            }
        }
        Ok(())
    }

    fn hash_into(&self, h: &mut Hasher) {
        h.update(self.raw_sha256.as_bytes());
        h.update(self.cas_blake3.as_bytes());
        h.update(self.harvest_receipt_digest.as_bytes());
        put_str(h, &self.parser_id);
        put_str(h, &self.parser_version);
        put_str(h, &self.locator);
        put_str(h, &self.raw_token);
        put_str(h, &self.unit);
        h.update(&(self.transform_chain.len() as u64).to_le_bytes());
        for step in &self.transform_chain {
            put_str(h, step);
        }
    }
}

/// Structure descriptor hashed into a `SchemaFingerprint` (`F-B5-12`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SchemaStructure {
    /// Ordered `(column_name, declared_type)` list (CSV, DBF, PUDL SQLite/Parquet).
    Tabular { columns: Vec<(String, String)> },
    /// XBRL taxonomy version and entry-point URI/path.
    XbrlTaxonomy { taxonomy_version: String, entry_point: String },
    /// Canonical JSON key set.
    JsonKeySet { keys: BTreeSet<String> },
}

impl SchemaStructure {
    pub fn structure_hash(&self) -> Result<Digest, VintageError> {
        let mut h = Hasher::new();
        h.update(b"fpline.harvest.schema_structure.v1\0");
        match self {
            Self::Tabular { columns } => {
                if columns.is_empty() || columns.len() > 4_096 {
                    return Err(VintageError::Invalid {
                        field: "columns",
                        reason: "tabular schema requires 1..=4096 columns",
                    });
                }
                h.update(&[1]);
                h.update(&(columns.len() as u64).to_le_bytes());
                for (name, ty) in columns {
                    check_bounded(name, "column_name")?;
                    check_bounded(ty, "column_type")?;
                    put_str(&mut h, name);
                    put_str(&mut h, ty);
                }
            }
            Self::XbrlTaxonomy { taxonomy_version, entry_point } => {
                check_bounded(taxonomy_version, "taxonomy_version")?;
                check_bounded(entry_point, "entry_point")?;
                h.update(&[2]);
                put_str(&mut h, taxonomy_version);
                put_str(&mut h, entry_point);
            }
            Self::JsonKeySet { keys } => {
                if keys.is_empty() || keys.len() > 4_096 {
                    return Err(VintageError::Invalid {
                        field: "keys",
                        reason: "JSON schema requires 1..=4096 keys",
                    });
                }
                h.update(&[3]);
                h.update(&(keys.len() as u64).to_le_bytes());
                for k in keys {
                    check_bounded(k, "json_key")?;
                    put_str(&mut h, k);
                }
            }
        }
        Ok(h.finalize())
    }
}

/// §47.2 `SchemaFingerprint` row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SchemaFingerprint {
    pub source_key: String,
    pub structure_hash: Digest,
    pub first_seen: Instant,
    pub last_seen: Instant,
    pub quarantined: bool,
    pub revalidation_golden_digest: Option<Digest>,
}

/// §47.7 vintage selection policy (required across restated vintages; `None` refuses 221).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HarvestVintagePolicy {
    AsOriginallyFiled,
    LatestAsKnownAt,
    AsUsedByOrder(String),
}

/// Scope of an amendment edge linking a new source vintage to the vintage it amends.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum AmendmentScope {
    FullReplacement,
    NamedSchedules(BTreeSet<String>),
    Ambiguous,
}

impl AmendmentScope {
    pub fn applies_to_schedule(&self, schedule: &str) -> bool {
        match self {
            Self::FullReplacement => true,
            Self::NamedSchedules(set) => set.contains(schedule),
            Self::Ambiguous => false,
        }
    }
}

/// Explicit revision edge linking `from_vintage_id` -> `to_vintage_id`.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct AmendmentEdge {
    pub source_key: String,
    pub respondent_id: String,
    pub from_vintage_id: String,
    pub to_vintage_id: String,
    pub scope: AmendmentScope,
    pub recorded_at_seq: u64,
}

/// One versioned harvested fact carrying all four §47.7 coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HarvestFactRecord {
    pub series: VintageSeriesKey,
    pub vintage_id: String,
    pub is_original: bool,
    pub reporting_interval: ReportingInterval,
    /// Evidenced public availability interval; `None` means unknown (never inferred from `retrieved_at`).
    pub public_availability: Option<AvailabilityWindow>,
    /// Descriptive private receipt lag relative to public disclosure. This is
    /// preserved separately, never added to publication or substituted for the
    /// admission's evidenced `available_to_decider` interval.
    pub private_receipt_lag_secs: Option<i64>,
    /// Statutory/rule posting deadline (e.g. D+3); informational only — never gates admission or excludes early postings.
    pub posting_deadline_unix_secs: Option<i64>,
    pub retrieved_at: Instant,
    pub admission: AdmissionCoordinate,
    pub evidence_class: HarvestEvidenceClass,
    pub schema_fingerprint: Digest,
    pub disposition: FactDisposition,
    pub provenance: Option<ProvenanceChain>,
    pub order_refs: BTreeSet<String>,
}

impl HarvestFactRecord {
    pub fn validate(&self) -> Result<(), VintageError> {
        self.series.validate()?;
        check_bounded(&self.vintage_id, "vintage_id")?;
        if self.reporting_interval.start_unix_secs > self.reporting_interval.end_unix_secs {
            return Err(VintageError::Invalid {
                field: "reporting_interval",
                reason: "start exceeds end",
            });
        }
        if let Some(av) = self.public_availability {
            if av.earliest_unix_secs > av.latest_unix_secs {
                return Err(VintageError::Invalid {
                    field: "public_availability",
                    reason: "earliest exceeds latest",
                });
            }
        }
        self.admission.validate()?;
        if !nonzero(self.schema_fingerprint) {
            return Err(VintageError::Invalid {
                field: "schema_fingerprint",
                reason: "schema_fingerprint must be non-zero",
            });
        }
        self.disposition.validate()?;
        for order in &self.order_refs {
            check_bounded(order, "order_refs")?;
        }
        Ok(())
    }

    /// Canonical digest over series, vintage, coordinates, disposition, and provenance.
    pub fn canonical_digest(&self) -> Digest {
        let mut h = Hasher::new();
        // v2 adds recipient availability to the parser/admission coordinate.
        h.update(b"fpline.harvest.vintage_fact.v2\0");
        self.series.hash_into(&mut h);
        put_str(&mut h, &self.vintage_id);
        h.update(&[u8::from(self.is_original)]);
        h.update(&self.reporting_interval.start_unix_secs.to_le_bytes());
        h.update(&self.reporting_interval.end_unix_secs.to_le_bytes());
        match self.public_availability {
            None => {
                h.update(&[0]);
            }
            Some(av) => {
                h.update(&[1]);
                h.update(&av.earliest_unix_secs.to_le_bytes());
                h.update(&av.latest_unix_secs.to_le_bytes());
            }
        }
        match self.private_receipt_lag_secs {
            None => {
                h.update(&[0]);
            }
            Some(lag) => {
                h.update(&[1]);
                h.update(&lag.to_le_bytes());
            }
        }
        match self.posting_deadline_unix_secs {
            None => {
                h.update(&[0]);
            }
            Some(dl) => {
                h.update(&[1]);
                h.update(&dl.to_le_bytes());
            }
        }
        h.update(&self.retrieved_at.unix_seconds().to_le_bytes());
        put_str(&mut h, &self.admission.parser_id);
        put_str(&mut h, &self.admission.parser_version);
        h.update(&self.admission.admission_seq.to_le_bytes());
        put_str(&mut h, &self.admission.anchor_id);
        match self.admission.available_to_decider {
            None => {
                h.update(&[0]);
            }
            Some(window) => {
                h.update(&[1]);
                h.update(&window.earliest_unix_secs.to_le_bytes());
                h.update(&window.latest_unix_secs.to_le_bytes());
            }
        }
        h.update(&[match self.evidence_class {
            HarvestEvidenceClass::OfficialFiling => 1,
            HarvestEvidenceClass::PublishedSeries => 2,
            HarvestEvidenceClass::Measured => 3,
            HarvestEvidenceClass::ScheduledPosting => 4,
            HarvestEvidenceClass::ReportedStagingOnly => 5,
        }]);
        h.update(self.schema_fingerprint.as_bytes());
        self.disposition.hash_into(&mut h);
        match &self.provenance {
            None => {
                h.update(&[0]);
            }
            Some(p) => {
                h.update(&[1]);
                p.hash_into(&mut h);
            }
        }
        h.update(&(self.order_refs.len() as u64).to_le_bytes());
        for o in &self.order_refs {
            put_str(&mut h, o);
        }
        h.finalize()
    }

    /// Re-parse verification digest covering source identity + parsed disposition.
    pub fn reparse_digest(&self) -> Result<Digest, VintageError> {
        let Some(prov) = &self.provenance else {
            return Err(VintageError::NoProvenanceChain("fact lacks ProvenanceChain"));
        };
        prov.validate()?;
        let mut h = Hasher::new();
        h.update(b"fpline.harvest.reparse.v1\0");
        self.series.hash_into(&mut h);
        put_str(&mut h, &self.vintage_id);
        prov.hash_into(&mut h);
        self.disposition.hash_into(&mut h);
        Ok(h.finalize())
    }

    pub fn verify_reparse(&self, observed_reparse_digest: Digest) -> Result<(), VintageError> {
        let expected = self.reparse_digest()?;
        if expected != observed_reparse_digest {
            return Err(VintageError::ReparseMismatch { expected, observed: observed_reparse_digest });
        }
        Ok(())
    }

    fn eligible_at(&self, mode: &AsOfReadMode) -> bool {
        match mode {
            AsOfReadMode::OperationalAsKnownAt { cut_seq, decision_time, .. } =>
                self.operationally_available(*cut_seq, *decision_time),
            AsOfReadMode::HistoricalPublicAsOf { public_time } => self.public_availability
                .is_some_and(|window| window.definitely_available_at(*public_time)),
        }
    }

    /// Acquisition, admitted-cut membership and recipient delivery are separate
    /// necessary conditions. Publication alone proves none of these conditions.
    fn operationally_available(&self, cut_seq: u64, decision_time: Instant) -> bool {
        self.admission.admission_seq <= cut_seq
            && self.retrieved_at <= decision_time
            && self.admission.available_to_decider
                .is_some_and(|window| window.definitely_available_at(decision_time))
    }
}

/// Source freshness policy taken from SourceCard latency (§47.10).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceFreshnessPolicy {
    pub expected_window_secs: i64,
    pub tolerance_secs: i64,
}

impl SourceFreshnessPolicy {
    pub fn new(expected_window_secs: i64, tolerance_secs: i64) -> Result<Self, VintageError> {
        if expected_window_secs < 0 || tolerance_secs < 0 {
            return Err(VintageError::Invalid {
                field: "freshness_policy",
                reason: "window and tolerance must be non-negative",
            });
        }
        Ok(Self { expected_window_secs, tolerance_secs })
    }

    pub fn allowed_age_secs(self) -> Result<i64, VintageError> {
        self.expected_window_secs
            .checked_add(self.tolerance_secs)
            .ok_or(VintageError::Invalid {
                field: "freshness_policy",
                reason: "freshness window overflow",
            })
    }
}

/// Transport health tracked strictly apart from dataset coverage (§47.10).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TransportHealth {
    pub last_http_200_at: Option<Instant>,
    pub last_http_304_at: Option<Instant>,
    pub unchanged_payload_count: u64,
}

/// Dataset coverage advances ONLY on validated complete vintage admissions.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DatasetCoverage {
    pub last_complete_validated_at: Option<Instant>,
    pub missing_windows: BTreeSet<String>,
}

/// Typed `CELL-SRC` delta for `fpline anchor diff` (IW-05).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SourceDelta {
    NewVintage {
        seq: u64,
        source_key: String,
        series_key: String,
        vintage_id: String,
    },
    ParserReextraction {
        seq: u64,
        source_key: String,
        series_key: String,
        vintage_id: String,
        parser_version: String,
    },
    AmendmentRecorded {
        seq: u64,
        source_key: String,
        from_vintage_id: String,
        to_vintage_id: String,
    },
    SchemaQuarantined {
        seq: u64,
        source_key: String,
        structure_hash: Digest,
    },
    SchemaRevalidated {
        seq: u64,
        source_key: String,
        structure_hash: Digest,
        golden_digest: Digest,
    },
}

/// Explicit label carried on every as-of response distinguishing operational vs. historical reconstruction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadLabel {
    OperationalAsKnownAt,
    HistoricalPublicReconstruction,
}

/// As-of query mode (§47.7).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AsOfReadMode {
    OperationalAsKnownAt {
        cut_seq: u64,
        decision_time: Instant,
        force_vintage: Option<String>,
    },
    HistoricalPublicAsOf {
        public_time: Instant,
    },
}

/// Options controlling freshness, provenance, and evidence-class gates on a query.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AsOfQueryOptions {
    pub policy: Option<HarvestVintagePolicy>,
    pub decision_facing: bool,
    pub explicit_historical_vintage: Option<String>,
    pub require_measured: bool,
    pub check_freshness_at: Option<Instant>,
}

impl Default for AsOfQueryOptions {
    fn default() -> Self {
        Self {
            policy: Some(HarvestVintagePolicy::LatestAsKnownAt),
            decision_facing: true,
            explicit_historical_vintage: None,
            require_measured: false,
            check_freshness_at: None,
        }
    }
}

/// Result of an as-of query over a harvested series.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AsOfResolution {
    Resolved(HarvestFactRecord),
    Conflicted {
        series_key: String,
        vintages: Vec<String>,
    },
    UnknownAvailability,
    Empty,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AsOfReadResponse {
    pub label: ReadLabel,
    pub resolution: AsOfResolution,
}

impl AsOfReadResponse {
    /// Enforce decision use: `Conflicted` refuses `FPLINE-REF-207`.
    pub fn require_resolved(&self) -> Result<&HarvestFactRecord, VintageError> {
        match &self.resolution {
            AsOfResolution::Resolved(rec) => Ok(rec),
            AsOfResolution::Conflicted { series_key, vintages } => Err(VintageError::Conflicted {
                series_key: series_key.clone(),
                vintages: vintages.clone(),
            }),
            AsOfResolution::UnknownAvailability => Err(VintageError::Invalid {
                field: "public_availability",
                reason: "historical public availability is unknown",
            }),
            AsOfResolution::Empty => Err(VintageError::Invalid {
                field: "series",
                reason: "no eligible vintage at requested cut",
            }),
        }
    }
}

/// Typed difference between two vintages for `survey vintage diff`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VintageDiffEntry {
    pub schedule: String,
    pub concept_or_line: String,
    pub period_key: String,
    pub from_disposition: Option<FactDisposition>,
    pub to_disposition: Option<FactDisposition>,
}

/// Versioned harvested-series store (`BD-051`).
#[derive(Clone, Debug, Default)]
pub struct VintageSeriesStore {
    facts: BTreeMap<Digest, HarvestFactRecord>,
    edges: BTreeSet<AmendmentEdge>,
    schemas: BTreeMap<(String, Digest), SchemaFingerprint>,
    // Keep the first sequence that released a drifted fingerprint. Its
    // current status cannot authorize a read at an earlier anchor.
    released_at: BTreeMap<(String, Digest), u64>,
    admitted_active_schema: BTreeMap<String, Digest>,
    freshness_policies: BTreeMap<String, SourceFreshnessPolicy>,
    transport: BTreeMap<String, TransportHealth>,
    coverage: BTreeMap<String, DatasetCoverage>,
    validated_at: BTreeMap<String, BTreeSet<Instant>>,
    deltas: Vec<SourceDelta>,
    ka_data_04_failed: Option<&'static str>,
}

fn reachable<'a>(
    graph: &BTreeMap<&'a str, Vec<&'a str>>,
    starts: impl IntoIterator<Item = &'a str>,
) -> BTreeSet<&'a str> {
    let mut seen = BTreeSet::new();
    let mut queue: VecDeque<_> = starts.into_iter().collect();
    while let Some(id) = queue.pop_front() {
        if seen.insert(id) && let Some(next) = graph.get(id) {
            queue.extend(next.iter().copied());
        }
    }
    seen
}

impl VintageSeriesStore {
    fn applicable_edges<'a>(&'a self, series: &'a VintageSeriesKey, mode: &'a AsOfReadMode)
        -> impl Iterator<Item = &'a AmendmentEdge> {
        self.edges.iter().filter(move |edge| {
            edge.source_key == series.source_key && edge.respondent_id == series.respondent_id
                && edge.scope.applies_to_schedule(&series.schedule)
                && !matches!(mode, AsOfReadMode::OperationalAsKnownAt { cut_seq, .. } if edge.recorded_at_seq > *cut_seq)
        })
    }

    pub fn new() -> Self {
        Self::default()
    }

    /// Record a `KA-DATA-04` gate failure; while failed, all as-of reads are refused (§52.3).
    pub fn set_ka_data_04_failure(&mut self, reason: Option<&'static str>) {
        self.ka_data_04_failed = reason;
    }

    /// Register the initial golden-verified `SchemaFingerprint` for a `source_key`.
    pub fn register_admitted_schema(
        &mut self,
        source_key: &str,
        structure: &SchemaStructure,
        seen_at: Instant,
        golden_digest: Digest,
    ) -> Result<Digest, VintageError> {
        check_bounded(source_key, "source_key")?;
        if !nonzero(golden_digest) {
            return Err(VintageError::Invalid {
                field: "golden_digest",
                reason: "golden verification digest must be non-zero",
            });
        }
        let sh = structure.structure_hash()?;
        let key = (source_key.to_owned(), sh);
        if self.schemas.get(&key).is_some_and(|fp| fp.quarantined) {
            return Err(VintageError::SchemaDrift {
                source_key: source_key.to_owned(),
                fingerprint: sh,
                reason: "a quarantined fingerprint requires a sequenced revalidation",
            });
        }
        self.schemas
            .entry(key)
            .and_modify(|fp| {
                fp.first_seen = fp.first_seen.min(seen_at);
                fp.last_seen = fp.last_seen.max(seen_at);
                fp.quarantined = false;
                fp.revalidation_golden_digest = Some(golden_digest);
            })
            .or_insert(SchemaFingerprint {
                source_key: source_key.to_owned(),
                structure_hash: sh,
                first_seen: seen_at,
                last_seen: seen_at,
                quarantined: false,
                revalidation_golden_digest: Some(golden_digest),
            });
        self.admitted_active_schema.insert(source_key.to_owned(), sh);
        Ok(sh)
    }

    /// Revalidate a quarantined `SchemaFingerprint` after parser goldens pass under that exact hash.
    pub fn revalidate_schema(
        &mut self,
        source_key: &str,
        structure_hash: Digest,
        golden_pass_digest: Digest,
        at: Instant,
        seq: u64,
    ) -> Result<(), VintageError> {
        if seq == 0 {
            return Err(VintageError::Invalid { field: "seq", reason: "revalidation requires a positive admission sequence" });
        }
        if !nonzero(golden_pass_digest) {
            return Err(VintageError::Invalid {
                field: "golden_pass_digest",
                reason: "golden pass digest must be non-zero",
            });
        }
        let Some(fp) = self.schemas.get_mut(&(source_key.to_owned(), structure_hash)) else {
            return Err(VintageError::Invalid {
                field: "schema_fingerprint",
                reason: "unknown schema fingerprint for source_key",
            });
        };
        let key = (source_key.to_owned(), structure_hash);
        if fp.quarantined || self.released_at.contains_key(&key) {
            self.released_at.entry(key).and_modify(|first| *first = (*first).min(seq)).or_insert(seq);
        }
        fp.quarantined = false;
        fp.last_seen = fp.last_seen.max(at);
        fp.revalidation_golden_digest = Some(golden_pass_digest);
        self.admitted_active_schema
            .insert(source_key.to_owned(), structure_hash);
        self.deltas.push(SourceDelta::SchemaRevalidated {
            seq,
            source_key: source_key.to_owned(),
            structure_hash,
            golden_digest: golden_pass_digest,
        });
        Ok(())
    }

    pub fn schema_fingerprint(&self, source_key: &str, structure_hash: Digest) -> Option<&SchemaFingerprint> {
        self.schemas.get(&(source_key.to_owned(), structure_hash))
    }

    pub fn set_freshness_policy(
        &mut self,
        source_key: &str,
        policy: SourceFreshnessPolicy,
    ) -> Result<(), VintageError> {
        check_bounded(source_key, "source_key")?;
        self.freshness_policies.insert(source_key.to_owned(), policy);
        Ok(())
    }

    /// Record HTTP 304 / unchanged transport health. NEVER advances dataset coverage (§47.10).
    pub fn record_transport_not_modified(&mut self, source_key: &str, at: Instant) -> Result<(), VintageError> {
        check_bounded(source_key, "source_key")?;
        let th = self.transport.entry(source_key.to_owned()).or_default();
        th.last_http_304_at = Some(th.last_http_304_at.map_or(at, |last| last.max(at)));
        th.unchanged_payload_count = th.unchanged_payload_count.saturating_add(1);
        Ok(())
    }

    /// Record validated complete dataset coverage (distinct from transport health).
    pub fn record_complete_coverage(
        &mut self,
        source_key: &str,
        validated_at: Instant,
        missing_windows: BTreeSet<String>,
    ) -> Result<(), VintageError> {
        check_bounded(source_key, "source_key")?;
        self.validated_at.entry(source_key.to_owned()).or_default().insert(validated_at);
        let th = self.transport.entry(source_key.to_owned()).or_default();
        th.last_http_200_at = Some(th.last_http_200_at.map_or(validated_at, |last| last.max(validated_at)));
        let cov = self.coverage.entry(source_key.to_owned()).or_default();
        if let Some(last) = cov.last_complete_validated_at {
            if last > validated_at { return Ok(()); }
            if last == validated_at {
                cov.missing_windows.extend(missing_windows);
                return Ok(());
            }
        }
        cov.last_complete_validated_at = Some(validated_at);
        cov.missing_windows = missing_windows;
        Ok(())
    }

    pub fn transport_health(&self, source_key: &str) -> Option<&TransportHealth> {
        self.transport.get(source_key)
    }

    pub fn dataset_coverage(&self, source_key: &str) -> Option<&DatasetCoverage> {
        self.coverage.get(source_key)
    }

    /// Record an explicit amendment edge (`ambiguous` overlay is refused).
    pub fn record_amendment(&mut self, edge: AmendmentEdge) -> Result<(), VintageError> {
        check_bounded(&edge.source_key, "source_key")?;
        check_bounded(&edge.respondent_id, "respondent_id")?;
        check_bounded(&edge.from_vintage_id, "from_vintage_id")?;
        check_bounded(&edge.to_vintage_id, "to_vintage_id")?;
        if edge.recorded_at_seq == 0 {
            return Err(VintageError::Invalid { field: "recorded_at_seq", reason: "amendment sequence must be positive" });
        }
        if self.edges.contains(&edge) { return Ok(()); }
        if edge.from_vintage_id == edge.to_vintage_id {
            return Err(VintageError::Invalid {
                field: "amendment_edge",
                reason: "amendment edge cannot be self-referential",
            });
        }
        match &edge.scope {
            AmendmentScope::Ambiguous => {
                return Err(VintageError::AmbiguousAmendment(
                    "amendment scope must be FullReplacement or NamedSchedules",
                ));
            }
            AmendmentScope::NamedSchedules(s) if s.is_empty() => {
                return Err(VintageError::AmbiguousAmendment(
                    "NamedSchedules amendment requires at least one schedule name",
                ));
            }
            AmendmentScope::NamedSchedules(s) => {
                for sched in s {
                    check_bounded(sched, "schedule")?;
                }
            }
            AmendmentScope::FullReplacement => {}
        }
        if self.edges.len() >= MAX_AMENDMENT_EDGES {
            return Err(VintageError::Invalid {
                field: "edges",
                reason: "amendment edge capacity exceeded",
            });
        }
        // Reject cycles on any schedule covered by this edge.
        let creates_cycle = match &edge.scope {
            AmendmentScope::FullReplacement => {
                // A named edge can predate every fact on that schedule.
                let mut scheds = BTreeSet::new();
                for prior in &self.edges {
                    if prior.source_key == edge.source_key && prior.respondent_id == edge.respondent_id
                        && let AmendmentScope::NamedSchedules(names) = &prior.scope
                    {
                        scheds.extend(names.iter().map(String::as_str));
                    }
                }
                scheds.insert("*");
                scheds.into_iter().any(|sc| {
                    self.amendment_reaches(
                        &edge.source_key,
                        &edge.respondent_id,
                        sc,
                        &edge.to_vintage_id,
                        &edge.from_vintage_id,
                        None,
                    )
                })
            }
            AmendmentScope::NamedSchedules(set) => set.iter().any(|sc| {
                self.amendment_reaches(
                    &edge.source_key,
                    &edge.respondent_id,
                    sc,
                    &edge.to_vintage_id,
                    &edge.from_vintage_id,
                    None,
                )
            }),
            AmendmentScope::Ambiguous => false,
        };
        if creates_cycle {
            return Err(VintageError::Invalid {
                field: "amendment_edge",
                reason: "amendment edge would create a revision cycle",
            });
        }
        self.deltas.push(SourceDelta::AmendmentRecorded {
            seq: edge.recorded_at_seq,
            source_key: edge.source_key.clone(),
            from_vintage_id: edge.from_vintage_id.clone(),
            to_vintage_id: edge.to_vintage_id.clone(),
        });
        self.edges.insert(edge);
        Ok(())
    }

    /// Append a versioned harvested fact (immutable; never overwrites prior vintages).
    /// Returns `(fact_digest, quarantined)`.
    pub fn ingest_fact(&mut self, record: HarvestFactRecord) -> Result<(Digest, bool), VintageError> {
        record.validate()?;
        let digest = record.canonical_digest();
        if !self.facts.contains_key(&digest) && self.facts.len() >= MAX_VINTAGE_FACTS {
            return Err(VintageError::Invalid {
                field: "facts",
                reason: "vintage fact store capacity exceeded",
            });
        }
        let skey = (record.series.source_key.clone(), record.schema_fingerprint);
        let quarantined = match self.schemas.get_mut(&skey) {
            Some(fp) => {
                fp.first_seen = fp.first_seen.min(record.retrieved_at);
                fp.last_seen = fp.last_seen.max(record.retrieved_at);
                fp.quarantined
            }
            None => {
                let has_admitted = self.admitted_active_schema.contains_key(&record.series.source_key);
                let q = has_admitted;
                self.schemas.insert(
                    skey,
                    SchemaFingerprint {
                        source_key: record.series.source_key.clone(),
                        structure_hash: record.schema_fingerprint,
                        first_seen: record.retrieved_at,
                        last_seen: record.retrieved_at,
                        quarantined: q,
                        revalidation_golden_digest: None,
                    },
                );
                if q {
                    self.deltas.push(SourceDelta::SchemaQuarantined {
                        seq: record.admission.admission_seq,
                        source_key: record.series.source_key.clone(),
                        structure_hash: record.schema_fingerprint,
                    });
                }
                q
            }
        };

        let same_vintage_exists = self.facts.values().any(|f| {
            f.series == record.series && f.vintage_id == record.vintage_id
        });
        if !self.facts.contains_key(&digest) {
            if same_vintage_exists {
                self.deltas.push(SourceDelta::ParserReextraction {
                    seq: record.admission.admission_seq,
                    source_key: record.series.source_key.clone(),
                    series_key: record.series.display_key(),
                    vintage_id: record.vintage_id.clone(),
                    parser_version: record.admission.parser_version.clone(),
                });
            } else {
                self.deltas.push(SourceDelta::NewVintage {
                    seq: record.admission.admission_seq,
                    source_key: record.series.source_key.clone(),
                    series_key: record.series.display_key(),
                    vintage_id: record.vintage_id.clone(),
                });
            }
            self.facts.insert(digest, record);
        }
        Ok((digest, quarantined))
    }

    /// Order-invariant canonical digest of the entire vintage fact & amendment graph.
    pub fn canonical_chain_digest(&self) -> Digest {
        Self::chain_digest(self.facts.keys(), self.edges.iter())
    }

    /// Commit only to evidence for this series at this cut. A later admission
    /// or a fact from another series must not change the serialized answer.
    pub fn as_of_chain_digest(&self, series: &VintageSeriesKey, mode: &AsOfReadMode) -> Digest {
        let mut ids = BTreeSet::new();
        let mut facts = Vec::new();
        for (digest, fact) in &self.facts {
            if &fact.series == series && fact.eligible_at(mode) {
                facts.push(digest);
                ids.insert(fact.vintage_id.as_str());
            }
        }
        // Include edges on paths between eligible vintages, including
        // intermediate amendments with no fact for this line.
        let mut parents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut edges = Vec::new();
        for edge in self.applicable_edges(series, mode) {
            parents.entry(&edge.to_vintage_id).or_default().push(&edge.from_vintage_id);
            children.entry(&edge.from_vintage_id).or_default().push(&edge.to_vintage_id);
            edges.push(edge);
        }
        let ancestors = reachable(&parents, ids.iter().copied());
        let descendants = reachable(&children, ids.iter().copied());
        edges.retain(|edge| descendants.contains(edge.from_vintage_id.as_str())
            && ancestors.contains(edge.to_vintage_id.as_str()));
        Self::chain_digest(facts.into_iter(), edges.into_iter())
    }

    fn chain_digest<'a>(
        facts: impl ExactSizeIterator<Item = &'a Digest>,
        edges: impl ExactSizeIterator<Item = &'a AmendmentEdge>,
    ) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.harvest.vintage_store.v1\0");
        h.update(&(facts.len() as u64).to_le_bytes());
        for dig in facts {
            h.update(dig.as_bytes());
        }
        h.update(&(edges.len() as u64).to_le_bytes());
        for e in edges {
            put_str(&mut h, &e.source_key);
            put_str(&mut h, &e.respondent_id);
            put_str(&mut h, &e.from_vintage_id);
            put_str(&mut h, &e.to_vintage_id);
            match &e.scope {
                AmendmentScope::FullReplacement => {
                    h.update(&[1]);
                }
                AmendmentScope::NamedSchedules(set) => {
                    h.update(&[2]);
                    h.update(&(set.len() as u64).to_le_bytes());
                    for s in set {
                        put_str(&mut h, s);
                    }
                }
                AmendmentScope::Ambiguous => {
                    h.update(&[3]);
                }
            }
            h.update(&e.recorded_at_seq.to_le_bytes());
        }
        h.finalize()
    }

    pub fn deltas(&self) -> &[SourceDelta] {
        &self.deltas
    }

    /// `survey vintage list`: ordered distinct vintages present for a series.
    pub fn list_vintages(&self, series: &VintageSeriesKey) -> Vec<String> {
        let set: BTreeSet<&str> = self
            .facts
            .values()
            .filter(|f| &f.series == series)
            .map(|f| f.vintage_id.as_str())
            .collect();
        set.into_iter().map(ToOwned::to_owned).collect()
    }

    /// A diff cannot represent conflicting dispositions at one admission.
    /// Refuse before a map iteration order could pick one of the two.
    pub fn checked_diff_vintages(
        &self, source_key: &str, respondent_id: &str, from: &str, to: &str,
    ) -> Result<Vec<VintageDiffEntry>, VintageError> {
        let mut latest = BTreeMap::new();
        for fact in self.facts.values().filter(|f| f.series.source_key == source_key
            && f.series.respondent_id == respondent_id && (f.vintage_id == from || f.vintage_id == to))
        {
            let seq = fact.admission.admission_seq;
            let entry = latest.entry((&fact.series, &fact.vintage_id)).or_insert((0, false));
            if seq > entry.0 { *entry = (seq, false); }
            else if seq == entry.0 { entry.1 = true; }
        }
        for ((series, id), (_, tied)) in latest {
            if tied {
                return Err(VintageError::Conflicted {
                    series_key: series.display_key(), vintages: vec![id.clone()],
                });
            }
        }
        Ok(self.diff_vintages(source_key, respondent_id, from, to))
    }

    /// `survey vintage diff`: typed differences between `from_vintage` and `to_vintage`
    /// across all schedules for `(source_key, respondent_id)`.
    pub fn diff_vintages(
        &self,
        source_key: &str,
        respondent_id: &str,
        from_vintage: &str,
        to_vintage: &str,
    ) -> Vec<VintageDiffEntry> {
        if from_vintage == to_vintage { return Vec::new(); }
        let mut from_map: BTreeMap<(&str, &str, &str), &HarvestFactRecord> = BTreeMap::new();
        let mut to_map: BTreeMap<(&str, &str, &str), &HarvestFactRecord> = BTreeMap::new();
        for f in self.facts.values() {
            if f.series.source_key != source_key || f.series.respondent_id != respondent_id {
                continue;
            }
            let k = (
                f.series.schedule.as_str(),
                f.series.concept_or_line.as_str(),
                f.series.period_key.as_str(),
            );
            if f.vintage_id == from_vintage {
                match from_map.get(&k) {
                    Some(cur) if cur.admission.admission_seq >= f.admission.admission_seq => {}
                    _ => {
                        from_map.insert(k, f);
                    }
                }
            } else if f.vintage_id == to_vintage {
                match to_map.get(&k) {
                    Some(cur) if cur.admission.admission_seq >= f.admission.admission_seq => {}
                    _ => {
                        to_map.insert(k, f);
                    }
                }
            }
        }
        // If from_vintage -> to_vintage is linked only by NamedSchedules partial amendment(s),
        // unaffected schedules carry forward from `from_vintage` and are not reported as deleted.
        let direct_edges: Vec<&AmendmentEdge> = self
            .edges
            .iter()
            .filter(|e| {
                e.source_key == source_key
                    && e.respondent_id == respondent_id
                    && e.from_vintage_id == from_vintage
                    && e.to_vintage_id == to_vintage
            })
            .collect();
        let has_full = direct_edges
            .iter()
            .any(|e| matches!(e.scope, AmendmentScope::FullReplacement));
        let partial_scheds: Option<BTreeSet<&str>> = if !direct_edges.is_empty() && !has_full {
            let mut s = BTreeSet::new();
            for e in &direct_edges {
                if let AmendmentScope::NamedSchedules(ns) = &e.scope {
                    for sched in ns {
                        s.insert(sched.as_str());
                    }
                }
            }
            Some(s)
        } else {
            None
        };

        let mut keys: BTreeSet<(&str, &str, &str)> = BTreeSet::new();
        keys.extend(from_map.keys().copied());
        keys.extend(to_map.keys().copied());
        let mut diffs = Vec::new();
        for k in keys {
            let a = from_map.get(&k).map(|f| &f.disposition);
            let b = match to_map.get(&k).map(|f| &f.disposition) {
                Some(disp) => Some(disp),
                None => {
                    if let Some(ref amended) = partial_scheds {
                        if !amended.contains(k.0) {
                            a
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
            };
            if a != b {
                diffs.push(VintageDiffEntry {
                    schedule: k.0.to_owned(),
                    concept_or_line: k.1.to_owned(),
                    period_key: k.2.to_owned(),
                    from_disposition: a.cloned(),
                    to_disposition: b.cloned(),
                });
            }
        }
        diffs
    }

    fn check_freshness(&self, source_key: &str, now: Instant, known_by: Instant) -> Result<(), VintageError> {
        let Some(&pol) = self.freshness_policies.get(source_key) else {
            return Ok(());
        };
        let allowed = pol.allowed_age_secs()?;
        let last = self.validated_at.get(source_key)
            .and_then(|times| times.range(..=known_by).next_back().copied());
        let Some(last_complete) = last else {
            return Err(VintageError::StaleSource {
                source_key: source_key.to_owned(),
                age_secs: i64::MAX,
                allowed_secs: allowed,
            });
        };
        let age = now.unix_seconds().saturating_sub(last_complete.unix_seconds());
        if age > allowed {
            return Err(VintageError::StaleSource {
                source_key: source_key.to_owned(),
                age_secs: age,
                allowed_secs: allowed,
            });
        }
        Ok(())
    }

    /// True iff `from_v` reaches `to_v` via applicable amendment edges for `(source_key, respondent_id, schedule)`
    /// within the optional operational `cut_seq` bound.
    fn amendment_reaches(
        &self,
        source_key: &str,
        respondent_id: &str,
        schedule: &str,
        from_v: &str,
        to_v: &str,
        cut_seq: Option<u64>,
    ) -> bool {
        if from_v == to_v {
            return false;
        }
        let mut visited: BTreeSet<&str> = BTreeSet::from([from_v]);
        let mut q: VecDeque<&str> = VecDeque::from([from_v]);
        while let Some(cur) = q.pop_front() {
            for edge in &self.edges {
                if edge.source_key != source_key
                    || edge.respondent_id != respondent_id
                    || edge.from_vintage_id != cur
                    || !edge.scope.applies_to_schedule(schedule)
                {
                    continue;
                }
                if let Some(limit) = cut_seq {
                    if edge.recorded_at_seq > limit {
                        continue;
                    }
                }
                if edge.to_vintage_id == to_v {
                    return true;
                }
                if visited.insert(edge.to_vintage_id.as_str()) {
                    q.push_back(edge.to_vintage_id.as_str());
                }
            }
        }
        false
    }

    fn enforce_record_guards(
        &self,
        rec: &HarvestFactRecord,
        opts: &AsOfQueryOptions,
        mode: &AsOfReadMode,
    ) -> Result<(), VintageError> {
        let Some(prov) = &rec.provenance else {
            return Err(VintageError::NoProvenanceChain(
                "selected fact has no ProvenanceChain",
            ));
        };
        prov.validate()?;
        if opts.require_measured && rec.evidence_class == HarvestEvidenceClass::ScheduledPosting {
            return Err(VintageError::ScheduledAsMeasured {
                source_key: rec.series.source_key.clone(),
                vintage_id: rec.vintage_id.clone(),
            });
        }
        if opts.decision_facing {
            if let Some(fp) = self
                .schemas
                .get(&(rec.series.source_key.clone(), rec.schema_fingerprint))
            {
                let outside_cut = matches!(mode,
                    AsOfReadMode::OperationalAsKnownAt { cut_seq, .. }
                    if self.released_at.get(&(rec.series.source_key.clone(), rec.schema_fingerprint))
                        .is_some_and(|release| release > cut_seq));
                if fp.quarantined || outside_cut {
                    return Err(VintageError::SchemaDrift {
                        source_key: rec.series.source_key.clone(),
                        fingerprint: rec.schema_fingerprint,
                        reason: "fact was parsed under a quarantined schema fingerprint; pass goldens to revalidate",
                    });
                }
            }
        }
        Ok(())
    }

    /// Execute an explicitly labelled operational or historical public-as-of query (`BD-051`).
    pub fn query_as_of(
        &self,
        series: &VintageSeriesKey,
        mode: &AsOfReadMode,
        opts: &AsOfQueryOptions,
    ) -> Result<AsOfReadResponse, VintageError> {
        if let Some(reason) = self.ka_data_04_failed {
            return Err(VintageError::KaData04Failed(reason));
        }
        series.validate()?;

        // §47.10 freshness gate applies to decision-facing reads unless pinned to an explicit historical vintage.
        if opts.decision_facing && opts.explicit_historical_vintage.is_none() {
            match mode {
                AsOfReadMode::OperationalAsKnownAt { decision_time, .. } => {
                    // An explicit later check can age the evidence but cannot
                    // borrow coverage validated after the decision.
                    let now = opts.check_freshness_at.unwrap_or(*decision_time).max(*decision_time);
                    self.check_freshness(&series.source_key, now, *decision_time)?;
                }
                AsOfReadMode::HistoricalPublicAsOf { .. } => {
                    if let Some(now) = opts.check_freshness_at {
                        self.check_freshness(&series.source_key, now, now)?;
                    }
                }
            }
        }

        let label = match mode {
            AsOfReadMode::OperationalAsKnownAt { .. } => ReadLabel::OperationalAsKnownAt,
            AsOfReadMode::HistoricalPublicAsOf { .. } => ReadLabel::HistoricalPublicReconstruction,
        };

        let forced = match mode {
            AsOfReadMode::OperationalAsKnownAt { force_vintage, .. } => force_vintage.as_deref(),
            AsOfReadMode::HistoricalPublicAsOf { .. } => None,
        };
        if let (Some(forced), Some(explicit)) = (forced, opts.explicit_historical_vintage.as_deref())
            && forced != explicit
        {
            return Err(VintageError::Invalid {
                field: "vintage",
                reason: "forced and explicit vintage selections disagree",
            });
        }

        // Select eligible admissions once for all policies, including forced
        // reads. A digest is an identity, never a parser revision tiebreaker.
        let target = forced.or(opts.explicit_historical_vintage.as_deref());
        let mut unknown_only = false;
        let mut matched = false;
        let mut by_vintage: BTreeMap<&str, &HarvestFactRecord> = BTreeMap::new();
        let mut tied = BTreeSet::new();
        for fact in self.facts.values().filter(|f| &f.series == series
            && target.is_none_or(|id| id == f.vintage_id)) {
            matched = true;
            if !fact.eligible_at(mode) {
                unknown_only |= matches!(mode, AsOfReadMode::HistoricalPublicAsOf { .. })
                    && fact.public_availability.is_none();
                continue;
            }
            let id = fact.vintage_id.as_str();
            let seq = fact.admission.admission_seq;
            match by_vintage.get(id) {
                Some(cur) if cur.admission.admission_seq > seq => {}
                Some(cur) if cur.admission.admission_seq == seq => { tied.insert(id); }
                _ => {
                    tied.remove(id);
                    by_vintage.insert(id, fact);
                }
            }
        }
        if let Some(id) = target && matched && by_vintage.is_empty() {
            return Err(VintageError::AvailabilityLookahead {
                vintage_id: id.to_owned(),
                reason: match mode {
                    AsOfReadMode::OperationalAsKnownAt { .. } =>
                        "selected vintage is not acquired, admitted and evidenced as available to the decider at the operational cut",
                    AsOfReadMode::HistoricalPublicAsOf { .. } =>
                        "selected vintage is not evidenced as public by the requested time",
                },
            });
        }
        if by_vintage.is_empty() {
            return Ok(AsOfReadResponse {
                label,
                resolution: if unknown_only {
                    AsOfResolution::UnknownAvailability
                } else {
                    AsOfResolution::Empty
                },
            });
        }

        // INV-CORE-17: querying across restated vintages without a VintagePolicy refuses 221.
        if by_vintage.len() > 1 && opts.policy.is_none() {
            return Err(VintageError::VintageUnspecified {
                series_key: series.display_key(),
                vintage_count: by_vintage.len(),
            });
        }

        let policy = opts
            .policy
            .as_ref()
            .unwrap_or(&HarvestVintagePolicy::LatestAsKnownAt);

        let selected: Option<&HarvestFactRecord> = if let Some(id) = target {
            by_vintage.get(id).copied()
        } else {
            match policy {
                HarvestVintagePolicy::AsOriginallyFiled => {
                    let originals: Vec<&HarvestFactRecord> =
                        by_vintage.values().copied().filter(|f| f.is_original).collect();
                    if originals.len() > 1 {
                        let mut vs: Vec<String> =
                            originals.iter().map(|f| f.vintage_id.clone()).collect();
                        vs.sort();
                        return Ok(AsOfReadResponse {
                            label,
                            resolution: AsOfResolution::Conflicted {
                                series_key: series.display_key(),
                                vintages: vs,
                            },
                        });
                    }
                    originals.first().copied()
                }
                HarvestVintagePolicy::AsUsedByOrder(order_id) => {
                    let ordered: Vec<&HarvestFactRecord> = by_vintage
                        .values()
                        .copied()
                        .filter(|f| f.order_refs.contains(order_id))
                        .collect();
                    if ordered.len() > 1 {
                        let mut vs: Vec<String> =
                            ordered.iter().map(|f| f.vintage_id.clone()).collect();
                        vs.sort();
                        return Ok(AsOfReadResponse {
                            label,
                            resolution: AsOfResolution::Conflicted {
                                series_key: series.display_key(),
                                vintages: vs,
                            },
                        });
                    }
                    ordered.first().copied()
                }
                HarvestVintagePolicy::LatestAsKnownAt => {
                    if by_vintage.len() == 1 {
                        by_vintage.values().next().copied()
                    } else {
                        // Traverse the applicable edges once in reverse from the
                        // candidates. Every proper ancestor has been superseded.
                        let mut parents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
                        for edge in self.applicable_edges(series, mode) {
                            parents.entry(&edge.to_vintage_id).or_default().push(&edge.from_vintage_id);
                        }
                        let candidates: Vec<&str> = by_vintage.keys().copied().collect();
                        let superseded = reachable(&parents, candidates.iter()
                            .flat_map(|id| parents.get(id).into_iter().flatten().copied()));
                        let maximals: Vec<_> = candidates.iter().copied()
                            .filter(|v| !superseded.contains(v)).collect();
                        if maximals.len() == 1 {
                            by_vintage.get(maximals[0]).copied()
                        } else {
                            let source = if maximals.is_empty() { candidates } else { maximals };
                            let mut vs: Vec<String> =
                                source.into_iter().map(ToOwned::to_owned).collect();
                            vs.sort();
                            return Ok(AsOfReadResponse {
                                label,
                                resolution: AsOfResolution::Conflicted {
                                    series_key: series.display_key(),
                                    vintages: vs,
                                },
                            });
                        }
                    }
                }
            }
        };

        let Some(rec) = selected else {
            return Ok(AsOfReadResponse { label, resolution: AsOfResolution::Empty });
        };
        if tied.contains(rec.vintage_id.as_str()) {
            return Ok(AsOfReadResponse {
                label,
                resolution: AsOfResolution::Conflicted {
                    series_key: series.display_key(),
                    vintages: vec![rec.vintage_id.clone()],
                },
            });
        }
        self.enforce_record_guards(rec, opts, mode)?;
        Ok(AsOfReadResponse {
            label,
            resolution: AsOfResolution::Resolved(rec.clone()),
        })
    }
}
