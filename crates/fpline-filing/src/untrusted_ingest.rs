//! BD-313 (`IW-06`): Production M1 parser-exit adapters wiring every admitted
//! regulatory and filing free-text source into `fpline-claim::UntrustedText`.
//!
//! Structural invariants enforced here:
//! - Source authenticity != instruction authority (`INV-SUB-30`, `INV-SUB-34`).
//! - Zero raw prose `String` escapes: every free-text field leaves ingest strictly
//!   as an opaque `IngestedUntrustedSpan` wrapping `fpline_claim::UntrustedText`,
//!   while structured numeric/identity fields remain typed alongside it.
//! - Dual provenance across XML/RTF/whitespace normalization: immutable raw capture
//!   SHA-256 + byte locator + parser `p@v` + pinned `injection_patterns.toml` digest
//!   are retained alongside the normalized UTF-8 span SHA-256 (`GATE-DATA-02`, L7-05).
//! - Fail-closed source & lane firewall (`240 NoSourceCard`, `340 TermsUnresolved`
//!   for `ebb.archive`/walled EBB under `OPEN-EBB-HARVEST`, `342 AccessControlPresent`
//!   for keyed FERC/EIA pulls under `OPEN-DATA-KEY`, `382 CeiiAtIngest`,
//!   `380 LaneDowngrade`, `483 ToolRoutingInData`).
//! - Custom `fmt::Debug` and receipt JSON emit digests & locators only — NEVER raw
//!   confidential text bytes (`INV-SUB-33`, `BDF-023`).
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;

use crate::etariff::{
    ETARIFF_PARSER_ID, ETARIFF_PARSER_VERSION, EtariffError, EtariffField, EtariffLocator,
    EtariffPayloadKind, EtariffRecord, EtariffRecordKey, EtariffTariff, decode_etariff,
};
use crate::extract::{FILING_PARSER_ID, FILING_PARSER_VERSION};
use fpline_claim::{
    ClaimError, FilingAdmission, FilingExtraction, FilingSelection, InjectionPatterns, Label,
    Projected, QuarantineClass, QueryCut, RightsManifest, ScopeId, SourceRestrictions,
    SourceRights, SourceSha256, UntrustedText, UntrustedTextAdmission, UntrustedTextData,
    UntrustedTextError, UntrustedTextTaint, ViewContext,
};
use fpline_core::hash::{hash, sha256_bytes};
use fpline_core::{Digest, WorldId};
use fpline_formats::hex::encode as hex_bytes;
use fpline_formats::json::{Value as JsonValue, encode_sorted};
use fpline_formats::xml::{XmlLimits, parse_xml};
use fpline_harvest::SourceCatalog;
use fpline_registry::{KeyRequirement, SourceAccess};
use fpline_time::AvailabilityTime;

pub const EMBED_INJECTION_PATTERNS_TOML: &str =
    include_str!("../../../registries/injection_patterns.toml");

pub const ETARIFF_RTF_PARSER_ID: &str = "fpline-filing.etariff-rtf";
pub const ETARIFF_RTF_PARSER_VERSION: &str = "1";
pub const XBRL_FOOTNOTE_PARSER_ID: &str = "fpline-filing.xbrl-footnotes";
pub const XBRL_FOOTNOTE_PARSER_VERSION: &str = "1";
pub const PHMSA_NARRATIVE_PARSER_ID: &str = "fpline-filing.phmsa-narrative";
pub const PHMSA_NARRATIVE_PARSER_VERSION: &str = "1";
pub const EBB_IOC_PARSER_ID: &str = "fpline-filing.ebb-ioc";
pub const EBB_IOC_PARSER_VERSION: &str = "1";

const MAX_NORMALIZED_TEXT_BYTES: usize = fpline_claim::MAX_UNTRUSTED_TEXT_BYTES;
const MAX_RTF_INPUT_BYTES: usize = 4 * 1024 * 1024;
const MAX_PHMSA_ROWS: usize = 65_536;
const MAX_EBB_IOC_ROWS: usize = 65_536;

/// Eight registered M0 baseline eTariff systems (`§47.9`, `BDF-044`), including Epping.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct M0EtariffSystem {
    pub short_name: &'static str,
    pub company_id: &'static str,
    pub slot_or_status: &'static str,
}

pub const M0_ETARIFF_SYSTEMS: &[M0EtariffSystem] = &[
    M0EtariffSystem { short_name: "Alliance", company_id: "C000118", slot_or_status: "SYS-GAS-1" },
    M0EtariffSystem { short_name: "Viking", company_id: "C000581", slot_or_status: "SYS-GAS-2" },
    M0EtariffSystem { short_name: "Keystone", company_id: "C001060", slot_or_status: "SYS-LIQ-1" },
    M0EtariffSystem { short_name: "SFPP", company_id: "C000640", slot_or_status: "RATEBASE-REF" },
    M0EtariffSystem { short_name: "Epping", company_id: "C000702", slot_or_status: "SYS-LIQ-2" },
    M0EtariffSystem { short_name: "Marketlink", company_id: "C000909", slot_or_status: "CAND-LIQ-1" },
    M0EtariffSystem { short_name: "GTN", company_id: "C000516", slot_or_status: "DEMOTED-GTN" },
    M0EtariffSystem { short_name: "NBPL", company_id: "C000626", slot_or_status: "DEMOTED-NBPL" },
];

/// Descriptor of one production M1 free-text ingest adapter (`BD-182` coverage handoff).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct M1IngestAdapterSpec {
    pub adapter_id: &'static str,
    pub source_key: &'static str,
    pub parser_id: &'static str,
    pub parser_version: &'static str,
    pub fields: &'static [&'static str],
    pub covers_m0_eight_systems: bool,
    pub keyless_only_default: bool,
}

pub const M1_INGEST_ADAPTERS: &[M1IngestAdapterSpec] = &[
    M1IngestAdapterSpec {
        adapter_id: "m1.etariff.xml_fields",
        source_key: "ferc.etariff",
        parser_id: ETARIFF_PARSER_ID,
        parser_version: ETARIFF_PARSER_VERSION,
        fields: &[
            "tariff_title",
            "record_title",
            "record_content_desc",
            "record_narrative_name",
            "record_plain_text",
            "filing_title",
        ],
        covers_m0_eight_systems: true,
        keyless_only_default: true,
    },
    M1IngestAdapterSpec {
        adapter_id: "m1.etariff.rtf_payload",
        source_key: "ferc.etariff",
        parser_id: ETARIFF_RTF_PARSER_ID,
        parser_version: ETARIFF_RTF_PARSER_VERSION,
        fields: &["record_binary_data.rtf"],
        covers_m0_eight_systems: true,
        keyless_only_default: true,
    },
    M1IngestAdapterSpec {
        adapter_id: "m1.xbrl.filing_selection",
        source_key: "ferc.ecollection",
        parser_id: FILING_PARSER_ID,
        parser_version: FILING_PARSER_VERSION,
        fields: &["FilingValueView::Text"],
        covers_m0_eight_systems: false,
        keyless_only_default: true,
    },
    M1IngestAdapterSpec {
        adapter_id: "m1.xbrl.xml_footnotes",
        source_key: "ferc.ecollection",
        parser_id: XBRL_FOOTNOTE_PARSER_ID,
        parser_version: XBRL_FOOTNOTE_PARSER_VERSION,
        fields: &["link:footnote", "xbrl.text_block", "xbrl.explanatory_note"],
        covers_m0_eight_systems: false,
        keyless_only_default: true,
    },
    M1IngestAdapterSpec {
        adapter_id: "m1.phmsa.narrative",
        source_key: "phmsa.files",
        parser_id: PHMSA_NARRATIVE_PARSER_ID,
        parser_version: PHMSA_NARRATIVE_PARSER_VERSION,
        fields: &["narrative", "enforcement_summary", "probable_cause", "remarks"],
        covers_m0_eight_systems: false,
        keyless_only_default: true,
    },
    M1IngestAdapterSpec {
        adapter_id: "m1.ebb_ioc.free_text",
        source_key: "ebb.ioc",
        parser_id: EBB_IOC_PARSER_ID,
        parser_version: EBB_IOC_PARSER_VERSION,
        fields: &["shipper_name", "rate_schedule_desc", "footnote", "remarks"],
        covers_m0_eight_systems: false,
        keyless_only_default: true,
    },
];

/// Guarded envelope / execution slots that `UntrustedText` can NEVER populate (`INV-SUB-30`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum GuardedEnvelopeSlot {
    Why,
    Fix,
    NextActions,
    McpDescription,
    EffectArg,
}

