//! BD-086: `KA-RB-GAS` NGA §5 staff earned-equity ROE replay engine (stage `replay`, kind K, class `record`).
//!
//! Replays FERC staff's earned-equity ROE calculations from the six public NGA §5
//! order appendices (12 pipeline-years: Columbia Gulf, Iroquois, Empire, Tuscarora
//! 2013–2014; WIC, NGPL 2014–2015) using exact rational arithmetic and explicit
//! per-appendix rounding rules.
//!
//! Binding invariants:
//! - Metric separation (G-FA-8 / C-11): strictly `ReturnMetric::EarnedEquityReturn`,
//!   never comparable with BD-085's `ReturnMetric::ReturnOnRateBase` (`FPLINE-REF-103`).
//! - Pre-comparison freeze (§51.3): all 12 cards are frozen and reviewed before
//!   comparison opens; editing a card yields a new version without altering prior runs.
//! - Honest denominators (B7 D-11 / §52.3): always reports both `matched / 12` and
//!   `matched / supported`, keeping unresolved cases (including both NGPL years) in
//!   the all-cases denominator.
//! - Never claims "staff-comparable" before BD-119 passes; refuses unquoted
//!   `over-earning` (`FPLINE-REF-618`) and unauthorized public real-pipeline names
//!   (`FPLINE-REF-346`) and unregistered tolerances (`FPLINE-REF-187`).
//! - Independent C2/C3 attribution qualification (PR2 BDF-059/BDF-061): unqualified
//!   attribution withholds only the attribution badge without erasing staff replay rows
//!   or shrinking the 12-case denominator.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_claim::SourceSha256;
use fpline_time::Instant;
use fpline_units::{Digest, Rational, RoundingMode, hash};

use crate::ror_interval::ReturnMetric;

pub const KA_RB_GAS_GATE_ID: &str = "KA-RB-GAS";
pub const KA_RB_GAS_STAGE: &str = "replay";
pub const KA_RB_GAS_CLAIM_KIND: &str = "K";
pub const KA_RB_GAS_CLASS: &str = "record";
pub const KA_RB_GAS_DETERMINISM: &str = "Exact";
pub const CANONICAL_NGA_S5_CASE_COUNT: usize = 12;
pub const ORACLE_CLASS_STAFF_APPENDICES: u8 = 3;

/// Provenance tag ensuring synthetic unit fixtures are never misrepresented as BD-064 authentic captures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceOrigin {
    AuthenticCapturedBd064,
    SyntheticUnitFixture,
}

impl EvidenceOrigin {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AuthenticCapturedBd064 => "authentic_captured_bd064",
            Self::SyntheticUnitFixture => "synthetic_unit_fixture",
        }
    }
}

/// Typed errors and refusals for `KA-RB-GAS` replay.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StaffRoeError {
    /// `FPLINE-REF-103`: conflated `EarnedEquityReturn` with `ReturnOnRateBase` (G-FA-8).
    MetricBasisMismatch,
    /// `FPLINE-REF-187`: tolerance row is missing or unregistered.
    ToleranceUnregistered(&'static str),
    /// `FPLINE-REF-618`: banned wording (e.g. unquoted `over-earning` or premature `staff-comparable`).
    BannedWording { phrase: &'static str },
    /// `FPLINE-REF-346`: real pipeline name rendered in a public export without an `odr_` ruling.
    RealPipelineNamed { pipeline: String },
    /// `FPLINE-REF-247`: pinned oracle manifest or frozen card bundle digest verification failed.
    IntegrityMismatch(&'static str),
    /// Comparison timestamp precedes card freeze timestamp (anti-fitting guard, §51.3).
    CompareBeforeFreeze,
    /// Cohort must contain all 12 registered pipeline-years with unique IDs and (CID, year).
    CohortCountMismatch { expected: usize, observed: usize },
    /// Exact rational arithmetic overflow or division by non-positive equity base.
    Arithmetic(&'static str),
    /// Structural validation error on input record.
    Invalid(&'static str),
}

impl StaffRoeError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::MetricBasisMismatch => Some(103),
            Self::ToleranceUnregistered(_) => Some(187),
            Self::IntegrityMismatch(_) => Some(247),
            Self::RealPipelineNamed { .. } => Some(346),
            Self::BannedWording { .. } => Some(618),
            Self::CompareBeforeFreeze
            | Self::CohortCountMismatch { .. }
            | Self::Arithmetic(_)
            | Self::Invalid(_) => None,
        }
    }

    pub const fn refusal_title(&self) -> Option<&'static str> {
        match self {
            Self::MetricBasisMismatch => Some("SupportMismatch"),
            Self::ToleranceUnregistered(_) => Some("ToleranceUnregistered"),
            Self::IntegrityMismatch(_) => Some("ReparseMismatch"),
            Self::RealPipelineNamed { .. } => Some("RealPipelineNamed"),
            Self::BannedWording { .. } => Some("BannedWording"),
            _ => None,
        }
    }
}

impl fmt::Display for StaffRoeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MetricBasisMismatch => write!(
                f,
                "FPLINE-REF-103 SupportMismatch: KA-RB-GAS EarnedEquityReturn cannot be conflated with BD-085 ReturnOnRateBase"
            ),
            Self::ToleranceUnregistered(msg) => {
                write!(f, "FPLINE-REF-187 ToleranceUnregistered: {msg}")
            }
            Self::BannedWording { phrase } => {
                write!(f, "FPLINE-REF-618 BannedWording: forbidden phrase `{phrase}`")
            }
            Self::RealPipelineNamed { pipeline } => write!(
                f,
                "FPLINE-REF-346 RealPipelineNamed: real pipeline `{pipeline}` requires odr_ ruling for public export"
            ),
            Self::IntegrityMismatch(msg) => write!(f, "FPLINE-REF-247 ReparseMismatch: {msg}"),
            Self::CompareBeforeFreeze => {
                write!(f, "KA-RB-GAS compare step precedes card freeze timestamp")
            }
            Self::CohortCountMismatch { expected, observed } => write!(
                f,
                "KA-RB-GAS cohort requires {expected} registered pipeline-years, observed {observed}"
            ),
            Self::Arithmetic(msg) => write!(f, "KA-RB-GAS exact arithmetic error: {msg}"),
            Self::Invalid(msg) => write!(f, "invalid KA-RB-GAS input: {msg}"),
        }
    }
}

