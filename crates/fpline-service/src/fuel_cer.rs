//! Captured CER gas inputs for the shared cross-schedule comparison owner.
//!
//! The owner declares a schema, series identity, publication/revision evidence,
//! calendar and receipt selectors. Daily observations always come from verified
//! governed CSV captures. Filing operands always come from the retained filing
//! authority. These declarations do not qualify an issuer interpretation, heat
//! uncertainty bound, exception roster, or system-slot promotion.

pub(crate) mod codec;
mod decision;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use fpline_claim::{
    ClaimError, DisclosureForm, Existence, FilingAdmission, FilingFactId, FilingQuery,
    FilingQueryError, FilingReadMode, FilingVintagePolicy, GuardedOutput, Label, Projected,
    RecordError, Restriction, RightsManifest, ScopeId, SourceRestrictions, SourceSha256,
    ViewContext,
    boundary_coverage::{
        BoundaryCoverageRequest, BoundaryHeatBasis, BoundaryHeatBound, BoundaryMeterIndependence,
        BoundarySystemScope, BoundaryWindowKey,
    },
    filing_quarters::{FilingQuarterInputs, FilingQuarterRequest, FilingQuarterSource},
    guard,
};
use fpline_core::{Digest, hash::hash};
use fpline_filing::boundary_coverage::{CerBoundaryError, project_cer_series};
use fpline_harvest::cer::{
    CER_GAS_SERIES_FIELD, CerCapture, CerError, CerGasHistory, CerGasSchema, CerGasSnapshot,
    CerSeriesKey, CerSeriesSnapshot, MAX_CER_BYTES,
};
use fpline_ledger::{Anchor, ContextRef, LedgerStore};
use fpline_object::CasStore;
use fpline_regscreen::cross_schedule_fuel::{
    CerComparisonInputs, CrossScheduleCase, CrossScheduleError, CrossScheduleSnapshot,
    FuelSystemScope,
};
use fpline_time::{AvailabilityTime, Instant, TimeInterval};
use fpline_units::Rational;

use crate::filing_store::{FilingConsumerState, operationally_available};
use crate::fuel_inputs::CrossScheduleSource;
use crate::harvest_store::{
    CaptureError, CapturedBytes, RetainedSourceInput, guard_source_inputs, project_source_inputs,
    retain_source_input,
};

pub const MAX_FUEL_CER_CAPTURES: usize = 16;
const MAX_RECEIPT_SLOTS: usize = 27;

/// An independently sourced heat interpretation for exactly one issuer vintage.
/// The resolver binds its series selection digest only after recovering this
/// exact capture/revision. A later capture cannot inherit an earlier bound.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FuelCerHeatBound {
    pub series_source_sha256: SourceSha256,
    pub series_revision: u64,
    pub source: SourceSha256,
    pub locator: String,
    pub period: TimeInterval,
    pub adverse_fraction: Rational,
}

/// Owner-installed, value-free selectors for a complete three-year panel.
/// Missing receipt selectors remain missing required windows in the shared
/// coverage owner. Every supplied source must have `selected: None`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FuelCerSpec {
    pub schema: CerGasSchema,
    pub series_key: CerSeriesKey,
    pub last_complete_year: i32,
    pub heat_basis: BoundaryHeatBasis,
    pub meter_independence: BoundaryMeterIndependence,
    pub annual_receipts: BTreeMap<i32, FilingQuarterSource>,
    pub quarterly_receipts: BTreeMap<(i32, u8), FilingQuarterRequest>,
    pub adverse_heat: Option<FuelCerHeatBound>,
}

/// Publication and issuer order are explicit interpretations of retained
/// evidence. Neither HTTP retrieval time nor the capture's CELL-SRC sequence
/// substitutes for these fields.
pub struct FuelCerCapture<'a> {
    pub capture: &'a CapturedBytes,
    pub revision: u64,
    pub revision_source: SourceSha256,
    pub publication: AvailabilityTime,
    pub publication_source: SourceSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RetainedCerCapture {
    pub source: RetainedSourceInput,
    pub revision: u64,
    pub revision_source: SourceSha256,
    pub publication: AvailabilityTime,
    pub publication_source: SourceSha256,
}

