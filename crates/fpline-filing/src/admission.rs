//! Source-bound Survey-to-Plumb admission (BD-055).
//!
//! This module consumes an already admitted FilingAct and source-owner metadata.
//! It does not authenticate an issuer, verify external acquisition grants or
//! qualify a mapping against independent goldens. It copies no caller-supplied
//! number: values, keys, units and raw tokens come from an immutable extraction.
#[path = "source_trace.rs"]
pub mod source_trace;

use crate::{
    dbf::{DbfExtractionBatch, DbfExtractionError, DBF_SCHEDULE_PARSER_ID, DBF_SCHEDULE_PARSER_VERSION},
    extract::{ExtractionBatch, ExtractionUseError, MappedValue, FILING_PARSER_ID, FILING_PARSER_VERSION},
    lexical::{DateSupport, Decimal, LexicalError},
    mapping::{MemberRole, ScheduleAddress, ValueTransform},
};
use fpline_claim::{
    Existence, FilingAccuracy, FilingCell, FilingDateSupport, FilingDimensionValue, FilingExtraction, FilingFact,
    FilingFactSpec, FilingKey, FilingLocator, FilingPeriod, FilingQName,
    FilingRespondent, FilingValue, FilingVintage, Label, LegalFact, RecordError,
    RightsManifest, ScopeId, SourceRestrictions, SourceSha256,
};
use fpline_money::Ccy;
use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
use fpline_units::{
    BasisId, DensityKind, DurationKind, EnergyKind, ExactQty, FractionDeltaKind, FractionKind,
    GasVolume, Kind, LengthKind, LiquidVolume, MassKind, PowerKind, PressureKind, Registry,
    TempAbsKind, TempDeltaKind, Unit, VolumeDistance, WorldId,
};
use fpline_xbrl::xbrl::{ContextMember, PeriodDate, PeriodDateKind, SourceLocator, XbrlPeriod, XbrlValue};
use std::{collections::BTreeMap, fmt, ops::Range};

/// Nonnumeric observation reasons. These remain distinct from `xsi-nil` and
/// from an absent cell; interpreting either as zero needs a separate cited rule.
pub const XBRL_BLANK_REASON: &str = "xbrl-blank";
pub const DBF_BLANK_REASON: &str = "dbf-blank";

#[derive(Debug)]
pub enum AdmissionError {
    Extraction(ExtractionUseError),
    Dbf(DbfExtractionError),
    Record(RecordError),
    Lexical(LexicalError),
    UndeclaredUnit,
    IdentityMismatch,
    UnsupportedValue,
    UnsupportedAccuracy,
    UnsupportedPeriod,
    MissingTimezone,
    InvalidTimezone,
    MappingMismatch,
    TotalAsMember,
    MissingCell,
}
impl AdmissionError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Extraction(e) => Some(e.refusal_code), Self::Dbf(e) => e.refusal_code(),
            Self::Record(e) => e.refusal_code(), Self::UndeclaredUnit => Some(184),
            Self::MappingMismatch => Some(242), Self::TotalAsMember => Some(105),
            Self::UnsupportedValue | Self::UnsupportedAccuracy | Self::MissingCell => Some(270), _ => None,
        }
    }
}
impl fmt::Display for AdmissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "filing admission: {self:?}") }
}
impl std::error::Error for AdmissionError {}
impl From<RecordError> for AdmissionError { fn from(value: RecordError) -> Self { Self::Record(value) } }
impl From<ExtractionUseError> for AdmissionError { fn from(value: ExtractionUseError) -> Self { Self::Extraction(value) } }
impl From<DbfExtractionError> for AdmissionError { fn from(value: DbfExtractionError) -> Self { Self::Dbf(value) } }
impl From<LexicalError> for AdmissionError { fn from(value: LexicalError) -> Self { Self::Lexical(value) } }

/// Metadata resolved by the acquisition/issuer owner. The FilingFact constructor
/// checks world, instrument, publication and raw-source agreement with the act.
#[derive(Clone)]
pub struct FilingAdmissionContext {
    pub world: WorldId,
    pub filing_id: ScopeId,
    pub vintage: FilingVintage,
    pub publication_time: AvailabilityTime,
    pub confidentiality: Label,
    pub rights: RightsManifest,
    pub existence: Existence,
}

/// Explicit source-owner interpretation of a zone-less reporting date/time.
/// An offset is not inferred from geography, the machine clock or a filing year.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PeriodConvention {
    RequireTimezone,
    FixedOffset { minutes_east_of_utc: i16, authority: SourceSha256 },
}

