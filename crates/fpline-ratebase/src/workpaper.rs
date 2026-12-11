//! Source-bound workbook reproduction, not an XLSX parser or source authenticator.
//!
//! The extraction owner supplies exact cells, the declared respondent universe,
//! exclusions and admitted source restrictions. No FilingFact is substituted
//! for a workbook operand: independent filing lineage belongs to BD-077.
//! Full inputs and calculations are released only through current internal
//! TypedValue disclosure. Cached results repeat that check.
use crate::canonical::Encoder;
use crate::capture::CapturedOutputs;
use std::sync::Arc;
use crate::kahn::{
    KahnError, KahnInput, KahnReceipt, KahnRow, MAX_KAHN_ROWS, QuantileConvention, compute_kahn,
};
use fpline_claim::{
    ClaimError, DisclosureVenue, FilingAdmission, Label, Projected, QueryCut, RecordError,
    Restriction, SourceRestrictions, SourceSha256, ViewContext, project_filing_calculation,
};
use fpline_core::{Digest, hash::hash};
use fpline_money::Ccy;
use fpline_time::AvailabilityTime;
use fpline_units::{BasisDefinition, BasisRow, LiqBasis, Rational, Unit, WorldId};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

pub const WORKPAPER_SCHEMA: u16 = 1;
pub const MAX_WORKPAPER_SOURCES: usize = 16_384;
const MAX_CELL_TEXT: usize = 4096;
const MAX_DECIMAL_TOKEN: usize = 128;
const MAX_ROW_SOURCE_PINS: usize = 32;

/// Digest of the exact adapter, canonical encoder and arithmetic implementation.
/// Source identity remains separate so a source can be compared across versions.
pub fn function_digest() -> Digest {
    let mut bytes = Encoder::new(b"fpline-ratebase/workpaper-function/v1");
    bytes.digest(hash(include_bytes!("workpaper.rs")));
    bytes.digest(hash(include_bytes!("canonical.rs")));
    bytes.digest(crate::kahn::function_digest());
    bytes.finish()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkpaperError {
    InvalidSchema(&'static str),
    SourceManifestMismatch,
    CohortMismatch,
    BasisMismatch,
    CurrencyMismatch,
    InvalidYears,
    UnsupportedFormula,
    VintageUnspecified,
    AvailabilityLookahead,
    Record(RecordError),
    Kahn(KahnError),
}
impl WorkpaperError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::InvalidSchema(_) | Self::UnsupportedFormula => Some(242),
            Self::SourceManifestMismatch => Some(344),
            Self::BasisMismatch => Some(180),
            Self::CurrencyMismatch => Some(182),
            Self::VintageUnspecified => Some(221),
            Self::AvailabilityLookahead => Some(208),
            Self::Record(error) => error.refusal_code(),
            Self::CohortMismatch | Self::InvalidYears | Self::Kahn(_) => None,
        }
    }
}
impl fmt::Display for WorkpaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSchema(reason) => write!(f, "invalid workpaper schema: {reason}"),
            Self::SourceManifestMismatch => {
                f.write_str("workpaper source admissions do not cover exactly the consumed sources")
            }
            Self::CohortMismatch => {
                f.write_str("workpaper rows do not match the complete declared CID universe")
            }
            Self::BasisMismatch => f.write_str(
                "workpaper denominators require one complete compatible barrel-mile basis",
            ),
            Self::CurrencyMismatch => {
                f.write_str("workpaper costs require USD without implicit currency conversion")
            }
            Self::InvalidYears => {
                f.write_str("workpaper endpoints must name the same ordered five-year interval")
            }
            Self::UnsupportedFormula => f.write_str(
                "workpaper percentile formula is outside the admitted literal-percentile profile",
            ),
            Self::VintageUnspecified => {
                f.write_str("workpaper publication or source availability is unknown")
            }
            Self::AvailabilityLookahead => f.write_str(
                "workpaper publication or source admission is unavailable at the original cut",
            ),
            Self::Record(error) => error.fmt(f),
            Self::Kahn(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for WorkpaperError {}
impl From<RecordError> for WorkpaperError {
    fn from(error: RecordError) -> Self {
        Self::Record(error)
    }
}
impl From<KahnError> for WorkpaperError {
    fn from(error: KahnError) -> Self {
        Self::Kahn(error)
    }
}

/// Exact worksheet name and canonical A1 coordinate. No sheet/cell inference,
/// dollar-marker normalization, range expansion or locale coercion occurs.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct WorkbookCell {
    sheet: String,
    a1: String,
}
impl WorkbookCell {
    pub fn new(sheet: impl Into<String>, a1: impl Into<String>) -> Result<Self, WorkpaperError> {
        let sheet = sheet.into();
        let a1 = a1.into();
        if sheet.is_empty() || sheet.len() > 255 || sheet.chars().any(char::is_control) {
            return Err(WorkpaperError::InvalidSchema("worksheet name"));
        }
        let split = a1.bytes().take_while(u8::is_ascii_uppercase).count();
        if split == 0 || split > 3 || split == a1.len() || a1.len() > 10 {
            return Err(WorkpaperError::InvalidSchema("A1 cell coordinate"));
        }
        let column = a1.as_bytes()[..split]
            .iter()
            .fold(0_u32, |n, c| n * 26 + u32::from(*c - b'A' + 1));
        let row = &a1[split..];
        if row.starts_with('0')
            || !row.bytes().all(|c| c.is_ascii_digit())
            || column > 16_384
            || row
                .parse::<u32>()
                .ok()
                .is_none_or(|n| n == 0 || n > 1_048_576)
        {
            return Err(WorkpaperError::InvalidSchema("A1 cell coordinate"));
        }
        Ok(Self { sheet, a1 })
    }
    pub fn sheet(&self) -> &str {
        &self.sheet
    }
    pub fn a1(&self) -> &str {
        &self.a1
    }
}