impl std::error::Error for StaffRoeError {}

/// G-FA-8 guard: assert a metric is `EarnedEquityReturn`, refusing `ReturnOnRateBase` (`FPLINE-REF-103`).
pub fn require_earned_equity_basis(metric: ReturnMetric) -> Result<(), StaffRoeError> {
    if metric != ReturnMetric::EarnedEquityReturn {
        return Err(StaffRoeError::MetricBasisMismatch);
    }
    Ok(())
}

/// G-FA-8 guard: refuse any direct comparison between `EarnedEquityReturn` and `ReturnOnRateBase`.
pub fn check_comparable_return_metrics(
    lhs: ReturnMetric,
    rhs: ReturnMetric,
) -> Result<(), StaffRoeError> {
    if lhs != rhs {
        return Err(StaffRoeError::MetricBasisMismatch);
    }
    Ok(())
}

fn nonzero(d: Digest) -> bool {
    d.as_bytes().iter().any(|b| *b != 0)
}

fn nonempty(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(char::is_control)
}

fn put_str(buf: &mut Vec<u8>, s: &str) {
    buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
}

fn put_rat(buf: &mut Vec<u8>, r: Rational) {
    buf.extend_from_slice(&r.numerator().to_le_bytes());
    buf.extend_from_slice(&r.denominator().to_le_bytes());
}

fn rounding_tag(mode: RoundingMode) -> u8 {
    match mode {
        RoundingMode::Exact => 1,
        RoundingMode::TowardZero => 2,
        RoundingMode::AwayFromZero => 3,
        RoundingMode::Floor => 4,
        RoundingMode::Ceiling => 5,
        RoundingMode::HalfUp => 6,
        RoundingMode::HalfDown => 7,
        RoundingMode::HalfEven => 8,
        RoundingMode::HalfAwayFromZero => 9,
        RoundingMode::HalfTowardZero => 10,
    }
}

/// Registered display-precision tolerance row (`INV-COUP-05`; literal tolerances are refused with 187).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DisplayPrecisionTolerance {
    pub tolerance_id: String,
    pub registry_row_digest: Digest,
    /// Display tenths of a percentage point (must be 0 for exact display-precision equality at 0.1 pp).
    pub max_abs_display_residual_tenths_pp: i64,
}

impl DisplayPrecisionTolerance {
    pub fn new(
        tolerance_id: impl Into<String>,
        registry_row_digest: Digest,
        max_abs_display_residual_tenths_pp: i64,
    ) -> Result<Self, StaffRoeError> {
        let tolerance_id = tolerance_id.into();
        if !nonempty(&tolerance_id) || !tolerance_id.starts_with("TOL-") || tolerance_id.len() <= 4 {
            return Err(StaffRoeError::ToleranceUnregistered(
                "tolerance_id must reference a registered TOL-* row",
            ));
        }
        if !nonzero(registry_row_digest) {
            return Err(StaffRoeError::ToleranceUnregistered(
                "tolerance registry_row_digest must be non-zero",
            ));
        }
        if max_abs_display_residual_tenths_pp < 0 {
            return Err(StaffRoeError::ToleranceUnregistered(
                "display residual tolerance must be non-negative",
            ));
        }
        Ok(Self {
            tolerance_id,
            registry_row_digest,
            max_abs_display_residual_tenths_pp,
        })
    }

    pub fn validate(&self) -> Result<(), StaffRoeError> {
        if !nonempty(&self.tolerance_id)
            || !self.tolerance_id.starts_with("TOL-")
            || self.tolerance_id.len() <= 4
            || !nonzero(self.registry_row_digest)
            || self.max_abs_display_residual_tenths_pp < 0
        {
            return Err(StaffRoeError::ToleranceUnregistered(
                "unregistered or literal tolerance refused (INV-COUP-05)",
            ));
        }
        Ok(())
    }
}

/// Supported reason why an appendix case cannot be replayed from disclosed inputs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnresolvedReason {
    InputNotDisclosed,
    AppendixTermAmbiguous,
}

impl UnresolvedReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InputNotDisclosed => "input_not_disclosed",
            Self::AppendixTermAmbiguous => "appendix_term_ambiguous",
        }
    }
}

/// Pinned appendix target expectation: displayed tenths of a percentage point (e.g. `143` = `14.3%`)
/// or a documented unresolved status (e.g. NGPL 2014/2015).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CaseExpectation {
    DisplayedTenthsPp(i64),
    Unresolved(UnresolvedReason),
}

/// One registered pipeline-year entry in BD-064's pinned oracle manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StaffRoeCaseTarget {
    pub case_id: String,
    pub pipeline_name: String,
    pub public_alias: String,
    pub cid: String,
    pub year: i32,
    pub docket: String,
    pub order_locator: String,
    pub order_vintage: String,
    pub appendix_page_row: String,
    pub source_sha256: SourceSha256,
    pub expected: CaseExpectation,
}

