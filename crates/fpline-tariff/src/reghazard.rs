//! `BD-127` — `RegHazard` (`rhz_`) and the rate-event calendar (§19.2, §19.6, §19.7.2, §19.10).
//!
//! Pure, Cx-free, deterministic Layer K kernel implementing:
//! - Bitemporal `RateCase` (`RC-`) LegalFact records and D-07 proceeding states (§4, §5,
//!   complaint, settlement, 501-G, oil index, oil cost-of-service) consuming `BD-320`'s
//!   anchored operative-rate chronology (`chargeability::OperativeRoute`).
//! - Paired `ComebackPositionEvent` (`pev_`) enforcement (`INV-TRF-04 = INV-CAP-03`,
//!   `FPLINE-REF-151 OrphanRight` at load time if any settlement lacks its comeback `pev_`).
//! - Mandatory `RefundExposureClaim` (`rfd_`) completeness per rate case (§5 cases carry
//!   `RetroactivityKind::ProspectiveOnly` with exact zero retroactive refund; §4 effective
//!   subject-to-refund cases carry an exact `i128` range over `r_final × billing determinants`;
//!   unsupported cases explicitly withhold numeric claims).
//! - Cause-specific hazard intensity `λ_i,c(t) = λ₀,c(t) · exp(β₁·x_excess + β₂·x_shipper
//!   + β₃·x_regime(t)) · (1 − M_i,c(t))` evaluated in exact pure-integer `1e-8` fixed-point
//!   arithmetic (`INV-CORE-13`: zero bare floats in Layer K) strictly as an interval
//!   (`Elicited` or `ModelledUncalibrated` in M1 — never a point estimate, never
//!   silently calibrated before M2 `GATE-TRF-02`, inheriting `screen-only` when resting on an
//!   unqualified CosShadow).
//! - Scoped moratoria (`M_i,c(t) == 1` only for cited barred causes & parties inside the
//!   effective interval; unresolved moratorium scopes are recorded as unresolved with `M = 0`).
//! - Structural separation of owner §4 policy actions (`is_owner_action`: intervention marker
//!   `z_i(t)` + censoring only, never counted as a hazard event, C-16) and `EarnedEquityReturn`
//!   vs total-capital `ReturnOnRateBase` (C-11: ROR proxy never enters `x_excess`).
//! - `FPLINE-REF-221 VintageUnspecified` refusal for multi-vintage queries lacking a vintage or
//!   explicit policy, and `FPLINE-REF-601 SealedTruthAccess` refusal at the Gym sealed-law
//!   authorization boundary.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, Hasher};
use fpline_formats::json::{self, Value as JsonValue};
use fpline_time::CivilDate;

use crate::chargeability::OperativeRoute;

pub mod portfolio;

/// Canonical model tag for M1 uncalibrated/elicited RegHazard evaluations.
pub const REGHAZARD_M1_MODEL_VERSION: &str = "reghazard-m1.v1";

/// Fixed-point unit scale (`1.00000000 == 100_000_000`) for Layer-K exact hazard intensities
/// and probabilities (`INV-CORE-13`: zero bare floating-point types or casts).
pub const RATE_SCALE_E8: u64 = 100_000_000;

/// Basis-point scale (`1.0000 == 10_000`) for covariates and sensitivity coefficients.
pub const BPS_SCALE: i64 = 10_000;

/// Format an `e8`-scaled fixed-point integer as an exact 8-decimal string (e.g. `3_000_000` -> `"0.03000000"`).
#[must_use]
pub fn format_e8(v_e8: u64) -> String {
    let whole = v_e8 / RATE_SCALE_E8;
    let frac = v_e8 % RATE_SCALE_E8;
    format!("{whole}.{frac:08}")
}

/// Format an `e8`-scaled fixed-point integer rounded half-up to 4 decimal places (e.g. `"0.0300"`).
#[must_use]
pub fn format_e8_4dp(v_e8: u64) -> String {
    let scaled_4 = (u128::from(v_e8) + 5_000) / 10_000;
    let whole = scaled_4 / 10_000;
    let frac = scaled_4 % 10_000;
    format!("{whole}.{frac:04}")
}

/// Pure-integer fixed-point `exp(x)` at `1e-8` scale (`RATE_SCALE_E8 = 1.0`).
///
/// Uses exact range reduction `x = k·ln(2) + r` (`|r| <= ln(2)/2 ≈ 0.3466`) in `1e-12`
/// intermediate precision followed by a 14-term `i128` Taylor polynomial. Strictly monotone,
/// bitwise identical across all targets, with zero floating-point operations (`INV-CORE-13`).
pub fn exp_e8(x_e8: i128) -> Result<u64, RegHazardError> {
    const P: i128 = 1_000_000_000_000; // 1e12 intermediate precision
    const E8_TO_P: i128 = 10_000;
    const LN2_P: i128 = 693_147_180_560; // round(ln(2) * 1e12)
    const MAX_X_E8: i128 = 20 * (RATE_SCALE_E8 as i128);
    const MIN_X_E8: i128 = -25 * (RATE_SCALE_E8 as i128);

    if x_e8 > MAX_X_E8 {
        return Err(RegHazardError::InvalidInput {
            field: "linear_predictor",
            detail: format!("exp_e8 input {x_e8} exceeds supported upper bound {MAX_X_E8}"),
        });
    }
    if x_e8 <= MIN_X_E8 {
        return Ok(0);
    }

    let x_p = x_e8.checked_mul(E8_TO_P).ok_or_else(|| RegHazardError::InvalidInput {
        field: "linear_predictor",
        detail: "i128 overflow scaling exp_e8 input".into(),
    })?;
    let k = if x_p >= 0 {
        (x_p + LN2_P / 2) / LN2_P
    } else {
        (x_p - LN2_P / 2) / LN2_P
    };
    let r_p = x_p - k * LN2_P;

    let mut sum: i128 = P;
    let mut term: i128 = P;
    for n in 1_i128..=14 {
        term = (term * r_p) / (n * P);
        sum += term;
    }

    let val_p = if k >= 0 {
        let shift = u32::try_from(k).map_err(|_| RegHazardError::InvalidInput {
            field: "linear_predictor",
            detail: "positive range shift overflow".into(),
        })?;
        sum.checked_shl(shift).ok_or_else(|| RegHazardError::InvalidInput {
            field: "linear_predictor",
            detail: "exp_e8 left shift overflow".into(),
        })?
    } else {
        let shift = u32::try_from(-k).unwrap_or(64);
        if shift >= 64 {
            0
        } else {
            let round = 1_i128 << (shift - 1);
            (sum + round) >> shift
        }
    };

    if val_p <= 0 {
        return Ok(0);
    }
    let val_e8 = (val_p + (E8_TO_P / 2)) / E8_TO_P;
    u64::try_from(val_e8).map_err(|_| RegHazardError::InvalidInput {
        field: "linear_predictor",
        detail: "exp_e8 result exceeds u64".into(),
    })
}

/// Typed error / refusal surface for `BD-127` load-time and compute-time invariants.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RegHazardError {
    /// `FPLINE-REF-151 OrphanRight` (exit 3): a settlement `RC-` lacks its paired comeback `pev_`
    /// or its comeback date precedes the moratorium end (`INV-TRF-04 = INV-CAP-03`).
    OrphanRight { case_id: String, detail: String },
    /// Load-time completeness error (non-151 per BD-127 spec): a rate case lacks its
    /// `RefundExposureClaim`.
    MissingExposureClaim { case_id: String },
    /// `FPLINE-REF-221 VintageUnspecified` (exit 3): multi-vintage filing input queried without
    /// an explicit vintage or vintage policy (`Q-EXEC-01`).
    VintageUnspecified { cid: String, vintage_count: usize },
    /// `FPLINE-REF-601 SealedTruthAccess` (exit 7): caller attempted direct read of sealed Gym
    /// regulator hazard law (`D-20`, `L10-09`).
    SealedTruthAccess { detail: String },
    /// `FPLINE-REF-201` (exit 2): malformed input, horizon, prefix, or non-finite arithmetic.
    InvalidInput { field: &'static str, detail: String },
    /// Structural invariant violation caught by C-11, C-16, or M1 evidence-class guards.
    StructuralViolation { rule: &'static str, detail: String },
}

impl RegHazardError {
    #[must_use]
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::OrphanRight { .. } => Some(151),
            Self::VintageUnspecified { .. } => Some(221),
            Self::SealedTruthAccess { .. } => Some(601),
            Self::InvalidInput { .. } => Some(201),
            Self::MissingExposureClaim { .. } | Self::StructuralViolation { .. } => None,
        }
    }

    #[must_use]
    pub const fn refusal_title(&self) -> &'static str {
        match self {
            Self::OrphanRight { .. } => "OrphanRight",
            Self::VintageUnspecified { .. } => "VintageUnspecified",
            Self::SealedTruthAccess { .. } => "SealedTruthAccess",
            Self::InvalidInput { .. } => "InvalidInput",
            Self::MissingExposureClaim { .. } => "MissingExposureClaim",
            Self::StructuralViolation { .. } => "StructuralViolation",
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::OrphanRight { .. } | Self::VintageUnspecified { .. } => 3,
            Self::SealedTruthAccess { .. } => 7,
            Self::InvalidInput { .. } => 2,
            Self::MissingExposureClaim { .. } | Self::StructuralViolation { .. } => 3,
        }
    }
}

impl fmt::Display for RegHazardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OrphanRight { case_id, detail } => {
                write!(f, "FPLINE-REF-151 OrphanRight ({case_id}): {detail}")
            }
            Self::MissingExposureClaim { case_id } => {
                write!(f, "rate case `{case_id}` is missing its mandatory refund-exposure Claim")
            }
            Self::VintageUnspecified { cid, vintage_count } => write!(
                f,
                "FPLINE-REF-221 VintageUnspecified ({cid}): {vintage_count} filing vintages available; specify --vintage or --vintage-policy"
            ),
            Self::SealedTruthAccess { detail } => {
                write!(f, "FPLINE-REF-601 SealedTruthAccess: {detail}")
            }
            Self::InvalidInput { field, detail } => {
                write!(f, "invalid input `{field}`: {detail}")
            }
            Self::StructuralViolation { rule, detail } => {
                write!(f, "structural invariant `{rule}` violated: {detail}")
            }
        }
    }
}

impl std::error::Error for RegHazardError {}

/// Cause-specific hazard processes (§19.7.2, R1-cod2-19).
/// Note: Owner §4 filings are NEVER a `HazardCause` (R5-ext1 C-16); they enter strictly as
/// intervention markers `z_i(t)` and censoring events.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum HazardCause {
    ShipperComplaint,
    CommissionAction,
    ExogenousRegimeChange,
}