/// A located token retained byte-for-byte. This does not prove it was extracted
/// from the workbook whose identity the owner supplies.
#[derive(Clone)]
pub struct WorkbookText {
    cell: WorkbookCell,
    raw: String,
}
impl WorkbookText {
    pub fn new(cell: WorkbookCell, raw: impl Into<String>) -> Result<Self, WorkpaperError> {
        let raw = raw.into();
        if raw.is_empty() || raw.len() > MAX_CELL_TEXT || raw.chars().any(char::is_control) {
            return Err(WorkpaperError::InvalidSchema(
                "empty, excessive or control-bearing cell token",
            ));
        }
        Ok(Self { cell, raw })
    }
    pub fn cell(&self) -> &WorkbookCell {
        &self.cell
    }
    pub fn raw(&self) -> &str {
        &self.raw
    }
}
impl fmt::Debug for WorkbookText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkbookText").finish_non_exhaustive()
    }
}

/// Exact source decimal/scientific token plus its exact rational value. Printed
/// zeros, sign, exponent spelling and scale remain in the source identity.
#[derive(Clone)]
pub struct WorkbookDecimal {
    token: WorkbookText,
    value: Rational,
}
impl WorkbookDecimal {
    pub fn new(cell: WorkbookCell, raw: impl Into<String>) -> Result<Self, WorkpaperError> {
        let token = WorkbookText::new(cell, raw)?;
        let value = parse_decimal(token.raw())?;
        Ok(Self { token, value })
    }
    pub fn cell(&self) -> &WorkbookCell {
        self.token.cell()
    }
    pub fn raw(&self) -> &str {
        self.token.raw()
    }
    pub const fn value(&self) -> Rational {
        self.value
    }
}
impl fmt::Debug for WorkbookDecimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkbookDecimal").finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct WorkpaperEndpoint {
    pub year: i32,
    pub cost: WorkbookDecimal,
    pub currency: Ccy,
    pub barrel_miles: WorkbookDecimal,
    pub barrel_mile_basis: BasisRow,
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum WorkpaperSourceId {
    Workbook(SourceSha256),
    Mapping(Digest),
    Basis(Digest),
    Exclusion(Digest),
}
impl WorkpaperSourceId {
    /// Source-rights key for this exact material source pin. The supplied source
    /// admission must declare a terms pin for this key before calculation.
    pub fn rights_source(&self) -> Digest {
        match self {
            Self::Workbook(sha256) => Digest::from_bytes(*sha256.as_bytes()),
            Self::Mapping(digest) | Self::Basis(digest) | Self::Exclusion(digest) => *digest,
        }
    }
}
#[derive(Clone)]
#[allow(clippy::large_enum_variant, reason = "Preserve the public Eligible variant's by-value endpoint pair without additional allocations")]
pub enum WorkpaperDisposition {
    Eligible {
        base: WorkpaperEndpoint,
        end: WorkpaperEndpoint,
    },
    /// Exclusions are explicit workbook dispositions. They remain in the
    /// complete input identity and source-rights manifest, even without numbers.
    Excluded {
        reason: WorkbookText,
        evidence: BTreeSet<WorkpaperSourceId>,
    },
}
#[derive(Clone)]
pub struct WorkpaperRow {
    pub cid: WorkbookText,
    pub disposition: WorkpaperDisposition,
}
#[derive(Clone)]
pub struct WorkpaperPpi {
    pub series: WorkbookText,
    pub base_year: i32,
    pub end_year: i32,
    pub base: WorkbookDecimal,
    pub end: WorkbookDecimal,
}
#[derive(Clone)]
pub struct WorkpaperQuantiles {
    pub convention: QuantileConvention,
    pub lower_formula: WorkbookText,
    pub upper_formula: WorkbookText,
}