impl StaffRoeCaseTarget {
    fn validate(&self) -> Result<(), StaffRoeError> {
        for s in [
            &self.case_id,
            &self.pipeline_name,
            &self.public_alias,
            &self.cid,
            &self.docket,
            &self.order_locator,
            &self.order_vintage,
            &self.appendix_page_row,
        ] {
            if !nonempty(s) {
                return Err(StaffRoeError::Invalid("case target contains empty or invalid text"));
            }
        }
        if self.public_alias.eq_ignore_ascii_case(&self.pipeline_name) {
            return Err(StaffRoeError::Invalid(
                "public_alias must be an unnamed ID distinct from pipeline_name",
            ));
        }
        if !(2010..=2030).contains(&self.year) {
            return Err(StaffRoeError::Invalid("case target year out of bounds"));
        }
        if self.source_sha256.as_bytes() == &[0; 32] {
            return Err(StaffRoeError::Invalid("case target source_sha256 must be non-zero"));
        }
        Ok(())
    }

    fn encode_into(&self, buf: &mut Vec<u8>) {
        for s in [
            &self.case_id,
            &self.pipeline_name,
            &self.public_alias,
            &self.cid,
            &self.docket,
            &self.order_locator,
            &self.order_vintage,
            &self.appendix_page_row,
        ] {
            put_str(buf, s);
        }
        buf.extend_from_slice(&self.year.to_le_bytes());
        buf.extend_from_slice(self.source_sha256.as_bytes());
        match self.expected {
            CaseExpectation::DisplayedTenthsPp(t) => {
                buf.push(1);
                buf.extend_from_slice(&t.to_le_bytes());
            }
            CaseExpectation::Unresolved(r) => {
                buf.push(2);
                put_str(buf, r.as_str());
            }
        }
    }
}

/// Pinned oracle-class-3 manifest covering all 12 NGA §5 staff-appendix pipeline-years.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StaffRoeOracleManifest {
    pub oracle_id: String,
    pub oracle_class: u8,
    pub captured_by: String,
    pub reviewer: String,
    pub evidence_origin: EvidenceOrigin,
    pub cases: BTreeMap<String, StaffRoeCaseTarget>,
    pub manifest_digest: Digest,
}

impl StaffRoeOracleManifest {
    pub fn from_cases(
        oracle_id: impl Into<String>,
        captured_by: impl Into<String>,
        reviewer: impl Into<String>,
        evidence_origin: EvidenceOrigin,
        cases: Vec<StaffRoeCaseTarget>,
    ) -> Result<Self, StaffRoeError> {
        let oracle_id = oracle_id.into();
        let captured_by = captured_by.into();
        let reviewer = reviewer.into();
        if !nonempty(&oracle_id) || !nonempty(&captured_by) || !nonempty(&reviewer) {
            return Err(StaffRoeError::Invalid("oracle metadata fields must be non-empty"));
        }
        if captured_by == reviewer {
            return Err(StaffRoeError::Invalid(
                "oracle capture reviewer must be distinct from capturer",
            ));
        }
        if cases.len() != CANONICAL_NGA_S5_CASE_COUNT {
            return Err(StaffRoeError::CohortCountMismatch {
                expected: CANONICAL_NGA_S5_CASE_COUNT,
                observed: cases.len(),
            });
        }
        let mut by_id = BTreeMap::new();
        let mut cid_years = BTreeSet::new();
        for c in cases {
            c.validate()?;
            if !cid_years.insert((c.cid.clone(), c.year))
                || by_id.insert(c.case_id.clone(), c).is_some()
            {
                return Err(StaffRoeError::Invalid(
                    "duplicate case_id or (cid, year) in oracle manifest",
                ));
            }
        }
        let mut draft = Self {
            oracle_id,
            oracle_class: ORACLE_CLASS_STAFF_APPENDICES,
            captured_by,
            reviewer,
            evidence_origin,
            cases: by_id,
            manifest_digest: Digest::from_bytes([0; 32]),
        };
        draft.manifest_digest = draft.compute_digest();
        Ok(draft)
    }

    pub fn compute_digest(&self) -> Digest {
        let mut buf = b"fpline.regscreen.ka_rb_gas.oracle_manifest.v1\0".to_vec();
        put_str(&mut buf, &self.oracle_id);
        buf.push(self.oracle_class);
        put_str(&mut buf, &self.captured_by);
        put_str(&mut buf, &self.reviewer);
        put_str(&mut buf, self.evidence_origin.as_str());
        buf.extend_from_slice(&(self.cases.len() as u64).to_le_bytes());
        for c in self.cases.values() {
            c.encode_into(&mut buf);
        }
        hash(&buf)
    }

    /// Recomputes and verifies the manifest digest (rejects post-pinning edits with 247).
    pub fn verify_integrity(&self) -> Result<(), StaffRoeError> {
        if !nonempty(&self.oracle_id) || !nonempty(&self.captured_by) || !nonempty(&self.reviewer) {
            return Err(StaffRoeError::Invalid(
                "oracle_id, captured_by, and reviewer must be non-empty",
            ));
        }
        if self.oracle_class != ORACLE_CLASS_STAFF_APPENDICES {
            return Err(StaffRoeError::Invalid("KA-RB-GAS oracle_class must be 3"));
        }
        if self.captured_by == self.reviewer {
            return Err(StaffRoeError::Invalid("oracle reviewer must differ from capturer"));
        }
        if self.cases.len() != CANONICAL_NGA_S5_CASE_COUNT {
            return Err(StaffRoeError::CohortCountMismatch {
                expected: CANONICAL_NGA_S5_CASE_COUNT,
                observed: self.cases.len(),
            });
        }
        let mut seen_keys = BTreeSet::new();
        for (key, c) in &self.cases {
            if key != &c.case_id {
                return Err(StaffRoeError::Invalid("manifest map key disagrees with case_id"));
            }
            c.validate()?;
            if !seen_keys.insert((c.cid.as_str(), c.year)) {
                return Err(StaffRoeError::Invalid("duplicate (cid, year) in manifest"));
            }
        }
        if self.compute_digest() != self.manifest_digest {
            return Err(StaffRoeError::IntegrityMismatch(
                "pinned oracle manifest was modified after capture",
            ));
        }
        Ok(())
    }
}

