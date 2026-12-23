//! Source-backed Keystone reconciliation over retained CER and filing bytes.
//!
//! Owner declarations name the exact published series, schema and filed cells.
//! The resolver recovers every numeric operand from its governed capture or
//! filing authority at one served cut. Interpretation remains an owner handoff;
//! a successful reconciliation does not qualify a known answer or a SYS slot.

pub(crate) mod codec;
mod resolve;

pub use codec::{decode_keystone_input, encode_keystone_input, MAX_KEYSTONE_DECLARATION_BYTES};
pub(crate) use resolve::{resolve_keystone, resolve_keystone_with_legacy_source};

use std::{collections::{BTreeMap, BTreeSet}, fmt};

use fpline_claim::{
    ClaimError, DisclosureForm, DisclosureVenue, FilingAdmission, FilingDecisionScope,
    FilingFactId, FilingFactView, FilingQueryError, FilingVintagePolicy, Label, Projected,
    QueryCut, Recipient, RecordError, ScopeId, SourceRestrictions, SourceSha256, ViewContext,
    filing_quarters::FilingQuarterSource,
};
use fpline_core::Digest;
use fpline_envelope::JsonValue;
use fpline_harvest::cer::{CerError, CerMonthlySeriesKey, CerOilSchema, CerOilSeriesSnapshot};
use fpline_ledger::{ContextId, ContextRef};
use fpline_regscreen::keystone::{AnnualReconciliation, InterstateLine, KeystoneError, Product, HASKETT};
use fpline_time::{AvailabilityTime, Instant, Month, TimeInterval};
use fpline_units::{BasisRow, Registry, Unit};

use crate::{ServiceNode, SessionCredential, ServiceRoleCap};
use crate::filing_access::FilingReader;
use crate::fuel_cer::DecisionCatalog;
use crate::filing_store::{FilingStoreError, RetainedFilingSource};
use crate::harvest_store::{CaptureError, CapturedBytes, RetainedSourceInput, retain_source_input};
use crate::session::AuthError;

pub const MAX_KEYSTONE_CAPTURES: usize = 16;
const MAX_INPUTS: usize = 64;

/// Exact, value-free interpretation of two published product series and the
/// filed annual interstate-volume cell. An absent filing remains an explicit
/// missing annual comparison; it never removes that year from the denominator.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeystoneYearSpec {
    pub heavy_key: CerMonthlySeriesKey,
    pub light_key: CerMonthlySeriesKey,
    pub coordinate: InterstateLine,
    pub filing: Option<FilingQuarterSource>,
}

/// The required six-year panel is fixed at 2020 through 2025 by BD-080. Company
/// spelling and all other series dimensions are declared for each year; no
/// company-name alias, product or flow-direction inference is performed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeystoneSpec {
    pub scope: FilingDecisionScope,
    pub cut: QueryCut,
    pub policy: FilingVintagePolicy,
    pub admission: FilingAdmission,
    pub mapping_source: SourceSha256,
    pub schema: CerOilSchema,
    pub reporting_utc_offset_seconds: i32,
    pub filed_basis: BasisRow,
    pub years: BTreeMap<i32, KeystoneYearSpec>,
}