/// The legacy respondent-to-CID relation is an upstream admitted, period-scoped
/// crosswalk. A DBF number is never assumed to be the numeric suffix of a CID.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegacyRespondentBinding {
    pub table: String,
    pub report_year: i32,
    pub legacy_respondent: u32,
    pub respondent: FilingRespondent,
    pub authority: SourceSha256,
}

/// Reviewed entity-scheme interpretation or crosswalk. CID-looking text in an
/// unrelated identifier scheme does not by itself establish a FERC respondent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XbrlRespondentBinding {
    pub scheme: String,
    pub identifier: String,
    pub respondent: FilingRespondent,
    pub authority: SourceSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExtractionCoordinate {
    Xbrl {
        locator: SourceLocator,
        context: String,
        unit_ref: Option<String>,
        decimals: Option<String>,
        precision: Option<String>,
    },
    Dbf {
        table: String,
        record_index: usize,
        record_byte_range: Range<usize>,
        field_index: usize,
        field_name: String,
        byte_range: Range<usize>,
        declared_decimal_count: u8,
        memo_sha256: Option<[u8; 32]>,
    },
}

/// Companion provenance for trusted storage. The record itself remains opaque
/// and its external projections continue through Plumb's disclosure guard.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtractionProvenance {
    pub source_sha256: SourceSha256,
    pub mapping_sha256: [u8; 32],
    pub parser: FilingExtraction,
    pub rule_id: String,
    pub address: ScheduleAddress,
    pub coordinate: ExtractionCoordinate,
    pub member_role: MemberRole,
    pub attributes: BTreeMap<String, String>,
    pub mapping_authority: String,
    pub mapping_effective_on: Option<CivilDate>,
    pub period_convention: PeriodConvention,
    pub respondent_authority: Option<SourceSha256>,
}

#[derive(Clone)]
pub struct AdmittedExtraction { fact: FilingFact, provenance: ExtractionProvenance }
impl fmt::Debug for AdmittedExtraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.debug_struct("AdmittedExtraction").finish_non_exhaustive() }
}
impl AdmittedExtraction {
    pub fn fact(&self) -> &FilingFact { &self.fact }
    /// Storage-owner API, not a public disclosure or serialization route.
    pub fn provenance_for_storage(&self) -> &ExtractionProvenance { &self.provenance }
    pub fn require_member(&self) -> Result<(), AdmissionError> {
        if self.provenance.member_role == MemberRole::Member { Ok(()) } else { Err(AdmissionError::TotalAsMember) }
    }
}

/// Select a row only inside its source batch. An arbitrary cloned/edited fact or
/// a value from a second batch cannot be passed across this boundary.
#[allow(clippy::too_many_arguments)]
pub fn admit_xbrl(
    batch: &ExtractionBatch<'_>, rule_id: &str, occurrence: usize,
    respondent: &XbrlRespondentBinding, context: &FilingAdmissionContext, convention: PeriodConvention,
    registry: &Registry, act: &LegalFact, source: &SourceRestrictions, sender_taint: &Label,
) -> Result<AdmittedExtraction, AdmissionError> {
    build_xbrl(None, false, batch, rule_id, occurrence, respondent, context, convention, registry, act, source, sender_taint)
}

/// Retain an actual source observation, including a present blank, as an
/// immutable FilingFact. A blank is `Nil` with `XBRL_BLANK_REASON`, retaining its
/// exact lexical token and locator. It grants no numeric use or completeness;
/// `admit_xbrl` and the extraction's `require_usable` still refuse blanks.
#[allow(clippy::too_many_arguments)]
pub fn admit_xbrl_observation(
    batch: &ExtractionBatch<'_>, rule_id: &str, occurrence: usize,
    respondent: &XbrlRespondentBinding, context: &FilingAdmissionContext, convention: PeriodConvention,
    registry: &Registry, act: &LegalFact, source: &SourceRestrictions, sender_taint: &Label,
) -> Result<AdmittedExtraction, AdmissionError> {
    build_xbrl(None, true, batch, rule_id, occurrence, respondent, context, convention, registry, act, source, sender_taint)
}