/// Optional independent C2/C3 attribution qualification check (PR2 BDF-059/BDF-061).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct C2C3AttributionCheck {
    pub concept_id: String,
    pub balance_sheet_locator: Option<String>,
    pub expected_vintage: String,
    pub actual_vintage: String,
    pub independent_support_sha256: Option<SourceSha256>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AttributionStatus {
    NotLinked,
    Qualified { concept_id: String },
    Withheld { concept_id: String, reason: &'static str },
}

impl C2C3AttributionCheck {
    pub fn evaluate(&self) -> AttributionStatus {
        if !nonempty(&self.concept_id) {
            return AttributionStatus::Withheld {
                concept_id: self.concept_id.clone(),
                reason: "missing_bd055_concept_id",
            };
        }
        if self
            .balance_sheet_locator
            .as_deref()
            .is_none_or(|s| !nonempty(s))
        {
            return AttributionStatus::Withheld {
                concept_id: self.concept_id.clone(),
                reason: "missing_balance_sheet_locator",
            };
        }
        if !nonempty(&self.expected_vintage)
            || !nonempty(&self.actual_vintage)
            || self.expected_vintage != self.actual_vintage
        {
            return AttributionStatus::Withheld {
                concept_id: self.concept_id.clone(),
                reason: "vintage_mismatch",
            };
        }
        if self
            .independent_support_sha256
            .is_none_or(|sha| sha.as_bytes() == &[0; 32])
        {
            return AttributionStatus::Withheld {
                concept_id: self.concept_id.clone(),
                reason: "missing_independent_support_coverage",
            };
        }
        AttributionStatus::Qualified {
            concept_id: self.concept_id.clone(),
        }
    }

    fn encode_into(&self, buf: &mut Vec<u8>) {
        put_str(buf, &self.concept_id);
        match &self.balance_sheet_locator {
            Some(loc) => {
                buf.push(1);
                put_str(buf, loc);
            }
            None => buf.push(0),
        }
        put_str(buf, &self.expected_vintage);
        put_str(buf, &self.actual_vintage);
        match self.independent_support_sha256 {
            Some(sha) => {
                buf.push(1);
                buf.extend_from_slice(sha.as_bytes());
            }
            None => buf.push(0),
        }
    }
}

/// Disclosed appendix inputs or documented undisclosed-input status.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StaffRoeInputs {
    Supported {
        /// Applicable operating income before debt return, in `dollar_scale_factor` currency units.
        operating_income: Rational,
        /// Additional appendix-stated tax or other operating-income adjustment (signed).
        tax_and_other_adjustment: Rational,
        /// Adjusted rate base in `dollar_scale_factor` currency units (> 0).
        rate_base: Rational,
        /// Debt capital share as exact fraction in `[0, 1)`.
        debt_share: Rational,
        /// Embedded cost of debt as exact fraction (e.g. `55/1000` for 5.5%).
        debt_cost: Rational,
        /// Equity capital share as exact fraction in `(0, 1]` (`debt_share + equity_share == 1`).
        equity_share: Rational,
        /// Positive declared currency scale (e.g. `1` = dollars, `1000` = thousands).
        dollar_scale_factor: Rational,
        /// Explicit appendix page/row citation for each disclosed input term.
        citations: BTreeMap<String, String>,
    },
    Undisclosed {
        missing_terms: Vec<String>,
        reason: UnresolvedReason,
    },
}

/// One versioned per-appendix replay recipe card (frozen and reviewed before comparison).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StaffRoeCard {
    pub case_id: String,
    pub version: u32,
    pub metric: ReturnMetric,
    pub rounding_mode: RoundingMode,
    pub author: String,
    pub reviewer: String,
    pub inputs: StaffRoeInputs,
    pub c2_c3_attribution: Option<C2C3AttributionCheck>,
}