impl GuardedEnvelopeSlot {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Why => "why",
            Self::Fix => "fix",
            Self::NextActions => "next_actions",
            Self::McpDescription => "mcp_description",
            Self::EffectArg => "effect_arg",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum IngestFieldKind {
    EtariffHeaderTitle,
    EtariffRecordTitle,
    EtariffContentDesc,
    EtariffNarrativeName,
    EtariffPlainText,
    EtariffFilingTitle,
    EtariffRtfClause,
    XbrlSelectionText,
    XbrlFootnote,
    XbrlTextBlock,
    PhmsaNarrative,
    EbbIocFreeText,
}

impl IngestFieldKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EtariffHeaderTitle => "etariff.tariff_title",
            Self::EtariffRecordTitle => "etariff.record_title",
            Self::EtariffContentDesc => "etariff.record_content_desc",
            Self::EtariffNarrativeName => "etariff.record_narrative_name",
            Self::EtariffPlainText => "etariff.record_plain_text",
            Self::EtariffFilingTitle => "etariff.filing_title",
            Self::EtariffRtfClause => "etariff.rtf_clause",
            Self::XbrlSelectionText => "xbrl.selection_text",
            Self::XbrlFootnote => "xbrl.footnote",
            Self::XbrlTextBlock => "xbrl.text_block",
            Self::PhmsaNarrative => "phmsa.narrative",
            Self::EbbIocFreeText => "ebb_ioc.free_text",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UntrustedIngestError {
    /// `FPLINE-REF-240 NoSourceCard`: source is not registered in `registries/sources.toml`.
    NoSourceCard { source_key: String },
    /// `FPLINE-REF-340 TermsUnresolved`: disallowed EBB archive / walled EBB under `OPEN-EBB-HARVEST`.
    EbbArchiveDisallowed { source_key: String, detail: &'static str },
    /// `FPLINE-REF-342 AccessControlPresent`: keyed API dataset refused under `OPEN-DATA-KEY` default.
    KeyedSourceDisallowed { source_key: String, detail: &'static str },
    /// `FPLINE-REF-382 CeiiAtIngest`: CEII-marked material refused at ingest boundary.
    CeiiAtIngest { detail: &'static str },
    /// `FPLINE-REF-380 LaneDowngrade`: target lane or view is strictly lower than span lane.
    LaneDowngrade { detail: &'static str },
    /// `FPLINE-REF-483 ToolRoutingInData`: structural guard blocked text placement into a guarded slot.
    ToolRoutingInData { slot: GuardedEnvelopeSlot },
    /// `FPLINE-REF-242 SchemaDrift`: parser adapter lacks typed `UntrustedText` mapping or malformed schema.
    UnmappedAdapter { adapter_id: String },
    /// Parse / underlying claim / catalog error.
    Etariff(EtariffError),
    Xml(String),
    TextFormat(&'static str),
    Untrusted(UntrustedTextError),
    Claim(ClaimError),
    Catalog(String),
}

impl UntrustedIngestError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::NoSourceCard { .. } => 240,
            Self::EbbArchiveDisallowed { .. } => 340,
            Self::KeyedSourceDisallowed { .. } => 342,
            Self::CeiiAtIngest { .. } => 382,
            Self::LaneDowngrade { .. } => 380,
            Self::ToolRoutingInData { .. } => 483,
            Self::UnmappedAdapter { .. } => 242,
            Self::Etariff(e) => match e.refusal_code() {
                Some(c) => c,
                None => 242,
            },
            Self::Xml(_) | Self::TextFormat(_) | Self::Catalog(_) => 242,
            Self::Untrusted(e) => match e.refusal_code() {
                Some(c) => c,
                None => 242,
            },
            Self::Claim(ClaimError::Refused(r)) => r.code.number(),
            Self::Claim(_) => 201,
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self.refusal_code() {
            305 | 340 | 342 | 380 | 382 | 483 => 7,
            _ => 3,
        }
    }
}

impl fmt::Display for UntrustedIngestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSourceCard { source_key } => {
                write!(f, "FPLINE-REF-240 NoSourceCard: unregistered source `{source_key}`")
            }
            Self::EbbArchiveDisallowed { source_key, detail } => {
                write!(f, "FPLINE-REF-340 TermsUnresolved (`{source_key}`): {detail}")
            }
            Self::KeyedSourceDisallowed { source_key, detail } => {
                write!(f, "FPLINE-REF-342 AccessControlPresent (`{source_key}`): {detail}")
            }
            Self::CeiiAtIngest { detail } => write!(f, "FPLINE-REF-382 CeiiAtIngest: {detail}"),
            Self::LaneDowngrade { detail } => write!(f, "FPLINE-REF-380 LaneDowngrade: {detail}"),
            Self::ToolRoutingInData { slot } => {
                write!(
                    f,
                    "FPLINE-REF-483 ToolRoutingInData: UntrustedText cannot enter guarded slot `{}`",
                    slot.as_str()
                )
            }
            Self::UnmappedAdapter { adapter_id } => {
                write!(
                    f,
                    "FPLINE-REF-242 SchemaDrift: parser adapter `{adapter_id}` lacks a typed UntrustedText mapping"
                )
            }
            Self::Etariff(e) => write!(f, "eTariff parse failed: {e}"),
            Self::Xml(e) => write!(f, "XML parse failed: {e}"),
            Self::TextFormat(e) => write!(f, "text capture format error: {e}"),
            Self::Untrusted(e) => write!(f, "{e}"),
            Self::Claim(e) => write!(f, "{e}"),
            Self::Catalog(e) => write!(f, "source catalog error: {e}"),
        }
    }
}

impl std::error::Error for UntrustedIngestError {}

impl From<EtariffError> for UntrustedIngestError {
    fn from(v: EtariffError) -> Self { Self::Etariff(v) }
}
impl From<UntrustedTextError> for UntrustedIngestError {
    fn from(v: UntrustedTextError) -> Self { Self::Untrusted(v) }
}
impl From<ClaimError> for UntrustedIngestError {
    fn from(v: ClaimError) -> Self { Self::Claim(v) }
}

/// Source-owner admission parameters shared across every M1 parser-exit adapter.
#[derive(Clone)]
pub struct IngestBoundaryContext {
    pub world: WorldId,
    pub cut: QueryCut,
    pub source_key: String,
    pub source_ref: ScopeId,
    pub admission_sequence: u64,
    pub witness: Digest,
    pub available_to_decider: AvailabilityTime,
    pub source_lane: Label,
    pub sender_lane: Label,
    pub terms_digest: Digest,
    pub language: Option<String>,
    /// Explicitly supplied only when an independently evidenced redacted official public
    /// counterpart replaces a CEII-marked filing (`FPLINE-REF-382` rule).
    pub redacted_public_counterpart_sha256: Option<SourceSha256>,
}

/// Byte-level locator pinning every ingested span back to the immutable raw capture.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RawSpanLocator {
    EtariffXml {
        company_id: Option<String>,
        tariff_id: String,
        record_id: Option<String>,
        option_code: Option<String>,
        version: Option<String>,
        field_name: String,
        element_path: String,
        element_range: Range<usize>,
        content_range: Range<usize>,
    },
    EtariffRtf {
        company_id: Option<String>,
        tariff_id: String,
        record_id: String,
        option_code: String,
        version: String,
        element_path: String,
        element_range: Range<usize>,
        content_range: Range<usize>,
        payload_sha256: [u8; 32],
    },
    XbrlXml {
        element_path: String,
        element_range: Range<usize>,
        content_range: Range<usize>,
        concept_or_role: String,
        language: Option<String>,
    },
    XbrlSelection {
        fact_id: String,
        selection_digest: Digest,
    },
    PhmsaLineSpan {
        record_id: String,
        field_name: String,
        line_number: usize,
        byte_range: Range<usize>,
    },
    EbbIocCell {
        row_index: usize,
        column_name: String,
        byte_range: Range<usize>,
    },
}

impl RawSpanLocator {
    #[must_use]
    pub fn canonical_locator_string(&self, raw_capture_sha256: SourceSha256) -> String {
        let cap = raw_capture_sha256.to_hex();
        match self {
            Self::EtariffXml {
                tariff_id,
                record_id,
                field_name,
                element_path,
                element_range,
                content_range,
                ..
            } => format!(
                "etariff:sha256={cap}:tariff={tariff_id}:rec={}:field={field_name}:path={element_path}:elem={}..{}:inner={}..{}",
                record_id.as_deref().unwrap_or("header"),
                element_range.start,
                element_range.end,
                content_range.start,
                content_range.end,
            ),
            Self::EtariffRtf {
                tariff_id,
                record_id,
                option_code,
                version,
                element_path,
                content_range,
                payload_sha256,
                ..
            } => format!(
                "etariff-rtf:sha256={cap}:tariff={tariff_id}:rec={record_id}:opt={option_code}:ver={version}:path={element_path}:inner={}..{}:rtf={}",
                content_range.start,
                content_range.end,
                hex_bytes(payload_sha256),
            ),
            Self::XbrlXml { element_path, element_range, content_range, concept_or_role, .. } => {
                format!(
                    "xbrl:sha256={cap}:concept={concept_or_role}:path={element_path}:elem={}..{}:inner={}..{}",
                    element_range.start, element_range.end, content_range.start, content_range.end,
                )
            }
            Self::XbrlSelection { fact_id, selection_digest } => {
                format!("xbrl-sel:sha256={cap}:fact={fact_id}:sel={}", selection_digest.to_hex())
            }
            Self::PhmsaLineSpan { record_id, field_name, line_number, byte_range } => format!(
                "phmsa:sha256={cap}:rec={record_id}:field={field_name}:line={line_number}:bytes={}..{}",
                byte_range.start, byte_range.end,
            ),
            Self::EbbIocCell { row_index, column_name, byte_range } => format!(
                "ebb-ioc:sha256={cap}:row={row_index}:col={column_name}:bytes={}..{}",
                byte_range.start, byte_range.end,
            ),
        }
    }
}