/// Append a corrected interpretation of the same source cell and issuer vintage.
/// The new batch passes the same source, duplicate, unit and identity checks as
/// initial admission. Core re-extraction requires a changed extraction identity
/// and preserves the predecessor's restrictions and immutable ancestry.
#[allow(clippy::too_many_arguments)]
pub fn reextract_xbrl(
    previous: &FilingFact, batch: &ExtractionBatch<'_>, rule_id: &str, occurrence: usize,
    respondent: &XbrlRespondentBinding, context: &FilingAdmissionContext, convention: PeriodConvention,
    registry: &Registry, act: &LegalFact, source: &SourceRestrictions, sender_taint: &Label,
) -> Result<AdmittedExtraction, AdmissionError> {
    build_xbrl(Some(previous), false, batch, rule_id, occurrence, respondent, context, convention, registry, act, source, sender_taint)
}

/// Reinterpret an observed cell while preserving blank state and the core's
/// immutable source, issuer-vintage and inherited-restriction checks.
#[allow(clippy::too_many_arguments)]
pub fn reextract_xbrl_observation(
    previous: &FilingFact, batch: &ExtractionBatch<'_>, rule_id: &str, occurrence: usize,
    respondent: &XbrlRespondentBinding, context: &FilingAdmissionContext, convention: PeriodConvention,
    registry: &Registry, act: &LegalFact, source: &SourceRestrictions, sender_taint: &Label,
) -> Result<AdmittedExtraction, AdmissionError> {
    build_xbrl(Some(previous), true, batch, rule_id, occurrence, respondent, context, convention, registry, act, source, sender_taint)
}

#[allow(clippy::too_many_arguments)]
fn build_xbrl(
    previous: Option<&FilingFact>, retain_blank: bool, batch: &ExtractionBatch<'_>, rule_id: &str, occurrence: usize,
    respondent: &XbrlRespondentBinding, context: &FilingAdmissionContext, convention: PeriodConvention,
    registry: &Registry, act: &LegalFact, source: &SourceRestrictions, sender_taint: &Label,
) -> Result<AdmittedExtraction, AdmissionError> {
    let rule = batch.mapping().rule(rule_id).ok_or(AdmissionError::MissingCell)?;
    let cell = batch.cell(rule_id).ok_or(AdmissionError::MissingCell)?;
    let mapped = cell.require_present()?.get(occurrence).ok_or(AdmissionError::MissingCell)?;
    let value = if retain_blank { mapped.require_observed()? } else { mapped.require_usable()? };
    let decoded = &batch.document().facts[mapped.fact_index()];
    let source_context = &batch.document().contexts[mapped.context_index()];
    if source_context.entity.scheme != respondent.scheme || source_context.entity.identifier != respondent.identifier {
        return Err(AdmissionError::IdentityMismatch);
    }
    let period = filing_period(&source_context.period, convention)?;
    let unit = rule.unit();
    let filing_value = match value {
        MappedValue::Nil => FilingValue::nil(scope("xsi-nil")?),
        MappedValue::Blank => FilingValue::nil(scope(XBRL_BLANK_REASON)?),
        MappedValue::Decimal(decimal) => {
            let unit = unit.ok_or(AdmissionError::UndeclaredUnit)?;
            let accuracy = FilingAccuracy::from_xbrl(decoded.decimals.as_deref(), decoded.precision.as_deref())
                .map_err(|_| AdmissionError::UnsupportedAccuracy)?;
            exact_value(*decimal, &unit.unit, unit.basis.as_deref(), unit.currency.as_deref(), decimal.source_scale, registry)?
                .with_xbrl_accuracy(accuracy)?
        }
        MappedValue::DurationHours(decimal) => {
            let unit = unit.ok_or(AdmissionError::UndeclaredUnit)?;
            // ISO duration has no numeric XBRL accuracy attribute. Preserve its
            // original token; these scales describe exact transformed hours,
            // not an invented accuracy claim about the reported duration.
            if unit.unit != "h" { return Err(AdmissionError::UndeclaredUnit); }
            exact_value(*decimal, &unit.unit, unit.basis.as_deref(), unit.currency.as_deref(), decimal.scale, registry)?
        }
        MappedValue::DateSupport(support) => FilingValue::date_support(match support {
            DateSupport::Single(date) => FilingDateSupport::Single(*date),
            DateSupport::List(dates) => FilingDateSupport::List(dates.clone()),
            DateSupport::InclusiveRange { start, end } => FilingDateSupport::InclusiveRange { start: *start, end: *end },
        })?,
        MappedValue::Text(text) => FilingValue::text(text)?,
    };
    let mut dimensions = BTreeMap::new();
    for container in [&source_context.segment, &source_context.scenario].into_iter().flatten() {
        for member in &container.members {
            let (axis, value) = match member {
                ContextMember::Explicit { dimension, member, .. } => (qname(dimension), FilingDimensionValue::Explicit(qname(member))),
                ContextMember::Typed { dimension, fragment, .. } => (qname(dimension), FilingDimensionValue::Typed(fragment.raw_xml.to_owned())),
                ContextMember::Other(_) => return Err(AdmissionError::MappingMismatch),
            };
            if dimensions.insert(axis, value).is_some() { return Err(AdmissionError::MappingMismatch); }
        }
    }
    let source_sha256 = source_digest(batch.source_sha256())?;
    let textual = rule.transform() == Some(ValueTransform::Text);
    // Newly retained numeric blanks have their own observation profile. The
    // textual profile still adds the language aspect; existing successful
    // numeric/date/text extraction identities stay stable for pinned replays.
    let parser_version = if matches!(decoded.value, XbrlValue::BlankNumeric) { "4" }
        else if textual { "3" } else { FILING_PARSER_VERSION };
    let parser = parser_binding(FILING_PARSER_ID, parser_version, batch.mapping().sha256(), convention, Some(respondent.authority), Some(batch.request().effective_on))?;
    let element = qname(&decoded.concept);
    let context_id = source_context.id.clone();
    let locator = match decoded.language.as_deref().filter(|lang| textual && !lang.is_empty()) {
        Some(language) => FilingLocator::XbrlText {
            element, context: context_id, dimensions, language: language.to_ascii_lowercase(),
        },
        None => FilingLocator::Xbrl { element, context: context_id, dimensions },
    };
    let spec = fact_spec(context, FilingCell {
        respondent: respondent.respondent.clone(), form: rule.address().form.clone(), period, locator,
    }, filing_value, decoded.raw_lexical_token.to_owned(), source_sha256, parser.clone());
    let fact = admit_fact(previous, spec, act, source, sender_taint)?;
    Ok(AdmittedExtraction { fact, provenance: ExtractionProvenance {
        source_sha256, mapping_sha256: batch.mapping().sha256(), parser, rule_id: rule_id.into(),
        address: rule.address().clone(),
        coordinate: ExtractionCoordinate::Xbrl { locator: decoded.locator.clone(), context: source_context.id.clone(),
            unit_ref: decoded.unit_ref.clone(), decimals: decoded.decimals.clone(), precision: decoded.precision.clone() },
        member_role: rule.role(), attributes: rule.attributes().clone(), mapping_authority: rule.authority().into(),
        mapping_effective_on: Some(batch.request().effective_on),
        period_convention: convention, respondent_authority: Some(respondent.authority),
    } })
}