impl StaffRoeCard {
    pub fn validate(&self) -> Result<(), StaffRoeError> {
        require_earned_equity_basis(self.metric)?;
        if !nonempty(&self.case_id) || self.version == 0 {
            return Err(StaffRoeError::Invalid("card requires non-empty case_id and version >= 1"));
        }
        if !nonempty(&self.author) || !nonempty(&self.reviewer) || self.author == self.reviewer {
            return Err(StaffRoeError::Invalid(
                "card requires distinct non-empty author and reviewer",
            ));
        }
        match &self.inputs {
            StaffRoeInputs::Supported {
                rate_base,
                debt_share,
                debt_cost,
                equity_share,
                dollar_scale_factor,
                citations,
                ..
            } => {
                if rate_base.numerator() <= 0 {
                    return Err(StaffRoeError::Arithmetic("rate_base must be strictly positive"));
                }
                if equity_share.numerator() <= 0 || debt_share.numerator() < 0 {
                    return Err(StaffRoeError::Invalid("invalid capital structure shares"));
                }
                if debt_cost.numerator() < 0 {
                    return Err(StaffRoeError::Invalid("debt_cost must be non-negative"));
                }
                let share_sum = debt_share
                    .checked_add(*equity_share)
                    .map_err(|_| StaffRoeError::Arithmetic("capital share sum overflow"))?;
                if share_sum != Rational::ONE {
                    return Err(StaffRoeError::Invalid(
                        "debt_share + equity_share must equal exactly 1",
                    ));
                }
                if dollar_scale_factor.numerator() <= 0 {
                    return Err(StaffRoeError::Invalid("dollar_scale_factor must be positive"));
                }
                if citations.is_empty() || citations.len() > 64 {
                    return Err(StaffRoeError::Invalid(
                        "supported replay card requires 1..=64 appendix page/row citations",
                    ));
                }
                for (k, v) in citations {
                    if !nonempty(k) || !nonempty(v) {
                        return Err(StaffRoeError::Invalid(
                            "appendix citation keys and values must be bounded non-empty text",
                        ));
                    }
                }
            }
            StaffRoeInputs::Undisclosed { missing_terms, .. } => {
                if missing_terms.is_empty() || missing_terms.len() > 64 {
                    return Err(StaffRoeError::Invalid(
                        "undisclosed replay card must list 1..=64 missing terms",
                    ));
                }
                for term in missing_terms {
                    if !nonempty(term) {
                        return Err(StaffRoeError::Invalid(
                            "missing_terms entries must be bounded non-empty text",
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    pub fn card_digest(&self) -> Digest {
        let mut buf = b"fpline.regscreen.ka_rb_gas.card.v1\0".to_vec();
        put_str(&mut buf, &self.case_id);
        buf.extend_from_slice(&self.version.to_le_bytes());
        buf.push(match self.metric {
            ReturnMetric::ReturnOnRateBase => 1,
            ReturnMetric::EarnedEquityReturn => 2,
        });
        buf.push(rounding_tag(self.rounding_mode));
        put_str(&mut buf, &self.author);
        put_str(&mut buf, &self.reviewer);
        match &self.inputs {
            StaffRoeInputs::Supported {
                operating_income,
                tax_and_other_adjustment,
                rate_base,
                debt_share,
                debt_cost,
                equity_share,
                dollar_scale_factor,
                citations,
            } => {
                buf.push(1);
                put_rat(&mut buf, *operating_income);
                put_rat(&mut buf, *tax_and_other_adjustment);
                put_rat(&mut buf, *rate_base);
                put_rat(&mut buf, *debt_share);
                put_rat(&mut buf, *debt_cost);
                put_rat(&mut buf, *equity_share);
                put_rat(&mut buf, *dollar_scale_factor);
                buf.extend_from_slice(&(citations.len() as u64).to_le_bytes());
                for (k, v) in citations {
                    put_str(&mut buf, k);
                    put_str(&mut buf, v);
                }
            }
            StaffRoeInputs::Undisclosed { missing_terms, reason } => {
                buf.push(2);
                put_str(&mut buf, reason.as_str());
                buf.extend_from_slice(&(missing_terms.len() as u64).to_le_bytes());
                for t in missing_terms {
                    put_str(&mut buf, t);
                }
            }
        }
        match &self.c2_c3_attribution {
            Some(c) => {
                buf.push(1);
                c.encode_into(&mut buf);
            }
            None => buf.push(0),
        }
        hash(&buf)
    }

    /// Exact earned-equity ROE as a dimensionless fraction and percentage points (unrounded + rounded).
    pub fn compute_roe(&self) -> Result<Option<(Rational, Rational, i64)>, StaffRoeError> {
        self.validate()?;
        let StaffRoeInputs::Supported {
            operating_income,
            tax_and_other_adjustment,
            rate_base,
            debt_share,
            debt_cost,
            equity_share,
            ..
        } = &self.inputs
        else {
            return Ok(None);
        };
        let adj_income = operating_income
            .checked_add(*tax_and_other_adjustment)
            .map_err(|_| StaffRoeError::Arithmetic("adjusted operating income overflow"))?;
        let debt_base = rate_base
            .checked_mul(*debt_share)
            .map_err(|_| StaffRoeError::Arithmetic("debt base overflow"))?;
        let debt_return = debt_base
            .checked_mul(*debt_cost)
            .map_err(|_| StaffRoeError::Arithmetic("debt return overflow"))?;
        let equity_income = adj_income
            .checked_sub(debt_return)
            .map_err(|_| StaffRoeError::Arithmetic("equity income subtraction overflow"))?;
        let equity_base = rate_base
            .checked_mul(*equity_share)
            .map_err(|_| StaffRoeError::Arithmetic("equity base overflow"))?;
        if equity_base.numerator() <= 0 {
            return Err(StaffRoeError::Arithmetic("equity base must be positive"));
        }
        let roe_fraction = equity_income
            .checked_div(equity_base)
            .map_err(|_| StaffRoeError::Arithmetic("equity ROE division overflow"))?;
        let roe_percent = roe_fraction
            .checked_mul(Rational::from_integer(100))
            .map_err(|_| StaffRoeError::Arithmetic("percentage scaling overflow"))?;
        let rounded = roe_percent
            .round_scaled(1, self.rounding_mode)
            .map_err(|_| StaffRoeError::Arithmetic("display tenth rounding overflow"))?;
        let tenths = i64::try_from(rounded.value)
            .map_err(|_| StaffRoeError::Arithmetic("rounded tenths outside i64"))?;
        Ok(Some((roe_fraction, roe_percent, tenths)))
    }
}

/// Pre-comparison frozen bundle of all 12 recipe cards (`FIX-KA-RB-GAS-cards`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrozenCardBundle {
    pub frozen_at: Instant,
    pub cards: BTreeMap<String, StaffRoeCard>,
    pub bundle_digest: Digest,
}

impl FrozenCardBundle {
    pub fn freeze(frozen_at: Instant, cards: Vec<StaffRoeCard>) -> Result<Self, StaffRoeError> {
        if cards.len() != CANONICAL_NGA_S5_CASE_COUNT {
            return Err(StaffRoeError::CohortCountMismatch {
                expected: CANONICAL_NGA_S5_CASE_COUNT,
                observed: cards.len(),
            });
        }
        let mut by_id = BTreeMap::new();
        for card in cards {
            card.validate()?;
            if by_id.insert(card.case_id.clone(), card).is_some() {
                return Err(StaffRoeError::Invalid("duplicate case_id in frozen card bundle"));
            }
        }
        let mut draft = Self {
            frozen_at,
            cards: by_id,
            bundle_digest: Digest::from_bytes([0; 32]),
        };
        draft.bundle_digest = draft.compute_digest();
        Ok(draft)
    }

    pub fn compute_digest(&self) -> Digest {
        let mut buf = b"fpline.regscreen.ka_rb_gas.frozen_bundle.v1\0".to_vec();
        buf.extend_from_slice(&self.frozen_at.unix_seconds().to_le_bytes());
        buf.extend_from_slice(&(self.cards.len() as u64).to_le_bytes());
        for (id, card) in &self.cards {
            put_str(&mut buf, id);
            buf.extend_from_slice(card.card_digest().as_bytes());
        }
        hash(&buf)
    }

    pub fn verify_integrity(&self) -> Result<(), StaffRoeError> {
        if self.cards.len() != CANONICAL_NGA_S5_CASE_COUNT {
            return Err(StaffRoeError::CohortCountMismatch {
                expected: CANONICAL_NGA_S5_CASE_COUNT,
                observed: self.cards.len(),
            });
        }
        for (key, card) in &self.cards {
            if key != &card.case_id {
                return Err(StaffRoeError::Invalid("card bundle map key disagrees with case_id"));
            }
            card.validate()?;
        }
        if self.compute_digest() != self.bundle_digest {
            return Err(StaffRoeError::IntegrityMismatch(
                "frozen card bundle was edited after freeze without creating a new version",
            ));
        }
        Ok(())
    }
}

/// Measured disposition of a single appendix case.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CaseOutcome {
    Match {
        recomputed_pct: Rational,
        recomputed_display_tenths_pp: i64,
        expected_display_tenths_pp: i64,
        unrounded_residual_pp: Rational,
        display_residual_tenths_pp: i64,
    },
    Mismatch {
        recomputed_pct: Rational,
        recomputed_display_tenths_pp: i64,
        expected_display_tenths_pp: i64,
        unrounded_residual_pp: Rational,
        display_residual_tenths_pp: i64,
    },
    Unresolved {
        reason: UnresolvedReason,
    },
}

/// Per-case replay record retained inside `KaResult`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaseReplayRecord {
    pub case_id: String,
    pub pipeline_name: String,
    pub public_alias: String,
    pub cid: String,
    pub year: i32,
    pub docket: String,
    pub card_version: u32,
    pub card_digest: Digest,
    pub rounding_mode: RoundingMode,
    pub outcome: CaseOutcome,
    pub attribution_status: AttributionStatus,
}

/// Rendering audience controlling `OPEN-NAMING-PUBLIC` enforcement (`FPLINE-REF-346`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RenderAudience {
    Internal,
    Public { naming_odr: Option<String> },
}

/// Complete §51.10 `record`-class run result for `KA-RB-GAS` stage `replay`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KaResult {
    pub gate_id: &'static str,
    pub stage: &'static str,
    pub claim_kind: &'static str,
    pub gate_class: &'static str,
    pub determinism_class: &'static str,
    pub metric: ReturnMetric,
    /// Structural guard: ALWAYS `false` before BD-119 passes.
    pub staff_comparable_claim: bool,
    pub evidence_origin: EvidenceOrigin,
    pub anchor_id: String,
    pub anchor_digest: Digest,
    pub oracle_id: String,
    pub oracle_manifest_digest: Digest,
    pub prerequisite_witnesses: Vec<Digest>,
    pub frozen_cards_digest: Digest,
    pub frozen_at: Instant,
    pub compared_at: Instant,
    pub tolerance_id: String,
    pub tolerance_row_digest: Digest,
    pub matched: usize,
    pub mismatched: usize,
    pub unresolved: usize,
    pub denominator_all: usize,
    pub denominator_supported: usize,
    pub cases: BTreeMap<String, CaseReplayRecord>,
    pub result_digest: Digest,
}

impl KaResult {
    /// Enforce G-FA-8 before comparing this replay output against any other return metric.
    pub fn check_comparable_with(&self, other_metric: ReturnMetric) -> Result<(), StaffRoeError> {
        check_comparable_return_metrics(self.metric, other_metric)
    }

    /// Render a deterministic summary while enforcing `FPLINE-REF-618` (banned wording)
    /// and `FPLINE-REF-346` (`OPEN-NAMING-PUBLIC` unnamed IDs on public exports).
    pub fn render_summary(
        &self,
        audience: RenderAudience,
        extra_note: Option<&str>,
    ) -> Result<String, StaffRoeError> {
        if let Some(note) = extra_note {
            check_banned_wording(note)?;
        }
        let allow_real_names = match &audience {
            RenderAudience::Internal => true,
            RenderAudience::Public { naming_odr } => naming_odr
                .as_deref()
                .is_some_and(|id| id.starts_with("odr_") && id.len() > 4),
        };
        let mut lines = Vec::with_capacity(self.cases.len() + 3);
        lines.push(format!(
            "KA-RB-GAS replay (record, {}): matched={}/{} all, {}/{} supported, mismatched={}, unresolved={}",
            self.evidence_origin.as_str(),
            self.matched,
            self.denominator_all,
            self.matched,
            self.denominator_supported,
            self.mismatched,
            self.unresolved
        ));
        for rec in self.cases.values() {
            let label = if allow_real_names {
                rec.pipeline_name.as_str()
            } else {
                rec.public_alias.as_str()
            };
            let status = match &rec.outcome {
                CaseOutcome::Match {
                    recomputed_display_tenths_pp,
                    ..
                } => format!("matches at display precision ({})", format_tenths(*recomputed_display_tenths_pp)),
                CaseOutcome::Mismatch {
                    recomputed_display_tenths_pp,
                    expected_display_tenths_pp,
                    display_residual_tenths_pp,
                    ..
                } => format!(
                    "mismatch: recomputed={} displayed={} residual={}",
                    format_tenths(*recomputed_display_tenths_pp),
                    format_tenths(*expected_display_tenths_pp),
                    format_signed_tenths(*display_residual_tenths_pp)
                ),
                CaseOutcome::Unresolved { reason } => {
                    format!("unresolved on the disclosed inputs ({})", reason.as_str())
                }
            };
            lines.push(format!("  {} [{}]: {}", label, rec.year, status));
        }
        if let Some(note) = extra_note {
            lines.push(format!("note: {note}"));
        }
        let rendered = lines.join("\n");
        check_banned_wording(&rendered)?;
        if !allow_real_names {
            self.validate_public_export_text(&rendered, None)?;
        }
        Ok(rendered)
    }

    /// Reject any public export text that leaks a real pipeline name without an `odr_` decision (`346`).
    pub fn validate_public_export_text(
        &self,
        text: &str,
        naming_odr: Option<&str>,
    ) -> Result<(), StaffRoeError> {
        check_banned_wording(text)?;
        if naming_odr.is_some_and(|id| id.starts_with("odr_") && id.len() > 4) {
            return Ok(());
        }
        let lower = text.to_ascii_lowercase();
        for rec in self.cases.values() {
            let needle = rec.pipeline_name.to_ascii_lowercase();
            if contains_identifier_word(&lower, &needle) {
                return Err(StaffRoeError::RealPipelineNamed {
                    pipeline: rec.pipeline_name.clone(),
                });
            }
        }
        Ok(())
    }
}

/// ASCII alphanumeric word-boundary matcher so short pipeline names (e.g. `"WIC"`)
/// reject `"WIC"`, `"(WIC)"`, `"WIC's"`, and `"WIC-2014"` without false-positiving
/// on unrelated English words such as `"twice"` or `"switching"`.
fn contains_identifier_word(haystack_lower: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return false;
    }
    let hb = haystack_lower.as_bytes();
    let nlen = needle_lower.len();
    let mut start = 0;
    while let Some(rel) = haystack_lower[start..].find(needle_lower) {
        let pos = start + rel;
        let end = pos + nlen;
        let left_ok = pos == 0 || !hb[pos - 1].is_ascii_alphanumeric();
        let right_ok = end == hb.len() || !hb[end].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        start = pos + 1;
    }
    false
}

/// Detect unquoted banned wording (`over-earning`, `overearning`, `over-earned`, `staff-comparable`)
/// across any context class (`FPLINE-REF-618`). Quoted text inside `"..."` is treated as citation only.
pub fn check_banned_wording(text: &str) -> Result<(), StaffRoeError> {
    // Only strip balanced double-quoted spans on a single line; an unclosed quote stays unquoted.
    let mut unquoted = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '"' {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == '"' || c == '\n') {
                if chars[i + 1 + rel_end] == '"' {
                    unquoted.push(' ');
                    i = i + 2 + rel_end;
                    continue;
                }
            }
        }
        unquoted.push(chars[i]);
        i += 1;
    }
    let lower = unquoted.to_ascii_lowercase();
    for phrase in [
        "over-earning",
        "over earning",
        "over\u{2013}earning",
        "over\u{2014}earning",
        "overearning",
        "over-earned",
        "over earned",
        "over\u{2013}earned",
        "over\u{2014}earned",
        "overearned",
        "staff-comparable",
        "staff comparable",
        "staff\u{2013}comparable",
        "staff\u{2014}comparable",
    ] {
        if lower.contains(phrase) {
            return Err(StaffRoeError::BannedWording { phrase });
        }
    }
    Ok(())
}