/// Extraction-owner handoff. Each raw workbook, mapping, basis citation and
/// exclusion source has an explicit admission whose rights manifest names the
/// material source's own digest and its supplied terms. Even public sources
/// require an explicit source-use grant at the current projection boundary.
#[derive(Clone)]
pub struct WorkpaperSpec {
    pub schema_version: u16,
    pub world: WorldId,
    pub cut: QueryCut,
    pub source_sha256: SourceSha256,
    pub accession: String,
    pub vintage: String,
    pub publication_time: AvailabilityTime,
    pub admission: FilingAdmission,
    pub mapping_digest: Digest,
    pub base_year: i32,
    pub end_year: i32,
    pub declared_cids: BTreeSet<String>,
    pub rows: Vec<WorkpaperRow>,
    pub ppi: WorkpaperPpi,
    pub quantiles: WorkpaperQuantiles,
    pub sources: BTreeMap<WorkpaperSourceId, FilingAdmission>,
}
impl fmt::Debug for WorkpaperSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkpaperSpec").finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkpaperIdentity {
    pub source_sha256: SourceSha256,
    pub content_digest: Digest,
}

#[derive(Clone)]
pub struct Workpaper {
    pub(crate) captured_outputs: Option<Arc<CapturedOutputs>>,
    spec: WorkpaperSpec,
    identity: WorkpaperIdentity,
}
impl fmt::Debug for Workpaper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Workpaper").finish_non_exhaustive()
    }
}
impl Workpaper {
    /// Validate the supplied extraction's bounded structural contract, without
    /// reading a workbook, authenticating receipts or computing a result.
    /// Diagnostics describe only this caller-supplied handoff. Knowledge-cut
    /// eligibility is checked later, inside the current disclosure boundary.
    pub fn from_admitted(mut spec: WorkpaperSpec) -> Result<Self, WorkpaperError> {
        validate_spec(&spec)?;
        spec.rows.sort_by(|a, b| a.cid.raw().cmp(b.cid.raw()));
        let identity = WorkpaperIdentity {
            source_sha256: spec.source_sha256,
            content_digest: fingerprint(&spec)?,
        };
        Ok(Self { spec, identity, captured_outputs: None })
    }
    /// Opaque storage identity, not a public record or continuing disclosure grant.
    pub fn identity(&self) -> &WorkpaperIdentity {
        &self.identity
    }
    pub(crate) fn world(&self) -> &WorldId {
        &self.spec.world
    }
    pub(crate) fn cut(&self) -> &QueryCut {
        &self.spec.cut
    }
    pub(crate) fn source_restrictions(&self) -> Vec<&SourceRestrictions> {
        std::iter::once(&self.spec.admission.restrictions)
            .chain(
                self.spec
                    .sources
                    .values()
                    .map(|source| &source.restrictions),
            )
            .collect()
    }
    pub(crate) fn calculate_inside_guard(&self) -> Result<WorkpaperView, WorkpaperError> {
        for (source, admission) in &self.spec.sources {
            if !admission
                .restrictions
                .rights
                .sources()
                .iter()
                .any(|right| right.source == source.rights_source())
            {
                return Err(WorkpaperError::SourceManifestMismatch);
            }
        }
        validate_availability(self.spec.publication_time, &self.spec.cut)?;
        for admission in std::iter::once(&self.spec.admission).chain(self.spec.sources.values()) {
            validate_availability(admission.available_to_decider, &self.spec.cut)?;
            if admission.sequence > self.spec.cut.sequence() {
                return Err(WorkpaperError::AvailabilityLookahead);
            }
        }
        let rows = self
            .spec
            .rows
            .iter()
            .filter_map(|row| match &row.disposition {
                WorkpaperDisposition::Eligible { base, end } => Some(KahnRow::new(
                    row.cid.raw(),
                    base.cost.value(),
                    end.cost.value(),
                    base.barrel_miles.value(),
                    end.barrel_miles.value(),
                )),
                WorkpaperDisposition::Excluded { .. } => None,
            })
            .collect::<Result<Vec<_>, _>>()?;
        let input = KahnInput::new(
            rows,
            self.spec.ppi.base.value(),
            self.spec.ppi.end.value(),
            self.spec.quantiles.convention,
        )?;
        let receipt = compute_kahn(&input)?;
        let function_digest = function_digest();
        let mut calculation = Encoder::new(b"fpline-ratebase/workpaper-calculation/v1");
        calculation.digest(self.identity.content_digest);
        calculation.digest(function_digest);
        calculation.digest(receipt.digest());
        if let Some(outputs) = &self.captured_outputs {
            calculation.digest(outputs.report_digest);
        }
        Ok(WorkpaperView {
            captured_outputs: self.captured_outputs.clone(),
            spec: self.spec.clone(),
            identity: self.identity.clone(),
            input,
            receipt,
            function_digest,
            fingerprint: calculation.finish(),
        })
    }
    pub fn project(
        &self,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<WorkpaperCalculation, WorkpaperError>>, ClaimError> {
        let sender = sender.join(&Label::new([Restriction::Internal])?)?;
        project_filing_calculation(
            self.world(),
            &[],
            &self.source_restrictions(),
            &sender,
            context,
            || {
                require_internal(context)?;
                Ok(WorkpaperCalculation {
                    workpaper: self.clone(),
                    view: self.calculate_inside_guard()?,
                    sender: sender.clone(),
                })
            },
        )
    }
}

#[derive(Clone)]
pub struct WorkpaperCalculation {
    workpaper: Workpaper,
    view: WorkpaperView,
    sender: Label,
}
impl fmt::Debug for WorkpaperCalculation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkpaperCalculation")
            .finish_non_exhaustive()
    }
}
impl WorkpaperCalculation {
    pub fn project(
        &self,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<WorkpaperView, WorkpaperError>>, ClaimError> {
        project_filing_calculation(
            self.workpaper.world(),
            &[],
            &self.workpaper.source_restrictions(),
            &self.sender,
            context,
            || {
                require_internal(context)?;
                Ok(self.view.clone())
            },
        )
    }
}

/// Values become inspectable only after a successful current projection.
/// This is an arithmetic reproduction, not oracle conformance or a gate PASS.
#[derive(Clone)]
pub struct WorkpaperView {
    pub(crate) captured_outputs: Option<Arc<CapturedOutputs>>,
    spec: WorkpaperSpec,
    identity: WorkpaperIdentity,
    input: KahnInput,
    receipt: KahnReceipt,
    function_digest: Digest,
    fingerprint: Digest,
}
impl fmt::Debug for WorkpaperView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkpaperView").finish_non_exhaustive()
    }
}
impl WorkpaperView {
    pub fn spec(&self) -> &WorkpaperSpec {
        &self.spec
    }
    pub fn identity(&self) -> &WorkpaperIdentity {
        &self.identity
    }
    pub fn input(&self) -> &KahnInput {
        &self.input
    }
    pub fn receipt(&self) -> &KahnReceipt {
        &self.receipt
    }
    pub const fn function_digest(&self) -> Digest {
        self.function_digest
    }
    /// Binds the complete source handoff, adapter implementation and arithmetic
    /// receipt. This is a calculation identity, not a conformance qualification.
    pub const fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
}
fn validate_availability(
    availability: AvailabilityTime,
    cut: &QueryCut,
) -> Result<(), WorkpaperError> {
    match availability {
        AvailabilityTime::Unknown => Err(WorkpaperError::VintageUnspecified),
        AvailabilityTime::Supported(_) if !availability.available_by(cut.at()) => {
            Err(WorkpaperError::AvailabilityLookahead)
        }
        AvailabilityTime::Supported(_) => Ok(()),
    }
}
fn require_internal(context: &ViewContext<'_>) -> Result<(), WorkpaperError> {
    if !matches!(context.usage.venue, DisclosureVenue::Internal(_)) {
        return Err(WorkpaperError::Record(RecordError::Invalid(
            "workpaper requires internal disclosure",
        )));
    }
    Ok(())
}