/// Publication and revision are source-owner interpretations with their own
/// retained supporting captures. Retrieval time never substitutes for them.
pub struct KeystoneCapture<'a> {
    pub capture: &'a CapturedBytes,
    pub revision: u64,
    pub revision_source: SourceSha256,
    pub publication: AvailabilityTime,
    pub publication_source: SourceSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RetainedKeystoneCapture {
    pub source: RetainedSourceInput,
    pub revision: u64,
    pub revision_source: SourceSha256,
    pub publication: AvailabilityTime,
    pub publication_source: SourceSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeystoneInput {
    pub spec: KeystoneSpec,
    pub sender_taint: Label,
    decision_catalog: Option<DecisionCatalog>,
    pub(crate) mapping: RetainedSourceInput,
    pub(crate) captures: Vec<RetainedKeystoneCapture>,
    pub(crate) supporting: Vec<RetainedSourceInput>,
}

impl KeystoneInput {
    pub fn from_captured(
        spec: KeystoneSpec, sender_taint: Label, mapping: &CapturedBytes,
        captures: &[KeystoneCapture<'_>], supporting: &[&CapturedBytes],
    ) -> Result<Self, KeystoneInputError> {
        if captures.is_empty() || captures.len().saturating_add(supporting.len()).saturating_add(1) > MAX_KEYSTONE_CAPTURES {
            return Err(KeystoneInputError::Invalid("Keystone captures exceed their bounded source roster"));
        }
        let mut captures = captures.iter().map(|capture| Ok(RetainedKeystoneCapture {
            source: retain_source_input(capture.capture)?, revision: capture.revision,
            revision_source: capture.revision_source, publication: capture.publication,
            publication_source: capture.publication_source,
        })).collect::<Result<Vec<_>, KeystoneInputError>>()?;
        captures.sort_by_key(|capture| (capture.revision, capture.source.raw.source_sha256, capture.source.committed));
        let mut supporting = supporting.iter().map(|capture| retain_source_input(capture))
            .collect::<Result<Vec<_>, _>>()?;
        supporting.sort_by_key(|source| (source.raw.source_sha256, source.committed));
        supporting.dedup();
        let input = Self { spec, sender_taint, decision_catalog: None, mapping: retain_source_input(mapping)?, captures, supporting };
        input.validate()?;
        Ok(input)
    }

    /// Qualify the selected throughput panel using the SourceCard governing
    /// the decision cut. Earlier source-only declarations remain replayable.
    pub fn with_decision_catalog(mut self, registry: String) -> Result<Self, KeystoneInputError> {
        self.decision_catalog = Some(DecisionCatalog::load(registry).map_err(|_|
            KeystoneInputError::Invalid("invalid SourceCard registry for the Keystone decision"))?);
        Ok(self)
    }

    pub fn fingerprint(&self) -> Result<Digest, KeystoneInputError> { codec::fingerprint(self) }

    pub fn mapping_capture(&self) -> RetainedFilingSource {
        RetainedFilingSource { raw: self.mapping.raw.clone(), committed: self.mapping.committed }
    }

    pub(crate) fn retained_sources(&self) -> Vec<&RetainedSourceInput> {
        self.captures.iter().map(|capture| &capture.source).chain([&self.mapping]).chain(&self.supporting).collect()
    }

    /// Structural validation only. Actual source authority and current source
    /// grants are rechecked by the resolver before any CAS object is opened.
    pub(crate) fn validate(&self) -> Result<(), KeystoneInputError> {
        let spec = &self.spec;
        if self.captures.is_empty()
            || self.captures.len().saturating_add(self.supporting.len()).saturating_add(1) > MAX_KEYSTONE_CAPTURES
            || spec.scope.context.as_str() != ContextId::CellFil.as_str()
            || spec.scope.observation_policy == Digest::from_bytes([0; 32])
            || spec.policy != FilingVintagePolicy::LatestAsKnownAt(spec.cut.at())
            || spec.mapping_source != self.mapping.raw.source_sha256
            || spec.filed_basis.unit() != Unit::Barrel
            || spec.years.keys().copied().ne(2020..=2025)
            || !(-86_399..=86_399).contains(&spec.reporting_utc_offset_seconds)
        {
            return Err(KeystoneInputError::Invalid("Keystone requires its complete six-year panel, captured mapping and operational filing scope"));
        }
        spec.admission.fingerprint()?;
        let retained = self.retained_sources();
        let mut coordinates = BTreeSet::new();
        if retained.iter().any(|source| source.world != spec.scope.world
            || !coordinates.insert((source.raw.source_sha256, source.committed)))
            || self.captures.iter().any(|capture| capture.revision == 0)
        {
            return Err(KeystoneInputError::Invalid("Keystone retained source worlds, coordinates or issuer revisions are invalid"));
        }
        let sources: BTreeSet<_> = retained.iter().map(|source| source.raw.source_sha256).collect();
        let required = std::iter::once(spec.schema.source())
            .chain(self.captures.iter().flat_map(|capture| [capture.revision_source, capture.publication_source]));
        if required.into_iter().any(|source| source.as_bytes() == &[0; 32] || !sources.contains(&source)) {
            return Err(KeystoneInputError::Invalid("Keystone schema, publication and revision pins require actual retained captures"));
        }
        for (year, row) in &spec.years {
            if !valid_pair(&row.heavy_key, &row.light_key)
                || row.filing.as_ref().is_some_and(|source| source.selected.is_some() || !source.source_pins_are_valid())
                || !valid_coordinate(*year, &row.coordinate)
            {
                return Err(KeystoneInputError::Invalid("Keystone years require exact Haskett export product keys and pinned source-only filing selectors"));
            }
        }
        Ok(())
    }
}

/// The series spelling CER publishes for Haskett exports in
/// `keystone-throughput-and-capacity.csv`, identical in the 2024-05, 2025-12 and 2026-12
/// vintages. Declared keys must equal the published keys exactly, so these are checked
/// as published and never case-folded or aliased.
const PUBLISHED_DIRECTION: &str = "south";
const PUBLISHED_TRADE_TYPE: &str = "export";
const PUBLISHED_HEAVY: &str = "domestic heavy";
const PUBLISHED_LIGHT: &str = "domestic light";

fn valid_pair(heavy: &CerMonthlySeriesKey, light: &CerMonthlySeriesKey) -> bool {
    fn text(value: &str) -> bool {
        !value.trim().is_empty() && value.len() <= 4096 && !value.chars().any(char::is_control)
    }
    fn key(key: &CerMonthlySeriesKey) -> bool {
        [&key.company, &key.pipeline, &key.point].into_iter().all(|value| text(value))
            && [&key.direction, &key.trade_type, &key.commodity, &key.product, &key.service]
                .into_iter().all(|value| value.as_ref().is_none_or(|value| text(value)))
            && key.point == HASKETT && key.direction.as_deref() == Some(PUBLISHED_DIRECTION)
            && key.trade_type.as_deref() == Some(PUBLISHED_TRADE_TYPE)
            && key.product.is_some()
    }
    key(heavy) && key(light) && heavy.company == light.company && heavy.pipeline == light.pipeline
        && heavy.point == light.point && heavy.direction == light.direction && heavy.trade_type == light.trade_type
        && heavy.commodity == light.commodity && heavy.service == light.service
        && heavy.product.as_deref() == Some(PUBLISHED_HEAVY) && light.product.as_deref() == Some(PUBLISHED_LIGHT)
}

fn valid_coordinate(year: i32, coordinate: &InterstateLine) -> bool {
    match (year, coordinate) {
        (2020, InterstateLine::LegacyDbf { table, respondent: 286, row: 110, column }) =>
            table == "f6_annual_cost_serv" && matches!(column.as_str(), "current" | "current-year"),
        (2021..=2025, InterstateLine::Xbrl { taxonomy_namespace }) =>
            !taxonomy_namespace.trim().is_empty() && taxonomy_namespace.len() <= 4096
                && !taxonomy_namespace.chars().any(char::is_control),
        _ => false,
    }
}

/// Per-year denominator and failure survive missing product-months or absent
/// filed operands. `result` is shared BD-080 engine output, never a local ratio.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeystoneAnnualView {
    pub year: i32,
    pub period: TimeInterval,
    pub observed_rows: usize,
    pub missing_months: BTreeSet<(Month, Product)>,
    pub result: Result<AnnualReconciliation, KeystoneError>,
}

#[derive(Clone, Debug)]
pub struct KeystoneSource {
    pub fact: FilingFactView,
    pub provenance: JsonValue,
    pub committed: ContextRef,
}

/// Original governed acquisition coordinates, distinct from the owner's
/// publication/revision interpretation in the filing decision context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeystoneCaptureEvidence {
    pub source_key: String,
    pub endpoint: String,
    pub source_sha256: SourceSha256,
    pub cas_root: Digest,
    pub content_digest: Digest,
    pub committed: ContextRef,
    pub refs: Vec<ContextRef>,
    pub retrieved_at: Instant,
    pub revision: u64,
    pub revision_source: SourceSha256,
    pub publication: AvailabilityTime,
    pub publication_source: SourceSha256,
}