fn format_tenths(tenths: i64) -> String {
    let sign = if tenths < 0 { "-" } else { "" };
    let abs = tenths.unsigned_abs();
    format!("{sign}{}.{}%", abs / 10, abs % 10)
}

fn format_signed_tenths(tenths: i64) -> String {
    let sign = if tenths < 0 { "-" } else { "+" };
    let abs = tenths.unsigned_abs();
    format!("{sign}{}.{} pp", abs / 10, abs % 10)
}

/// Pure deterministic `KA-RB-GAS` stage-`replay` entrypoint (`fpline_regscreen::recipes::staff_roe_replay::run`).
pub fn run(
    anchor_id: &str,
    anchor_digest: Digest,
    compared_at: Instant,
    manifest: &StaffRoeOracleManifest,
    cards: &FrozenCardBundle,
    tolerance: &DisplayPrecisionTolerance,
) -> Result<KaResult, StaffRoeError> {
    if !anchor_id.starts_with("anc_") || anchor_id.len() <= 4 || !nonzero(anchor_digest) {
        return Err(StaffRoeError::Invalid(
            "replay requires a valid non-zero anchor_id (`anc_*`) and anchor_digest",
        ));
    }
    manifest.verify_integrity()?;
    cards.verify_integrity()?;
    tolerance.validate()?;
    if compared_at < cards.frozen_at {
        return Err(StaffRoeError::CompareBeforeFreeze);
    }

    let mut out_cases = BTreeMap::new();
    let mut matched = 0usize;
    let mut mismatched = 0usize;
    let mut unresolved = 0usize;

    for (case_id, target) in &manifest.cases {
        let Some(card) = cards.cards.get(case_id) else {
            return Err(StaffRoeError::Invalid(
                "frozen card bundle case_ids do not match oracle manifest cohort",
            ));
        };
        let attribution_status = match &card.c2_c3_attribution {
            None => AttributionStatus::NotLinked,
            Some(check) => check.evaluate(),
        };
        let outcome = match (card.compute_roe()?, target.expected) {
            (Some((_frac, recomputed_pct, recomputed_tenths)), CaseExpectation::DisplayedTenthsPp(expected_tenths)) => {
                let expected_pct = Rational::from_decimal(i128::from(expected_tenths), 1)
                    .map_err(|_| StaffRoeError::Arithmetic("expected percentage conversion"))?;
                let unrounded_residual_pp = recomputed_pct
                    .checked_sub(expected_pct)
                    .map_err(|_| StaffRoeError::Arithmetic("residual subtraction overflow"))?;
                let display_residual_tenths_pp = recomputed_tenths
                    .checked_sub(expected_tenths)
                    .ok_or(StaffRoeError::Arithmetic("display residual overflow"))?;
                if display_residual_tenths_pp.unsigned_abs()
                    <= tolerance.max_abs_display_residual_tenths_pp.unsigned_abs()
                {
                    matched += 1;
                    CaseOutcome::Match {
                        recomputed_pct,
                        recomputed_display_tenths_pp: recomputed_tenths,
                        expected_display_tenths_pp: expected_tenths,
                        unrounded_residual_pp,
                        display_residual_tenths_pp,
                    }
                } else {
                    mismatched += 1;
                    CaseOutcome::Mismatch {
                        recomputed_pct,
                        recomputed_display_tenths_pp: recomputed_tenths,
                        expected_display_tenths_pp: expected_tenths,
                        unrounded_residual_pp,
                        display_residual_tenths_pp,
                    }
                }
            }
            (None, _) => {
                let reason = match &card.inputs {
                    StaffRoeInputs::Undisclosed { reason, .. } => *reason,
                    StaffRoeInputs::Supported { .. } => UnresolvedReason::InputNotDisclosed,
                };
                unresolved += 1;
                CaseOutcome::Unresolved { reason }
            }
            (Some(_), CaseExpectation::Unresolved(reason)) => {
                unresolved += 1;
                CaseOutcome::Unresolved { reason }
            }
        };
        out_cases.insert(
            case_id.clone(),
            CaseReplayRecord {
                case_id: case_id.clone(),
                pipeline_name: target.pipeline_name.clone(),
                public_alias: target.public_alias.clone(),
                cid: target.cid.clone(),
                year: target.year,
                docket: target.docket.clone(),
                card_version: card.version,
                card_digest: card.card_digest(),
                rounding_mode: card.rounding_mode,
                outcome,
                attribution_status,
            },
        );
    }

    let denominator_all = out_cases.len();
    let denominator_supported = matched + mismatched;

    let mut digest_buf = b"fpline.regscreen.ka_rb_gas.result.v1\0".to_vec();
    put_str(&mut digest_buf, anchor_id);
    digest_buf.extend_from_slice(anchor_digest.as_bytes());
    put_str(&mut digest_buf, &manifest.oracle_id);
    put_str(&mut digest_buf, manifest.evidence_origin.as_str());
    digest_buf.extend_from_slice(manifest.manifest_digest.as_bytes());
    digest_buf.extend_from_slice(cards.bundle_digest.as_bytes());
    put_str(&mut digest_buf, &tolerance.tolerance_id);
    digest_buf.extend_from_slice(tolerance.registry_row_digest.as_bytes());
    digest_buf.extend_from_slice(&(matched as u64).to_le_bytes());
    digest_buf.extend_from_slice(&(mismatched as u64).to_le_bytes());
    digest_buf.extend_from_slice(&(unresolved as u64).to_le_bytes());
    digest_buf.extend_from_slice(&(denominator_all as u64).to_le_bytes());
    digest_buf.extend_from_slice(&(denominator_supported as u64).to_le_bytes());
    for rec in out_cases.values() {
        put_str(&mut digest_buf, &rec.case_id);
        digest_buf.extend_from_slice(rec.card_digest.as_bytes());
        match &rec.outcome {
            CaseOutcome::Match {
                recomputed_display_tenths_pp,
                unrounded_residual_pp,
                display_residual_tenths_pp,
                ..
            } => {
                digest_buf.push(1);
                digest_buf.extend_from_slice(&recomputed_display_tenths_pp.to_le_bytes());
                digest_buf.extend_from_slice(&display_residual_tenths_pp.to_le_bytes());
                put_rat(&mut digest_buf, *unrounded_residual_pp);
            }
            CaseOutcome::Mismatch {
                recomputed_display_tenths_pp,
                unrounded_residual_pp,
                display_residual_tenths_pp,
                ..
            } => {
                digest_buf.push(2);
                digest_buf.extend_from_slice(&recomputed_display_tenths_pp.to_le_bytes());
                digest_buf.extend_from_slice(&display_residual_tenths_pp.to_le_bytes());
                put_rat(&mut digest_buf, *unrounded_residual_pp);
            }
            CaseOutcome::Unresolved { reason } => {
                digest_buf.push(3);
                put_str(&mut digest_buf, reason.as_str());
            }
        }
        match &rec.attribution_status {
            AttributionStatus::NotLinked => digest_buf.push(0),
            AttributionStatus::Qualified { concept_id } => {
                digest_buf.push(1);
                put_str(&mut digest_buf, concept_id);
            }
            AttributionStatus::Withheld { concept_id, reason } => {
                digest_buf.push(2);
                put_str(&mut digest_buf, concept_id);
                put_str(&mut digest_buf, reason);
            }
        }
    }

    Ok(KaResult {
        gate_id: KA_RB_GAS_GATE_ID,
        stage: KA_RB_GAS_STAGE,
        claim_kind: KA_RB_GAS_CLAIM_KIND,
        gate_class: KA_RB_GAS_CLASS,
        determinism_class: KA_RB_GAS_DETERMINISM,
        metric: ReturnMetric::EarnedEquityReturn,
        staff_comparable_claim: false,
        evidence_origin: manifest.evidence_origin,
        anchor_id: anchor_id.to_owned(),
        anchor_digest,
        oracle_id: manifest.oracle_id.clone(),
        oracle_manifest_digest: manifest.manifest_digest,
        prerequisite_witnesses: vec![manifest.manifest_digest],
        frozen_cards_digest: cards.bundle_digest,
        frozen_at: cards.frozen_at,
        compared_at,
        tolerance_id: tolerance.tolerance_id.clone(),
        tolerance_row_digest: tolerance.registry_row_digest,
        matched,
        mismatched,
        unresolved,
        denominator_all,
        denominator_supported,
        cases: out_cases,
        result_digest: hash(&digest_buf),
    })
}