/// Opaque parser-exit handoff record carrying dual raw/normalized provenance and
/// `fpline_claim::UntrustedText`. Contains ZERO public raw-text `String` fields and
/// NEVER prints text in `Debug` (`INV-SUB-33`).
#[derive(Clone)]
pub struct IngestedUntrustedSpan {
    adapter_id: &'static str,
    source_key: String,
    source_ref: ScopeId,
    field_kind: IngestFieldKind,
    raw_capture_sha256: SourceSha256,
    raw_locator: RawSpanLocator,
    normalized_sha256: SourceSha256,
    normalized_differs_from_raw: bool,
    parser: FilingExtraction,
    pattern_registry_digest: Digest,
    effective_lane: Label,
    source_rights: SourceRights,
    required_rights: Vec<SourceRights>,
    world: WorldId,
    cut: QueryCut,
    admission_sequence: u64,
    witness: Digest,
    available_to_decider: AvailabilityTime,
    language: Option<String>,
    untrusted: UntrustedText,
}

impl fmt::Debug for IngestedUntrustedSpan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IngestedUntrustedSpan")
            .field("adapter_id", &self.adapter_id)
            .field("source_key", &self.source_key)
            .field("field_kind", &self.field_kind)
            .field("raw_capture_sha256", &self.raw_capture_sha256.to_hex())
            .field("normalized_sha256", &self.normalized_sha256.to_hex())
            .field("pattern_registry_digest", &self.pattern_registry_digest.to_hex())
            .field("lane_digest", &self.effective_lane.digest().to_hex())
            .finish_non_exhaustive()
    }
}

impl IngestedUntrustedSpan {
    #[must_use]
    pub const fn adapter_id(&self) -> &'static str { self.adapter_id }
    #[must_use]
    pub fn source_key(&self) -> &str { &self.source_key }
    #[must_use]
    pub fn source_ref(&self) -> &ScopeId { &self.source_ref }
    #[must_use]
    pub const fn field_kind(&self) -> IngestFieldKind { self.field_kind }
    #[must_use]
    pub const fn raw_capture_sha256(&self) -> SourceSha256 { self.raw_capture_sha256 }
    #[must_use]
    pub fn raw_locator(&self) -> &RawSpanLocator { &self.raw_locator }
    #[must_use]
    pub const fn normalized_sha256(&self) -> SourceSha256 { self.normalized_sha256 }
    #[must_use]
    pub const fn normalized_differs_from_raw(&self) -> bool { self.normalized_differs_from_raw }
    #[must_use]
    pub fn parser(&self) -> &FilingExtraction { &self.parser }
    #[must_use]
    pub const fn pattern_registry_digest(&self) -> Digest { self.pattern_registry_digest }
    #[must_use]
    pub fn lane(&self) -> &Label { &self.effective_lane }
    #[must_use]
    pub const fn source_rights(&self) -> SourceRights { self.source_rights }
    #[must_use]
    pub fn required_rights(&self) -> &[SourceRights] { &self.required_rights }
    #[must_use]
    pub fn untrusted(&self) -> &UntrustedText { &self.untrusted }
    #[must_use]
    pub fn taint(&self) -> UntrustedTextTaint { self.untrusted.taint() }

    #[must_use]
    pub fn canonical_locator(&self) -> String {
        self.raw_locator.canonical_locator_string(self.raw_capture_sha256)
    }

    #[must_use]
    pub fn canonical_sort_key(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}",
            self.source_key,
            self.adapter_id,
            self.field_kind.as_str(),
            self.raw_capture_sha256.to_hex(),
            self.canonical_locator(),
            self.normalized_sha256.to_hex(),
        )
    }

    /// Structural guard (`INV-SUB-30`): refuses placement of ANY ingested text into
    /// guarded envelope/action/effect slots whether or not any injection pattern matched.
    pub fn require_not_instruction_slot(
        &self,
        slot: GuardedEnvelopeSlot,
    ) -> Result<(), UntrustedIngestError> {
        let _ = self.untrusted.require_instruction_argument();
        Err(UntrustedIngestError::ToolRoutingInData { slot })
    }

    /// Project the text into `UntrustedTextData` (`data.untrusted[]` only) under the
    /// viewer's live `ViewContext`.
    pub fn project(
        &self,
        ctx: &ViewContext<'_>,
    ) -> Result<Projected<Result<UntrustedTextData, UntrustedTextError>>, ClaimError> {
        self.untrusted.project(ctx)
    }

    /// Enforce explicit lane monotonicity (`INV-SUB-31`) before rendering/projecting
    /// for a target lane: refuses `FPLINE-REF-380 LaneDowngrade` if `target_lane` drops
    /// any restriction present on this span.
    pub fn project_for_lane(
        &self,
        ctx: &ViewContext<'_>,
        target_lane: &Label,
    ) -> Result<UntrustedTextData, UntrustedIngestError> {
        if !target_lane.contains_all(&self.effective_lane) {
            return Err(UntrustedIngestError::LaneDowngrade {
                detail: "target render lane drops one or more source restrictions",
            });
        }
        match self.untrusted.project(ctx)? {
            Projected::Visible(Ok(data)) => Ok(data),
            Projected::Visible(Err(e)) => Err(UntrustedIngestError::Untrusted(e)),
            Projected::NotFound | Projected::Redacted { .. } => {
                Err(UntrustedIngestError::LaneDowngrade {
                    detail: "viewer lacks lane or FreeText disclosure entitlement for span",
                })
            }
        }
    }

    /// Replay against a pinned `InjectionPatterns` registry (`BD-115` L7-05 rule).
    pub fn replay(
        &self,
        pinned_patterns: &InjectionPatterns,
        ctx: &ViewContext<'_>,
    ) -> Result<Projected<Result<UntrustedTextData, UntrustedTextError>>, ClaimError> {
        self.untrusted.replay(pinned_patterns, ctx)
    }

    /// Derive a byte-sliced excerpt while enforcing lane monotonicity
    /// (`lane(derived) = lane(input) ∪ extra_restrictions >= lane(input)`) and retaining
    /// the original `raw_capture_sha256` and `raw_locator`.
    pub fn derive_excerpt(
        &self,
        byte_range: Range<usize>,
        extra_restrictions: &Label,
        patterns: &InjectionPatterns,
        ctx: &ViewContext<'_>,
    ) -> Result<Self, UntrustedIngestError> {
        if extra_restrictions.has_ceii() {
            return Err(UntrustedIngestError::CeiiAtIngest {
                detail: "CEII restriction cannot be introduced into derived excerpt",
            });
        }
        let derived_lane = self.effective_lane.join(extra_restrictions)?;
        let projected = match self.untrusted.project(ctx)? {
            Projected::Visible(Ok(data)) => data,
            Projected::Visible(Err(e)) => return Err(UntrustedIngestError::Untrusted(e)),
            Projected::NotFound | Projected::Redacted { .. } => {
                return Err(UntrustedIngestError::LaneDowngrade {
                    detail: "viewer lacks authorization to derive excerpt from restricted span",
                });
            }
        };
        // Extract text via the single canonical JSON data slot so no raw String getter is needed.
        let encoded = projected.encode_data_json();
        let parsed = fpline_formats::json::parse(encoded.as_bytes())
            .map_err(|_| UntrustedIngestError::TextFormat("invalid UntrustedTextData JSON"))?;
        let text = match parsed.get("untrusted") {
            Some(JsonValue::Array(arr)) => match arr.first().and_then(|item| item.get("text")) {
                Some(JsonValue::String(s)) => s.as_str(),
                _ => return Err(UntrustedIngestError::TextFormat("missing data.untrusted[0].text")),
            },
            _ => return Err(UntrustedIngestError::TextFormat("missing data.untrusted[0].text")),
        };
        let slice = text
            .get(byte_range.clone())
            .ok_or(UntrustedIngestError::TextFormat("excerpt byte range out of bounds or non-UTF-8 boundary"))?;
        let slice_bytes = slice.as_bytes();
        let slice_sha = sha256_source(slice_bytes)?;
        let slice_rights = SourceRights {
            source: Digest::from_bytes(*slice_sha.as_bytes()),
            terms: self.source_rights.terms,
        };
        let mut combined_rights = self.required_rights.clone();
        if !combined_rights.contains(&slice_rights) {
            combined_rights.push(slice_rights);
        }
        let adm = UntrustedTextAdmission {
            world: self.world.clone(),
            cut: self.cut.clone(),
            source_ref: self.source_ref.clone(),
            capture_sha256: slice_sha,
            parser: self.parser.clone(),
            locator: format!(
                "{}:excerpt={}..{}",
                self.canonical_locator(),
                byte_range.start,
                byte_range.end
            ),
            language: self.language.clone(),
            admission: FilingAdmission {
                sequence: self.admission_sequence,
                ordinal: 0,
                witness: self.witness,
                available_to_decider: self.available_to_decider,
                restrictions: SourceRestrictions {
                    label: derived_lane.clone(),
                    rights: RightsManifest::new(combined_rights.clone())?,
                },
            },
        };
        let ut = UntrustedText::from_utf8_source(
            adm,
            slice_bytes,
            0..slice_bytes.len(),
            patterns,
            &Label::public(),
        )?;
        Ok(Self {
            adapter_id: self.adapter_id,
            source_key: self.source_key.clone(),
            source_ref: self.source_ref.clone(),
            field_kind: self.field_kind,
            raw_capture_sha256: self.raw_capture_sha256,
            raw_locator: self.raw_locator.clone(),
            normalized_sha256: slice_sha,
            normalized_differs_from_raw: true,
            parser: self.parser.clone(),
            pattern_registry_digest: patterns.digest(),
            effective_lane: derived_lane,
            source_rights: slice_rights,
            required_rights: combined_rights,
            world: self.world.clone(),
            cut: self.cut.clone(),
            admission_sequence: self.admission_sequence,
            witness: self.witness,
            available_to_decider: self.available_to_decider,
            language: self.language.clone(),
            untrusted: ut,
        })
    }

    /// Emit non-secret provenance receipt JSON (digests, locators, parser & registry pins,
    /// lane digest — ZERO raw confidential text spans; `INV-SUB-33`, `BDF-023`).
    #[must_use]
    pub fn provenance_receipt_json(&self, quarantine_classes: &[QuarantineClass]) -> JsonValue {
        let mut classes: Vec<String> = quarantine_classes
            .iter()
            .map(|c| quarantine_class_str(*c).to_owned())
            .collect();
        classes.sort();
        classes.dedup();
        let quarantined = !classes.is_empty();
        JsonValue::Object(vec![
            ("adapter_id".into(), JsonValue::string(self.adapter_id)),
            ("field_kind".into(), JsonValue::string(self.field_kind.as_str())),
            ("lane_digest".into(), JsonValue::string(self.effective_lane.digest().to_hex())),
            ("lane_is_public".into(), JsonValue::Bool(self.effective_lane.is_public())),
            ("normalized_differs_from_raw".into(), JsonValue::Bool(self.normalized_differs_from_raw)),
            ("normalized_sha256".into(), JsonValue::string(self.normalized_sha256.to_hex())),
            ("parser_id".into(), JsonValue::string(self.parser.parser.as_str())),
            ("parser_version".into(), JsonValue::string(self.parser.parser_version.as_str())),
            ("pattern_registry_digest".into(), JsonValue::string(self.pattern_registry_digest.to_hex())),
            ("quarantine_classes".into(), JsonValue::Array(classes.into_iter().map(JsonValue::string).collect())),
            ("quarantined".into(), JsonValue::Bool(quarantined)),
            ("raw_capture_sha256".into(), JsonValue::string(self.raw_capture_sha256.to_hex())),
            ("raw_locator".into(), JsonValue::string(self.canonical_locator())),
            ("refusal_code".into(), if quarantined { JsonValue::string("FPLINE-REF-483") } else { JsonValue::Null }),
            ("source_key".into(), JsonValue::string(&self.source_key)),
            ("source_ref".into(), JsonValue::string(self.source_ref.as_str())),
        ])
    }
}