#[allow(clippy::too_many_arguments)]
pub fn admit_dbf(
    batch: &DbfExtractionBatch<'_>, rule_id: &str, respondent: &LegacyRespondentBinding,
    context: &FilingAdmissionContext, convention: PeriodConvention,
    registry: &Registry, act: &LegalFact, source: &SourceRestrictions, sender_taint: &Label,
) -> Result<AdmittedExtraction, AdmissionError> {
    build_dbf(None, false, batch, rule_id, respondent, context, convention, registry, act, source, sender_taint)
}

/// Preserve an active, uniquely mapped DBF blank field as a nonnumeric
/// `DBF_BLANK_REASON` observation with its original padded bytes and coordinates.
/// Missing, unasked, deleted and conflicting cells still refuse admission.
#[allow(clippy::too_many_arguments)]
pub fn admit_dbf_observation(
    batch: &DbfExtractionBatch<'_>, rule_id: &str, respondent: &LegacyRespondentBinding,
    context: &FilingAdmissionContext, convention: PeriodConvention,
    registry: &Registry, act: &LegalFact, source: &SourceRestrictions, sender_taint: &Label,
) -> Result<AdmittedExtraction, AdmissionError> {
    build_dbf(None, true, batch, rule_id, respondent, context, convention, registry, act, source, sender_taint)
}