/// Immutable retained source handles, never caller-supplied daily values.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FuelCerInput {
    pub spec: FuelCerSpec,
    pub(crate) captures: Vec<RetainedCerCapture>,
    pub(crate) supporting: Vec<RetainedSourceInput>,
    decision_catalog: Option<DecisionCatalog>,
}

#[derive(Clone)]
pub(crate) struct DecisionCatalog {
    pub(crate) source: String,
    pub(crate) parsed: fpline_harvest::SourceCatalog,
}
impl DecisionCatalog {
    pub(crate) fn load(source: String) -> Result<Self, fpline_harvest::HarvestError> {
        let parsed = fpline_harvest::SourceCatalog::load(&source)?;
        Ok(Self { source, parsed })
    }
}

impl PartialEq for DecisionCatalog {
    fn eq(&self, other: &Self) -> bool { self.source == other.source }
}
impl Eq for DecisionCatalog {}
impl fmt::Debug for DecisionCatalog {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.parsed, formatter)
    }
}

impl FuelCerInput {
    pub fn from_captured(
        spec: FuelCerSpec,
        captures: &[FuelCerCapture<'_>],
        supporting: &[&CapturedBytes],
    ) -> Result<Self, FuelCerError> {
        if captures.is_empty()
            || captures.len().saturating_add(supporting.len()) > MAX_FUEL_CER_CAPTURES
        {
            return Err(FuelCerError::Invalid(
                "CER captures exceed their bounded source roster",
            ));
        }
        let mut captures = captures
            .iter()
            .map(|input| {
                Ok(RetainedCerCapture {
                    source: retain_source_input(input.capture)?,
                    revision: input.revision,
                    revision_source: input.revision_source,
                    publication: input.publication,
                    publication_source: input.publication_source,
                })
            })
            .collect::<Result<Vec<_>, FuelCerError>>()?;
        captures.sort_by_key(|capture| {
            (
                capture.revision,
                capture.source.raw.source_sha256,
                capture.source.committed,
            )
        });
        let mut supporting = supporting
            .iter()
            .map(|input| retain_source_input(input))
            .collect::<Result<Vec<_>, _>>()?;
        supporting.sort_by_key(|source| (source.raw.source_sha256, source.committed));
        supporting.dedup();
        let input = Self {
            spec,
            captures,
            supporting,
            decision_catalog: None,
        };
        input.validate()?;
        Ok(input)
    }

    /// Supply the actual SourceCard registry for decision-time validation.
    /// The immutable selection still has to match the source authority's
    /// retained registry at the requested anchor and decision time.
    pub fn with_decision_catalog(mut self, registry: String) -> Result<Self, FuelCerError> {
        self.decision_catalog = Some(DecisionCatalog::load(registry).map_err(|_| {
            FuelCerError::Invalid("invalid SourceCard registry for the CER decision")
        })?);
        Ok(self)
    }

    /// Validate only declaration structure and retained source pins. This does
    /// not open source bytes, grant disclosure, or assert issuer authenticity.
    pub(crate) fn validate(&self) -> Result<(), FuelCerError> {
        let spec = &self.spec;
        if self.captures.is_empty()
            || self.captures.len().saturating_add(self.supporting.len()) > MAX_FUEL_CER_CAPTURES
            || !(1902..=9998).contains(&spec.last_complete_year)
            || spec.annual_receipts.len() > 3
            || spec.quarterly_receipts.len() > 12
            || !valid_key(&spec.series_key)
        {
            return Err(FuelCerError::Invalid(
                "CER declaration requires a bounded exact gas series and three-year panel",
            ));
        }
        let years = spec.last_complete_year - 2..=spec.last_complete_year;
        if spec
            .annual_receipts
            .keys()
            .any(|year| !years.contains(year))
            || spec
                .quarterly_receipts
                .iter()
                .any(|((year, quarter), request)| {
                    !years.contains(year)
                        || !(1..=4).contains(quarter)
                        || request.quarter != *quarter
                        || request.contract.year != *year
                })
        {
            return Err(FuelCerError::Invalid(
                "CER receipt selector is outside its required panel",
            ));
        }
        let slots = self.filing_sources();
        if slots.len() > MAX_RECEIPT_SLOTS
            || slots
                .iter()
                .any(|source| source.selected.is_some() || !source.source_pins_are_valid())
        {
            return Err(FuelCerError::Invalid(
                "CER receipts require pinned selectors without projected operands",
            ));
        }
        let retained = self.retained_sources();
        let first_world = &self.captures[0].source.world;
        if retained.iter().any(|source| &source.world != first_world)
            || self.captures.iter().any(|capture| capture.revision == 0)
        {
            return Err(FuelCerError::Invalid(
                "CER capture owner scope or revision is invalid",
            ));
        }
        let mut coordinates = BTreeSet::new();
        if retained
            .iter()
            .any(|source| !coordinates.insert((source.raw.source_sha256, source.committed)))
        {
            return Err(FuelCerError::Invalid(
                "CER retained source coordinate is duplicated",
            ));
        }
        let sources: BTreeSet<_> = retained
            .iter()
            .map(|source| source.raw.source_sha256)
            .collect();
        let mut required = BTreeSet::from([spec.schema.source(), spec.heat_basis.source()]);
        for capture in &self.captures {
            required.extend([capture.revision_source, capture.publication_source]);
        }
        if let Some(bound) = &spec.adverse_heat {
            if bound.series_revision == 0
                || bound.locator.trim().is_empty()
                || bound.locator.len() > 4096
                || bound.locator.chars().any(char::is_control)
                || bound.adverse_fraction.numerator() < 0
                || bound.adverse_fraction.numerator().unsigned_abs()
                    > bound.adverse_fraction.denominator()
                || bound.source == spec.heat_basis.source()
                || !self.captures.iter().any(|capture| {
                    capture.revision == bound.series_revision
                        && capture.source.raw.source_sha256 == bound.series_source_sha256
                })
            {
                return Err(FuelCerError::Invalid(
                    "CER heat bound requires independent evidence for an exact source vintage",
                ));
            }
            required.insert(bound.source);
        }
        if required
            .iter()
            .any(|source| source.as_bytes() == &[0; 32] || !sources.contains(source))
        {
            return Err(FuelCerError::Invalid(
                "CER schema, publication, revision and heat pins require actual retained captures",
            ));
        }
        if matches!(&spec.heat_basis, BoundaryHeatBasis::Fixed { gigajoules_per_thousand_cubic_metres, .. }
            if !gigajoules_per_thousand_cubic_metres.is_positive())
        {
            return Err(FuelCerError::Invalid(
                "CER fixed heat factor must be positive",
            ));
        }
        Ok(())
    }

    pub(crate) fn retained_sources(&self) -> Vec<&RetainedSourceInput> {
        self.captures
            .iter()
            .map(|capture| &capture.source)
            .chain(&self.supporting)
            .collect()
    }

    pub(crate) fn filing_sources(&self) -> Vec<&FilingQuarterSource> {
        self.spec
            .annual_receipts
            .values()
            .chain(
                self.spec
                    .quarterly_receipts
                    .values()
                    .flat_map(|quarter| quarter.inputs.sources()),
            )
            .collect()
    }

    pub(crate) fn restrictions(&self, sender: &Label) -> Result<SourceRestrictions, FuelCerError> {
        let mut restrictions = SourceRestrictions {
            label: sender.join(&Label::new([Restriction::Internal])?)?,
            rights: RightsManifest::new([])?,
        };
        for source in self.retained_sources() {
            restrictions = join(&restrictions, &source.restrictions)?;
        }
        Ok(restrictions)
    }

    /// Relations to the original installed declaration, before the service
    /// rebinds all queries to one actual served cut.
    pub(crate) fn validate_for(
        &self,
        snapshot: &CrossScheduleSnapshot,
        case: &CrossScheduleCase,
    ) -> Result<(), FuelCerError> {
        self.validate()?;
        if self
            .retained_sources()
            .iter()
            .any(|source| source.world != snapshot.decision.world)
            || !(self.spec.last_complete_year - 2..=self.spec.last_complete_year)
                .contains(&case.key.year)
            || self.spec.quarterly_receipts.values().any(|quarter| {
                quarter.contract.scope != snapshot.decision
                    || quarter.contract.cut != snapshot.cut
                    || quarter.contract.policy != snapshot.policy
                    || quarter.contract.mapping_source != snapshot.mapping_source
                    || quarter.contract.family != case.family
                    || quarter.contract.basis != snapshot.energy_basis
                    || quarter.contract.reporting_utc_offset_seconds
                        != snapshot.reporting_utc_offset_seconds
                    || quarter.contract.respondent
                        != fpline_claim::FilingRespondent::Cid(case.key.cid.clone())
            })
        {
            return Err(CrossScheduleError::CerSupportMismatch.into());
        }
        Ok(())
    }
}

/// Actual acquisition provenance retained alongside the parsed series. The
/// issuer publication/revision fields remain labeled owner interpretations;
/// committed/refs are the real CELL-SRC authority coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FuelCerCaptureEvidence {
    pub source_key: String,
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

/// Lossless parser output and source lineage for deterministic wire/archive
/// receipts. This is a retained input, not continuing disclosure permission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FuelCerProvenance {
    pub series: CerSeriesSnapshot,
    pub captures: Vec<FuelCerCaptureEvidence>,
    pub decision_slice: Option<fpline_harvest::cer::CerValidatedSlice>,
}