impl HazardCause {
    pub const ALL: [Self; 3] = [
        Self::ShipperComplaint,
        Self::CommissionAction,
        Self::ExogenousRegimeChange,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ShipperComplaint => "shipper_complaint",
            Self::CommissionAction => "commission_action",
            Self::ExogenousRegimeChange => "exogenous_regime_change",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "shipper_complaint" => Some(Self::ShipperComplaint),
            "commission_action" => Some(Self::CommissionAction),
            "exogenous_regime_change" => Some(Self::ExogenousRegimeChange),
            _ => None,
        }
    }
}

/// Proceeding type of a `RateCase` (`RC-`) LegalFact (§19.2).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum RateCaseKind {
    Section4,
    Section5,
    Complaint,
    Settlement,
    Order501G,
    OilIndex,
    OilCostOfService,
}

impl RateCaseKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Section4 => "sec4",
            Self::Section5 => "sec5",
            Self::Complaint => "complaint",
            Self::Settlement => "settlement",
            Self::Order501G => "order_501g",
            Self::OilIndex => "oil_index",
            Self::OilCostOfService => "oil_cost_of_service",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "sec4" | "section4" => Some(Self::Section4),
            "sec5" | "section5" => Some(Self::Section5),
            "complaint" => Some(Self::Complaint),
            "settlement" => Some(Self::Settlement),
            "order_501g" | "501g" => Some(Self::Order501G),
            "oil_index" => Some(Self::OilIndex),
            "oil_cost_of_service" => Some(Self::OilCostOfService),
            _ => None,
        }
    }

    /// True if this proceeding kind is legally prospective-only under NGA §5 / complaint law
    /// (zero retroactive refunds).
    #[must_use]
    pub const fn is_prospective_only(self) -> bool {
        matches!(self, Self::Section5 | Self::Complaint | Self::Order501G)
    }
}

/// Rate-proceeding states on the D-07 bitemporal legal-status lattice (§19.6, §8.4).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RateCaseState {
    Filed,
    Accepted,
    Suspended {
        max_months: Option<u8>,
        until: Option<CivilDate>,
        /// `OPEN-TRF-2`: ICA §15(7) seven-month oil suspension clock stays `unknown`-labelled.
        clock_unknown: bool,
    },
    EffectiveSubjectToRefund,
    Investigation,
    Complaint,
    Hearing,
    InitialDecision,
    Order {
        prospective_date: CivilDate,
    },
    Opinion,
    Rehearing,
    Appeal,
    Vacated,
    Remanded,
    Final {
        refund_computed: bool,
    },
    Settled {
        moratorium_until: CivilDate,
    },
}

impl RateCaseState {
    #[must_use]
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Filed => "filed",
            Self::Accepted => "accepted",
            Self::Suspended { .. } => "suspended",
            Self::EffectiveSubjectToRefund => "effective_subject_to_refund",
            Self::Investigation => "investigation",
            Self::Complaint => "complaint",
            Self::Hearing => "hearing",
            Self::InitialDecision => "initial_decision",
            Self::Order { .. } => "order",
            Self::Opinion => "opinion",
            Self::Rehearing => "rehearing",
            Self::Appeal => "appeal",
            Self::Vacated => "vacated",
            Self::Remanded => "remanded",
            Self::Final { .. } => "final",
            Self::Settled { .. } => "settled",
        }
    }

    #[must_use]
    pub const fn reopens_proceeding(&self) -> bool {
        matches!(self, Self::Vacated | Self::Remanded)
    }

    #[must_use]
    pub const fn is_pending_or_active_intervention(&self) -> bool {
        matches!(
            self,
            Self::Filed
                | Self::Accepted
                | Self::Suspended { .. }
                | Self::EffectiveSubjectToRefund
                | Self::Hearing
                | Self::InitialDecision
                | Self::Opinion
                | Self::Rehearing
                | Self::Appeal
                | Self::Vacated
                | Self::Remanded
        )
    }
}

/// Bitemporal state transition entry on a `RateCase` (`RC-`) LegalFact (§19.6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StateTransitionRecord {
    pub state: RateCaseState,
    pub effective_from: CivilDate,
    pub effective_to: Option<CivilDate>,
    pub known_at: CivilDate,
    pub legal_status: String,
    pub source_citation: String,
}

/// Scoped moratorium provision carried on a settlement `RateCase` (§19.7.2, R1-cod2-19).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MoratoriumScope {
    pub provision_citation: String,
    pub barred_causes: BTreeSet<HazardCause>,
    pub barred_parties: BTreeSet<String>,
    pub all_parties_barred: bool,
    pub effective_from: CivilDate,
    pub effective_until: CivilDate,
    /// When `false`, the moratorium scope is unresolved and MUST NOT mask any cause (`M = 0`).
    pub scope_resolved: bool,
    pub unresolved_reason: Option<String>,
}

impl MoratoriumScope {
    /// Evaluate `M_i,c(t) ∈ {0, 1}` at civil date `at` for `(cause, party)`.
    /// Returns `(masked, status_label)`:
    /// - `masked == true` iff `scope_resolved`, `effective_from <= at < effective_until`,
    ///   `barred_causes.contains(&cause)`, and either `all_parties_barred` or `party` is in
    ///   `barred_parties`.
    /// - Unresolved scopes NEVER mask (`masked == false`, status `"unresolved"`).
    #[must_use]
    pub fn masks(&self, cause: HazardCause, party: Option<&str>, at: CivilDate) -> (bool, &'static str) {
        if !self.scope_resolved {
            return (false, "unresolved");
        }
        if at < self.effective_from || at >= self.effective_until {
            return (false, "outside_interval");
        }
        if !self.barred_causes.contains(&cause) {
            return (false, "cause_not_barred");
        }
        if self.all_parties_barred {
            return (true, "masked");
        }
        match party {
            Some(p) if self.barred_parties.contains(p) => (true, "masked"),
            Some(_) => (false, "party_not_barred"),
            None => (false, "party_unspecified_not_masked"),
        }
    }
}

/// Paired comeback `PositionEvent` (`pev_`) required by `INV-TRF-04 = INV-CAP-03` for every
/// settlement `RateCase`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComebackPositionEvent {
    pub event_id: String,
    pub right_id: String,
    pub system_key: String,
    pub legal_fact_id: String,
    pub legal_fact_digest: Digest,
    pub moratorium_end_date: CivilDate,
    pub comeback_date: CivilDate,
    pub opens_red: bool,
    pub elibrary_accession: String,
    pub available_at_unix_secs: i64,
}

/// Retroactivity axis of a `RefundExposureClaim` (§8.3, §8.4, §19.2).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RetroactivityKind {
    SubjectToRefundWithInterest,
    ProspectiveOnly,
    FinalSettled,
    UnknownPendingSupport,
}

impl RetroactivityKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SubjectToRefundWithInterest => "subject_to_refund_with_interest",
            Self::ProspectiveOnly => "prospective_only",
            Self::FinalSettled => "final_settled",
            Self::UnknownPendingSupport => "unknown_pending_support",
        }
    }
}

/// Exact monetary/volume exposure shape on a `RefundExposureClaim` (zero floating point).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RefundExposureKind {
    /// NGA §4 suspended-then-effective subject-to-refund distribution over `r_final × determinants`.
    SubjectToRefundRange {
        r_final_low_cents_per_dth: i64,
        r_final_high_cents_per_dth: i64,
        collected_rate_cents_per_dth: i64,
        billing_determinants_dth: u64,
        exposure_low_cents: i128,
        exposure_high_cents: i128,
        currency: String,
    },
    /// NGA §5 / complaint / 501-G prospective-only relief: exact zero retroactive refund.
    ProspectiveOnly {
        prospective_effective_date: Option<CivilDate>,
    },
    /// Missing support: numeric Claim explicitly withheld.
    Withheld {
        reason: String,
    },
}

/// Refund-exposure Claim (`rfd_`) owned per `RateCase` (`RC-`), readable via `legal exposure show`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundExposureClaim {
    pub claim_id: String,
    pub rate_case_id: String,
    pub legal_fact_id: String,
    pub docket: String,
    pub retroactivity: RetroactivityKind,
    pub kind: RefundExposureKind,
    pub legal_status: String,
    /// `OPEN-CORE-16`: vacatur/rehearing keeps the exposure Claim open.
    pub open_due_to_vacatur_or_rehearing: bool,
    pub anchor_id: String,
    pub digest: Digest,
}

impl RefundExposureClaim {
    /// Construct a verified §4 subject-to-refund exposure Claim using exact `i128` arithmetic
    /// over `max(0, collected - r_final) × billing_determinants_dth`.
    #[allow(clippy::too_many_arguments)]
    pub fn new_section4_exposure(
        claim_id: impl Into<String>,
        rate_case_id: impl Into<String>,
        legal_fact_id: impl Into<String>,
        docket: impl Into<String>,
        collected_rate_cents_per_dth: i64,
        r_final_low_cents_per_dth: i64,
        r_final_high_cents_per_dth: i64,
        billing_determinants_dth: u64,
        legal_status: impl Into<String>,
        open_due_to_vacatur_or_rehearing: bool,
        anchor_id: impl Into<String>,
    ) -> Result<Self, RegHazardError> {
        let claim_id = claim_id.into();
        let rate_case_id = rate_case_id.into();
        let legal_fact_id = legal_fact_id.into();
        let docket = docket.into();
        let legal_status = legal_status.into();
        let anchor_id = anchor_id.into();
        if !claim_id.starts_with("rfd_") {
            return Err(RegHazardError::InvalidInput {
                field: "claim_id",
                detail: "refund-exposure Claim id must start with `rfd_`".into(),
            });
        }
        if r_final_low_cents_per_dth > r_final_high_cents_per_dth {
            return Err(RegHazardError::InvalidInput {
                field: "r_final_range",
                detail: "r_final_low_cents_per_dth must be <= r_final_high_cents_per_dth".into(),
            });
        }
        // Widen both operands before subtracting. An i64 subtraction can
        // wrap an extreme but representable spread into a zero refund.
        let collected = i128::from(collected_rate_cents_per_dth);
        let delta_low = (collected - i128::from(r_final_high_cents_per_dth)).max(0);
        let delta_high = (collected - i128::from(r_final_low_cents_per_dth)).max(0);
        let det = i128::from(billing_determinants_dth);
        let exposure_low_cents = delta_low
            .checked_mul(det)
            .ok_or_else(|| RegHazardError::InvalidInput {
                field: "exposure_low_cents",
                detail: "i128 overflow computing lower refund exposure".into(),
            })?;
        let exposure_high_cents = delta_high
            .checked_mul(det)
            .ok_or_else(|| RegHazardError::InvalidInput {
                field: "exposure_high_cents",
                detail: "i128 overflow computing upper refund exposure".into(),
            })?;
        let kind = RefundExposureKind::SubjectToRefundRange {
            r_final_low_cents_per_dth,
            r_final_high_cents_per_dth,
            collected_rate_cents_per_dth,
            billing_determinants_dth,
            exposure_low_cents,
            exposure_high_cents,
            currency: "USD".into(),
        };
        let mut claim = Self {
            claim_id,
            rate_case_id,
            legal_fact_id,
            docket,
            retroactivity: RetroactivityKind::SubjectToRefundWithInterest,
            kind,
            legal_status,
            open_due_to_vacatur_or_rehearing,
            anchor_id,
            digest: Digest::from_bytes([0u8; 32]),
        };
        claim.digest = claim.compute_digest();
        Ok(claim)
    }