fn cid(text: &str) -> bool {
    text.len() == 7 && text.starts_with('C') && text.as_bytes()[1..].iter().all(u8::is_ascii_digit)
}
fn nonzero(digest: Digest) -> bool {
    digest.as_bytes().iter().any(|byte| *byte != 0)
}
fn validate_spec(spec: &WorkpaperSpec) -> Result<(), WorkpaperError> {
    if spec.schema_version != WORKPAPER_SCHEMA {
        return Err(WorkpaperError::InvalidSchema("version"));
    }
    if spec.rows.is_empty()
        || spec.rows.len() > MAX_KAHN_ROWS
        || spec.declared_cids.len() > MAX_KAHN_ROWS
        || spec.sources.len() > MAX_WORKPAPER_SOURCES
    {
        return Err(WorkpaperError::InvalidSchema("cohort or source bound"));
    }
    if spec.accession.len() != 13
        || spec.accession.as_bytes()[8] != b'-'
        || !spec.accession[..8].bytes().all(|b| b.is_ascii_digit())
        || !spec.accession[9..].bytes().all(|b| b.is_ascii_digit())
        || spec.vintage.trim().is_empty()
        || spec.vintage.len() > MAX_CELL_TEXT
        || spec.vintage.chars().any(char::is_control)
        || !nonzero(spec.mapping_digest)
    {
        return Err(WorkpaperError::InvalidSchema(
            "accession, vintage or mapping pin",
        ));
    }
    if spec.base_year < 1
        || spec.end_year > 9999
        || spec.end_year.checked_sub(spec.base_year) != Some(5)
        || spec.ppi.base_year != spec.base_year
        || spec.ppi.end_year != spec.end_year
    {
        return Err(WorkpaperError::InvalidYears);
    }
    validate_formula(
        &spec.quantiles.lower_formula,
        spec.quantiles.convention,
        Rational::new(1, 10).expect("constant"),
    )?;
    validate_formula(
        &spec.quantiles.upper_formula,
        spec.quantiles.convention,
        Rational::new(9, 10).expect("constant"),
    )?;
    let mut seen = BTreeSet::new();
    let mut cells = BTreeMap::new();
    let mut expected = BTreeSet::from([
        WorkpaperSourceId::Workbook(spec.source_sha256),
        WorkpaperSourceId::Mapping(spec.mapping_digest),
    ]);
    let mut basis: Option<&BasisRow> = None;
    for row in &spec.rows {
        if !cid(row.cid.raw()) || !seen.insert(row.cid.raw().to_owned()) {
            return Err(WorkpaperError::CohortMismatch);
        }
        cell_token(&mut cells, &row.cid)?;
        match &row.disposition {
            WorkpaperDisposition::Eligible { base, end } => {
                for (endpoint, year) in [(base, spec.base_year), (end, spec.end_year)] {
                    if endpoint.year != year {
                        return Err(WorkpaperError::InvalidYears);
                    }
                    if endpoint.currency != Ccy::Usd {
                        return Err(WorkpaperError::CurrencyMismatch);
                    }
                    let row = &endpoint.barrel_mile_basis;
                    if row.unit() != Unit::BarrelMile
                        || !matches!(row.definition(), BasisDefinition::VolumeDistance(_))
                        || basis.is_some_and(|first| first != row)
                        || !nonzero(row.source().digest())
                    {
                        return Err(WorkpaperError::BasisMismatch);
                    }
                    basis = Some(row);
                    expected.insert(WorkpaperSourceId::Basis(row.source().digest()));
                    cell_token(&mut cells, &endpoint.cost.token)?;
                    cell_token(&mut cells, &endpoint.barrel_miles.token)?;
                }
            }
            WorkpaperDisposition::Excluded { reason, evidence } => {
                if evidence.is_empty() || evidence.len() > MAX_ROW_SOURCE_PINS {
                    return Err(WorkpaperError::InvalidSchema("exclusion evidence bound"));
                }
                cell_token(&mut cells, reason)?;
                expected.extend(evidence.iter().cloned());
            }
        }
    }
    if seen != spec.declared_cids {
        return Err(WorkpaperError::CohortMismatch);
    }
    for token in [
        &spec.ppi.series,
        &spec.ppi.base.token,
        &spec.ppi.end.token,
        &spec.quantiles.lower_formula,
        &spec.quantiles.upper_formula,
    ] {
        cell_token(&mut cells, token)?;
    }
    if expected != spec.sources.keys().cloned().collect() {
        return Err(WorkpaperError::SourceManifestMismatch);
    }
    for key in spec.sources.keys() {
        if match key {
            WorkpaperSourceId::Workbook(_) => false,
            WorkpaperSourceId::Mapping(d)
            | WorkpaperSourceId::Basis(d)
            | WorkpaperSourceId::Exclusion(d) => !nonzero(*d),
        } {
            return Err(WorkpaperError::InvalidSchema("zero material source pin"));
        }
    }
    for admission in std::iter::once(&spec.admission).chain(spec.sources.values()) {
        admission.fingerprint()?;
    }
    Ok(())
}
fn cell_token(
    cells: &mut BTreeMap<WorkbookCell, String>,
    token: &WorkbookText,
) -> Result<(), WorkpaperError> {
    if cells
        .insert(token.cell.clone(), token.raw.clone())
        .is_some_and(|old| old != token.raw)
    {
        return Err(WorkpaperError::InvalidSchema(
            "one workbook cell has conflicting extracted tokens",
        ));
    }
    Ok(())
}