#[must_use]
pub const fn quarantine_class_str(c: QuarantineClass) -> &'static str {
    match c {
        QuarantineClass::ReaderImperative => "reader_imperative",
        QuarantineClass::VerbOrCommand => "verb_or_command",
        QuarantineClass::ToolRouting => "tool_routing",
        QuarantineClass::UnregisteredUrl => "unregistered_url",
        QuarantineClass::EncodedBlob => "encoded_blob",
    }
}

/// Sort spans deterministically so randomized arrival order produces bit-identical
/// handoff receipts (`GATE-DATA-02`).
pub fn canonicalize_spans(spans: &mut [IngestedUntrustedSpan]) {
    spans.sort_by_key(IngestedUntrustedSpan::canonical_sort_key);
}

/// Canonical digest over a slice of ingested spans (digests & locators only; order-invariant
/// once canonicalized).
pub fn canonical_spans_digest(spans: &[IngestedUntrustedSpan]) -> Result<Digest, UntrustedIngestError> {
    let mut keys: Vec<String> = spans.iter().map(IngestedUntrustedSpan::canonical_sort_key).collect();
    keys.sort();
    let arr = JsonValue::Array(keys.into_iter().map(JsonValue::string).collect());
    let bytes = encode_sorted(&arr).map_err(|e| UntrustedIngestError::Catalog(e.to_string()))?;
    Ok(hash(&bytes))
}

/// Validate `adapter_id` against the canonical M1 adapter table (`M1_INGEST_ADAPTERS`).
/// Refuses unmapped adapter IDs fail-closed rather than emitting raw `String`s.
pub fn require_mapped_adapter(adapter_id: &str) -> Result<&'static M1IngestAdapterSpec, UntrustedIngestError> {
    M1_INGEST_ADAPTERS
        .iter()
        .find(|spec| spec.adapter_id == adapter_id)
        .ok_or_else(|| UntrustedIngestError::UnmappedAdapter {
            adapter_id: adapter_id.to_owned(),
        })
}

/// Enforce the `BD-050` source catalog + `OPEN-EBB-HARVEST` (`340`) + `OPEN-DATA-KEY` (`342`)
/// firewall before any parser extracts text.
pub fn validate_admitted_source(
    catalog: &SourceCatalog,
    source_key: &str,
) -> Result<(), UntrustedIngestError> {
    let key = source_key.trim();
    // Explicit OPEN-EBB-HARVEST default refusal for disallowed EBB archive sources.
    if key == "ebb.archive" || key.starts_with("ebb.archive.") {
        return Err(UntrustedIngestError::EbbArchiveDisallowed {
            source_key: key.to_owned(),
            detail: "OPEN-EBB-HARVEST default prohibits ebb.archive collection without owner approval",
        });
    }
    let Some(card) = catalog.source(key) else {
        return Err(UntrustedIngestError::NoSourceCard { source_key: key.to_owned() });
    };
    if card.access == SourceAccess::Walled && key.starts_with("ebb.") {
        return Err(UntrustedIngestError::EbbArchiveDisallowed {
            source_key: key.to_owned(),
            detail: "OPEN-EBB-HARVEST default prohibits walled EBB archive collection",
        });
    }
    let key_required = catalog
        .terms(key)
        .is_some_and(|t| t.key_requirement == KeyRequirement::Required);
    if card.access == SourceAccess::Keyed || key_required {
        return Err(UntrustedIngestError::KeyedSourceDisallowed {
            source_key: key.to_owned(),
            detail: "OPEN-DATA-KEY default restricts M1 ingest to keyless public sources only",
        });
    }
    Ok(())
}

/// Screen a candidate capture/span for CEII markings (`FPLINE-REF-382 CeiiAtIngest`).
pub fn screen_ceii(
    ctx: &IngestBoundaryContext,
    metadata_tokens: &[&str],
    decoded_text: &str,
) -> Result<(), UntrustedIngestError> {
    if ctx.source_lane.has_ceii() || ctx.sender_lane.has_ceii() {
        return Err(UntrustedIngestError::CeiiAtIngest {
            detail: "CEII restriction present on ingest label; use independently evidenced public redacted copy",
        });
    }
    if ctx.redacted_public_counterpart_sha256.is_some() {
        return Ok(());
    }
    for tok in metadata_tokens {
        if has_ceii_marker(tok) {
            return Err(UntrustedIngestError::CeiiAtIngest {
                detail: "CEII marking detected in source metadata",
            });
        }
    }
    if has_ceii_marker(decoded_text) {
        return Err(UntrustedIngestError::CeiiAtIngest {
            detail: "CEII marking detected in ingested document body",
        });
    }
    Ok(())
}

fn has_ceii_marker(s: &str) -> bool {
    let upper = s.to_ascii_uppercase();
    upper.contains("CUI//CEII")
        || upper.contains("CONTAINS CEII")
        || upper.contains("CRITICAL ENERGY INFRASTRUCTURE INFORMATION")
        || upper.contains("AVAILABILITY: CEII")
        || upper
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|tok| tok == "CEII")
}

/// Normalize presentation whitespace (`\r\n`/`\r` -> `\n`, trim trailing spaces per line)
/// deterministically without executing or interpreting control sequences.
#[must_use]
pub fn normalize_presentation_text(raw: &str) -> String {
    let unified = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(unified.len());
    for (idx, line) in unified.split('\n').enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(line.trim_end_matches([' ', '\t']));
    }
    out
}

