//! Exact structural controls before numerical workpaper conformance (BD-076).
//!
//! The expected input, retained CIDs, weights and answer are independently
//! supplied, pinned data. This module never derives an oracle from a candidate
//! result, fetches a workbook, authenticates a capture, or writes a gate PASS.
//! `compare` is a pure comparison for callers already entitled to all its inputs;
//! the workpaper integration supplies the current aggregate disclosure boundary.

use crate::canonical::Encoder;
use crate::kahn::{KahnInput, KahnReceipt, compare_rational};
use crate::workpaper::{Workpaper, WorkpaperError, WorkpaperIdentity, WorkpaperView};
use fpline_claim::{
    AbsoluteTolerance, ClaimError, DisclosureVenue, FilingAdmission, Label, Projected, QueryCut,
    RecordError, Restriction, ScopeId, ViewContext, project_filing_calculation,
};
use fpline_core::{CanonicalF64, Digest, WorldId, hash::hash};
use fpline_time::AvailabilityTime;
use fpline_units::{Rational, RoundedInteger, RoundingMode, UnitError};
use std::{cmp::Ordering, collections::BTreeSet, fmt};

/// The maximum KA-RB-01 acceptance tolerance, in percentage points. Display
/// rounding is a separate diagnostic and cannot enlarge this threshold.
pub const MAX_ERROR_PP: Rational = match Rational::new(1, 1_000_000_000) {
    Ok(value) => value,
    Err(_) => unreachable!(),
};

/// Identity of the comparison and its exact canonical encoding implementation.
pub fn function_digest() -> Digest {
    let mut out = Encoder::new(b"fpline.ratebase.kahn-oracle-function/1\0");
    out.digest(hash(include_bytes!("oracle.rs")));
    out.digest(hash(include_bytes!("canonical.rs")));
    out.finish()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KahnOracleSpec {
    pub id: ScopeId,
    pub world: WorldId,
    pub cut: QueryCut,
    /// Identity of the independently frozen manifest/expected-answer source.
    pub manifest_source: Digest,
    pub workpaper: WorkpaperIdentity,
    /// All expected eligible rows, including their original endpoint operands.
    /// Base-year weights are read from this immutable declaration.
    pub expected_input: KahnInput,
    pub retained_cids: BTreeSet<String>,
    pub expected_pp: Rational,
    pub tolerance: AbsoluteTolerance,
    pub answer_worksheet: String,
    pub answer_cell: String,
    pub admission: FilingAdmission,
}

/// A content-checked oracle handoff. The caller must obtain `expected_pin`
/// independently of the candidate and authenticate its admission. Matching a
/// supplied digest alone is not proof of independence, capture or preregistration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KahnOracle {
    spec: KahnOracleSpec,
    pin: Digest,
    fingerprint: Digest,
}
impl KahnOracle {
    pub fn from_pinned(spec: KahnOracleSpec, expected_pin: Digest) -> Result<Self, OracleError> {
        let pin = Self::content_digest(&spec)?;
        if pin != expected_pin {
            return Err(OracleError::PinMismatch);
        }
        let mut out = Encoder::new(b"fpline.ratebase.kahn-oracle-admission/1\0");
        out.digest(pin);
        out.digest(spec.admission.fingerprint()?);
        Ok(Self {
            spec,
            pin,
            fingerprint: out.finish(),
        })
    }