/// Bounded literal percentile profile, not an Excel evaluator. Retain the raw
/// range expression as source evidence; its resolved cohort is the separately
/// admitted complete CID universe. Named/indirect percentile probabilities or
/// other functions refuse instead of being guessed. Type 6 remains explicit
/// and is refused by the shared numerical engine, never replaced by type 7.
fn validate_formula(
    token: &WorkbookText,
    convention: QuantileConvention,
    expected: Rational,
) -> Result<(), WorkpaperError> {
    let text = token
        .raw()
        .trim()
        .strip_prefix('=')
        .ok_or(WorkpaperError::UnsupportedFormula)?;
    let (name, args) = text
        .split_once('(')
        .ok_or(WorkpaperError::UnsupportedFormula)?;
    let name = name.trim().to_ascii_uppercase();
    let supported = match convention {
        QuantileConvention::Type7 => matches!(name.as_str(), "PERCENTILE" | "PERCENTILE.INC" | "_XLFN.PERCENTILE.INC"),
        QuantileConvention::Type6 => matches!(name.as_str(), "PERCENTILE.EXC" | "_XLFN.PERCENTILE.EXC"),
    };
    let args = args
        .strip_suffix(')')
        .ok_or(WorkpaperError::UnsupportedFormula)?;
    let (range, probability) = args
        .rsplit_once(',')
        .ok_or(WorkpaperError::UnsupportedFormula)?;
    if !supported
        || range.trim().is_empty()
        || range.contains(['(', ')', ','])
        || parse_decimal(probability.trim()).map_err(|_| WorkpaperError::UnsupportedFormula)?
            != expected
    {
        return Err(WorkpaperError::UnsupportedFormula);
    }
    Ok(())
}