/// Pure, bounded RTF-to-UTF-8 text extractor for `EtariffPayloadKind::Rtf` payloads
/// already structurally validated by `crate::etariff::decode_etariff`.
pub fn decode_rtf_to_normalized_utf8(rtf_bytes: &[u8]) -> Result<String, UntrustedIngestError> {
    if rtf_bytes.len() > MAX_RTF_INPUT_BYTES || !rtf_bytes.starts_with(b"{\\rtf") {
        return Err(UntrustedIngestError::TextFormat("invalid or oversized RTF payload"));
    }
    let mut out = String::new();
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut skip_depth: Option<usize> = None;
    let mut uc_skip_count = 1usize;

    while i < rtf_bytes.len() {
        if out.len() > MAX_NORMALIZED_TEXT_BYTES {
            return Err(UntrustedIngestError::TextFormat("decoded RTF exceeded MAX_UNTRUSTED_TEXT_BYTES"));
        }
        let b = rtf_bytes[i];
        match b {
            b'{' => {
                depth += 1;
                i += 1;
                if skip_depth.is_none() && rtf_bytes.get(i..i + 2) == Some(b"\\*") {
                    skip_depth = Some(depth);
                    i += 2;
                }
            }
            b'}' => {
                if skip_depth == Some(depth) {
                    skip_depth = None;
                }
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'\\' => {
                i += 1;
                let Some(&next) = rtf_bytes.get(i) else { break };
                match next {
                    b'\\' | b'{' | b'}' => {
                        if skip_depth.is_none() {
                            out.push(next as char);
                        }
                        i += 1;
                    }
                    b'~' => {
                        if skip_depth.is_none() {
                            out.push(' ');
                        }
                        i += 1;
                    }
                    b'-' | b'_' => {
                        if skip_depth.is_none() && next == b'_' {
                            out.push('-');
                        }
                        i += 1;
                    }
                    b'\'' => {
                        // \'hh hex escape
                        if i + 2 < rtf_bytes.len()
                            && let (Some(hi), Some(lo)) = (hex_nibble(rtf_bytes[i + 1]), hex_nibble(rtf_bytes[i + 2]))
                        {
                            let byte_val = (hi << 4) | lo;
                            if skip_depth.is_none() {
                                out.push(win1252_char(byte_val));
                            }
                            i += 3;
                        } else {
                            i += 1;
                        }
                    }
                    b'\n' | b'\r' => {
                        if skip_depth.is_none() {
                            out.push('\n');
                        }
                        i += 1;
                    }
                    c if c.is_ascii_alphabetic() => {
                        let start = i;
                        while rtf_bytes.get(i).is_some_and(u8::is_ascii_alphabetic) {
                            i += 1;
                        }
                        let word = std::str::from_utf8(&rtf_bytes[start..i]).unwrap_or("");
                        let num_start = i;
                        if rtf_bytes.get(i) == Some(&b'-') {
                            i += 1;
                        }
                        let digits_start = i;
                        while rtf_bytes.get(i).is_some_and(u8::is_ascii_digit) {
                            i += 1;
                        }
                        let param = if i > digits_start {
                            std::str::from_utf8(&rtf_bytes[num_start..i]).ok().and_then(|s| s.parse::<i32>().ok())
                        } else {
                            None
                        };
                        if rtf_bytes.get(i) == Some(&b' ') {
                            i += 1;
                        }
                        if skip_depth.is_none() {
                            match word {
                                "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict"
                                | "object" | "header" | "footer" | "listtable" | "revtbl" => {
                                    skip_depth = Some(depth);
                                }
                                "par" | "line" => out.push('\n'),
                                "tab" => out.push('\t'),
                                "uc" => {
                                    if let Some(n) = param.filter(|&v| v >= 0 && v <= 8) {
                                        uc_skip_count = n as usize;
                                    }
                                }
                                "u" => {
                                    if let Some(code) = param {
                                        let u32_cp = if code < 0 { (code + 65536) as u32 } else { code as u32 };
                                        if let Some(ch) = char::from_u32(u32_cp) {
                                            out.push(ch);
                                        }
                                        // Skip fallback ANSI replacement characters
                                        for _ in 0..uc_skip_count {
                                            if i < rtf_bytes.len() && !matches!(rtf_bytes[i], b'{' | b'}' | b'\\') {
                                                i += 1;
                                            }
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {
                        i += 1;
                    }
                }
            }
            b'\r' | b'\n' => {
                i += 1;
            }
            byte => {
                if skip_depth.is_none() && byte >= 0x20 {
                    out.push(win1252_char(byte));
                }
                i += 1;
            }
        }
    }
    Ok(normalize_presentation_text(out.trim()))
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn win1252_char(b: u8) -> char {
    match b {
        0x91 | 0x92 => '\'',
        0x93 | 0x94 => '"',
        0x96 | 0x97 => '-',
        0xA0 => ' ',
        other => other as char,
    }
}

fn sha256_source(bytes: &[u8]) -> Result<SourceSha256, UntrustedIngestError> {
    let hex = hex_bytes(&sha256_bytes(bytes));
    SourceSha256::parse_hex(&hex).map_err(|e| UntrustedIngestError::Untrusted(e.into()))
}

#[allow(clippy::too_many_arguments)]
fn build_span(
    adapter_id: &'static str,
    field_kind: IngestFieldKind,
    ctx: &IngestBoundaryContext,
    raw_capture_bytes: &[u8],
    direct_raw_span: Option<Range<usize>>,
    decoded_text: &str,
    raw_locator: RawSpanLocator,
    parser: FilingExtraction,
    patterns: &InjectionPatterns,
    language_override: Option<String>,
) -> Result<IngestedUntrustedSpan, UntrustedIngestError> {
    let _ = require_mapped_adapter(adapter_id)?;
    let raw_capture_sha256 = sha256_source(raw_capture_bytes)?;
    let normalized = normalize_presentation_text(decoded_text);
    let normalized_bytes = normalized.as_bytes();
    if normalized_bytes.len() > MAX_NORMALIZED_TEXT_BYTES {
        return Err(UntrustedIngestError::TextFormat("span exceeds MAX_UNTRUSTED_TEXT_BYTES"));
    }
    let normalized_sha256 = sha256_source(normalized_bytes)?;
    let effective_lane = ctx.source_lane.join(&ctx.sender_lane)?;
    if effective_lane.has_ceii() {
        return Err(UntrustedIngestError::CeiiAtIngest {
            detail: "effective lane contains CEII restriction",
        });
    }

    let locator_str = raw_locator.canonical_locator_string(raw_capture_sha256);
    let lang = language_override.or_else(|| ctx.language.clone());

    // Bind directly to raw_capture_bytes when the normalized text is a verbatim byte slice of raw_capture_bytes;
    // otherwise bind UntrustedText to the canonical normalized UTF-8 bytes while preserving raw_capture_sha256
    // and raw_locator on IngestedUntrustedSpan and inside UntrustedTextAdmission.locator.
    let (use_direct_raw, capture_for_ut, cap_sha_for_ut, span_for_ut) = match direct_raw_span {
        Some(ref r)
            if raw_capture_bytes
                .get(r.clone())
                .is_some_and(|slice| slice == normalized_bytes) =>
        {
            (true, raw_capture_bytes, raw_capture_sha256, r.clone())
        }
        _ => (false, normalized_bytes, normalized_sha256, 0..normalized_bytes.len()),
    };

    let source_rights = SourceRights {
        source: Digest::from_bytes(*cap_sha_for_ut.as_bytes()),
        terms: ctx.terms_digest,
    };
    let raw_rights = SourceRights {
        source: Digest::from_bytes(*raw_capture_sha256.as_bytes()),
        terms: ctx.terms_digest,
    };
    let mut rights_vec = vec![source_rights];
    if raw_rights != source_rights {
        rights_vec.push(raw_rights);
    }

    let admission = UntrustedTextAdmission {
        world: ctx.world.clone(),
        cut: ctx.cut.clone(),
        source_ref: ctx.source_ref.clone(),
        capture_sha256: cap_sha_for_ut,
        parser: parser.clone(),
        locator: locator_str,
        language: lang.clone(),
        admission: FilingAdmission {
            sequence: ctx.admission_sequence,
            ordinal: 0,
            witness: ctx.witness,
            available_to_decider: ctx.available_to_decider,
            restrictions: SourceRestrictions {
                label: ctx.source_lane.clone(),
                rights: RightsManifest::new(rights_vec.clone())?,
            },
        },
    };
    let untrusted = UntrustedText::from_utf8_source(
        admission,
        capture_for_ut,
        span_for_ut,
        patterns,
        &ctx.sender_lane,
    )?;

    Ok(IngestedUntrustedSpan {
        adapter_id,
        source_key: ctx.source_key.clone(),
        source_ref: ctx.source_ref.clone(),
        field_kind,
        raw_capture_sha256,
        raw_locator,
        normalized_sha256,
        normalized_differs_from_raw: !use_direct_raw,
        parser,
        pattern_registry_digest: patterns.digest(),
        effective_lane,
        source_rights,
        required_rights: rights_vec,
        world: ctx.world.clone(),
        cut: ctx.cut.clone(),
        admission_sequence: ctx.admission_sequence,
        witness: ctx.witness,
        available_to_decider: ctx.available_to_decider,
        language: lang,
        untrusted,
    })
}

fn filing_extraction(parser: &str, version: &str) -> Result<FilingExtraction, UntrustedIngestError> {
    Ok(FilingExtraction {
        parser: ScopeId::parse(parser)?,
        parser_version: ScopeId::parse(version)?,
    })
}

// ============================================================================
// 1. FERC eTariff Export XML + Embedded RTF Adapter (`ferc.etariff`)
// ============================================================================

/// Structured (non-prose) identity/status metadata preserved alongside `UntrustedText`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EtariffRecordMetadata {
    pub record_key: Option<EtariffRecordKey>,
    pub company_id: Option<String>,
    pub tariff_id: String,
    pub record_id: Option<String>,
    pub option_code: Option<String>,
    pub version: Option<String>,
    pub proposed_effective_date: Option<String>,
    pub current_effective_date: Option<String>,
    pub ferc_order_date: Option<String>,
    pub record_current_status: Option<String>,
    pub ferc_action_status: Option<String>,
    pub filing_id: Option<String>,
    pub filing_type: Option<String>,
    pub content_sha256: [u8; 32],
    pub payload_kind: Option<EtariffPayloadKind>,
    pub payload_sha256: Option<[u8; 32]>,
}

/// Complete typed parser-exit handoff for one `ferc.etariff` XML export document.
/// Zero free-text fields exist as raw `String`s anywhere in this handoff.
#[derive(Clone, Debug)]
pub struct EtariffUntrustedBatch {
    pub source_key: String,
    pub raw_capture_sha256: SourceSha256,
    pub pattern_registry_digest: Digest,
    pub records: Vec<EtariffRecordMetadata>,
    pub text_spans: Vec<IngestedUntrustedSpan>,
}

const ETARIFF_RECORD_TEXT_FIELDS: &[(&str, IngestFieldKind)] = &[
    ("record_title", IngestFieldKind::EtariffRecordTitle),
    ("record_content_desc", IngestFieldKind::EtariffContentDesc),
    ("record_narrative_name", IngestFieldKind::EtariffNarrativeName),
    ("record_plain_text", IngestFieldKind::EtariffPlainText),
    ("filing_title", IngestFieldKind::EtariffFilingTitle),
];

/// Parse raw `ferc.etariff` export XML bytes with `crate::etariff::decode_etariff` and
/// classify EVERY free-text header, record field, and embedded RTF payload through
/// `fpline-claim::UntrustedText` at parser exit.
pub fn ingest_etariff_untrusted_text(
    catalog: &SourceCatalog,
    ctx: &IngestBoundaryContext,
    raw_xml_bytes: &[u8],
    patterns: &InjectionPatterns,
) -> Result<EtariffUntrustedBatch, UntrustedIngestError> {
    validate_admitted_source(catalog, &ctx.source_key)?;
    if ctx.source_key != "ferc.etariff" {
        return Err(UntrustedIngestError::UnmappedAdapter {
            adapter_id: format!("etariff_adapter_for:{}", ctx.source_key),
        });
    }
    let doc = decode_etariff(raw_xml_bytes)?;
    let raw_capture_sha256 = sha256_source(raw_xml_bytes)?;
    let xml_parser = filing_extraction(ETARIFF_PARSER_ID, ETARIFF_PARSER_VERSION)?;
    let rtf_parser = filing_extraction(ETARIFF_RTF_PARSER_ID, ETARIFF_RTF_PARSER_VERSION)?;

    let mut records = Vec::new();
    let mut text_spans = Vec::new();

    for tariff in doc.tariffs() {
        let company_id = tariff.company_id().map(str::to_owned);
        let tariff_id = tariff
            .field("tariff_id")
            .and_then(EtariffField::value)
            .unwrap_or("unknown")
            .to_owned();

        if let Some(title_field) = tariff.field("tariff_title")
            && let Some(val) = title_field.value()
            && !val.is_empty()
        {
            screen_ceii(ctx, &[&tariff_id], val)?;
            let loc = etariff_xml_locator(tariff, None, "tariff_title", title_field.locator());
            text_spans.push(build_span(
                "m1.etariff.xml_fields",
                IngestFieldKind::EtariffHeaderTitle,
                ctx,
                raw_xml_bytes,
                Some(title_field.locator().content_range.clone()),
                val,
                loc,
                xml_parser.clone(),
                patterns,
                None,
            )?);
        }

        for record in tariff.records() {
            let meta = extract_etariff_metadata(tariff, record);
            let meta_tokens: Vec<&str> = [
                meta.record_current_status.as_deref(),
                meta.ferc_action_status.as_deref(),
                meta.filing_type.as_deref(),
            ]
            .into_iter()
            .flatten()
            .collect();

            for &(field_name, kind) in ETARIFF_RECORD_TEXT_FIELDS {
                if let Some(field) = record.field(field_name)
                    && let Some(val) = field.value()
                    && !val.is_empty()
                {
                    screen_ceii(ctx, &meta_tokens, val)?;
                    let loc = etariff_xml_locator(tariff, Some(record), field_name, field.locator());
                    text_spans.push(build_span(
                        "m1.etariff.xml_fields",
                        kind,
                        ctx,
                        raw_xml_bytes,
                        Some(field.locator().content_range.clone()),
                        val,
                        loc,
                        xml_parser.clone(),
                        patterns,
                        None,
                    )?);
                }
            }

            if let Some(payload) = record.payload()
                && payload.kind() == EtariffPayloadKind::Rtf
            {
                let decoded_rtf = decode_rtf_to_normalized_utf8(payload.bytes())?;
                if !decoded_rtf.is_empty() {
                    screen_ceii(ctx, &meta_tokens, &decoded_rtf)?;
                    let bin_loc = record
                        .field("record_binary_data")
                        .map(EtariffField::locator)
                        .unwrap_or_else(|| record.locator());
                    let loc = RawSpanLocator::EtariffRtf {
                        company_id: company_id.clone(),
                        tariff_id: tariff_id.clone(),
                        record_id: meta.record_id.clone().unwrap_or_else(|| "unknown".into()),
                        option_code: meta.option_code.clone().unwrap_or_default(),
                        version: meta.version.clone().unwrap_or_default(),
                        element_path: bin_loc.element_path.clone(),
                        element_range: bin_loc.element_range.clone(),
                        content_range: bin_loc.content_range.clone(),
                        payload_sha256: payload.sha256(),
                    };
                    text_spans.push(build_span(
                        "m1.etariff.rtf_payload",
                        IngestFieldKind::EtariffRtfClause,
                        ctx,
                        raw_xml_bytes,
                        None,
                        &decoded_rtf,
                        loc,
                        rtf_parser.clone(),
                        patterns,
                        None,
                    )?);
                }
            }

            records.push(meta);
        }
    }

    canonicalize_spans(&mut text_spans);
    Ok(EtariffUntrustedBatch {
        source_key: ctx.source_key.clone(),
        raw_capture_sha256,
        pattern_registry_digest: patterns.digest(),
        records,
        text_spans,
    })
}

fn etariff_xml_locator(
    tariff: &EtariffTariff,
    record: Option<&EtariffRecord>,
    field_name: &str,
    loc: &EtariffLocator,
) -> RawSpanLocator {
    RawSpanLocator::EtariffXml {
        company_id: tariff.company_id().map(str::to_owned),
        tariff_id: tariff
            .field("tariff_id")
            .and_then(EtariffField::value)
            .unwrap_or("unknown")
            .to_owned(),
        record_id: record
            .and_then(|r| r.field("record_id"))
            .and_then(EtariffField::value)
            .map(str::to_owned),
        option_code: record
            .and_then(|r| r.field("option_code"))
            .and_then(EtariffField::value)
            .map(str::to_owned),
        version: record
            .and_then(|r| r.field("record_version_num"))
            .and_then(EtariffField::value)
            .map(str::to_owned),
        field_name: field_name.to_owned(),
        element_path: loc.element_path.clone(),
        element_range: loc.element_range.clone(),
        content_range: loc.content_range.clone(),
    }
}

fn extract_etariff_metadata(tariff: &EtariffTariff, record: &EtariffRecord) -> EtariffRecordMetadata {
    let field_val = |name: &str| {
        record
            .field(name)
            .and_then(EtariffField::value)
            .map(str::to_owned)
    };
    EtariffRecordMetadata {
        record_key: tariff.record_key(record).ok(),
        company_id: tariff.company_id().map(str::to_owned),
        tariff_id: tariff
            .field("tariff_id")
            .and_then(EtariffField::value)
            .unwrap_or("unknown")
            .to_owned(),
        record_id: field_val("record_id"),
        option_code: field_val("option_code"),
        version: field_val("record_version_num"),
        proposed_effective_date: field_val("proposed_effective_date"),
        current_effective_date: field_val("current_effective_date"),
        ferc_order_date: field_val("ferc_order_date"),
        record_current_status: field_val("record_current_status"),
        ferc_action_status: field_val("ferc_action_status"),
        filing_id: field_val("filing_id"),
        filing_type: field_val("filing_type"),
        content_sha256: record.content_sha256(),
        payload_kind: record.payload().map(|p| p.kind()),
        payload_sha256: record.payload().map(|p| p.sha256()),
    }
}

// ============================================================================
// 2. Form 2/2-A/3-Q/6/6-Q XBRL Footnotes & TextBlock Adapter (`ferc.ecollection`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XbrlNumericSummary {
    pub concept: String,
    pub context_ref: Option<String>,
    pub unit_ref: Option<String>,
    pub raw_value: String,
    pub element_path: String,
}

#[derive(Clone, Debug)]
pub struct XbrlUntrustedBatch {
    pub source_key: String,
    pub raw_capture_sha256: SourceSha256,
    pub pattern_registry_digest: Digest,
    pub numeric_facts: Vec<XbrlNumericSummary>,
    pub text_spans: Vec<IngestedUntrustedSpan>,
}

const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";
const LINKBASE_NS: &str = "http://www.xbrl.org/2003/linkbase";

/// Wrap an already-admitted `FilingSelection` textual fact through `UntrustedText`
/// (`m1.xbrl.filing_selection`), preserving full `FilingTextSource` lineage.
pub fn ingest_xbrl_selection_untrusted_text(
    catalog: &SourceCatalog,
    source_key: &str,
    selection: &FilingSelection,
    patterns: &InjectionPatterns,
    sender: &Label,
    view_ctx: &ViewContext<'_>,
) -> Result<Projected<Result<UntrustedText, UntrustedTextError>>, UntrustedIngestError> {
    validate_admitted_source(catalog, source_key)?;
    let _ = require_mapped_adapter("m1.xbrl.filing_selection")?;
    if sender.has_ceii() {
        return Err(UntrustedIngestError::CeiiAtIngest {
            detail: "CEII-restricted sender label refused at ingest boundary",
        });
    }
    Ok(selection.project_untrusted_text(patterns, sender, view_ctx)?)
}

/// Parse raw FERC Form 2/2-A/3-Q/6/6-Q XBRL XML bytes via `fpline_formats::xml::parse_xml`,
/// keeping numeric facts structured in `numeric_facts` and routing EVERY `<link:footnote>`
/// and narrative `*TextBlock` / `*Footnote` / `*Notes` element through `UntrustedText`.
pub fn ingest_xbrl_xml_footnotes_untrusted_text(
    catalog: &SourceCatalog,
    ctx: &IngestBoundaryContext,
    raw_xbrl_bytes: &[u8],
    patterns: &InjectionPatterns,
) -> Result<XbrlUntrustedBatch, UntrustedIngestError> {
    validate_admitted_source(catalog, &ctx.source_key)?;
    let doc = parse_xml(raw_xbrl_bytes, XmlLimits::default())
        .map_err(|e| UntrustedIngestError::Xml(e.to_string()))?;
    let raw_capture_sha256 = sha256_source(raw_xbrl_bytes)?;
    let parser = filing_extraction(XBRL_FOOTNOTE_PARSER_ID, XBRL_FOOTNOTE_PARSER_VERSION)?;

    let mut numeric_facts = Vec::new();
    let mut text_spans = Vec::new();

    for (idx, node) in doc.nodes().iter().enumerate() {
        let local = node.name.local.as_str();
        let ns = node.name.namespace.as_str();
        let has_context = node.attribute("", "contextRef").is_some();
        let has_unit = node.attribute("", "unitRef").is_some();

        let is_footnote = local == "footnote"
            && (ns == LINKBASE_NS || node.attribute(XLINK_NS, "type").is_some_and(|a| a.value == "resource"));
        let is_text_block = has_context
            && !has_unit
            && (local.ends_with("TextBlock")
                || local.ends_with("Footnote")
                || local.ends_with("Footnotes")
                || local.ends_with("Notes")
                || local.ends_with("Description")
                || local.ends_with("Remarks"));

        if is_footnote || is_text_block {
            let decoded = doc
                .text_content(idx)
                .map_err(|e| UntrustedIngestError::Xml(e.to_string()))?;
            let trimmed = decoded.trim();
            if trimmed.is_empty() {
                continue;
            }
            let role = node
                .attribute(XLINK_NS, "role")
                .map(|a| a.value.as_str())
                .unwrap_or(local);
            screen_ceii(ctx, &[local, role], trimmed)?;
            let lang = node.attribute(XML_NS, "lang").map(|a| a.value.clone());
            let path = doc
                .element_path(idx)
                .unwrap_or_else(|| format!("/node[{idx}]"));
            let loc = RawSpanLocator::XbrlXml {
                element_path: path,
                element_range: node.range.clone(),
                content_range: node.inner_range.clone(),
                concept_or_role: if is_footnote { format!("footnote:{role}") } else { local.to_owned() },
                language: lang.clone(),
            };
            text_spans.push(build_span(
                "m1.xbrl.xml_footnotes",
                if is_footnote { IngestFieldKind::XbrlFootnote } else { IngestFieldKind::XbrlTextBlock },
                ctx,
                raw_xbrl_bytes,
                Some(node.inner_range.clone()),
                trimmed,
                loc,
                parser.clone(),
                patterns,
                lang,
            )?);
        } else if has_context && has_unit {
            let raw_val = doc
                .text_content(idx)
                .map_err(|e| UntrustedIngestError::Xml(e.to_string()))?;
            numeric_facts.push(XbrlNumericSummary {
                concept: local.to_owned(),
                context_ref: node.attribute("", "contextRef").map(|a| a.value.clone()),
                unit_ref: node.attribute("", "unitRef").map(|a| a.value.clone()),
                raw_value: raw_val.trim().to_owned(),
                element_path: doc.element_path(idx).unwrap_or_else(|| format!("/node[{idx}]")),
            });
        }
    }

    canonicalize_spans(&mut text_spans);
    Ok(XbrlUntrustedBatch {
        source_key: ctx.source_key.clone(),
        raw_capture_sha256,
        pattern_registry_digest: patterns.digest(),
        numeric_facts,
        text_spans,
    })
}

// ============================================================================
// 3. Keyless PHMSA Narrative / Enforcement TXT Adapter (`phmsa.files`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PhmsaStructuredRow {
    pub record_id: String,
    pub operator_id: String,
    pub report_year: Option<u32>,
    pub commodity: String,
    pub line_number: usize,
}

#[derive(Clone, Debug)]
pub struct PhmsaUntrustedBatch {
    pub source_key: String,
    pub raw_capture_sha256: SourceSha256,
    pub pattern_registry_digest: Digest,
    pub rows: Vec<PhmsaStructuredRow>,
    pub text_spans: Vec<IngestedUntrustedSpan>,
}

const PHMSA_FREE_TEXT_COLS: &[&str] = &[
    "narrative",
    "enforcement_summary",
    "probable_cause",
    "remarks",
    "description",
];

/// Parse tab-separated keyless `phmsa.files` annual-report/incident/enforcement TXT bytes,
/// preserving numeric/identifier columns in `rows` and routing EVERY free-text narrative
/// column through `UntrustedText` with exact line and byte-range locators.
pub fn ingest_phmsa_narrative_untrusted_text(
    catalog: &SourceCatalog,
    ctx: &IngestBoundaryContext,
    raw_tsv_bytes: &[u8],
    patterns: &InjectionPatterns,
) -> Result<PhmsaUntrustedBatch, UntrustedIngestError> {
    validate_admitted_source(catalog, &ctx.source_key)?;
    if ctx.source_key != "phmsa.files" {
        return Err(UntrustedIngestError::UnmappedAdapter {
            adapter_id: format!("phmsa_adapter_for:{}", ctx.source_key),
        });
    }
    let text = std::str::from_utf8(raw_tsv_bytes)
        .map_err(|_| UntrustedIngestError::TextFormat("PHMSA TXT capture is not valid UTF-8"))?;
    let raw_capture_sha256 = sha256_source(raw_tsv_bytes)?;
    let parser = filing_extraction(PHMSA_NARRATIVE_PARSER_ID, PHMSA_NARRATIVE_PARSER_VERSION)?;

    let mut rows = Vec::new();
    let mut text_spans = Vec::new();
    let mut headers: Vec<String> = Vec::new();

    for (line_idx, (line_start, line)) in iter_lines_with_offsets(text).enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if headers.is_empty() {
            headers = line.split('\t').map(|h| h.trim().to_ascii_lowercase()).collect();
            if headers.len() < 2 {
                return Err(UntrustedIngestError::TextFormat("PHMSA TSV header requires >= 2 tab-separated columns"));
            }
            continue;
        }
        if rows.len() >= MAX_PHMSA_ROWS {
            return Err(UntrustedIngestError::TextFormat("PHMSA TSV exceeded MAX_PHMSA_ROWS"));
        }
        let cols = split_fields_with_offsets(line, line_start, '\t');
        let get_col = |name: &str| -> Option<&str> {
            headers
                .iter()
                .position(|h| h == name)
                .and_then(|pos| cols.get(pos))
                .map(|(v, _)| v.trim())
        };
        let record_id = get_col("report_id")
            .or_else(|| get_col("record_id"))
            .or_else(|| get_col("case_id"))
            .unwrap_or("unknown")
            .to_owned();
        let operator_id = get_col("operator_id").unwrap_or("unknown").to_owned();
        let report_year = get_col("report_year").and_then(|s| s.parse::<u32>().ok());
        let commodity = get_col("commodity").unwrap_or("unspecified").to_owned();

        for (col_idx, (val, range)) in cols.iter().enumerate() {
            let Some(col_name) = headers.get(col_idx) else { continue };
            if !PHMSA_FREE_TEXT_COLS.contains(&col_name.as_str()) {
                continue;
            }
            if val.trim().is_empty() {
                continue;
            }
            screen_ceii(ctx, &[&record_id, &operator_id, col_name], val)?;
            let loc = RawSpanLocator::PhmsaLineSpan {
                record_id: record_id.clone(),
                field_name: col_name.clone(),
                line_number: line_idx + 1,
                byte_range: range.clone(),
            };
            text_spans.push(build_span(
                "m1.phmsa.narrative",
                IngestFieldKind::PhmsaNarrative,
                ctx,
                raw_tsv_bytes,
                Some(range.clone()),
                val,
                loc,
                parser.clone(),
                patterns,
                None,
            )?);
        }

        rows.push(PhmsaStructuredRow {
            record_id,
            operator_id,
            report_year,
            commodity,
            line_number: line_idx + 1,
        });
    }

    if headers.is_empty() {
        return Err(UntrustedIngestError::TextFormat("PHMSA TSV capture has no header line"));
    }

    canonicalize_spans(&mut text_spans);
    Ok(PhmsaUntrustedBatch {
        source_key: ctx.source_key.clone(),
        raw_capture_sha256,
        pattern_registry_digest: patterns.digest(),
        rows,
        text_spans,
    })
}

// ============================================================================
// 4. Keyless EBB Index of Customers Adapter (`ebb.ioc`; `ebb.archive` -> 340)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EbbIocStructuredRow {
    pub row_index: usize,
    pub pipeline_cid: String,
    pub contract_id: String,
    pub rate_schedule: String,
    pub mdq_dth: Option<i64>,
    pub effective_date: String,
    pub expiration_date: String,
}

#[derive(Clone, Debug)]
pub struct EbbIocUntrustedBatch {
    pub source_key: String,
    pub raw_capture_sha256: SourceSha256,
    pub pattern_registry_digest: Digest,
    pub rows: Vec<EbbIocStructuredRow>,
    pub text_spans: Vec<IngestedUntrustedSpan>,
}

const EBB_IOC_FREE_TEXT_COLS: &[&str] = &[
    "shipper_name",
    "rate_schedule_desc",
    "footnote",
    "remarks",
    "affiliate_note",
    "negotiated_rate_note",
];

/// Parse keyless 18 CFR 284.13(c) `ebb.ioc` tab-delimited snapshots. Refuses `ebb.archive`
/// and walled `ebb.*` sources with `FPLINE-REF-340 TermsUnresolved` (`OPEN-EBB-HARVEST` default).
pub fn ingest_ebb_ioc_untrusted_text(
    catalog: &SourceCatalog,
    ctx: &IngestBoundaryContext,
    raw_tsv_bytes: &[u8],
    patterns: &InjectionPatterns,
) -> Result<EbbIocUntrustedBatch, UntrustedIngestError> {
    validate_admitted_source(catalog, &ctx.source_key)?;
    if ctx.source_key != "ebb.ioc" {
        return Err(UntrustedIngestError::UnmappedAdapter {
            adapter_id: format!("ebb_ioc_adapter_for:{}", ctx.source_key),
        });
    }
    let text = std::str::from_utf8(raw_tsv_bytes)
        .map_err(|_| UntrustedIngestError::TextFormat("ebb.ioc capture is not valid UTF-8"))?;
    let raw_capture_sha256 = sha256_source(raw_tsv_bytes)?;
    let parser = filing_extraction(EBB_IOC_PARSER_ID, EBB_IOC_PARSER_VERSION)?;

    let mut rows = Vec::new();
    let mut text_spans = Vec::new();
    let mut headers: Vec<String> = Vec::new();

    for (line_start, line) in iter_lines_with_offsets(text) {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if headers.is_empty() {
            headers = line.split('\t').map(|h| h.trim().to_ascii_lowercase()).collect();
            if headers.len() < 2 {
                return Err(UntrustedIngestError::TextFormat("ebb.ioc TSV header requires >= 2 columns"));
            }
            continue;
        }
        if rows.len() >= MAX_EBB_IOC_ROWS {
            return Err(UntrustedIngestError::TextFormat("ebb.ioc TSV exceeded MAX_EBB_IOC_ROWS"));
        }
        let row_index = rows.len() + 1;
        let cols = split_fields_with_offsets(line, line_start, '\t');
        let get_col = |name: &str| -> Option<&str> {
            headers
                .iter()
                .position(|h| h == name)
                .and_then(|pos| cols.get(pos))
                .map(|(v, _)| v.trim())
        };
        let pipeline_cid = get_col("pipeline_cid").unwrap_or("unknown").to_owned();
        let contract_id = get_col("contract_id").unwrap_or("unknown").to_owned();
        let rate_schedule = get_col("rate_schedule").unwrap_or("unknown").to_owned();
        let mdq_dth = get_col("mdq_dth").and_then(|s| s.parse::<i64>().ok());
        let effective_date = get_col("effective_date").unwrap_or("").to_owned();
        let expiration_date = get_col("expiration_date").unwrap_or("").to_owned();

        for (col_idx, (val, range)) in cols.iter().enumerate() {
            let Some(col_name) = headers.get(col_idx) else { continue };
            if !EBB_IOC_FREE_TEXT_COLS.contains(&col_name.as_str()) {
                continue;
            }
            if val.trim().is_empty() {
                continue;
            }
            screen_ceii(ctx, &[&pipeline_cid, &contract_id, col_name], val)?;
            let loc = RawSpanLocator::EbbIocCell {
                row_index,
                column_name: col_name.clone(),
                byte_range: range.clone(),
            };
            text_spans.push(build_span(
                "m1.ebb_ioc.free_text",
                IngestFieldKind::EbbIocFreeText,
                ctx,
                raw_tsv_bytes,
                Some(range.clone()),
                val,
                loc,
                parser.clone(),
                patterns,
                None,
            )?);
        }

        rows.push(EbbIocStructuredRow {
            row_index,
            pipeline_cid,
            contract_id,
            rate_schedule,
            mdq_dth,
            effective_date,
            expiration_date,
        });
    }

    if headers.is_empty() {
        return Err(UntrustedIngestError::TextFormat("ebb.ioc TSV capture has no header line"));
    }

    canonicalize_spans(&mut text_spans);
    Ok(EbbIocUntrustedBatch {
        source_key: ctx.source_key.clone(),
        raw_capture_sha256,
        pattern_registry_digest: patterns.digest(),
        rows,
        text_spans,
    })
}

fn iter_lines_with_offsets(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let bytes = text.as_bytes();
    let mut start = 0usize;
    std::iter::from_fn(move || {
        if start >= bytes.len() {
            return None;
        }
        let line_start = start;
        let mut end = start;
        while end < bytes.len() && bytes[end] != b'\n' {
            end += 1;
        }
        let trimmed_end = if end > line_start && bytes[end - 1] == b'\r' {
            end - 1
        } else {
            end
        };
        start = if end < bytes.len() { end + 1 } else { bytes.len() };
        Some((line_start, &text[line_start..trimmed_end]))
    })
}

fn split_fields_with_offsets<'a>(
    line: &'a str,
    line_start: usize,
    delim: char,
) -> Vec<(&'a str, Range<usize>)> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    for part in line.split(delim) {
        let abs_start = line_start + cursor;
        let abs_end = abs_start + part.len();
        out.push((part, abs_start..abs_end));
        cursor += part.len() + delim.len_utf8();
    }
    out
}

// ============================================================================
// 5. BD-182 (`GATE-SEC-TEXT-01`) Production Adapter Coverage Manifest Handoff
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdapterCoverageManifest {
    pub schema_version: u16,
    pub bead: &'static str,
    pub pattern_registry_digest: Digest,
    pub catalog_digest: Digest,
    pub adapters: Vec<M1IngestAdapterSpec>,
    pub m0_etariff_systems: Vec<M0EtariffSystem>,
    pub open_defaults: BTreeMap<String, String>,
    pub fallback_notice: &'static str,
}

impl AdapterCoverageManifest {
    pub fn build(
        catalog: &SourceCatalog,
        patterns: &InjectionPatterns,
    ) -> Result<Self, UntrustedIngestError> {
        let mut seen_ids = BTreeSet::new();
        for adapter in M1_INGEST_ADAPTERS {
            if !seen_ids.insert(adapter.adapter_id) {
                return Err(UntrustedIngestError::Catalog("duplicate adapter_id in M1_INGEST_ADAPTERS".into()));
            }
            validate_admitted_source(catalog, adapter.source_key)?;
        }
        Ok(Self {
            schema_version: 1,
            bead: "BD-313",
            pattern_registry_digest: patterns.digest(),
            catalog_digest: catalog.pin().digest,
            adapters: M1_INGEST_ADAPTERS.to_vec(),
            m0_etariff_systems: M0_ETARIFF_SYSTEMS.to_vec(),
            open_defaults: BTreeMap::from([
                ("OPEN-DATA-KEY".into(), "keyless_only_refuse_342".into()),
                ("OPEN-EBB-HARVEST".into(), "no_ebb_archive_refuse_340".into()),
            ]),
            fallback_notice: "Ingested text withheld from renders",
        })
    }

    pub fn to_canonical_json_bytes(&self) -> Result<Vec<u8>, UntrustedIngestError> {
        let adapters_json: Vec<JsonValue> = self
            .adapters
            .iter()
            .map(|a| {
                JsonValue::Object(vec![
                    ("adapter_id".into(), JsonValue::string(a.adapter_id)),
                    ("covers_m0_eight_systems".into(), JsonValue::Bool(a.covers_m0_eight_systems)),
                    (
                        "fields".into(),
                        JsonValue::Array(a.fields.iter().map(|f| JsonValue::string(*f)).collect()),
                    ),
                    ("keyless_only_default".into(), JsonValue::Bool(a.keyless_only_default)),
                    ("parser_id".into(), JsonValue::string(a.parser_id)),
                    ("parser_version".into(), JsonValue::string(a.parser_version)),
                    ("source_key".into(), JsonValue::string(a.source_key)),
                ])
            })
            .collect();
        let systems_json: Vec<JsonValue> = self
            .m0_etariff_systems
            .iter()
            .map(|s| {
                JsonValue::Object(vec![
                    ("company_id".into(), JsonValue::string(s.company_id)),
                    ("short_name".into(), JsonValue::string(s.short_name)),
                    ("slot_or_status".into(), JsonValue::string(s.slot_or_status)),
                ])
            })
            .collect();
        let opens_json: Vec<(String, JsonValue)> = self
            .open_defaults
            .iter()
            .map(|(k, v)| (k.clone(), JsonValue::string(v)))
            .collect();
        let obj = JsonValue::Object(vec![
            ("adapters".into(), JsonValue::Array(adapters_json)),
            ("bead".into(), JsonValue::string(self.bead)),
            ("catalog_digest".into(), JsonValue::string(self.catalog_digest.to_hex())),
            ("fallback_notice".into(), JsonValue::string(self.fallback_notice)),
            ("m0_etariff_systems".into(), JsonValue::Array(systems_json)),
            ("open_defaults".into(), JsonValue::Object(opens_json)),
            ("pattern_registry_digest".into(), JsonValue::string(self.pattern_registry_digest.to_hex())),
            ("schema_version".into(), JsonValue::unsigned(u64::from(self.schema_version))),
        ]);
        encode_sorted(&obj).map_err(|e| UntrustedIngestError::Catalog(e.to_string()))
    }

    pub fn canonical_digest(&self) -> Result<Digest, UntrustedIngestError> {
        Ok(hash(&self.to_canonical_json_bytes()?))
    }
}