    /// Construct a §5 / Complaint prospective-only exposure Claim (exact zero retroactive refund).
    #[allow(clippy::too_many_arguments)]
    pub fn new_prospective_only(
        claim_id: impl Into<String>,
        rate_case_id: impl Into<String>,
        legal_fact_id: impl Into<String>,
        docket: impl Into<String>,
        prospective_effective_date: Option<CivilDate>,
        legal_status: impl Into<String>,
        anchor_id: impl Into<String>,
    ) -> Result<Self, RegHazardError> {
        let claim_id = claim_id.into();
        if !claim_id.starts_with("rfd_") {
            return Err(RegHazardError::InvalidInput {
                field: "claim_id",
                detail: "refund-exposure Claim id must start with `rfd_`".into(),
            });
        }
        let mut claim = Self {
            claim_id,
            rate_case_id: rate_case_id.into(),
            legal_fact_id: legal_fact_id.into(),
            docket: docket.into(),
            retroactivity: RetroactivityKind::ProspectiveOnly,
            kind: RefundExposureKind::ProspectiveOnly {
                prospective_effective_date,
            },
            legal_status: legal_status.into(),
            open_due_to_vacatur_or_rehearing: false,
            anchor_id: anchor_id.into(),
            digest: Digest::from_bytes([0u8; 32]),
        };
        claim.digest = claim.compute_digest();
        Ok(claim)
    }

    /// Construct an explicitly withheld exposure Claim when required support is absent.
    pub fn new_withheld(
        claim_id: impl Into<String>,
        rate_case_id: impl Into<String>,
        legal_fact_id: impl Into<String>,
        docket: impl Into<String>,
        reason: impl Into<String>,
        legal_status: impl Into<String>,
        anchor_id: impl Into<String>,
    ) -> Result<Self, RegHazardError> {
        let claim_id = claim_id.into();
        if !claim_id.starts_with("rfd_") {
            return Err(RegHazardError::InvalidInput {
                field: "claim_id",
                detail: "refund-exposure Claim id must start with `rfd_`".into(),
            });
        }
        let mut claim = Self {
            claim_id,
            rate_case_id: rate_case_id.into(),
            legal_fact_id: legal_fact_id.into(),
            docket: docket.into(),
            retroactivity: RetroactivityKind::UnknownPendingSupport,
            kind: RefundExposureKind::Withheld {
                reason: reason.into(),
            },
            legal_status: legal_status.into(),
            open_due_to_vacatur_or_rehearing: false,
            anchor_id: anchor_id.into(),
            digest: Digest::from_bytes([0u8; 32]),
        };
        claim.digest = claim.compute_digest();
        Ok(claim)
    }

    /// Exact retroactive refund upper bound in cents (`Some(0)` for §5 prospective-only,
    /// `None` when withheld).
    #[must_use]
    pub const fn max_retroactive_refund_cents(&self) -> Option<i128> {
        match &self.kind {
            RefundExposureKind::SubjectToRefundRange {
                exposure_high_cents,
                ..
            } => Some(*exposure_high_cents),
            RefundExposureKind::ProspectiveOnly { .. } => Some(0),
            RefundExposureKind::Withheld { .. } => None,
        }
    }

    #[must_use]
    pub fn compute_digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.refund_exposure.v1\0");
        hash_str(&mut h, &self.claim_id);
        hash_str(&mut h, &self.rate_case_id);
        hash_str(&mut h, &self.legal_fact_id);
        hash_str(&mut h, &self.docket);
        hash_str(&mut h, self.retroactivity.as_str());
        hash_str(&mut h, &self.legal_status);
        h.update(&[u8::from(self.open_due_to_vacatur_or_rehearing)]);
        hash_str(&mut h, &self.anchor_id);
        match &self.kind {
            RefundExposureKind::SubjectToRefundRange {
                r_final_low_cents_per_dth,
                r_final_high_cents_per_dth,
                collected_rate_cents_per_dth,
                billing_determinants_dth,
                exposure_low_cents,
                exposure_high_cents,
                currency,
            } => {
                h.update(&[1]);
                h.update(&r_final_low_cents_per_dth.to_le_bytes());
                h.update(&r_final_high_cents_per_dth.to_le_bytes());
                h.update(&collected_rate_cents_per_dth.to_le_bytes());
                h.update(&billing_determinants_dth.to_le_bytes());
                h.update(&exposure_low_cents.to_le_bytes());
                h.update(&exposure_high_cents.to_le_bytes());
                hash_str(&mut h, currency);
            }
            RefundExposureKind::ProspectiveOnly {
                prospective_effective_date,
            } => {
                h.update(&[2]);
                match prospective_effective_date {
                    Some(d) => {
                        h.update(&[1]);
                        hash_str(&mut h, &d.to_string());
                    }
                    None => {
                        h.update(&[0]);
                    }
                }
            }
            RefundExposureKind::Withheld { reason } => {
                h.update(&[3]);
                hash_str(&mut h, reason);
            }
        }
        h.finalize()
    }
}

/// `RateCase` (`RC-`) LegalFact record on the bitemporal rate-event calendar (§19.2, §19.6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RateCaseRecord {
    pub case_id: String,
    pub legal_fact_id: String,
    pub pipeline_cid: String,
    pub system_key: String,
    pub docket: String,
    /// Additional consolidated dockets belonging to this single proceeding lineage.
    pub consolidated_dockets: Vec<String>,
    /// Canonical proceeding lineage id: guarantees one reset per lineage (zero double counting).
    pub lineage_id: String,
    pub kind: RateCaseKind,
    pub test_period: Option<String>,
    pub filed_cos_cents: Option<i128>,
    pub states: Vec<StateTransitionRecord>,
    pub moratorium: Option<MoratoriumScope>,
    pub comeback_pev: Option<ComebackPositionEvent>,
    pub exposure: Option<RefundExposureClaim>,
    /// True when initiated by the pipeline owner (NGA §4 filing or owner settlement offer).
    /// Owner filings enter ONLY as intervention markers `z_i(t)` and censoring (C-16).
    pub is_owner_action: bool,
    /// Consumed `BD-320` anchored operative route when available.
    pub operative_route: Option<OperativeRoute>,
    /// Optional 2016 §5 / historical ROE note (basis points) for BD-189 calibration calendar.
    pub recorded_roe_bps: Option<i64>,
}

impl RateCaseRecord {
    /// Latest state known on or before `as_known` and effective on or before `as_effective`.
    #[must_use]
    pub fn state_as_of(&self, as_effective: CivilDate, as_known: CivilDate) -> Option<&StateTransitionRecord> {
        self.states
            .iter()
            .filter(|s| s.known_at <= as_known && s.effective_from <= as_effective)
            .filter(|s| s.effective_to.is_none_or(|to| as_effective < to))
            .last()
    }

    /// True if an owner §4 filing is pending or effective as an intervention marker at `at`.
    #[must_use]
    pub fn is_active_owner_intervention(&self, as_effective: CivilDate, as_known: CivilDate) -> bool {
        if !self.is_owner_action {
            return false;
        }
        self.state_as_of(as_effective, as_known)
            .is_some_and(|st| st.state.is_pending_or_active_intervention())
    }
}

/// Non-fabricated coverage entry recording `none_found` eLibrary searches for systems
/// without settlements (matching `BD-088` `SettlementCoverageRow`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CalendarCoverageNote {
    pub system_key: String,
    pub pipeline_cid: String,
    pub outcome: String,
    pub search_record_digest: Digest,
    pub available_at_unix_secs: i64,
}

/// Validated bitemporal rate-event calendar enforcing `INV-TRF-04` (`FPLINE-REF-151`) and
/// per-case refund-exposure completeness at load time.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RateEventCalendar {
    cases: BTreeMap<String, RateCaseRecord>,
    by_legal_fact: BTreeMap<String, String>,
    coverage: BTreeMap<String, CalendarCoverageNote>,
}

impl RateEventCalendar {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Load and validate a full batch of rate cases and coverage rows.
    /// Enforces:
    /// 1. Every `RateCase` id starts with `RC-` and `legal_fact_id` starts with `lf_`.
    /// 2. `INV-TRF-04 = INV-CAP-03`: every settlement `RC-` (either `kind == Settlement` or
    ///    carrying a `Settled { .. }` state or a `moratorium`) MUST carry a valid paired
    ///    comeback `pev_` with `comeback_date >= moratorium_end_date`; missing one refuses
    ///    with `FPLINE-REF-151 OrphanRight`!
    /// 3. Completeness: every `RC-` MUST carry its `RefundExposureClaim` (`MissingExposureClaim`
    ///    load-time error, distinct from 151); §5/Complaint cases MUST have
    ///    `RetroactivityKind::ProspectiveOnly` (or `Withheld`) and never retroactive refunds.
    /// 4. C-16: `RateCaseKind::Section4` owner filings are recorded as `is_owner_action = true`.
    pub fn load(
        cases: Vec<RateCaseRecord>,
        coverage: Vec<CalendarCoverageNote>,
    ) -> Result<Self, RegHazardError> {
        let mut cal = Self::new();
        for note in coverage {
            if note.system_key.trim().is_empty()
                || note.outcome != "none_found"
                || note.search_record_digest.as_bytes() == &[0u8; 32]
            {
                return Err(RegHazardError::InvalidInput {
                    field: "coverage",
                    detail: "coverage note requires system_key, outcome=\"none_found\", and non-zero digest".into(),
                });
            }
            cal.coverage.insert(note.system_key.clone(), note);
        }
        for rec in cases {
            cal.insert_case(rec)?;
        }
        Ok(cal)
    }