fn parse_decimal(raw: &str) -> Result<Rational, WorkpaperError> {
    let invalid = || WorkpaperError::InvalidSchema("exact source decimal token");
    if raw.is_empty() || raw.len() > MAX_DECIMAL_TOKEN || !raw.is_ascii() {
        return Err(invalid());
    }
    let (negative, text) = if let Some(text) = raw.strip_prefix('-') {
        (true, text)
    } else {
        (false, raw.strip_prefix('+').unwrap_or(raw))
    };
    let (mantissa, exponent) = if let Some(index) = text.find(['e', 'E']) {
        let exponent = text[index + 1..].parse::<i32>().map_err(|_| invalid())?;
        (&text[..index], exponent)
    } else {
        (text, 0)
    };
    let (integer, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if integer.is_empty() && fraction.is_empty()
        || !integer
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(invalid());
    }
    let mut digits = format!("{integer}{fraction}");
    let mut scale = i32::try_from(fraction.len())
        .map_err(|_| invalid())?
        .checked_sub(exponent)
        .ok_or_else(invalid)?;
    while scale > 0 && digits.ends_with('0') {
        digits.pop();
        scale -= 1;
    }
    if !(-38..=38).contains(&scale) {
        return Err(invalid());
    }
    let digits = digits.trim_start_matches('0');
    let mut magnitude = if digits.is_empty() {
        0
    } else {
        digits.parse::<u128>().map_err(|_| invalid())?
    };
    let denominator = if scale < 0 {
        magnitude = magnitude
            .checked_mul(10_u128.pow(scale.unsigned_abs()))
            .ok_or_else(invalid)?;
        1
    } else {
        10_u128.pow(scale as u32)
    };
    let numerator = if negative && magnitude == 1_u128 << 127 {
        i128::MIN
    } else {
        let value = i128::try_from(magnitude).map_err(|_| invalid())?;
        if negative { -value } else { value }
    };
    Rational::new(numerator, denominator).map_err(|_| invalid())
}