#[derive(Clone, Debug)]
pub struct ResolvedKeystone {
    pub cut: QueryCut,
    pub years: BTreeMap<i32, KeystoneAnnualView>,
    pub series: CerOilSeriesSnapshot,
    pub captures: Vec<KeystoneCaptureEvidence>,
    pub sources: BTreeMap<FilingFactId, KeystoneSource>,
    pub restrictions: SourceRestrictions,
    pub evidence_refs: Vec<ContextRef>,
    pub input_anchor_digest: Digest,
}

#[derive(Debug)]
pub enum KeystoneInputError {
    Invalid(&'static str), Authorization(AuthError), Claim(ClaimError), Record(RecordError),
    Capture(CaptureError), Store(FilingStoreError), Query(FilingQueryError), Parse(CerError), Screen(KeystoneError),
}
impl KeystoneInputError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Authorization(error) => Some(error.refusal_code()),
            Self::Claim(ClaimError::Refused(error)) => Some(error.code.number()),
            Self::Record(error) => error.refusal_code(), Self::Query(error) => error.refusal_code(),
            Self::Parse(error) => error.refusal_code(), Self::Screen(error) => error.refusal_code(),
            Self::Capture(CaptureError::AvailabilityLookahead) => Some(208), _ => None,
        }
    }
}
impl fmt::Display for KeystoneInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) => f.write_str(message), Self::Authorization(error) => error.fmt(f),
            Self::Claim(error) => error.fmt(f), Self::Record(error) => error.fmt(f), Self::Capture(error) => error.fmt(f),
            Self::Store(error) => error.fmt(f), Self::Query(error) => error.fmt(f), Self::Parse(error) => error.fmt(f),
            Self::Screen(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for KeystoneInputError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for KeystoneInputError { fn from(error: $source) -> Self { Self::$variant(error) } }
    };
}
from_error!(AuthError, Authorization);
from_error!(ClaimError, Claim);
from_error!(RecordError, Record);
from_error!(CaptureError, Capture);
from_error!(FilingStoreError, Store);
from_error!(FilingQueryError, Query);
from_error!(CerError, Parse);
from_error!(KeystoneError, Screen);