    /// Canonical format for independent oracle freezers. This serializes only
    /// supplied expectations; it has no candidate receipt or computed-answer input.
    pub fn content_digest(spec: &KahnOracleSpec) -> Result<Digest, OracleError> {
        validate_spec(spec)?;
        let mut out = Encoder::new(b"fpline.ratebase.kahn-oracle-content/1\0");
        out.text(spec.id.as_str());
        out.bytes(&spec.world.to_canonical_bytes());
        out.text(spec.cut.anchor().as_str());
        out.u64(spec.cut.sequence());
        out.i64(spec.cut.at().unix_seconds());
        out.digest(spec.manifest_source);
        out.bytes(spec.workpaper.source_sha256.as_bytes());
        out.digest(spec.workpaper.content_digest);
        out.digest(spec.expected_input.digest());
        out.u64(spec.retained_cids.len() as u64);
        for cid in &spec.retained_cids {
            out.text(cid);
        }
        out.rational(spec.expected_pp);
        out.text(spec.tolerance.id().as_str());
        out.rational(spec.tolerance.value());
        out.digest(spec.tolerance.registry_digest());
        out.text(&spec.answer_worksheet);
        out.text(&spec.answer_cell);
        Ok(out.finish())
    }
    pub fn spec(&self) -> &KahnOracleSpec {
        &self.spec
    }
    pub const fn pin(&self) -> Digest {
        self.pin
    }
    pub const fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
}

fn validate_spec(spec: &KahnOracleSpec) -> Result<(), OracleError> {
    for digest in [
        spec.manifest_source,
        spec.workpaper.content_digest,
        spec.tolerance.registry_digest(),
    ] {
        if digest.as_bytes() == &[0; 32] {
            return Err(OracleError::Invalid("zero oracle evidence pin"));
        }
    }
    spec.admission.fingerprint()?;
    let tolerance = spec.tolerance.value();
    if tolerance.numerator() < 0 || compare_rational(tolerance, MAX_ERROR_PP) == Ordering::Greater {
        return Err(OracleError::Invalid(
            "KA-RB-01 tolerance exceeds 1e-9 percentage points",
        ));
    }
    let eligible: BTreeSet<_> = spec
        .expected_input
        .rows()
        .iter()
        .map(|row| row.cid().to_owned())
        .collect();
    if spec.retained_cids.is_empty() || !spec.retained_cids.is_subset(&eligible) {
        return Err(OracleError::Invalid(
            "oracle retained CIDs must be a nonempty eligible subset",
        ));
    }
    if spec.answer_worksheet.is_empty()
        || spec.answer_worksheet.len() > 255
        || spec.answer_worksheet.chars().any(char::is_control)
        || !valid_cell(&spec.answer_cell)
    {
        return Err(OracleError::Invalid("oracle answer cell locator"));
    }
    // The oracle may describe a different workbook from the actual candidate.
    // Its original workbook must remain guarded even on structural mismatch;
    // the actual-workpaper guard alone cannot authorize expected operands.
    for source in [
        spec.manifest_source,
        spec.tolerance.registry_digest(),
        Digest::from_bytes(*spec.workpaper.source_sha256.as_bytes()),
    ] {
        if !spec
            .admission
            .restrictions
            .rights
            .sources()
            .iter()
            .any(|right| right.source == source)
        {
            return Err(OracleError::Invalid(
                "oracle source needs explicit rights coverage",
            ));
        }
    }
    Ok(())
}

fn valid_cell(value: &str) -> bool {
    let column_len = value.bytes().take_while(u8::is_ascii_uppercase).count();
    if column_len == 0 || column_len > 3 || column_len == value.len() {
        return false;
    }
    let row = &value[column_len..];
    if row.starts_with('0') || !row.bytes().all(|value| value.is_ascii_digit()) {
        return false;
    }
    let column = value.as_bytes()[..column_len]
        .iter()
        .fold(0_u32, |acc, value| acc * 26 + u32::from(*value - b'A' + 1));
    column <= 16_384
        && row
            .parse::<u32>()
            .is_ok_and(|value| (1..=1_048_576).contains(&value))
}