    /// Validate and insert a single `RateCaseRecord` into the calendar.
    pub fn insert_case(&mut self, rec: RateCaseRecord) -> Result<(), RegHazardError> {
        if self.cases.contains_key(&rec.case_id) || self.by_legal_fact.contains_key(&rec.legal_fact_id) {
            return Err(RegHazardError::InvalidInput {
                field: "case_id",
                detail: "duplicate case or LegalFact identity in a single calendar".into(),
            });
        }
        if !rec.case_id.starts_with("RC-") || rec.case_id.len() <= 3 {
            return Err(RegHazardError::InvalidInput {
                field: "case_id",
                detail: format!("rate case id `{}` must start with `RC-`", rec.case_id),
            });
        }
        if !rec.legal_fact_id.starts_with("lf_") || rec.legal_fact_id.len() <= 3 {
            return Err(RegHazardError::InvalidInput {
                field: "legal_fact_id",
                detail: format!("legal_fact_id `{}` must start with `lf_`", rec.legal_fact_id),
            });
        }
        if rec.docket.trim().is_empty() || rec.lineage_id.trim().is_empty() {
            return Err(RegHazardError::InvalidInput {
                field: "docket",
                detail: "docket and lineage_id must be non-empty".into(),
            });
        }

        // Check INV-TRF-04 / INV-CAP-03: every settlement must have a paired comeback `pev_`.
        let settled_moratorium_end = rec.states.iter().rev().find_map(|s| match s.state {
            RateCaseState::Settled { moratorium_until } => Some(moratorium_until),
            _ => None,
        });
        let has_settlement = rec.kind == RateCaseKind::Settlement
            || settled_moratorium_end.is_some()
            || rec.moratorium.is_some();

        if has_settlement {
            let Some(ref pev) = rec.comeback_pev else {
                return Err(RegHazardError::OrphanRight {
                    case_id: rec.case_id.clone(),
                    detail: "settlement RC- is missing its paired comeback PositionEvent (pev_) per INV-TRF-04".into(),
                });
            };
            if !pev.event_id.starts_with("pev_") || pev.event_id.len() <= 4 {
                return Err(RegHazardError::OrphanRight {
                    case_id: rec.case_id.clone(),
                    detail: format!("comeback event `{}` must carry a canonical `pev_` id", pev.event_id),
                });
            }
            if pev.legal_fact_id != rec.legal_fact_id {
                return Err(RegHazardError::OrphanRight {
                    case_id: rec.case_id.clone(),
                    detail: "comeback pev_ legal_fact_id does not match its owning settlement RC-".into(),
                });
            }
            if pev.comeback_date < pev.moratorium_end_date {
                return Err(RegHazardError::OrphanRight {
                    case_id: rec.case_id.clone(),
                    detail: format!(
                        "comeback date {} precedes moratorium end date {}",
                        pev.comeback_date, pev.moratorium_end_date
                    ),
                });
            }
            if let Some(m_end) = settled_moratorium_end
                && pev.comeback_date < m_end
            {
                return Err(RegHazardError::OrphanRight {
                    case_id: rec.case_id.clone(),
                    detail: format!(
                        "comeback date {} precedes settled moratorium_until {}",
                        pev.comeback_date, m_end
                    ),
                });
            }
            if let Some(ref mor) = rec.moratorium
                && pev.comeback_date < mor.effective_until
            {
                return Err(RegHazardError::OrphanRight {
                    case_id: rec.case_id.clone(),
                    detail: format!(
                        "comeback date {} precedes moratorium scope effective_until {}",
                        pev.comeback_date, mor.effective_until
                    ),
                });
            }
        }

        // Check mandatory refund-exposure Claim completeness (non-151 per spec).
        let Some(ref exp) = rec.exposure else {
            return Err(RegHazardError::MissingExposureClaim {
                case_id: rec.case_id.clone(),
            });
        };
        if exp.rate_case_id != rec.case_id || exp.legal_fact_id != rec.legal_fact_id {
            return Err(RegHazardError::InvalidInput {
                field: "exposure",
                detail: format!(
                    "refund-exposure Claim `{}` does not bind RC `{}` / LF `{}`",
                    exp.claim_id, rec.case_id, rec.legal_fact_id
                ),
            });
        }
        // Legal invariant: §5 / complaint / 501-G relief is prospective-only (never invents refunds).
        if rec.kind.is_prospective_only()
            && matches!(exp.kind, RefundExposureKind::SubjectToRefundRange { .. })
        {
            return Err(RegHazardError::StructuralViolation {
                rule: "NGA_SEC5_PROSPECTIVE_ONLY",
                detail: format!(
                    "rate case `{}` ({}) cannot carry retroactive SubjectToRefundRange",
                    rec.case_id,
                    rec.kind.as_str()
                ),
            });
        }

        // OPEN-TRF-2: oil suspension clock must be marked unknown-labelled if suspended.
        if matches!(rec.kind, RateCaseKind::OilIndex | RateCaseKind::OilCostOfService) {
            for st in &rec.states {
                if let RateCaseState::Suspended { clock_unknown, .. } = st.state
                    && !clock_unknown
                {
                    return Err(RegHazardError::StructuralViolation {
                        rule: "OPEN-TRF-2",
                        detail: format!(
                            "oil suspension in `{}` must label suspension clock as unknown (ICA §15(7) unverified)",
                            rec.case_id
                        ),
                    });
                }
            }
        }

        self.by_legal_fact
            .insert(rec.legal_fact_id.clone(), rec.case_id.clone());
        self.cases.insert(rec.case_id.clone(), rec);
        Ok(())
    }

    #[must_use]
    pub fn cases(&self) -> impl Iterator<Item = &RateCaseRecord> {
        self.cases.values()
    }

    #[must_use]
    pub fn cases_for_cid(&self, cid: &str) -> Vec<&RateCaseRecord> {
        self.cases
            .values()
            .filter(|c| c.pipeline_cid == cid || c.system_key == cid)
            .collect()
    }

    #[must_use]
    pub fn get_case(&self, case_id: &str) -> Option<&RateCaseRecord> {
        self.cases.get(case_id)
    }

    /// Look up the `RefundExposureClaim` for `legal_fact_id` (`lf_...`) or `case_id` (`RC-...`).
    #[must_use]
    pub fn exposure_for(&self, id: &str) -> Option<&RefundExposureClaim> {
        let rc = if let Some(cid) = self.by_legal_fact.get(id) {
            self.cases.get(cid)
        } else {
            self.cases.get(id)
        };
        rc.and_then(|c| c.exposure.as_ref())
    }

    /// Return all paired comeback `pev_` events (for `firm event list` / `position.event.list`).
    #[must_use]
    pub fn comeback_events(&self) -> Vec<&ComebackPositionEvent> {
        self.cases
            .values()
            .filter_map(|c| c.comeback_pev.as_ref())
            .collect()
    }

    #[must_use]
    pub fn coverage_for(&self, system_key: &str) -> Option<&CalendarCoverageNote> {
        self.coverage.get(system_key)
    }

    /// Count distinct proceeding lineages for `cid` — consolidating multiple dockets into one
    /// `lineage_id` guarantees one reset per proceeding lineage (zero double counting).
    #[must_use]
    pub fn distinct_lineages_for(&self, cid: &str) -> BTreeSet<String> {
        self.cases_for_cid(cid)
            .into_iter()
            .map(|c| c.lineage_id.clone())
            .collect()
    }

    /// Canonical BLAKE3 digest of the entire validated rate-event calendar.
    #[must_use]
    pub fn canonical_digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.rate_event_calendar.v1\0");
        h.update(&(self.cases.len() as u64).to_le_bytes());
        for c in self.cases.values() {
            hash_str(&mut h, &c.case_id);
            hash_str(&mut h, &c.legal_fact_id);
            hash_str(&mut h, &c.pipeline_cid);
            hash_str(&mut h, &c.system_key);
            hash_str(&mut h, &c.docket);
            hash_str(&mut h, &c.lineage_id);
            hash_str(&mut h, c.kind.as_str());
            h.update(&[u8::from(c.is_owner_action)]);
            if let Some(ref exp) = c.exposure {
                h.update(exp.digest.as_bytes());
            }
            if let Some(ref pev) = c.comeback_pev {
                hash_str(&mut h, &pev.event_id);
                hash_str(&mut h, &pev.comeback_date.to_string());
            }
        }
        h.update(&(self.coverage.len() as u64).to_le_bytes());
        for cov in self.coverage.values() {
            hash_str(&mut h, &cov.system_key);
            hash_str(&mut h, &cov.outcome);
            h.update(cov.search_record_digest.as_bytes());
        }
        h.finalize()
    }
}

/// Allowed evidence classes for M1 `RegHazard` outputs (§19.7.2).
/// Calibrated probabilities are structurally forbidden until M2 `GATE-TRF-02` passes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RegHazardEvidenceClass {
    Elicited,
    ModelledUncalibrated,
}

impl RegHazardEvidenceClass {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Elicited => "Elicited",
            Self::ModelledUncalibrated => "ModelledUncalibrated",
        }
    }
}

/// Qualification status of upstream `CosShadow` (`BD-074`, D-39).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CosShadowQualification {
    Qualified,
    /// Unqualified CosShadow forces `screen_only = true` on dependent real-data `RegHazard`.
    UnqualifiedScreenOnly,
}

/// Excess equity return covariate `x_excess = (EarnedEquityReturn - ROE_allowed)_+` (R5-ext1 C-11).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExcessReturnInput {
    /// Staff-comparable equity return admitted by `KA-RB-GAS` (`BD-119`).
    AdmittedKaRbGas {
        earned_equity_return_bps: i64,
        roe_allowed_bps: i64,
        ka_rb_gas_gate_record_id: String,
    },
    /// `KA-RB-GAS` not yet admitted (M1 real-data default): `x_excess` is explicitly `unknown`.
    Unknown { reason: String },
    /// Structural mutant trap (C-11): attempting to feed total-capital `ReturnOnRateBase` into
    /// `x_excess` is rejected — ROR belongs strictly in `ReturnOnRateBaseFeature`.
    TotalCapitalRorProxyRejected { ror_bps: i64 },
}

/// Separate total-capital `ReturnOnRateBase` feature (C-11: never mixed into equity `x_excess`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnOnRateBaseFeature {
    pub ror_low_bps: Option<i64>,
    pub ror_high_bps: Option<i64>,
    pub same_basis_benchmark_bps: Option<i64>,
    pub basis_label: String,
}

/// Deduplicated shipper concentration input (`ShipperPopulationCard`, never path rows) + protests.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShipperConcentrationInput {
    /// Normalized deduplicated HHI / concentration index in basis points (`0..=10_000`), or `None` if unknown.
    pub deduplicated_hhi_bps: Option<u32>,
    /// Historical shipper protest count on distinct proceedings.
    pub protest_count: u32,
    pub deduplicated_rights_only: bool,
}

/// Multi-vintage filing selection policy (`Q-EXEC-01`, `FPLINE-REF-221`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HazardVintagePolicy {
    ExplicitVintage(String),
    LatestAtCut,
    Unspecified,
}

/// Authorization world boundary for `tariff hazard run` (`D-20`, `L10-09`, `FPLINE-REF-601`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HazardWorldBoundary {
    ShadowOrLive,
    /// Actor-visible estimate in Gym world (never exposes sealed law parameters).
    GymActorVisible,
    /// Direct read of the sealed Gym regulator hazard law -> MUST refuse `601 SealedTruthAccess`!
    GymDirectSealedLawRead,
}