pub(crate) struct ResolvedFuelCer {
    pub comparison: CerComparisonInputs,
    pub provenance: FuelCerProvenance,
    pub restrictions: SourceRestrictions,
    pub filing_sources: BTreeMap<FilingFactId, CrossScheduleSource>,
    pub evidence_refs: Vec<ContextRef>,
}

#[derive(Debug)]
pub enum FuelCerError {
    Invalid(&'static str),
    Claim(ClaimError),
    Record(RecordError),
    Capture(CaptureError),
    Parse(CerError),
    Boundary(CerBoundaryError),
    Query(FilingQueryError),
    Screen(CrossScheduleError),
}
impl FuelCerError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Claim(ClaimError::Refused(error)) => Some(error.code.number()),
            Self::Record(error) => error.refusal_code(),
            Self::Parse(error) => error.refusal_code(),
            Self::Boundary(error) => error.refusal_code(),
            Self::Query(error) => error.refusal_code(),
            Self::Screen(error) => error.refusal_code(),
            Self::Capture(CaptureError::AvailabilityLookahead) => Some(208),
            _ => None,
        }
    }
}
impl fmt::Display for FuelCerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) => formatter.write_str(message),
            Self::Claim(error) => error.fmt(formatter),
            Self::Record(error) => error.fmt(formatter),
            Self::Capture(error) => error.fmt(formatter),
            Self::Parse(error) => error.fmt(formatter),
            Self::Boundary(error) => error.fmt(formatter),
            Self::Query(error) => error.fmt(formatter),
            Self::Screen(error) => error.fmt(formatter),
        }
    }
}
impl std::error::Error for FuelCerError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for FuelCerError {
            fn from(error: $source) -> Self {
                Self::$variant(error)
            }
        }
    };
}
from_error!(ClaimError, Claim);
from_error!(RecordError, Record);
from_error!(CaptureError, Capture);
from_error!(CerError, Parse);
from_error!(CerBoundaryError, Boundary);
from_error!(FilingQueryError, Query);
from_error!(CrossScheduleError, Screen);

