//! BD-052: bounded, source-bearing FERC eCollection RSS inventory.
//!
//! Parsing consumes caller-owned capture bytes and admitted metadata. It does
//! not retrieve documents, establish complete feed coverage, authenticate an
//! admission, or turn an Accepted status into an original filing. The history
//! owner separately guards current disclosure and reconciles missing windows.
mod document;
mod history;

pub use document::{DocumentAcquisition, DocumentPlan};
pub(crate) use document::DocumentEndpoint;
mod parse;

pub use history::{
    FeedCohort, FeedCoverageGap, FeedCoverageGapReason, FeedEvidence,
    FeedHistory, FeedHistoryError, FeedIdentity, FeedInventory, FeedMonth,
    FeedObservation, FeedSnapshotCut, FeedSubmission, FeedTransition,
    MAX_FEED_CAPTURES, MAX_FEED_HISTORY_ITEMS, MAX_RECONCILIATION_MONTHS,
    MonthReconciliation, MonthReconciliationIssue, OfficialInventory,
    OfficialSubmission, history_fingerprint,
};

use fpline_claim::{ClaimError, FilingAdmission, FilingDecisionScope, RecordError, SourceSha256};
use fpline_core::{Digest, hash::hash};
use fpline_time::Instant;
use std::{collections::{BTreeMap, BTreeSet}, fmt, ops::Range};

pub const ECOLLECTION_PARSER_ID: &str = "ferc.ecollection-rss@1";
pub const ECOLLECTION_INVENTORY_FIELD: &str = "ecollection.inventory";
pub const MAX_FEED_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_FEED_ITEMS: usize = 8192;
pub const MAX_FEED_FILES: usize = 32;
pub const MAX_FEED_FIELD_BYTES: usize = 8192;
pub const FERC_NAMESPACE: &str = "https://ferc.gov";
pub const ATOM_NAMESPACE: &str = "http://www.w3.org/2005/Atom";