/// Non-degenerate interval `[low, high]` for event rate λ per year in `1e-8` fixed-point units
/// (`RATE_SCALE_E8 == 1.00000000/yr`; never a point estimate).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct HazardInterval {
    pub low_per_year_e8: u64,
    pub high_per_year_e8: u64,
}

impl HazardInterval {
    pub fn new(low_per_year_e8: u64, high_per_year_e8: u64) -> Result<Self, RegHazardError> {
        if high_per_year_e8 < low_per_year_e8 {
            return Err(RegHazardError::InvalidInput {
                field: "hazard_interval",
                detail: format!("invalid interval [{low_per_year_e8}, {high_per_year_e8}]"),
            });
        }
        // Strictly reject degenerate positive point estimates (a zero interval [0, 0] is valid
        // ONLY when every cause is masked by a resolved moratorium!).
        if high_per_year_e8 > 0 && high_per_year_e8 == low_per_year_e8 {
            return Err(RegHazardError::StructuralViolation {
                rule: "HAZARD_INTERVAL_NOT_POINT",
                detail: format!(
                    "RegHazard must emit a non-degenerate interval, got point estimate {}",
                    format_e8(low_per_year_e8)
                ),
            });
        }
        Ok(Self {
            low_per_year_e8,
            high_per_year_e8,
        })
    }

    /// Cumulative expected event count interval over `horizon_months` in `1e-8` fixed-point units.
    #[must_use]
    pub fn over_horizon_months(&self, horizon_months: u32) -> (u64, u64) {
        let m = u128::from(horizon_months);
        let lo = (u128::from(self.low_per_year_e8) * m + 6) / 12;
        let hi = (u128::from(self.high_per_year_e8) * m + 6) / 12;
        (
            u64::try_from(lo).unwrap_or(u64::MAX),
            u64::try_from(hi).unwrap_or(u64::MAX),
        )
    }

    /// Complement probability `1 - exp(-λ · T)` interval in `1e-8` units (`0..=RATE_SCALE_E8`).
    pub fn reset_probability_over_horizon_months(
        &self,
        horizon_months: u32,
    ) -> Result<(u64, u64), RegHazardError> {
        let (cum_lo, cum_hi) = self.over_horizon_months(horizon_months);
        let surv_hi = exp_e8(-i128::from(cum_lo))?;
        let surv_lo = exp_e8(-i128::from(cum_hi))?;
        let p_low = RATE_SCALE_E8.saturating_sub(surv_hi);
        let p_high = RATE_SCALE_E8.saturating_sub(surv_lo);
        Ok((p_low, p_high))
    }
}

/// Cause-specific baseline (`1e-8`/yr) & sensitivity (`bps` = `1e-4`) parameters for `λ_i,c(t)` (§19.7.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CauseParams {
    pub lambda0_low_e8: u64,
    pub lambda0_high_e8: u64,
    pub beta_excess_bps: i64,
    pub beta_shipper_bps: i64,
    pub beta_regime_z_bps: i64,
}

/// Parameterization for `evaluate_reg_hazard` (real-data elicited intervals or synthetic gym law).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HazardModelParams {
    pub model_version: String,
    pub evidence_class: RegHazardEvidenceClass,
    /// True for explicit synthetic company v0 / 3-node toy parameters (D-39 FINAL).
    pub synthetic: bool,
    pub by_cause: BTreeMap<HazardCause, CauseParams>,
}

impl HazardModelParams {
    /// Standard M1 elicited real-data scenario-interval parameterization (uncalibrated prior to M2).
    #[must_use]
    pub fn m1_elicited_default() -> Self {
        let mut by_cause = BTreeMap::new();
        by_cause.insert(
            HazardCause::ShipperComplaint,
            CauseParams {
                lambda0_low_e8: 1_500_000,   // 0.015/yr
                lambda0_high_e8: 5_500_000,  // 0.055/yr
                beta_excess_bps: 40_000,     // 4.0000
                beta_shipper_bps: 6_000,     // 0.6000
                beta_regime_z_bps: 2_500,    // 0.2500
            },
        );
        by_cause.insert(
            HazardCause::CommissionAction,
            CauseParams {
                lambda0_low_e8: 1_000_000,   // 0.010/yr
                lambda0_high_e8: 4_000_000,  // 0.040/yr
                beta_excess_bps: 50_000,     // 5.0000
                beta_shipper_bps: 3_000,     // 0.3000
                beta_regime_z_bps: 1_500,    // 0.1500
            },
        );
        by_cause.insert(
            HazardCause::ExogenousRegimeChange,
            CauseParams {
                lambda0_low_e8: 500_000,     // 0.005/yr
                lambda0_high_e8: 2_500_000,  // 0.025/yr
                beta_excess_bps: 0,
                beta_shipper_bps: 0,
                beta_regime_z_bps: 0,
            },
        );
        Self {
            model_version: REGHAZARD_M1_MODEL_VERSION.into(),
            evidence_class: RegHazardEvidenceClass::Elicited,
            synthetic: false,
            by_cause,
        }
    }

    /// Explicit synthetic-parameter hazard law for the 3-node toy and synthetic company v0 (D-39 FINAL).
    #[must_use]
    pub fn synthetic_company_v0() -> Self {
        let mut by_cause = BTreeMap::new();
        by_cause.insert(
            HazardCause::ShipperComplaint,
            CauseParams {
                lambda0_low_e8: 2_500_000,   // 0.025/yr
                lambda0_high_e8: 7_500_000,  // 0.075/yr
                beta_excess_bps: 45_000,     // 4.5000
                beta_shipper_bps: 8_000,     // 0.8000
                beta_regime_z_bps: 3_000,    // 0.3000
            },
        );
        by_cause.insert(
            HazardCause::CommissionAction,
            CauseParams {
                lambda0_low_e8: 1_500_000,   // 0.015/yr
                lambda0_high_e8: 5_000_000,  // 0.050/yr
                beta_excess_bps: 55_000,     // 5.5000
                beta_shipper_bps: 4_000,     // 0.4000
                beta_regime_z_bps: 2_000,    // 0.2000
            },
        );
        by_cause.insert(
            HazardCause::ExogenousRegimeChange,
            CauseParams {
                lambda0_low_e8: 800_000,     // 0.008/yr
                lambda0_high_e8: 2_800_000,  // 0.028/yr
                beta_excess_bps: 0,
                beta_shipper_bps: 0,
                beta_regime_z_bps: 0,
            },
        );
        Self {
            model_version: "reghazard-synth-v0.v1".into(),
            evidence_class: RegHazardEvidenceClass::ModelledUncalibrated,
            synthetic: true,
            by_cause,
        }
    }
}

/// Request envelope for `evaluate_reg_hazard` (`fpline tariff hazard run`).
#[derive(Clone, Debug)]
pub struct HazardRunRequest {
    pub pipeline_cid: String,
    pub system_key: String,
    pub anchor_id: String,
    pub as_effective: CivilDate,
    pub as_known: CivilDate,
    /// Horizon label such as `"5y"` or `"1y"`.
    pub horizon_label: String,
    /// Optional party identifier when testing party-scoped moratorium masking.
    pub evaluating_party: Option<String>,
    pub excess_return: ExcessReturnInput,
    pub ror_feature: ReturnOnRateBaseFeature,
    pub shipper_concentration: ShipperConcentrationInput,
    pub cos_shadow_qualification: CosShadowQualification,
    pub available_filing_vintages: Vec<String>,
    pub vintage_policy: HazardVintagePolicy,
    pub world_boundary: HazardWorldBoundary,
    /// Optional cited precedence `lpr_` for `OPEN-TRF-4`; when `None`, both orders are reported.
    pub competing_precedence_lpr: Option<String>,
    pub params: HazardModelParams,
}

/// Evaluation of one moratorium provision against one hazard cause.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MoratoriumEvaluation {
    pub case_id: String,
    pub provision_citation: String,
    pub cause: HazardCause,
    pub masked: bool,
    pub status: String,
    pub unresolved_reason: Option<String>,
}

/// Owner §4 filing intervention marker (`z_i(t)`) & censoring record (never a hazard event, C-16).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnerInterventionMarker {
    pub case_id: String,
    pub docket: String,
    pub lineage_id: String,
    pub state_tag: String,
    pub censors_hazard_window: bool,
    pub counted_as_hazard_event: bool,
}

/// Competing owner §4 filing + §5 complaint resolution within one consolidated lineage (`OPEN-TRF-4`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompetingEventLineage {
    pub lineage_id: String,
    pub owner_case_id: String,
    pub hazard_case_id: String,
    pub precedence_lpr: Option<String>,
    pub reported_orders: Vec<String>,
    pub consolidated_reset_count: u8,
}

/// Per-cause breakdown of `λ_i,c(t)` inside a `RegHazardRecord`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CauseHazardDetail {
    pub cause: HazardCause,
    pub lambda_interval: HazardInterval,
    pub moratorium_mask_m: u8,
    pub moratorium_status: String,
    pub reset_prob_horizon_low_e8: u64,
    pub reset_prob_horizon_high_e8: u64,
}

/// Explainable driver row on `RegHazard` (`rhz_`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HazardDriver {
    pub name: String,
    pub status: String,
    pub detail: String,
}

/// Anchored `RegHazard` (`rhz_`) Claim output (§19.2, §19.7.2, `BDF-087`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegHazardRecord {
    pub claim_id: String,
    pub pipeline_cid: String,
    pub system_key: String,
    pub anchor_id: String,
    pub as_effective: CivilDate,
    pub as_known: CivilDate,
    pub horizon_label: String,
    pub horizon_months: u32,
    pub evidence_class: RegHazardEvidenceClass,
    pub screen_only: bool,
    pub synthetic_params: bool,
    pub model_version: String,
    pub gate_trf_02_status: String,
    pub selected_filing_vintage: Option<String>,
    pub lambda_total_interval: HazardInterval,
    pub reset_prob_horizon_low_e8: u64,
    pub reset_prob_horizon_high_e8: u64,
    pub by_cause: BTreeMap<HazardCause, CauseHazardDetail>,
    pub drivers: Vec<HazardDriver>,
    pub moratorium_evaluations: Vec<MoratoriumEvaluation>,
    pub owner_intervention_markers: Vec<OwnerInterventionMarker>,
    pub competing_event_lineages: Vec<CompetingEventLineage>,
    pub x_excess_status: String,
    pub ror_feature_separate: ReturnOnRateBaseFeature,
    pub operative_routes_consumed: Vec<OperativeRoute>,
    pub distinct_lineage_count: usize,
    pub digest: Digest,
}