/// Complete this metadata-only preflight for EVERY CER input before opening
/// any base-screen, filing, schema, material-policy or CER source CAS object.
/// The parser's original CSV text requires both forms and the exact series field.
pub(crate) fn guard_cer_input(
    ledger: &LedgerStore,
    input: &FuelCerInput,
    snapshot: &CrossScheduleSnapshot,
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<Projected<()>, FuelCerError> {
    if input.captures.is_empty()
        || input.captures.len().saturating_add(input.supporting.len()) > MAX_FUEL_CER_CAPTURES
    {
        return Ok(Projected::NotFound);
    }
    let Ok(restrictions) = input.restrictions(sender) else {
        return Ok(Projected::NotFound);
    };
    let Ok(mut declared) = join(&restrictions, &snapshot.admission.restrictions) else {
        return Ok(Projected::NotFound);
    };
    for quarter in input.spec.quarterly_receipts.values() {
        let Ok(joined) = join(&declared, &quarter.contract.admission.restrictions) else {
            return Ok(Projected::NotFound);
        };
        declared = joined;
    }
    if context.usage.form != DisclosureForm::TypedValue
        || input
            .retained_sources()
            .iter()
            .any(|source| source.world != snapshot.decision.world)
    {
        return Ok(Projected::NotFound);
    }
    if !matches!(
        guard(
            Some(GuardedOutput {
                world: &snapshot.decision.world,
                label: &declared.label,
                rights: &declared.rights,
                existence: &Existence::ContentOnly,
                digest: hash(b"fpline.fuel-cer-declared-preflight/1"),
            }),
            context,
            || ()
        ),
        Ok(Projected::Visible(()))
    ) {
        return Ok(Projected::NotFound);
    }
    let mut usage = context.usage.clone();
    usage
        .sources
        .retain(|source, _| restrictions.rights.sources().contains(source));
    if restrictions.rights.sources().iter().any(|source| {
        usage.sources.get(source).is_none_or(|used| {
            !used
                .fields
                .iter()
                .any(|field| field.as_str() == CER_GAS_SERIES_FIELD)
        })
    }) {
        return Ok(Projected::NotFound);
    }
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        usage.form = form;
        let scoped_context = ViewContext {
            usage: &usage,
            ..*context
        };
        if !matches!(
            guard(
                Some(GuardedOutput {
                    world: &snapshot.decision.world,
                    label: &declared.label,
                    rights: &restrictions.rights,
                    existence: &Existence::ContentOnly,
                    digest: hash(b"fpline.fuel-cer-source-preflight/1"),
                }),
                &scoped_context,
                || ()
            ),
            Ok(Projected::Visible(()))
        ) || !matches!(
            guard_source_inputs(ledger, &input.retained_sources(), &scoped_context)?,
            Projected::Visible(())
        ) {
            return Ok(Projected::NotFound);
        }
    }
    Ok(Projected::Visible(()))
}