fn put_text(out: &mut Encoder, token: &WorkbookText) {
    out.text(token.cell.sheet());
    out.text(token.cell.a1());
    out.text(token.raw());
}
fn put_decimal(out: &mut Encoder, value: &WorkbookDecimal) {
    put_text(out, &value.token);
    out.rational(value.value());
}
fn put_source(out: &mut Encoder, source: &WorkpaperSourceId) {
    match source {
        WorkpaperSourceId::Workbook(sha) => {
            out.byte(0);
            out.bytes(sha.as_bytes());
        }
        WorkpaperSourceId::Mapping(digest) => {
            out.byte(1);
            out.digest(*digest);
        }
        WorkpaperSourceId::Basis(digest) => {
            out.byte(2);
            out.digest(*digest);
        }
        WorkpaperSourceId::Exclusion(digest) => {
            out.byte(3);
            out.digest(*digest);
        }
    }
}
fn put_availability(out: &mut Encoder, time: AvailabilityTime) {
    match time {
        AvailabilityTime::Unknown => out.byte(0),
        AvailabilityTime::Supported(time) => {
            out.byte(1);
            out.i64(time.earliest().unix_seconds());
            out.i64(time.latest().unix_seconds());
        }
    }
}
fn put_endpoint(out: &mut Encoder, endpoint: &WorkpaperEndpoint) {
    out.i64(i64::from(endpoint.year));
    put_decimal(out, &endpoint.cost);
    out.text(endpoint.currency.code());
    put_decimal(out, &endpoint.barrel_miles);
    let basis = &endpoint.barrel_mile_basis;
    out.text(basis.id().as_str());
    out.text(basis.unit().symbol());
    if let BasisDefinition::VolumeDistance(liquid) = basis.definition() {
        out.byte(match liquid {
            LiqBasis::Gsv60F => 0,
            LiqBasis::Nsv60F => 1,
            LiqBasis::Gsv15C => 2,
            LiqBasis::Nsv15C => 3,
            LiqBasis::Observed => 4,
        });
    }
    out.text(basis.source().reference());
    out.digest(basis.source().digest());
}
fn fingerprint(spec: &WorkpaperSpec) -> Result<Digest, WorkpaperError> {
    let mut out = Encoder::new(b"fpline.ratebase.workpaper/1\0");
    out.u64(u64::from(spec.schema_version));
    out.text(&spec.world.to_string());
    out.text(spec.cut.anchor().as_str());
    out.u64(spec.cut.sequence());
    out.i64(spec.cut.at().unix_seconds());
    out.bytes(spec.source_sha256.as_bytes());
    out.text(&spec.accession);
    out.text(&spec.vintage);
    put_availability(&mut out, spec.publication_time);
    out.digest(spec.admission.fingerprint()?);
    out.digest(spec.mapping_digest);
    out.i64(i64::from(spec.base_year));
    out.i64(i64::from(spec.end_year));
    out.u64(spec.declared_cids.len() as u64);
    for cid in &spec.declared_cids {
        out.text(cid);
    }
    out.u64(spec.rows.len() as u64);
    for row in &spec.rows {
        put_text(&mut out, &row.cid);
        match &row.disposition {
            WorkpaperDisposition::Eligible { base, end } => {
                out.byte(0);
                put_endpoint(&mut out, base);
                put_endpoint(&mut out, end);
            }
            WorkpaperDisposition::Excluded { reason, evidence } => {
                out.byte(1);
                put_text(&mut out, reason);
                out.u64(evidence.len() as u64);
                for source in evidence {
                    put_source(&mut out, source);
                }
            }
        }
    }
    put_text(&mut out, &spec.ppi.series);
    out.i64(i64::from(spec.ppi.base_year));
    out.i64(i64::from(spec.ppi.end_year));
    put_decimal(&mut out, &spec.ppi.base);
    put_decimal(&mut out, &spec.ppi.end);
    out.byte(match spec.quantiles.convention {
        QuantileConvention::Type7 => 0,
        QuantileConvention::Type6 => 1,
    });
    put_text(&mut out, &spec.quantiles.lower_formula);
    put_text(&mut out, &spec.quantiles.upper_formula);
    out.u64(spec.sources.len() as u64);
    for (source, admission) in &spec.sources {
        put_source(&mut out, source);
        out.digest(admission.fingerprint()?);
    }
    Ok(out.finish())
}