pub fn validate_keystone_inputs(
    inputs: &[KeystoneInput], readers: &BTreeMap<ScopeId, FilingReader>,
) -> Result<(), &'static str> {
    if inputs.len() > MAX_INPUTS { return Err("Keystone configuration exceeds its bounded input roster"); }
    for (index, input) in inputs.iter().enumerate() {
        input.validate().map_err(|_| "invalid captured Keystone declaration")?;
        if !readers.values().any(|reader| reader.scope == input.spec.scope) {
            return Err("Keystone input requires a configured filing reader scope");
        }
        if inputs[..index].iter().any(|previous| previous.spec.scope == input.spec.scope) {
            return Err("ambiguous Keystone panel for one reader scope");
        }
    }
    Ok(())
}

impl ServiceNode {
    /// Authenticated public entry point for the same source resolver used by
    /// the screen route. A restart or current permission change is rechecked.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_keystone_input(
        &self, credential: &SessionCredential, peer_uid: u32, scope: &FilingDecisionScope,
        input: &KeystoneInput, anchor: &str, registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<ResolvedKeystone>, KeystoneInputError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        if scope.world != session.world || context.viewer.world() != &session.world
            || context.viewer.recipient() != &Recipient::Principal(ScopeId::parse(&session.principal_id)?)
            || context.usage.form != DisclosureForm::TypedValue
        {
            return Err(KeystoneInputError::Invalid("Keystone scope/viewer must match its authenticated world and typed form"));
        }
        if !matches!(context.usage.venue, DisclosureVenue::Internal(_)) { return Err(KeystoneError::InternalOnly.into()); }
        let Some(anchor) = self.anchor_at(anchor) else { return Ok(Projected::NotFound); };
        resolve_keystone(&self.ledger, &self.cas, input, scope, anchor, registry, context)
    }
}