/// Pin the actual implementation used by this source-bound parse, including the
/// shared XML decoder it delegates to. This is not a qualification receipt or
/// proof of independent review.
pub fn parser_fingerprint() -> Digest {
    let mut out = b"fpline.ecollection-parser/2\0".to_vec();
    out.extend_from_slice(hash(include_str!("mod.rs").as_bytes()).as_bytes());
    out.extend_from_slice(hash(include_str!("parse.rs").as_bytes()).as_bytes());
    out.extend_from_slice(fpline_formats::xml::decoder_fingerprint().as_bytes());
    hash(&out)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FeedScope {
    Current,
    Month { year: i32, month: u8 },
}

/// Capture and decision coordinates are owner handoffs, not claims made by
/// the parser. An item's first local observation is this retrieval coordinate,
/// never its publisher's RSS timestamp.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedCapture {
    pub source_sha256: SourceSha256,
    pub retrieved_at: Instant,
    pub feed_scope: FeedScope,
    pub decision: FilingDecisionScope,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedLocator {
    /// One-based RSS item ordinal, distinct from a filing or document id.
    pub record: u64,
    pub bytes: Range<usize>,
    pub path: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedTimestamp {
    pub raw: String,
    pub instant: Instant,
    pub locator: FeedLocator,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FeedForm {
    Form1, Form1F, Form2, Form2A, Form3QGas, Form3QElectric,
    Form6, Form6Q, Form60, Form714,
}
impl FeedForm {
    pub const fn downloads_in_scope(self) -> bool {
        matches!(self, Self::Form2 | Self::Form2A | Self::Form3QGas | Self::Form6 | Self::Form6Q)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FeedPeriod { Annual, Quarter(u8) }

/// RSS Status is a separate publisher field. The observed feed does not prove
/// whether an Accepted filing is original, amended or a migrated VFP filing.
/// Those classifications require independent source-owner evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FeedSourceClass { Unknown, Original, Amended, Migrated }

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FeedFileKind { XbrlInstance, HtmlRendering, Other(String) }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedFile {
    pub name: String,
    pub kind: FeedFileKind,
    pub url: String,
    pub availability: String,
    pub locator: FeedLocator,
}
impl FeedFile {
    /// A descriptor is not a request or an access grant. The governed requester
    /// still checks current source terms, scope, host budget and redirects.
    pub fn eligible_download(&self) -> bool {
        self.availability == "Public"
            && matches!(self.kind, FeedFileKind::XbrlInstance | FeedFileKind::HtmlRendering)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedItem {
    pub filing_id: String,
    pub guid: String,
    pub title: String,
    pub cid: String,
    pub form: FeedForm,
    pub form_name: String,
    pub year: i32,
    pub period: FeedPeriod,
    pub period_name: String,
    pub status: String,
    pub source_class: FeedSourceClass,
    pub publication: FeedTimestamp,
    pub updated: FeedTimestamp,
    /// This publisher value lacks an explicit zone. It is retained verbatim
    /// and is never promoted to publication, retrieval or ordering evidence.
    pub submitted_on: String,
    /// All recognized simple FERC fields, including CPA flags and an empty
    /// PrivilegedAccessionNumber, are retained without interpretation.
    pub metadata: BTreeMap<String, String>,
    pub files: Vec<FeedFile>,
    pub locator: FeedLocator,
    pub raw_xml: String,
}
impl FeedItem {
    /// The history owner additionally requires strict newest-first ordering.
    /// Disagreeing publisher clocks cannot support a rollover continuity claim.
    pub fn order_time(&self) -> Option<Instant> {
        (self.publication.instant == self.updated.instant).then_some(self.publication.instant)
    }

    pub fn eligible_files(&self) -> impl Iterator<Item = &FeedFile> {
        self.files.iter().filter(|file| self.form.downloads_in_scope() && file.eligible_download())
    }

    /// Identity of the substantive publisher evidence, independent of a row's
    /// position, namespace prefixes, capture time or raw-byte locator. Repeated
    /// identical descriptors do not manufacture additional inventory evidence.
    pub fn inventory_fingerprint(&self) -> Digest {
        let mut out = b"fpline.ecollection-item/1\0".to_vec();
        for value in [&self.filing_id, &self.guid, &self.title, &self.cid,
            &self.form_name, &self.period_name, &self.status, &self.submitted_on] {
            put_text(&mut out, value);
        }
        out.push(self.form as u8);
        out.extend_from_slice(&self.year.to_le_bytes());
        match self.period {
            FeedPeriod::Annual => out.push(0),
            FeedPeriod::Quarter(quarter) => { out.push(1); out.push(quarter); }
        }
        out.push(self.source_class as u8);
        for time in [&self.publication, &self.updated] {
            put_text(&mut out, &time.raw);
            out.extend_from_slice(&time.instant.unix_seconds().to_le_bytes());
        }
        out.extend_from_slice(&(self.metadata.len() as u64).to_le_bytes());
        for (name, value) in &self.metadata { put_text(&mut out, name); put_text(&mut out, value); }
        let files: BTreeSet<_> = self.files.iter().map(file_bytes).collect();
        out.extend_from_slice(&(files.len() as u64).to_le_bytes());
        for file in files { put_blob(&mut out, &file); }
        hash(&out)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FeedGapReason {
    MissingField(&'static str),
    DuplicateField(&'static str),
    UnexpectedField,
    InvalidIdentifier,
    UnknownForm,
    InvalidPeriod,
    InvalidTimestamp,
    InvalidDescriptor,
    UnsafeDownloadUrl,
    Limit,
    /// The publisher's time for this item is later than the moment its bytes
    /// were retrieved, so that time cannot be evidence of publication.
    DatedAfterCapture,
}
impl FeedGapReason {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Self::MissingField(field) => { out.push(0); put_text(out, field); }
            Self::DuplicateField(field) => { out.push(1); put_text(out, field); }
            Self::UnexpectedField => out.push(2),
            Self::InvalidIdentifier => out.push(3),
            Self::UnknownForm => out.push(4),
            Self::InvalidPeriod => out.push(5),
            Self::InvalidTimestamp => out.push(6),
            Self::InvalidDescriptor => out.push(7),
            Self::UnsafeDownloadUrl => out.push(8),
            Self::Limit => out.push(9),
            Self::DatedAfterCapture => out.push(10),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedGap {
    pub locator: FeedLocator,
    pub reason: FeedGapReason,
    /// Commitment to the complete malformed item, never a guessed identity.
    pub raw_digest: Digest,
}
impl FeedGap {
    pub fn inventory_fingerprint(&self) -> Digest {
        let mut out = b"fpline.ecollection-gap/1\0".to_vec();
        self.reason.encode(&mut out);
        out.extend_from_slice(self.raw_digest.as_bytes());
        hash(&out)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FeedOrderEntry {
    Item { filing_id: String, status: String, record: u64 },
    Gap { record: u64 },
}

/// An immutable parse of the supplied original bytes. Item order is retained
/// separately from the semantic inventory digest. Debug withholds source text.
#[derive(Clone, Eq, PartialEq)]
pub struct FeedSnapshot {
    capture: FeedCapture,
    items: Vec<FeedItem>,
    gaps: Vec<FeedGap>,
    source_order: Vec<FeedOrderEntry>,
    inventory_digest: Digest,
    digest: Digest,
}
impl fmt::Debug for FeedSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FeedSnapshot").finish_non_exhaustive()
    }
}
impl FeedSnapshot {
    pub fn capture(&self) -> &FeedCapture { &self.capture }
    pub fn items(&self) -> &[FeedItem] { &self.items }
    pub fn gaps(&self) -> &[FeedGap] { &self.gaps }
    pub fn source_order(&self) -> &[FeedOrderEntry] { &self.source_order }
    pub const fn inventory_digest(&self) -> Digest { self.inventory_digest }
    pub const fn fingerprint(&self) -> Digest { self.digest }
    pub fn material_sources(&self) -> BTreeSet<SourceSha256> {
        BTreeSet::from([self.capture.source_sha256])
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FeedError {
    Limit, InvalidXml, SchemaDrift, DigestMismatch, InvalidCapture, Record(RecordError),
}
impl FeedError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SchemaDrift => Some(242),
            Self::DigestMismatch => Some(247),
            Self::Record(error) => error.refusal_code(),
            _ => None,
        }
    }
}
impl From<RecordError> for FeedError {
    fn from(error: RecordError) -> Self { Self::Record(error) }
}
impl From<ClaimError> for FeedError {
    fn from(error: ClaimError) -> Self { Self::Record(error.into()) }
}
impl fmt::Display for FeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "eCollection RSS: {self:?}") }
}
impl std::error::Error for FeedError {}

fn put_text(out: &mut Vec<u8>, value: &str) { put_blob(out, value.as_bytes()); }
fn put_blob(out: &mut Vec<u8>, value: &[u8]) {
    out.extend_from_slice(&(value.len() as u64).to_le_bytes());
    out.extend_from_slice(value);
}
fn file_bytes(file: &FeedFile) -> Vec<u8> {
    let mut out = Vec::new();
    put_text(&mut out, &file.name);
    match &file.kind {
        FeedFileKind::XbrlInstance => out.push(0),
        FeedFileKind::HtmlRendering => out.push(1),
        FeedFileKind::Other(value) => { out.push(2); put_text(&mut out, value); }
    }
    put_text(&mut out, &file.url); put_text(&mut out, &file.availability);
    out
}