/// All structural differences are retained. Numerical comparison remains absent
/// if any one of these controls fails, even if a rounded answer happens to match.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StructuralMismatch {
    WorkbookSource,
    WorkpaperContent,
    EligibleCids {
        missing: BTreeSet<String>,
        unexpected: BTreeSet<String>,
    },
    RetainedCids {
        missing: BTreeSet<String>,
        unexpected: BTreeSet<String>,
    },
    BaseWeights {
        cids: BTreeSet<String>,
    },
    EndpointInputs,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComparisonVerdict {
    StructuralMismatch,
    OutsideTolerance,
    WithinTolerance,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NumericComparison {
    observed_pp: CanonicalF64,
    expected_pp: Rational,
    /// Exact difference between the actual binary64 output and the independently
    /// declared decimal answer. No rounded display enters tolerance comparison.
    residual_pp: Rational,
    absolute_error_pp: Rational,
    within_tolerance: bool,
    observed_display: RoundedInteger,
    expected_display: RoundedInteger,
}
impl NumericComparison {
    pub const fn observed_pp(&self) -> CanonicalF64 {
        self.observed_pp
    }
    pub const fn expected_pp(&self) -> Rational {
        self.expected_pp
    }
    pub const fn residual_pp(&self) -> Rational {
        self.residual_pp
    }
    pub const fn absolute_error_pp(&self) -> Rational {
        self.absolute_error_pp
    }
    pub const fn within_tolerance(&self) -> bool {
        self.within_tolerance
    }
    /// Values are integer hundredths of one percentage point. Half-even is
    /// explicit; this diagnostic does not change the unrounded acceptance rule.
    pub const fn observed_display(&self) -> RoundedInteger {
        self.observed_display
    }
    pub const fn expected_display(&self) -> RoundedInteger {
        self.expected_display
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConformanceReport {
    oracle: KahnOracle,
    receipt_digest: Digest,
    workpaper: WorkpaperIdentity,
    structural_mismatches: Vec<StructuralMismatch>,
    numeric: Option<NumericComparison>,
    fingerprint: Digest,
}
impl ConformanceReport {
    pub fn oracle(&self) -> &KahnOracle {
        &self.oracle
    }
    pub const fn receipt_digest(&self) -> Digest {
        self.receipt_digest
    }
    pub fn workpaper(&self) -> &WorkpaperIdentity {
        &self.workpaper
    }
    pub fn structural_mismatches(&self) -> &[StructuralMismatch] {
        &self.structural_mismatches
    }
    pub fn numeric(&self) -> Option<&NumericComparison> {
        self.numeric.as_ref()
    }
    pub const fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
    pub fn verdict(&self) -> ComparisonVerdict {
        match &self.numeric {
            None => ComparisonVerdict::StructuralMismatch,
            Some(value) if value.within_tolerance => ComparisonVerdict::WithinTolerance,
            Some(_) => ComparisonVerdict::OutsideTolerance,
        }
    }
}

/// Compare actual calculated membership and exact operands before considering
/// the answer. This is not an authorization boundary or production gate evaluator.
pub fn compare(
    receipt: &KahnReceipt,
    identity: &WorkpaperIdentity,
    oracle: &KahnOracle,
) -> Result<ConformanceReport, OracleError> {
    let spec = oracle.spec();
    let mut structural_mismatches = Vec::new();
    if identity.source_sha256 != spec.workpaper.source_sha256 {
        structural_mismatches.push(StructuralMismatch::WorkbookSource);
    }
    if identity.content_digest != spec.workpaper.content_digest {
        structural_mismatches.push(StructuralMismatch::WorkpaperContent);
    }
    let actual: BTreeSet<_> = receipt
        .rows()
        .iter()
        .map(|row| row.row().cid().to_owned())
        .collect();
    let expected: BTreeSet<_> = spec
        .expected_input
        .rows()
        .iter()
        .map(|row| row.cid().to_owned())
        .collect();
    if actual != expected {
        structural_mismatches.push(StructuralMismatch::EligibleCids {
            missing: expected.difference(&actual).cloned().collect(),
            unexpected: actual.difference(&expected).cloned().collect(),
        });
    }
    let retained: BTreeSet<_> = receipt
        .rows()
        .iter()
        .filter(|row| row.retained())
        .map(|row| row.row().cid().to_owned())
        .collect();
    if retained != spec.retained_cids {
        structural_mismatches.push(StructuralMismatch::RetainedCids {
            missing: spec.retained_cids.difference(&retained).cloned().collect(),
            unexpected: retained.difference(&spec.retained_cids).cloned().collect(),
        });
    }
    let weights: BTreeSet<_> = receipt
        .rows()
        .iter()
        .filter_map(|actual| {
            // expected_input is in canonical CID order; no O(n^2) panel scan.
            let rows = spec.expected_input.rows();
            rows.binary_search_by(|row| row.cid().cmp(actual.row().cid()))
                .ok()
                .filter(|index| {
                    rows[*index].base_barrel_miles() != actual.row().base_barrel_miles()
                })
                .map(|_| actual.row().cid().to_owned())
        })
        .collect();
    if !weights.is_empty() {
        structural_mismatches.push(StructuralMismatch::BaseWeights { cids: weights });
    }
    if receipt.input_digest() != spec.expected_input.digest() {
        structural_mismatches.push(StructuralMismatch::EndpointInputs);
    }
    let numeric = if structural_mismatches.is_empty() {
        Some(compare_number(receipt.differential_pp(), spec.expected_pp, spec.tolerance.value())?)
    } else {
        None
    };
    let mut report = ConformanceReport {
        oracle: oracle.clone(),
        receipt_digest: receipt.digest(),
        workpaper: identity.clone(),
        structural_mismatches,
        numeric,
        fingerprint: Digest::from_bytes([0; 32]),
    };
    report.fingerprint = report_fingerprint(&report);
    Ok(report)
}

/// One exact comparison for sealed-oracle and workbook-cache diagnostics.
pub(crate) fn compare_number(
    candidate: CanonicalF64,
    expected_pp: Rational,
    tolerance: Rational,
) -> Result<NumericComparison, OracleError> {
    let observed = exact_binary64(candidate)?;
    let residual_pp = observed.checked_sub(expected_pp)?;
    let absolute_error_pp = if residual_pp.numerator() < 0 {
        residual_pp.checked_neg()?
    } else {
        residual_pp
    };
    Ok(NumericComparison {
        observed_pp: candidate,
        expected_pp,
        residual_pp,
        absolute_error_pp,
        within_tolerance: compare_rational(absolute_error_pp, tolerance)
            != Ordering::Greater,
        observed_display: observed.round_scaled(2, RoundingMode::HalfEven)?,
        expected_display: expected_pp.round_scaled(2, RoundingMode::HalfEven)?,
    })
}

/// Decode the finite IEEE value exactly where the shared Rational can represent
/// it. An extreme value outside this bound refuses comparison; it cannot pass
/// by underflowing the residual or widening the declared tolerance.
fn exact_binary64(value: CanonicalF64) -> Result<Rational, OracleError> {
    let bits = value.to_bits();
    let exponent_bits = ((bits >> 52) & 0x7ff) as i32;
    let mut mantissa = u128::from(bits & ((1_u64 << 52) - 1));
    let mut exponent = if exponent_bits == 0 {
        -1074
    } else {
        mantissa |= 1_u128 << 52;
        exponent_bits - 1023 - 52
    };
    if mantissa == 0 {
        return Ok(Rational::ZERO);
    }
    let zeros = mantissa.trailing_zeros();
    mantissa >>= zeros;
    exponent += zeros as i32;
    let denominator = if exponent >= 0 {
        let shift = u32::try_from(exponent).map_err(|_| OracleError::ComparisonRange)?;
        if shift >= 128 || mantissa > (u128::MAX >> shift) {
            return Err(OracleError::ComparisonRange);
        }
        mantissa <<= shift;
        1
    } else {
        let shift = exponent.unsigned_abs();
        if shift >= 128 {
            return Err(OracleError::ComparisonRange);
        }
        1_u128 << shift
    };
    let negative = bits >> 63 != 0;
    let numerator = if negative && mantissa == 1_u128 << 127 {
        i128::MIN
    } else {
        let numerator = i128::try_from(mantissa).map_err(|_| OracleError::ComparisonRange)?;
        if negative { -numerator } else { numerator }
    };
    Ok(Rational::new(numerator, denominator)?)
}

fn report_fingerprint(report: &ConformanceReport) -> Digest {
    let mut out = Encoder::new(b"fpline.ratebase.kahn-conformance/1\0");
    out.digest(function_digest());
    out.digest(report.oracle.fingerprint());
    out.digest(report.receipt_digest);
    out.bytes(report.workpaper.source_sha256.as_bytes());
    out.digest(report.workpaper.content_digest);
    out.u64(report.structural_mismatches.len() as u64);
    for mismatch in &report.structural_mismatches {
        match mismatch {
            StructuralMismatch::WorkbookSource => out.byte(0),
            StructuralMismatch::WorkpaperContent => out.byte(1),
            StructuralMismatch::EligibleCids {
                missing,
                unexpected,
            }
            | StructuralMismatch::RetainedCids {
                missing,
                unexpected,
            } => {
                out.byte(
                    if matches!(mismatch, StructuralMismatch::EligibleCids { .. }) {
                        2
                    } else {
                        3
                    },
                );
                for set in [missing, unexpected] {
                    out.u64(set.len() as u64);
                    for cid in set {
                        out.text(cid);
                    }
                }
            }
            StructuralMismatch::BaseWeights { cids } => {
                out.byte(4);
                out.u64(cids.len() as u64);
                for cid in cids {
                    out.text(cid);
                }
            }
            StructuralMismatch::EndpointInputs => out.byte(5),
        }
    }
    match &report.numeric {
        None => out.byte(0),
        Some(value) => {
            out.byte(1);
            out.bytes(&value.observed_pp.to_le_bytes());
            out.rational(value.expected_pp);
            out.rational(value.residual_pp);
            out.rational(value.absolute_error_pp);
            out.byte(u8::from(value.within_tolerance));
        }
    }
    out.finish()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OracleError {
    Invalid(&'static str),
    PinMismatch,
    ComparisonRange,
    CutMismatch,
    VintageUnspecified,
    AvailabilityLookahead,
    Record(RecordError),
    Arithmetic(UnitError),
    Workpaper(WorkpaperError),
}
impl From<RecordError> for OracleError {
    fn from(value: RecordError) -> Self {
        Self::Record(value)
    }
}
impl From<UnitError> for OracleError {
    fn from(value: UnitError) -> Self {
        Self::Arithmetic(value)
    }
}
impl From<WorkpaperError> for OracleError {
    fn from(value: WorkpaperError) -> Self {
        Self::Workpaper(value)
    }
}
impl OracleError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::VintageUnspecified => Some(221),
            Self::AvailabilityLookahead => Some(208),
            Self::Record(error) => error.refusal_code(),
            Self::Workpaper(error) => error.refusal_code(),
            _ => None,
        }
    }
}
impl fmt::Display for OracleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(f, "invalid Kahn oracle: {reason}"),
            Self::PinMismatch => {
                f.write_str("Kahn oracle content differs from its independent pin")
            }
            Self::ComparisonRange => {
                f.write_str("Kahn result exceeds the exact comparison representation")
            }
            Self::CutMismatch => {
                f.write_str("oracle admission and workpaper require the same original cut")
            }
            Self::VintageUnspecified => f.write_str("oracle original availability is unknown"),
            Self::AvailabilityLookahead => {
                f.write_str("oracle was unavailable at the original cut")
            }
            Self::Record(error) => error.fmt(f),
            Self::Arithmetic(error) => error.fmt(f),
            Self::Workpaper(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for OracleError {}

/// Opaque combined calculation. A matching number never caches permission to
/// inspect its workbook, exclusions, expected cohorts, or tolerance source.
#[derive(Clone)]
pub struct WorkpaperConformance {
    workpaper: Workpaper,
    oracle: KahnOracle,
    sender: Label,
    view: WorkpaperConformanceView,
}
impl fmt::Debug for WorkpaperConformance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkpaperConformance")
            .finish_non_exhaustive()
    }
}
#[derive(Clone)]
pub struct WorkpaperConformanceView {
    workpaper: WorkpaperView,
    report: ConformanceReport,
    fingerprint: Digest,
}
impl fmt::Debug for WorkpaperConformanceView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkpaperConformanceView")
            .finish_non_exhaustive()
    }
}
impl WorkpaperConformanceView {
    pub fn workpaper(&self) -> &WorkpaperView {
        &self.workpaper
    }
    pub fn report(&self) -> &ConformanceReport {
        &self.report
    }
    /// Binds the source adapter's function, admitted calculation and comparison.
    pub const fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
}