impl ClassifiedOutput for RegHazardRecord {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Parse horizon strings like `"5y"`, `"1y"`, `"10y"`, `"6m"` into exact positive months.
pub fn parse_horizon_months(label: &str) -> Result<u32, RegHazardError> {
    let trimmed = label.trim();
    if let Some(y_str) = trimmed.strip_suffix('y') {
        let years: u32 = y_str.parse().map_err(|_| RegHazardError::InvalidInput {
            field: "horizon",
            detail: format!("invalid year horizon `{label}`"),
        })?;
        if years == 0 || years > 50 {
            return Err(RegHazardError::InvalidInput {
                field: "horizon",
                detail: format!("horizon years `{years}` out of supported range 1..=50"),
            });
        }
        return Ok(years * 12);
    }
    if let Some(m_str) = trimmed.strip_suffix('m') {
        let months: u32 = m_str.parse().map_err(|_| RegHazardError::InvalidInput {
            field: "horizon",
            detail: format!("invalid month horizon `{label}`"),
        })?;
        if months == 0 || months > 600 {
            return Err(RegHazardError::InvalidInput {
                field: "horizon",
                detail: format!("horizon months `{months}` out of supported range 1..=600"),
            });
        }
        return Ok(months);
    }
    Err(RegHazardError::InvalidInput {
        field: "horizon",
        detail: format!("horizon `{label}` must end with `y` or `m` (e.g. `5y`, `12m`)"),
    })
}

/// Structural check (C-16): reject any hazard event table that includes an owner §4 filing.
pub fn validate_no_owner_filing_in_hazard_events(
    hazard_event_kinds: &[RateCaseKind],
) -> Result<(), RegHazardError> {
    if hazard_event_kinds.contains(&RateCaseKind::Section4) {
        return Err(RegHazardError::StructuralViolation {
            rule: "R5-EXT1-C16",
            detail: "owner NGA §4 filing may never be counted as a hazard event in λ; record only as intervention marker z_i(t) and censoring".into(),
        });
    }
    Ok(())
}

/// Structural check (C-11): reject any attempt to swap total-capital `ReturnOnRateBase` into
/// equity `x_excess`.
pub fn validate_no_ror_swap_into_xexcess(
    input: &ExcessReturnInput,
) -> Result<(), RegHazardError> {
    if matches!(input, ExcessReturnInput::TotalCapitalRorProxyRejected { .. }) {
        return Err(RegHazardError::StructuralViolation {
            rule: "R5-EXT1-C11",
            detail: "total-capital ReturnOnRateBase cannot be substituted for KA-RB-GAS EarnedEquityReturn in x_excess".into(),
        });
    }
    Ok(())
}

/// Structural check (D-39 / GATE-TRF-02): forbid silent promotion of uncalibrated M1 outputs to
/// calibrated probability labels.
pub fn validate_m1_evidence_class_uncalibrated(label: &str) -> Result<(), RegHazardError> {
    if !matches!(label, "Elicited" | "ModelledUncalibrated") {
        return Err(RegHazardError::StructuralViolation {
            rule: "GATE-TRF-02-M1-UNCALIBRATED",
            detail: format!(
                "M1 RegHazard output cannot be promoted to `{label}` before M2 GATE-TRF-02 calibration passes"
            ),
        });
    }
    Ok(())
}

/// Pure, deterministic `RegHazard` (`rhz_`) computation (§19.7.2, `BDF-087`).
pub fn evaluate_reg_hazard(
    calendar: &RateEventCalendar,
    req: &HazardRunRequest,
) -> Result<RegHazardRecord, RegHazardError> {
    // 1. Sealed-data authorization boundary (L10-09, D-20): NEVER leak sealed Gym law!
    if req.world_boundary == HazardWorldBoundary::GymDirectSealedLawRead {
        return Err(RegHazardError::SealedTruthAccess {
            detail: "direct read of sealed Gym RegHazard law is refused; use actor-visible estimate only".into(),
        });
    }

    if req.pipeline_cid.trim().is_empty() || req.anchor_id.trim().is_empty() {
        return Err(RegHazardError::InvalidInput {
            field: "pipeline_cid",
            detail: "pipeline_cid and anchor_id are required".into(),
        });
    }
    let horizon_months = parse_horizon_months(&req.horizon_label)?;

    // 2. Multi-vintage filing guard (`Q-EXEC-01`, `FPLINE-REF-221 VintageUnspecified`).
    let selected_filing_vintage = match &req.vintage_policy {
        HazardVintagePolicy::Unspecified => {
            if req.available_filing_vintages.len() >= 2 {
                return Err(RegHazardError::VintageUnspecified {
                    cid: req.pipeline_cid.clone(),
                    vintage_count: req.available_filing_vintages.len(),
                });
            }
            req.available_filing_vintages.first().cloned()
        }
        HazardVintagePolicy::LatestAtCut => req.available_filing_vintages.last().cloned(),
        HazardVintagePolicy::ExplicitVintage(v) => {
            if !req.available_filing_vintages.is_empty()
                && !req.available_filing_vintages.iter().any(|x| x == v)
            {
                return Err(RegHazardError::InvalidInput {
                    field: "vintage",
                    detail: format!("requested filing vintage `{v}` not found at anchor"),
                });
            }
            Some(v.clone())
        }
    };

    // 3. Structural C-11 check: reject total-capital ROR proxy in x_excess.
    validate_no_ror_swap_into_xexcess(&req.excess_return)?;

    // 4. Require deduplicated rights for shipper concentration (P6 §49.7).
    if !req.shipper_concentration.deduplicated_rights_only {
        return Err(RegHazardError::StructuralViolation {
            rule: "P6-49.7-DEDUP-RIGHTS",
            detail: "x_shipper must use deduplicated ShipperPopulationCard rights, never raw path rows".into(),
        });
    }

    let (x_excess_bps, x_excess_status) = match &req.excess_return {
        ExcessReturnInput::AdmittedKaRbGas {
            earned_equity_return_bps,
            roe_allowed_bps,
            ka_rb_gas_gate_record_id,
        } => {
            if ka_rb_gas_gate_record_id.trim().is_empty() {
                return Err(RegHazardError::InvalidInput {
                    field: "ka_rb_gas_gate_record_id",
                    detail: "admitted KA-RB-GAS estimate requires non-empty gate record id".into(),
                });
            }
            let diff_bps = (*earned_equity_return_bps - *roe_allowed_bps).max(0);
            (
                diff_bps,
                format!(
                    "admitted_ka_rb_gas:{} (excess_bps={diff_bps})",
                    ka_rb_gas_gate_record_id
                ),
            )
        }
        ExcessReturnInput::Unknown { reason } => (0_i64, format!("unknown:{reason}")),
        ExcessReturnInput::TotalCapitalRorProxyRejected { .. } => unreachable!(),
    };

    let x_shipper_bps = i64::from(req.shipper_concentration.deduplicated_hhi_bps.unwrap_or(0));
    if !(0..=BPS_SCALE).contains(&x_shipper_bps) {
        return Err(RegHazardError::InvalidInput {
            field: "deduplicated_hhi_bps",
            detail: "deduplicated_hhi_bps must be in 0..=10_000".into(),
        });
    }

    // 5. Gather pipeline cases, owner intervention markers z_i(t), operative routes, and
    //    competing-event lineages (OPEN-TRF-4).
    let pipe_cases = calendar.cases_for_cid(&req.pipeline_cid);
    let mut owner_intervention_markers = Vec::new();
    let mut operative_routes_consumed = Vec::new();
    let mut active_z_flag: u8 = 0;

    let mut owner_by_lineage: BTreeMap<String, Vec<&RateCaseRecord>> = BTreeMap::new();
    let mut hazard_by_lineage: BTreeMap<String, Vec<&RateCaseRecord>> = BTreeMap::new();

    for c in &pipe_cases {
        if let Some(route) = c.operative_route {
            operative_routes_consumed.push(route);
        }
        if c.is_owner_action {
            let active = c.is_active_owner_intervention(req.as_effective, req.as_known);
            let state_tag = c
                .state_as_of(req.as_effective, req.as_known)
                .map_or("inactive", |s| s.state.tag());
            if active {
                active_z_flag = 1;
            }
            owner_intervention_markers.push(OwnerInterventionMarker {
                case_id: c.case_id.clone(),
                docket: c.docket.clone(),
                lineage_id: c.lineage_id.clone(),
                state_tag: state_tag.to_owned(),
                censors_hazard_window: active,
                counted_as_hazard_event: false,
            });
            owner_by_lineage
                .entry(c.lineage_id.clone())
                .or_default()
                .push(c);
        } else if matches!(
            c.kind,
            RateCaseKind::Section5 | RateCaseKind::Complaint | RateCaseKind::Order501G
        ) {
            hazard_by_lineage
                .entry(c.lineage_id.clone())
                .or_default()
                .push(c);
        }
    }

    // Competing-event precedence when an owner §4 filing and a §5/complaint overlap in one lineage.
    let mut competing_event_lineages = Vec::new();
    for (lin, owners) in &owner_by_lineage {
        if let Some(hazards) = hazard_by_lineage.get(lin) {
            let owner_case = owners[0];
            let hazard_case = hazards[0];
            let reported_orders = match &req.competing_precedence_lpr {
                Some(lpr) => vec![format!("cited_lpr:{lpr}")],
                None => vec![
                    "order_a:owner_sec4_before_sec5_complaint".into(),
                    "order_b:sec5_complaint_before_owner_sec4".into(),
                ],
            };
            competing_event_lineages.push(CompetingEventLineage {
                lineage_id: lin.clone(),
                owner_case_id: owner_case.case_id.clone(),
                hazard_case_id: hazard_case.case_id.clone(),
                precedence_lpr: req.competing_precedence_lpr.clone(),
                reported_orders,
                consolidated_reset_count: 1,
            });
        }
    }

    // 6. Evaluate scoped moratoria M_i,c(t) across all causes & compute λ_i,c(t) in exact e8 arithmetic!
    let mut moratorium_evaluations = Vec::new();
    let mut by_cause = BTreeMap::new();
    let mut total_low_e8: u64 = 0;
    let mut total_high_e8: u64 = 0;
    let active_z_bps = i64::from(active_z_flag) * BPS_SCALE;

    for cause in HazardCause::ALL {
        let params = req.params.by_cause.get(&cause).ok_or_else(|| {
            RegHazardError::InvalidInput {
                field: "params.by_cause",
                detail: format!("missing parameters for cause `{}`", cause.as_str()),
            }
        })?;
        // Validate baseline interval is non-degenerate!
        let _ = HazardInterval::new(params.lambda0_low_e8, params.lambda0_high_e8)?;

        let mut masked = false;
        let mut status_summary = "no_moratorium".to_owned();
        for c in &pipe_cases {
            if let Some(ref mor) = c.moratorium {
                let (m_here, st) =
                    mor.masks(cause, req.evaluating_party.as_deref(), req.as_effective);
                moratorium_evaluations.push(MoratoriumEvaluation {
                    case_id: c.case_id.clone(),
                    provision_citation: mor.provision_citation.clone(),
                    cause,
                    masked: m_here,
                    status: st.to_owned(),
                    unresolved_reason: if mor.scope_resolved {
                        None
                    } else {
                        mor.unresolved_reason.clone()
                    },
                });
                if m_here {
                    masked = true;
                    status_summary = format!("masked_by:{}", c.case_id);
                } else if !masked && st == "unresolved" {
                    status_summary = format!("unresolved:{}", c.case_id);
                }
            }
        }

        let mask_m: u8 = u8::from(masked);
        // Product of two bps-scaled values (1e4 * 1e4) is exact in 1e8 scale!
        let lin_pred_e8 = i128::from(params.beta_excess_bps) * i128::from(x_excess_bps)
            + i128::from(params.beta_shipper_bps) * i128::from(x_shipper_bps)
            + i128::from(params.beta_regime_z_bps) * i128::from(active_z_bps);
        let mult_e8 = exp_e8(lin_pred_e8)?;
        let factor_e8 = if masked { 0_u64 } else { mult_e8 };
        let l_low_e8 = mul_e8(params.lambda0_low_e8, factor_e8)?;
        let l_high_e8 = mul_e8(params.lambda0_high_e8, factor_e8)?;
        let interval = HazardInterval::new(l_low_e8, l_high_e8)?;
        let (p_low_e8, p_high_e8) = interval.reset_probability_over_horizon_months(horizon_months)?;
        total_low_e8 = total_low_e8.checked_add(l_low_e8).ok_or_else(|| RegHazardError::InvalidInput {
            field: "lambda_total_low_e8",
            detail: "u64 overflow summing total hazard lower bound".into(),
        })?;
        total_high_e8 = total_high_e8.checked_add(l_high_e8).ok_or_else(|| RegHazardError::InvalidInput {
            field: "lambda_total_high_e8",
            detail: "u64 overflow summing total hazard upper bound".into(),
        })?;

        by_cause.insert(
            cause,
            CauseHazardDetail {
                cause,
                lambda_interval: interval,
                moratorium_mask_m: mask_m,
                moratorium_status: status_summary,
                reset_prob_horizon_low_e8: p_low_e8,
                reset_prob_horizon_high_e8: p_high_e8,
            },
        );
    }

    let lambda_total_interval = HazardInterval::new(total_low_e8, total_high_e8)?;
    let (reset_prob_horizon_low_e8, reset_prob_horizon_high_e8) =
        lambda_total_interval.reset_probability_over_horizon_months(horizon_months)?;

    // D-39: real-data RegHazard resting on an unqualified CosShadow MUST inherit `screen-only`.
    let screen_only = !req.params.synthetic
        && req.cos_shadow_qualification == CosShadowQualification::UnqualifiedScreenOnly;

    let mut drivers = vec![
        HazardDriver {
            name: "x_excess_earned_equity_return".into(),
            status: x_excess_status.clone(),
            detail: "EarnedEquityReturn - ROE_allowed (KA-RB-GAS gated; total-capital ROR excluded per C-11)".into(),
        },
        HazardDriver {
            name: "return_on_rate_base_separate".into(),
            status: match (req.ror_feature.ror_low_bps, req.ror_feature.ror_high_bps) {
                (Some(lo), Some(hi)) => format!("{lo}..{hi}bps ({})", req.ror_feature.basis_label),
                _ => "unknown".into(),
            },
            detail: "Separate total-capital ROR feature; never substituted into equity x_excess".into(),
        },
        HazardDriver {
            name: "x_shipper_concentration".into(),
            status: format!(
                "hhi={} protests={}",
                req.shipper_concentration
                    .deduplicated_hhi_bps
                    .map_or_else(|| "unknown".into(), |bps| format!("{}.{:04}", bps / 10_000, bps % 10_000)),
                req.shipper_concentration.protest_count
            ),
            detail: "Deduplicated ShipperPopulationCard rights + protest history".into(),
        },
        HazardDriver {
            name: "x_regime_owner_intervention_z".into(),
            status: format!(
                "z={} active_markers={}",
                active_z_flag,
                owner_intervention_markers
                    .iter()
                    .filter(|m| m.censors_hazard_window)
                    .count()
            ),
            detail: "Owner §4 filings enter strictly as intervention markers/censoring, never as hazard events (C-16)".into(),
        },
    ];
    if screen_only {
        drivers.push(HazardDriver {
            name: "cos_shadow_qualification".into(),
            status: "screen-only".into(),
            detail: "Inherited screen-only limit from unqualified CosShadow (D-39)".into(),
        });
    }

    let distinct_lineage_count = calendar.distinct_lineages_for(&req.pipeline_cid).len();
    let cal_digest = calendar.canonical_digest();
    let mut h = Hasher::new();
    h.update(b"fpline.reghazard.v1\0");
    hash_str(&mut h, &req.pipeline_cid);
    hash_str(&mut h, &req.system_key);
    hash_str(&mut h, &req.anchor_id);
    hash_str(&mut h, &req.as_effective.to_string());
    hash_str(&mut h, &req.as_known.to_string());
    hash_str(&mut h, &req.horizon_label);
    hash_str(&mut h, &req.params.model_version);
    hash_str(&mut h, req.params.evidence_class.as_str());
    h.update(&[u8::from(screen_only), u8::from(req.params.synthetic)]);
    h.update(cal_digest.as_bytes());
    h.update(&lambda_total_interval.low_per_year_e8.to_le_bytes());
    h.update(&lambda_total_interval.high_per_year_e8.to_le_bytes());
    for (cause, det_row) in &by_cause {
        hash_str(&mut h, cause.as_str());
        h.update(&[det_row.moratorium_mask_m]);
        h.update(&det_row.lambda_interval.low_per_year_e8.to_le_bytes());
        h.update(&det_row.lambda_interval.high_per_year_e8.to_le_bytes());
    }
    let digest = h.finalize();
    let claim_id = format!("rhz_{}", &digest.to_hex()[..16]);

    Ok(RegHazardRecord {
        claim_id,
        pipeline_cid: req.pipeline_cid.clone(),
        system_key: req.system_key.clone(),
        anchor_id: req.anchor_id.clone(),
        as_effective: req.as_effective,
        as_known: req.as_known,
        horizon_label: req.horizon_label.clone(),
        horizon_months,
        evidence_class: req.params.evidence_class,
        screen_only,
        synthetic_params: req.params.synthetic,
        model_version: req.params.model_version.clone(),
        gate_trf_02_status: "pending_m2_calibration".into(),
        selected_filing_vintage,
        lambda_total_interval,
        reset_prob_horizon_low_e8,
        reset_prob_horizon_high_e8,
        by_cause,
        drivers,
        moratorium_evaluations,
        owner_intervention_markers,
        competing_event_lineages,
        x_excess_status,
        ror_feature_separate: req.ror_feature.clone(),
        operative_routes_consumed,
        distinct_lineage_count,
        digest,
    })
}

fn mul_e8(a_e8: u64, b_e8: u64) -> Result<u64, RegHazardError> {
    let scale = u128::from(RATE_SCALE_E8);
    let prod = u128::from(a_e8) * u128::from(b_e8);
    let res = (prod + scale / 2) / scale;
    u64::try_from(res).map_err(|_| RegHazardError::InvalidInput {
        field: "mul_e8",
        detail: "u64 overflow multiplying e8 fixed-point values".into(),
    })
}

/// Load a `RateEventCalendar` from canonical JSON fixture bytes (e.g., `fixtures/tariff/reghazard/calendar_bd127.json`).
pub fn load_calendar_from_json(bytes: &[u8]) -> Result<RateEventCalendar, RegHazardError> {
    let root = json::parse(bytes).map_err(|e| RegHazardError::InvalidInput {
        field: "calendar_json",
        detail: format!("parse JSON: {e}"),
    })?;
    parse_calendar(&root)
}

fn parse_calendar(root: &JsonValue) -> Result<RateEventCalendar, RegHazardError> {
    let cases_val = root.get("cases").ok_or_else(|| RegHazardError::InvalidInput {
        field: "cases",
        detail: "missing `cases` array".into(),
    })?;
    let JsonValue::Array(case_items) = cases_val else {
        return Err(RegHazardError::InvalidInput {
            field: "cases",
            detail: "`cases` must be an array".into(),
        });
    };

    let mut cases = Vec::with_capacity(case_items.len());
    for item in case_items {
        cases.push(parse_rate_case_json(item)?);
    }

    let mut coverage = Vec::new();
    if let Some(JsonValue::Array(cov_items)) = root.get("coverage") {
        for item in cov_items {
            let system_key = req_str(item, "system_key")?;
            let pipeline_cid = req_str(item, "pipeline_cid")?;
            let outcome = req_str(item, "outcome")?;
            let dig_hex = req_str(item, "search_record_digest")?;
            let search_record_digest = Digest::parse_hex(&dig_hex).map_err(|_| {
                RegHazardError::InvalidInput {
                    field: "search_record_digest",
                    detail: format!("invalid 64-hex digest `{dig_hex}`"),
                }
            })?;
            let available_at_unix_secs = req_i64(item, "available_at_unix_secs")?;
            coverage.push(CalendarCoverageNote {
                system_key,
                pipeline_cid,
                outcome,
                search_record_digest,
                available_at_unix_secs,
            });
        }
    }

    RateEventCalendar::load(cases, coverage)
}

fn parse_rate_case_json(v: &JsonValue) -> Result<RateCaseRecord, RegHazardError> {
    let case_id = req_str(v, "case_id")?;
    let legal_fact_id = req_str(v, "legal_fact_id")?;
    let pipeline_cid = req_str(v, "pipeline_cid")?;
    let system_key = req_str(v, "system_key")?;
    let docket = req_str(v, "docket")?;
    let lineage_id = req_str(v, "lineage_id")?;
    let kind_str = req_str(v, "kind")?;
    let kind = RateCaseKind::parse(&kind_str).ok_or_else(|| RegHazardError::InvalidInput {
        field: "kind",
        detail: format!("unknown rate case kind `{kind_str}`"),
    })?;
    let bad_dockets = || RegHazardError::InvalidInput {
        field: "consolidated_dockets",
        detail: "expected a list of nonempty docket identifiers".into(),
    };
    let consolidated_dockets = match v.get("consolidated_dockets") {
        Some(JsonValue::Array(arr)) => arr.iter().map(|d| d.as_str()
            .filter(|s| !s.is_empty() && *s == s.trim())
            .map(str::to_owned).ok_or_else(bad_dockets)).collect::<Result<Vec<_>, _>>()?,
        None | Some(JsonValue::Null) => Vec::new(),
        _ => return Err(bad_dockets()),
    };
    let test_period = opt_str(v, "test_period");
    let filed_cos_cents = v
        .get("filed_cos_cents")
        .and_then(|x| match x {
            JsonValue::Number(s) | JsonValue::String(s) => s.parse::<i128>().ok(),
            _ => None,
        });
    let is_owner_action = v
        .get("is_owner_action")
        .and_then(|x| match x {
            JsonValue::Bool(b) => Some(*b),
            _ => None,
        })
        .unwrap_or(kind == RateCaseKind::Section4);
    let recorded_roe_bps = v.get("recorded_roe_bps").and_then(json_i64);

    let mut states = Vec::new();
    if let Some(JsonValue::Array(st_arr)) = v.get("states") {
        for s in st_arr {
            let tag = req_str(s, "state")?;
            let state = match tag.as_str() {
                "filed" => RateCaseState::Filed,
                "accepted" => RateCaseState::Accepted,
                "suspended" => RateCaseState::Suspended {
                    max_months: s.get("max_months").and_then(json_u64).and_then(|n| u8::try_from(n).ok()),
                    until: opt_date(s, "until")?,
                    clock_unknown: matches!(s.get("clock_unknown"), Some(JsonValue::Bool(true))),
                },
                "effective_subject_to_refund" => RateCaseState::EffectiveSubjectToRefund,
                "investigation" => RateCaseState::Investigation,
                "complaint" => RateCaseState::Complaint,
                "hearing" => RateCaseState::Hearing,
                "initial_decision" => RateCaseState::InitialDecision,
                "order" => RateCaseState::Order {
                    prospective_date: req_date(s, "prospective_date")?,
                },
                "opinion" => RateCaseState::Opinion,
                "rehearing" => RateCaseState::Rehearing,
                "appeal" => RateCaseState::Appeal,
                "vacated" => RateCaseState::Vacated,
                "remanded" => RateCaseState::Remanded,
                "final" => RateCaseState::Final {
                    refund_computed: matches!(s.get("refund_computed"), Some(JsonValue::Bool(true))),
                },
                "settled" => RateCaseState::Settled {
                    moratorium_until: req_date(s, "moratorium_until")?,
                },
                other => {
                    return Err(RegHazardError::InvalidInput {
                        field: "state",
                        detail: format!("unknown state `{other}`"),
                    });
                }
            };
            states.push(StateTransitionRecord {
                state,
                effective_from: req_date(s, "effective_from")?,
                effective_to: opt_date(s, "effective_to")?,
                known_at: req_date(s, "known_at")?,
                legal_status: req_str(s, "legal_status")?,
                source_citation: req_str(s, "source_citation")?,
            });
        }
    }

    let moratorium = match v.get("moratorium") {
        None | Some(JsonValue::Null) => None,
        Some(m) => {
            let mut barred_causes = BTreeSet::new();
            if let Some(JsonValue::Array(arr)) = m.get("barred_causes") {
                for item in arr {
                    let cs = item.as_str().ok_or_else(|| RegHazardError::InvalidInput {
                        field: "barred_causes",
                        detail: "cause must be string".into(),
                    })?;
                    let c = HazardCause::parse(cs).ok_or_else(|| RegHazardError::InvalidInput {
                        field: "barred_causes",
                        detail: format!("unknown hazard cause `{cs}`"),
                    })?;
                    barred_causes.insert(c);
                }
            }
            let mut barred_parties = BTreeSet::new();
            if let Some(JsonValue::Array(arr)) = m.get("barred_parties") {
                for item in arr {
                    if let Some(p) = item.as_str() {
                        barred_parties.insert(p.to_owned());
                    }
                }
            }
            Some(MoratoriumScope {
                provision_citation: req_str(m, "provision_citation")?,
                barred_causes,
                barred_parties,
                all_parties_barred: matches!(m.get("all_parties_barred"), Some(JsonValue::Bool(true))),
                effective_from: req_date(m, "effective_from")?,
                effective_until: req_date(m, "effective_until")?,
                scope_resolved: !matches!(m.get("scope_resolved"), Some(JsonValue::Bool(false))),
                unresolved_reason: opt_str(m, "unresolved_reason"),
            })
        }
    };

    let comeback_pev = match v.get("comeback_pev") {
        None | Some(JsonValue::Null) => None,
        Some(p) => {
            let dig_hex = req_str(p, "legal_fact_digest")?;
            let legal_fact_digest =
                Digest::parse_hex(&dig_hex).map_err(|_| RegHazardError::InvalidInput {
                    field: "legal_fact_digest",
                    detail: format!("invalid 64-hex digest `{dig_hex}`"),
                })?;
            Some(ComebackPositionEvent {
                event_id: req_str(p, "event_id")?,
                right_id: req_str(p, "right_id")?,
                system_key: req_str(p, "system_key")?,
                legal_fact_id: req_str(p, "legal_fact_id")?,
                legal_fact_digest,
                moratorium_end_date: req_date(p, "moratorium_end_date")?,
                comeback_date: req_date(p, "comeback_date")?,
                opens_red: !matches!(p.get("opens_red"), Some(JsonValue::Bool(false))),
                elibrary_accession: req_str(p, "elibrary_accession")?,
                available_at_unix_secs: req_i64(p, "available_at_unix_secs")?,
            })
        }
    };

    let exposure = match v.get("exposure") {
        None | Some(JsonValue::Null) => None,
        Some(e) => {
            if [v, e].iter().any(|obj| obj.get("currency").is_some_and(|c| c.as_str() != Some("USD"))) {
                return Err(RegHazardError::InvalidInput {
                    field: "currency",
                    detail: "refund amounts require USD, without currency conversion".into(),
                });
            }
            let claim_id = req_str(e, "claim_id")?;
            let ek = req_str(e, "kind")?;
            let legal_status = req_str(e, "legal_status")?;
            let anchor_id = req_str(e, "anchor_id")?;
            if [("case_id", &case_id), ("rate_case_id", &case_id), ("legal_fact_id", &legal_fact_id), ("docket", &docket)]
                .iter().any(|(key, expected)| e.get(key).is_some_and(|actual| actual.as_str() != Some(expected.as_str())))
            {
                return Err(RegHazardError::InvalidInput {
                    field: "exposure",
                    detail: "claim and parent case must identify the same proceeding".into(),
                });
            }
            if e.get("open_due_to_vacatur_or_rehearing").is_some_and(|v| {
                !matches!(v, JsonValue::Bool(false))
                    && !(ek == "subject_to_refund_range" && matches!(v, JsonValue::Bool(true)))
            })
                || (ek != "subject_to_refund_range" && [
                    "collected_rate_cents_per_dth", "r_final_low_cents_per_dth",
                    "r_final_high_cents_per_dth", "billing_determinants_dth",
                ].iter().any(|key| e.get(key).is_some_and(|value| !matches!(value, JsonValue::Null))))
            {
                return Err(RegHazardError::InvalidInput {
                    field: "exposure",
                    detail: "invalid open flag or pricing inputs on an unpriced claim".into(),
                });
            }
            let built = match ek.as_str() {
                "subject_to_refund_range" => RefundExposureClaim::new_section4_exposure(
                    claim_id,
                    &case_id,
                    &legal_fact_id,
                    &docket,
                    req_i64(e, "collected_rate_cents_per_dth")?,
                    req_i64(e, "r_final_low_cents_per_dth")?,
                    req_i64(e, "r_final_high_cents_per_dth")?,
                    req_u64(e, "billing_determinants_dth")?,
                    legal_status,
                    matches!(e.get("open_due_to_vacatur_or_rehearing"), Some(JsonValue::Bool(true))),
                    anchor_id,
                )?,
                "prospective_only" => RefundExposureClaim::new_prospective_only(
                    claim_id,
                    &case_id,
                    &legal_fact_id,
                    &docket,
                    opt_date(e, "prospective_effective_date")?,
                    legal_status,
                    anchor_id,
                )?,
                "withheld" => RefundExposureClaim::new_withheld(
                    claim_id,
                    &case_id,
                    &legal_fact_id,
                    &docket,
                    req_str(e, "reason")?,
                    legal_status,
                    anchor_id,
                )?,
                other => {
                    return Err(RegHazardError::InvalidInput {
                        field: "exposure.kind",
                        detail: format!("unknown exposure kind `{other}`"),
                    });
                }
            };
            Some(built)
        }
    };

    let operative_route = opt_str(v, "operative_route").and_then(|s| match s.as_str() {
        "nga_section_4_notice" => Some(OperativeRoute::NgaSection4Notice),
        "ica_18cfr_342_3a" => Some(OperativeRoute::IcaIndex342_3a),
        "commission_order" => Some(OperativeRoute::CommissionOrder),
        _ => None,
    });

    Ok(RateCaseRecord {
        case_id,
        legal_fact_id,
        pipeline_cid,
        system_key,
        docket,
        consolidated_dockets,
        lineage_id,
        kind,
        test_period,
        filed_cos_cents,
        states,
        moratorium,
        comeback_pev,
        exposure,
        is_owner_action,
        operative_route,
        recorded_roe_bps,
    })
}

fn hash_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn req_str(v: &JsonValue, key: &'static str) -> Result<String, RegHazardError> {
    v.get(key)
        .and_then(JsonValue::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| RegHazardError::InvalidInput {
            field: key,
            detail: format!("missing string field `{key}`"),
        })
}

fn opt_str(v: &JsonValue, key: &str) -> Option<String> {
    v.get(key).and_then(JsonValue::as_str).map(ToOwned::to_owned)
}

fn req_date(v: &JsonValue, key: &'static str) -> Result<CivilDate, RegHazardError> {
    let s = req_str(v, key)?;
    s.parse::<CivilDate>().map_err(|_| RegHazardError::InvalidInput {
        field: key,
        detail: format!("invalid YYYY-MM-DD date `{s}`"),
    })
}

fn opt_date(v: &JsonValue, key: &'static str) -> Result<Option<CivilDate>, RegHazardError> {
    match v.get(key) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::String(s)) => s
            .parse::<CivilDate>()
            .map(Some)
            .map_err(|_| RegHazardError::InvalidInput {
                field: key,
                detail: format!("invalid YYYY-MM-DD date `{s}`"),
            }),
        _ => Err(RegHazardError::InvalidInput {
            field: key,
            detail: format!("expected date string or null for `{key}`"),
        }),
    }
}

fn json_i64(v: &JsonValue) -> Option<i64> {
    match v {
        JsonValue::Number(s) | JsonValue::String(s) => s.parse::<i64>().ok(),
        _ => None,
    }
}

fn json_u64(v: &JsonValue) -> Option<u64> {
    match v {
        JsonValue::Number(s) | JsonValue::String(s) => s.parse::<u64>().ok(),
        _ => None,
    }
}

fn req_i64(v: &JsonValue, key: &'static str) -> Result<i64, RegHazardError> {
    v.get(key)
        .and_then(json_i64)
        .ok_or_else(|| RegHazardError::InvalidInput {
            field: key,
            detail: format!("missing integer field `{key}`"),
        })
}

fn req_u64(v: &JsonValue, key: &'static str) -> Result<u64, RegHazardError> {
    v.get(key)
        .and_then(json_u64)
        .ok_or_else(|| RegHazardError::InvalidInput {
            field: key,
            detail: format!("missing unsigned integer field `{key}`"),
        })
}