/// Append a parser or mapping correction for an existing DBF FilingFact. The
/// source bytes, raw field token, key, filing act and publication remain fixed;
/// the newly pinned interpretation retains its own physical source provenance.
#[allow(clippy::too_many_arguments)]
pub fn reextract_dbf(
    previous: &FilingFact, batch: &DbfExtractionBatch<'_>, rule_id: &str, respondent: &LegacyRespondentBinding,
    context: &FilingAdmissionContext, convention: PeriodConvention,
    registry: &Registry, act: &LegalFact, source: &SourceRestrictions, sender_taint: &Label,
) -> Result<AdmittedExtraction, AdmissionError> {
    build_dbf(Some(previous), false, batch, rule_id, respondent, context, convention, registry, act, source, sender_taint)
}

/// Re-extract a retained DBF observation under a changed pinned interpretation.
/// Blank fields keep their source bytes, lineage and nonnumeric reason.
#[allow(clippy::too_many_arguments)]
pub fn reextract_dbf_observation(
    previous: &FilingFact, batch: &DbfExtractionBatch<'_>, rule_id: &str, respondent: &LegacyRespondentBinding,
    context: &FilingAdmissionContext, convention: PeriodConvention,
    registry: &Registry, act: &LegalFact, source: &SourceRestrictions, sender_taint: &Label,
) -> Result<AdmittedExtraction, AdmissionError> {
    build_dbf(Some(previous), true, batch, rule_id, respondent, context, convention, registry, act, source, sender_taint)
}

#[allow(clippy::too_many_arguments)]
fn build_dbf(
    previous: Option<&FilingFact>, retain_blank: bool, batch: &DbfExtractionBatch<'_>, rule_id: &str, respondent: &LegacyRespondentBinding,
    context: &FilingAdmissionContext, convention: PeriodConvention,
    registry: &Registry, act: &LegalFact, source: &SourceRestrictions, sender_taint: &Label,
) -> Result<AdmittedExtraction, AdmissionError> {
    let request = batch.request();
    if respondent.table != request.table || respondent.report_year != request.report_year
        || respondent.legacy_respondent != request.respondent { return Err(AdmissionError::IdentityMismatch); }
    let rule = batch.mapping().rule(rule_id).ok_or(AdmissionError::MissingCell)?;
    let cell = batch.cell(rule_id).ok_or(AdmissionError::MissingCell)?;
    let observed = if retain_blank { cell.require_observed()? } else { cell.require_usable()? };
    let value = match observed.value() {
        Some(decimal) => exact_value(*decimal, &rule.unit.unit, rule.unit.basis.as_deref(), rule.unit.currency.as_deref(), observed.declared_decimal_count(), registry)?,
        None => FilingValue::nil(scope(DBF_BLANK_REASON)?),
    };
    let year = cell.reporting_year();
    let period = filing_period(&XbrlPeriod::Duration {
        start: PeriodDate { kind: PeriodDateKind::Date, lexical: format!("{year:04}-01-01") },
        end: PeriodDate { kind: PeriodDateKind::Date, lexical: format!("{year:04}-12-31") },
    }, convention)?;
    let source_sha256 = source_digest(request.source_sha256)?;
    let parser = parser_binding(DBF_SCHEDULE_PARSER_ID, DBF_SCHEDULE_PARSER_VERSION, batch.mapping().sha256(), convention, Some(respondent.authority), None)?;
    let raw_token = std::str::from_utf8(observed.raw_token()).map_err(|_| AdmissionError::UnsupportedValue)?.to_owned();
    let spec = fact_spec(context, FilingCell {
        respondent: respondent.respondent.clone(), form: rule.address.form.clone(), period,
        locator: FilingLocator::PageLine { page: rule.address.page.clone(), line: rule.address.line.clone(), column: Some(rule.address.column.clone()) },
    }, value, raw_token, source_sha256, parser.clone());
    let fact = admit_fact(previous, spec, act, source, sender_taint)?;
    Ok(AdmittedExtraction { fact, provenance: ExtractionProvenance {
        source_sha256, mapping_sha256: batch.mapping().sha256(), parser, rule_id: rule_id.into(), address: rule.address.clone(),
        coordinate: ExtractionCoordinate::Dbf { table: request.table.clone(), record_index: observed.record_index(),
            record_byte_range: observed.record_byte_range().clone(), field_index: observed.field_index(),
            field_name: rule.value_field.clone(), byte_range: observed.byte_range().clone(),
            declared_decimal_count: observed.declared_decimal_count(), memo_sha256: request.memo_sha256 },
        member_role: MemberRole::Reported, attributes: BTreeMap::new(),
        mapping_authority: format!("sha256:{}", hex(batch.mapping().sha256())),
        mapping_effective_on: None,
        period_convention: convention, respondent_authority: Some(respondent.authority),
    } })
}