/// Check all workbook and oracle source restrictions together, then compute
/// and compare. Hidden material suppresses the whole operation before a public
/// source's mapping, temporal or numeric diagnostic can reveal anything.
pub fn compare_workpaper(
    workpaper: &Workpaper,
    oracle: &KahnOracle,
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<Projected<Result<WorkpaperConformance, OracleError>>, ClaimError> {
    if workpaper.world() != &oracle.spec.world {
        return Ok(Projected::NotFound);
    }
    let sender = sender.join(&Label::new([Restriction::Internal])?)?;
    let mut sources = workpaper.source_restrictions();
    sources.push(&oracle.spec.admission.restrictions);
    project_filing_calculation(workpaper.world(), &[], &sources, &sender, context, || {
        require_internal(context)?;
        if workpaper.cut() != &oracle.spec.cut {
            return Err(OracleError::CutMismatch);
        }
        match oracle.spec.admission.available_to_decider {
            AvailabilityTime::Unknown => return Err(OracleError::VintageUnspecified),
            AvailabilityTime::Supported(time) if !time.available_by(workpaper.cut().at()) => {
                return Err(OracleError::AvailabilityLookahead);
            }
            AvailabilityTime::Supported(_) => {}
        }
        if oracle.spec.admission.sequence > workpaper.cut().sequence() {
            return Err(OracleError::AvailabilityLookahead);
        }
        let view = workpaper.calculate_inside_guard()?;
        let report = compare(view.receipt(), view.identity(), oracle)?;
        let mut fingerprint = Encoder::new(b"fpline.ratebase.workpaper-conformance/1\0");
        fingerprint.digest(view.fingerprint());
        fingerprint.digest(report.fingerprint());
        Ok(WorkpaperConformance {
            workpaper: workpaper.clone(),
            oracle: oracle.clone(),
            sender: sender.clone(),
            view: WorkpaperConformanceView {
                workpaper: view,
                report,
                fingerprint: fingerprint.finish(),
            },
        })
    })
}
impl WorkpaperConformance {
    pub fn project(
        &self,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<WorkpaperConformanceView, OracleError>>, ClaimError> {
        let mut sources = self.workpaper.source_restrictions();
        sources.push(&self.oracle.spec.admission.restrictions);
        project_filing_calculation(
            self.workpaper.world(),
            &[],
            &sources,
            &self.sender,
            context,
            || {
                require_internal(context)?;
                Ok(self.view.clone())
            },
        )
    }
}
fn require_internal(context: &ViewContext<'_>) -> Result<(), OracleError> {
    if !matches!(context.usage.venue, DisclosureVenue::Internal(_)) {
        return Err(OracleError::Invalid(
            "workpaper conformance requires internal disclosure",
        ));
    }
    Ok(())
}