/// Resolve one matched case at the same actual served cut as comparisons A/B.
/// Call only after all source and filing-scope preflights. This function repeats
/// its own CER guard so a direct internal caller cannot bypass source rights.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_cer_input(
    ledger: &LedgerStore,
    cas: &CasStore,
    input: &FuelCerInput,
    snapshot: &CrossScheduleSnapshot,
    case: &CrossScheduleCase,
    state: &FilingConsumerState,
    retained_material_sources: &BTreeSet<SourceSha256>,
    anchor: &Anchor,
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<Projected<ResolvedFuelCer>, FuelCerError> {
    if !matches!(
        guard_cer_input(ledger, input, snapshot, sender, context)?,
        Projected::Visible(())
    ) {
        return Ok(Projected::NotFound);
    }
    input.validate()?;
    validate_scope(input, snapshot, case)?;
    let retained = input.retained_sources();
    let Projected::Visible(verified) = project_source_inputs(ledger, cas, &retained, context)?
    else {
        return Ok(Projected::NotFound);
    };
    let mut restrictions = input.restrictions(sender)?;
    let mut refs = BTreeSet::new();
    let mut ready = BTreeMap::new();
    let mut material_sources = retained_material_sources.clone();
    let at = snapshot.cut.at();
    for source in &verified {
        restrictions = join(&restrictions, &source.restrictions)?;
        material_sources.insert(source.metadata.source_sha256);
        for reference in &source.refs {
            if reference.seq
                > anchor
                    .contexts
                    .get(&reference.context)
                    .map_or(0, |head| head.seq)
                || !operationally_available(ledger, *reference, at, &mut ready)
            {
                return Err(CrossScheduleError::AvailabilityLookahead.into());
            }
            refs.insert(*reference);
        }
    }
    let mut parsed = Vec::new();
    let mut captures = Vec::new();
    for (capture, source) in input.captures.iter().zip(&verified) {
        if source.metadata.size > MAX_CER_BYTES as u64 {
            return Err(FuelCerError::Invalid(
                "CER captured CSV exceeds the parser byte bound",
            ));
        }
        if source.metadata.retrieved_at > at {
            return Err(CrossScheduleError::AvailabilityLookahead.into());
        }
        let (_, bytes) = cas
            .get_verified(capture.source.raw.cas_root)
            .map_err(CaptureError::from)?;
        if hash(&bytes) != capture.source.raw.content_digest {
            return Err(FuelCerError::Invalid(
                "CER raw content differs from its retained capture",
            ));
        }
        // The interpretation is sequenced in the filing decision context.
        // Original acquisition coordinates stay in captures/refs below; a
        // CELL-SRC sequence is never relabeled as a CELL-FIL sequence.
        let admission = FilingAdmission {
            restrictions: restrictions.clone(),
            ..snapshot.admission.clone()
        };
        parsed.push(CerGasSnapshot::parse(
            &bytes,
            input.spec.schema.clone(),
            CerCapture {
                source_key: source.source_key.clone(),
                source_sha256: source.metadata.source_sha256,
                revision: capture.revision,
                revision_source: capture.revision_source,
                publication: capture.publication,
                publication_source: capture.publication_source,
                retrieved_at: source.metadata.retrieved_at,
                scope: snapshot.decision.clone(),
                admission,
            },
        )?);
        captures.push(FuelCerCaptureEvidence {
            source_key: source.source_key.clone(),
            source_sha256: source.metadata.source_sha256,
            cas_root: capture.source.raw.cas_root,
            content_digest: capture.source.raw.content_digest,
            committed: capture.source.committed,
            refs: source.refs.clone(),
            retrieved_at: source.metadata.retrieved_at,
            revision: capture.revision,
            revision_source: capture.revision_source,
            publication: capture.publication,
            publication_source: capture.publication_source,
        });
    }
    let history = CerGasHistory::new(parsed)?;
    let series =
        match history.project_series(&input.spec.series_key, &snapshot.cut, sender, context)? {
            Projected::Visible(Ok(series)) => series,
            Projected::Visible(Err(error)) => return Err(error.into()),
            _ => return Ok(Projected::NotFound),
        };
    let decision_slice = if let Some(registry) = &input.decision_catalog {
        match decision::validate_slice(&registry.parsed, &history, &series, input, ledger,
            snapshot, anchor, sender, context)? {
            Projected::Visible(slice) => Some(slice),
            _ => return Ok(Projected::NotFound),
        }
    } else {
        None
    };
    let boundary_series = match project_cer_series(
        &series,
        input.spec.last_complete_year,
        snapshot.reporting_utc_offset_seconds,
        input.spec.heat_basis.clone(),
        sender,
        context,
    )? {
        Projected::Visible(Ok(series)) => series,
        Projected::Visible(Err(error)) => return Err(error.into()),
        _ => return Ok(Projected::NotFound),
    };
    let mut annual_receipts = input.spec.annual_receipts.clone();
    let mut quarterly_receipts = input.spec.quarterly_receipts.clone();
    let mut filing_sources = BTreeMap::new();
    let retained_cells: BTreeSet<_> = state
        .facts
        .values()
        .map(|record| record.fact.key().cell.clone())
        .collect();
    for quarter in quarterly_receipts.values_mut() {
        quarter.contract.cut = snapshot.cut.clone();
        quarter.contract.policy = snapshot.policy.clone();
    }
    let mut slots: Vec<_> = annual_receipts.values_mut().collect();
    for quarter in quarterly_receipts.values_mut() {
        slots.extend(quarter_sources_mut(quarter));
    }
    for slot in slots {
        let query = FilingQuery {
            cell: slot.binding.cell.clone(),
            parser: slot.binding.extraction.clone(),
            policy: Some(snapshot.policy.clone()),
            cut: snapshot.cut.clone(),
            mode: FilingReadMode::Operational,
            require_fact: None,
        };
        match state.history.project(&query, context)? {
            Projected::Visible(Ok(selected)) => {
                if !slot.matches_selection(&selected) {
                    return Err(CrossScheduleError::SourceMismatch.into());
                }
                material_sources.extend(selected.material_source_sha256s().iter().copied());
                let record = state
                    .facts
                    .get(selected.fact().id())
                    .ok_or(FuelCerError::Invalid(
                        "selected CER receipt is absent from retained filing authority",
                    ))?;
                filing_sources.insert(
                    selected.fact().id().clone(),
                    CrossScheduleSource {
                        fact: record.fact.clone(),
                        provenance: record.provenance.clone(),
                        committed: record.committed,
                    },
                );
                slot.selected = Some(selected);
            }
            Projected::Visible(Err(FilingQueryError::NoFactInDomain)) => {}
            Projected::NotFound if !retained_cells.contains(&slot.binding.cell) => {}
            Projected::Visible(Err(error)) => return Err(error.into()),
            _ => return Ok(Projected::NotFound),
        }
    }
    if annual_receipts
        .values()
        .chain(
            quarterly_receipts
                .values()
                .flat_map(|quarter| quarter.inputs.sources()),
        )
        .any(|slot| !slot.binding.source_sha256s.is_subset(&material_sources))
    {
        return Err(CrossScheduleError::SourceMismatch.into());
    }
    let adverse_heat = match &input.spec.adverse_heat {
        Some(bound) => {
            if series.capture().source_sha256 != bound.series_source_sha256
                || series.capture().revision != bound.series_revision
            {
                return Err(CrossScheduleError::SourceMismatch.into());
            }
            Some(BoundaryHeatBound {
                series_key: boundary_series.key.clone(),
                series_selection_digest: boundary_series.selection_digest,
                heat_basis: input.spec.heat_basis.clone(),
                reporting_utc_offset_seconds: snapshot.reporting_utc_offset_seconds,
                period: bound.period,
                adverse_fraction: bound.adverse_fraction,
                source: bound.source,
                locator: bound.locator.clone(),
                admission: FilingAdmission {
                    restrictions: restrictions.clone(),
                    ..snapshot.admission.clone()
                },
            })
        }
        None => None,
    };
    let filing_system = match &case.system {
        FuelSystemScope::LegacyPageLines => BoundarySystemScope::LegacyPageLines,
        FuelSystemScope::Xbrl {
            system_axis,
            system_member,
            ..
        } => BoundarySystemScope::Xbrl {
            system_axis: system_axis.clone(),
            system_member: system_member.clone(),
        },
    };
    let boundary = BoundaryCoverageRequest {
        system: case.key.system.clone(),
        cid: case.key.cid.clone(),
        commodity: ScopeId::parse("natural_gas")?,
        family: case.family,
        filing_system,
        last_complete_year: input.spec.last_complete_year,
        decision: snapshot.decision.clone(),
        cut: snapshot.cut.clone(),
        policy: snapshot.policy.clone(),
        reporting_utc_offset_seconds: snapshot.reporting_utc_offset_seconds,
        energy_basis: snapshot.energy_basis.clone(),
        mapping_source: snapshot.mapping_source,
        admission: snapshot.admission.clone(),
        series_key: boundary_series.key.clone(),
        series: boundary_series,
        annual_receipts,
        quarterly_receipts,
        adverse_heat,
        meter_independence: input.spec.meter_independence,
    };
    restrictions = join(&restrictions, &state.restrictions)?;
    refs.extend(state.refs.iter().copied());
    Ok(Projected::Visible(ResolvedFuelCer {
        comparison: CerComparisonInputs {
            boundary,
            explanations: BTreeMap::new(),
        },
        provenance: FuelCerProvenance { series, captures, decision_slice },
        restrictions,
        filing_sources,
        evidence_refs: refs.into_iter().collect(),
    }))
}