fn admit_fact(
    previous: Option<&FilingFact>, spec: FilingFactSpec, act: &LegalFact,
    source: &SourceRestrictions, sender_taint: &Label,
) -> Result<FilingFact, AdmissionError> {
    // Keep inheritance inside the core constructor: a guarded projection is
    // neither the complete previous record nor a source of its restrictions.
    match previous {
        Some(previous) => FilingFact::reextract(previous, spec, act, source, sender_taint),
        None => FilingFact::from_admitted_act(spec, act, source, sender_taint),
    }.map_err(Into::into)
}

fn exact_value(
    decimal: Decimal, unit: &str, basis: Option<&str>, currency: Option<&str>,
    reporting_scale: u8, registry: &Registry,
) -> Result<FilingValue, AdmissionError> {
    match (basis, currency) {
        (None, Some(currency)) => {
            let currency: Ccy = currency.parse().map_err(|_| AdmissionError::UndeclaredUnit)?;
            if unit != currency.code() { return Err(AdmissionError::UndeclaredUnit); }
            Ok(FilingValue::money(decimal.to_money(currency, reporting_scale)?))
        }
        (Some(basis), None) => {
            let declared = Unit::parse(unit).map_err(|_| AdmissionError::UndeclaredUnit)?;
            let basis = BasisId::parse(basis).map_err(|_| AdmissionError::UndeclaredUnit)?;
            macro_rules! qty { ($kind:ty) => { quantity::<$kind>(decimal, declared, basis, reporting_scale, registry) }; }
            match declared {
                Unit::Dth | Unit::Mmbtu | Unit::Gigajoule => qty!(EnergyKind),
                Unit::Mcf | Unit::ThousandCubicMetres => qty!(GasVolume),
                Unit::Barrel | Unit::CubicMetre => qty!(LiquidVolume),
                Unit::BarrelMile => qty!(VolumeDistance),
                Unit::Fraction => qty!(FractionKind), Unit::FractionDelta => qty!(FractionDeltaKind),
                Unit::Pascal => qty!(PressureKind), Unit::Kelvin => qty!(TempAbsKind), Unit::KelvinDelta => qty!(TempDeltaKind),
                Unit::Hour | Unit::Second => qty!(DurationKind),
                Unit::MechanicalHorsepower | Unit::Watt => qty!(PowerKind),
                Unit::Mile | Unit::Metre => qty!(LengthKind),
                Unit::Kilogram => qty!(MassKind),
                Unit::KgPerCubicMetre => qty!(DensityKind),
            }
        }
        _ => Err(AdmissionError::UndeclaredUnit),
    }
}
fn quantity<K: Kind>(decimal: Decimal, unit: Unit, basis: BasisId, reporting_scale: u8, registry: &Registry) -> Result<FilingValue, AdmissionError> {
    let row = registry.basis::<K>(&basis).map_err(|_| AdmissionError::UndeclaredUnit)?;
    // A Dth/MMBtu equivalence may be explicit upstream; this bridge retains
    // exactly the registered output unit and never changes it implicitly.
    if row.unit() != unit { return Err(AdmissionError::UndeclaredUnit); }
    let quantity = ExactQty::<K>::new(decimal.mantissa, decimal.scale, decimal.source_scale, reporting_scale, basis, registry)
        .map_err(|_| AdmissionError::UnsupportedValue)?;
    FilingValue::quantity(&quantity).map_err(Into::into)
}
fn fact_spec(context: &FilingAdmissionContext, cell: FilingCell, value: FilingValue, raw_token: String, source_sha256: SourceSha256, extraction: FilingExtraction) -> FilingFactSpec {
    FilingFactSpec { key: FilingKey { cell, vintage: context.vintage }, world: context.world.clone(),
        filing_id: context.filing_id.clone(), value, publication_time: context.publication_time,
        raw_token, source_sha256, extraction, confidentiality: context.confidentiality.clone(),
        rights: context.rights.clone(), existence: context.existence.clone() }
}
fn parser_binding(id: &str, version: &str, map: [u8; 32], convention: PeriodConvention, identity: Option<SourceSha256>, effective_on: Option<CivilDate>) -> Result<FilingExtraction, AdmissionError> {
    let zone = match convention {
        PeriodConvention::RequireTimezone => "explicit-zone".into(),
        PeriodConvention::FixedOffset { minutes_east_of_utc, authority } => {
            validate_offset(minutes_east_of_utc)?;
            format!("offset-{}-{}.{}", if minutes_east_of_utc < 0 { "w" } else { "e" }, minutes_east_of_utc.unsigned_abs(), authority.to_hex())
        }
    };
    let mut value = format!("{version}.map.{}.{}", hex(map), zone);
    if let Some(identity) = identity { value.push_str(".identity."); value.push_str(&identity.to_hex()); }
    if let Some(date) = effective_on { value.push_str(".on."); value.push_str(&date.to_string()); }
    Ok(FilingExtraction { parser: scope(id)?, parser_version: scope(&value)? })
}
fn qname(name: &fpline_xbrl::xml::ExpandedName) -> FilingQName { FilingQName { namespace: name.namespace.clone(), local_name: name.local.clone() } }
fn scope(value: &str) -> Result<ScopeId, AdmissionError> { ScopeId::parse(value).map_err(RecordError::from).map_err(Into::into) }
fn source_digest(bytes: [u8; 32]) -> Result<SourceSha256, AdmissionError> { SourceSha256::parse_hex(&hex(bytes)).map_err(Into::into) }
fn hex(bytes: [u8; 32]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }

/// XBRL 2.1 §4.7.2: date-only start is midnight at the start of the day;
/// date-only end/instant is midnight at the start of the following day.
/// Fractional seconds that cannot fit the core's integer-second Instant refuse.
pub fn filing_period(period: &XbrlPeriod, convention: PeriodConvention) -> Result<FilingPeriod, AdmissionError> {
    match period {
        XbrlPeriod::Instant(at) => Ok(FilingPeriod::Instant(period_instant(at, true, convention)?)),
        XbrlPeriod::Duration { start, end } => TimeInterval::new(period_instant(start, false, convention)?, period_instant(end, true, convention)?)
            .map(FilingPeriod::Duration).map_err(|_| AdmissionError::UnsupportedPeriod),
        XbrlPeriod::Forever => Err(AdmissionError::UnsupportedPeriod),
    }
}
/// Civil year of an XBRL instant or a supported calendar reporting duration.
/// Endpoints use their own source timezone before calendar classification.
pub fn xbrl_reporting_year(
    source: &XbrlPeriod, issued: FilingPeriod, convention: PeriodConvention,
) -> Result<i32, AdmissionError> {
    if filing_period(source, convention)? != issued { return Err(AdmissionError::MappingMismatch); }
    match source {
        XbrlPeriod::Instant(value) => {
            let (_, local) = period_endpoints(value, true, convention)?;
            // The date-only instant denotes the end of its printed day. A
            // dateTime denotes the exact local point, including 24:00:00.
            let at = if value.kind == PeriodDateKind::Date {
                local.checked_add_seconds(-1).map_err(|_| AdmissionError::UnsupportedPeriod)?
            } else { local };
            at.to_utc().map(|date| date.date().year()).map_err(|_| AdmissionError::UnsupportedPeriod)
        }
        XbrlPeriod::Duration { start, end } => {
            let (_, local_start) = period_endpoints(start, false, convention)?;
            let (_, local_end) = period_endpoints(end, true, convention)?;
            calendar_duration_year(local_start, local_end)
        }
        XbrlPeriod::Forever => Err(AdmissionError::UnsupportedPeriod),
    }
}

/// Legacy DBF schedule periods were constructed from the admitted reporting
/// year under this fixed offset. Apply the same bounded calendar semantics.
pub fn dbf_reporting_year(period: FilingPeriod, convention: PeriodConvention) -> Result<i32, AdmissionError> {
    let FilingPeriod::Duration(interval) = period else { return Err(AdmissionError::UnsupportedPeriod); };
    let PeriodConvention::FixedOffset { minutes_east_of_utc, .. } = convention
        else { return Err(AdmissionError::MissingTimezone); };
    validate_offset(minutes_east_of_utc)?;
    let offset = i64::from(minutes_east_of_utc) * 60;
    let start = interval.start().checked_add_seconds(offset).map_err(|_| AdmissionError::UnsupportedPeriod)?;
    let end = interval.end().checked_add_seconds(offset).map_err(|_| AdmissionError::UnsupportedPeriod)?;
    calendar_duration_year(start, end)
}

// Inputs encode source-local wall coordinates. Both are half-open boundaries.
fn calendar_duration_year(start: Instant, end: Instant) -> Result<i32, AdmissionError> {
    let unsupported = AdmissionError::UnsupportedPeriod;
    if start.unix_seconds().rem_euclid(86_400) != 0 || end.unix_seconds().rem_euclid(86_400) != 0 {
        return Err(unsupported);
    }
    let first = start.to_utc().map_err(|_| AdmissionError::UnsupportedPeriod)?.date();
    let after = end.to_utc().map_err(|_| AdmissionError::UnsupportedPeriod)?.date();
    let months = (i64::from(after.year()) - i64::from(first.year())) * 12
        + i64::from(after.month()) - i64::from(first.month());
    if first.day() != 1 || after.day() != 1
        || !matches!(first.month(), 1 | 4 | 7 | 10) || !matches!(after.month(), 1 | 4 | 7 | 10)
        || !(months == 3 || (first.month() == 1 && matches!(months, 6 | 9 | 12))) {
        return Err(unsupported);
    }
    Ok(first.year())
}

fn period_instant(value: &PeriodDate, end: bool, convention: PeriodConvention) -> Result<Instant, AdmissionError> {
    period_endpoints(value, end, convention).map(|(utc, _)| utc)
}

fn period_endpoints(value: &PeriodDate, end: bool, convention: PeriodConvention) -> Result<(Instant, Instant), AdmissionError> {
    let raw = value.lexical.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
    if !raw.is_ascii() || raw.len() < 10 || raw.len() > 128 { return Err(AdmissionError::UnsupportedPeriod); }
    let mut date: CivilDate = raw[..10].parse().map_err(|_| AdmissionError::UnsupportedPeriod)?;
    let mut rest = &raw[10..];
    let (hour, minute, second) = match value.kind {
        PeriodDateKind::Date => {
            if end { date = date.checked_add_days(1).map_err(|_| AdmissionError::UnsupportedPeriod)?; }
            (0, 0, 0)
        }
        PeriodDateKind::DateTime => {
            if !rest.starts_with('T') || rest.len() < 9 || &rest[3..4] != ":" || &rest[6..7] != ":" {
                return Err(AdmissionError::UnsupportedPeriod);
            }
            let hour = two_digits(&rest[1..3])?;
            let minute = two_digits(&rest[4..6])?;
            let second = two_digits(&rest[7..9])?;
            rest = &rest[9..];
            if let Some(fraction) = rest.strip_prefix('.') {
                let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
                if digits == 0 || fraction[..digits].bytes().any(|b| b != b'0') { return Err(AdmissionError::UnsupportedPeriod); }
                rest = &fraction[digits..];
            }
            if hour == 24 && minute == 0 && second == 0 {
                date = date.checked_add_days(1).map_err(|_| AdmissionError::UnsupportedPeriod)?; (0, 0, 0)
            } else { (hour, minute, second) }
        }
    };
    let offset = if rest == "Z" { 0 } else if rest.is_empty() {
        match convention {
            PeriodConvention::RequireTimezone => return Err(AdmissionError::MissingTimezone),
            PeriodConvention::FixedOffset { minutes_east_of_utc, .. } => minutes_east_of_utc,
        }
    } else {
        if rest.len() != 6 || !matches!(rest.as_bytes()[0], b'+' | b'-') || &rest[3..4] != ":" { return Err(AdmissionError::InvalidTimezone); }
        let h = two_digits(&rest[1..3])?; let m = two_digits(&rest[4..6])?;
        if m >= 60 { return Err(AdmissionError::InvalidTimezone); }
        let absolute = i16::from(h) * 60 + i16::from(m);
        if rest.starts_with('-') { -absolute } else { absolute }
    };
    validate_offset(offset)?;
    let local = Instant::from_utc(date, hour, minute, second).map_err(|_| AdmissionError::UnsupportedPeriod)?;
    let utc = local.checked_add_seconds(-i64::from(offset) * 60).map_err(|_| AdmissionError::UnsupportedPeriod)?;
    Ok((utc, local))
}
fn validate_offset(offset: i16) -> Result<(), AdmissionError> {
    if (-840..=840).contains(&offset) { Ok(()) } else { Err(AdmissionError::InvalidTimezone) }
}
fn two_digits(value: &str) -> Result<u8, AdmissionError> {
    if value.len() != 2 || !value.bytes().all(|b| b.is_ascii_digit()) { return Err(AdmissionError::UnsupportedPeriod); }
    value.parse().map_err(|_| AdmissionError::UnsupportedPeriod)
}