fn validate_scope(
    input: &FuelCerInput,
    snapshot: &CrossScheduleSnapshot,
    case: &CrossScheduleCase,
) -> Result<(), FuelCerError> {
    if !(input.spec.last_complete_year - 2..=input.spec.last_complete_year).contains(&case.key.year)
        || snapshot.policy != FilingVintagePolicy::LatestAsKnownAt(snapshot.cut.at())
    {
        return Err(CrossScheduleError::CerSupportMismatch.into());
    }
    let start = BoundaryWindowKey::Annual(input.spec.last_complete_year - 2)
        .period(snapshot.reporting_utc_offset_seconds)
        .map_err(CrossScheduleError::from)?
        .start();
    let end = BoundaryWindowKey::Annual(input.spec.last_complete_year)
        .period(snapshot.reporting_utc_offset_seconds)
        .map_err(CrossScheduleError::from)?
        .end();
    if end > snapshot.cut.at() {
        return Err(CrossScheduleError::AvailabilityLookahead.into());
    }
    // The served cut fixes the required calendar panel. An owner cannot make
    // an otherwise complete but stale three-year panel stand in for the latest
    // complete reporting years, including at a fixed-offset year boundary.
    let reporting_date = snapshot
        .cut
        .at()
        .checked_add_seconds(i64::from(snapshot.reporting_utc_offset_seconds))
        .and_then(Instant::to_utc)
        .map_err(|_| CrossScheduleError::Arithmetic)?
        .date();
    if input.spec.last_complete_year != reporting_date.year() - 1 {
        return Err(CrossScheduleError::CerSupportMismatch.into());
    }
    for quarter in input.spec.quarterly_receipts.values() {
        if quarter.contract.scope != snapshot.decision
            || quarter.contract.mapping_source != snapshot.mapping_source
            || quarter.contract.family != case.family
            || quarter.contract.reporting_utc_offset_seconds
                != snapshot.reporting_utc_offset_seconds
            || quarter.contract.basis != snapshot.energy_basis
            || quarter.contract.respondent
                != fpline_claim::FilingRespondent::Cid(case.key.cid.clone())
            || quarter.contract.cut.at() > snapshot.cut.at()
            || quarter.contract.cut.sequence() > snapshot.cut.sequence()
            || quarter.contract.policy
                != FilingVintagePolicy::LatestAsKnownAt(quarter.contract.cut.at())
        {
            return Err(CrossScheduleError::CerSupportMismatch.into());
        }
    }
    if input
        .spec
        .adverse_heat
        .as_ref()
        .is_some_and(|bound| bound.period.start() > start || bound.period.end() < end)
    {
        return Err(CrossScheduleError::CerSupportMismatch.into());
    }
    Ok(())
}

fn quarter_sources_mut(quarter: &mut FilingQuarterRequest) -> Vec<&mut FilingQuarterSource> {
    match &mut quarter.inputs {
        FilingQuarterInputs::Direct(source) => vec![source],
        FilingQuarterInputs::YtdDifference { current, previous } => vec![current, previous],
        FilingQuarterInputs::AnnualMinusYtd { annual, through_q3 } => vec![annual, through_q3],
    }
}
fn valid_key(key: &CerSeriesKey) -> bool {
    let text = |text: &str| !text.trim().is_empty() && text.len() <= 4096 && !text.contains('\0');
    [
        &key.company,
        &key.pipeline,
        &key.point,
        &key.direction,
        &key.trade_type,
    ]
    .into_iter()
    .all(|value| text(value))
        && key.commodity.as_deref().is_none_or(text)
        && key.product.as_deref().is_none_or(text)
}
fn join(
    left: &SourceRestrictions,
    right: &SourceRestrictions,
) -> Result<SourceRestrictions, FuelCerError> {
    Ok(SourceRestrictions {
        label: left.label.join(&right.label)?,
        rights: left.rights.join(&right.rights)?,
    })
}
