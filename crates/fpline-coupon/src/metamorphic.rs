//! M0 Ratebase metamorphic conformance harness (`BD-104`, `GATE-COUP-04`, `§51.5`).
//!
//! Provides:
//! - Deterministic seeded permutation and additive quarter-split generators (no wall clock / OS RNG).
//! - Independent reference predictors for vintage tie-breaks (`MR-2`), additive quarterly/YTD
//!   recomposition (`MR-3`), and exact physical/thermal unit re-expressions (`MR-4`) that share
//!   zero production selection code with `fpline-ratebase` / `fpline-regscreen` / `fpline-tariff`.
//! - Registered `ToleranceTable` enforcement (`FPLINE-REF-187`: rejects literal / unregistered rows).
//! - Typed negative/refusal enforcement (`103`, `105`, `180`, `184`, `187`, `221`, `270`).
//! - Planted order-dependent fault control (`MR-1` first-match join) verifying the harness catches
//!   hidden input-order dependence.
//! - Per-family `GATE-COUP-04/M0/mr-1`..`mr-4` receipts convertible into `GateChildReceipt`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::hash::{Hasher, hash};

use crate::runner::{ClaimKind, CouponError, GateChildReceipt, ToleranceTable};

/// Parent gate identifier for the M0 Ratebase metamorphic suite (`§52.3`, `BD-104`).
pub const GATE_COUP_04_ID: &str = "GATE-COUP-04";

/// Exact physical conversion constants (`§38.2`, NIST SP 811 / KA-SUB-03 / KA-SUB-05).
/// 1 bbl = 42 US gal = 0.158987294928 m³ = 9936705933 / 62500000000 m³.
pub const BBL_TO_M3_NUM: i128 = 9_936_705_933;
pub const BBL_TO_M3_DEN: i128 = 62_500_000_000;
/// 1 Dth (IT) = 1 MMBtu (IT) = 1.05505585262 GJ = 52752792631 / 50000000000 GJ.
pub const DTH_IT_TO_GJ_NUM: i128 = 52_752_792_631;
pub const DTH_IT_TO_GJ_DEN: i128 = 50_000_000_000;

/// Four M0 Ratebase metamorphic relation families (`BD-104`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum MrFamily {
    /// Permute filer/record arrival order; verify exact invariance and catch planted order bugs.
    Mr1Permutation,
    /// Re-key filing vintages under one policy (`MR-2a` order-preserving, `MR-2b` tie-break reversal).
    Mr2VintagePolicy,
    /// Split additive annual flows into quarters / YTD increments (`MR-3a` invariant, `MR-3b` known-change).
    Mr3AdditiveSplit,
    /// Re-express thermal (`Dth ↔ MMBtu ↔ GJ`) and oil volume (`bbl ↔ m³`) units (`MR-4a/4b`).
    Mr4UnitReexpression,
}

impl MrFamily {
    pub const ALL: [Self; 4] = [
        Self::Mr1Permutation,
        Self::Mr2VintagePolicy,
        Self::Mr3AdditiveSplit,
        Self::Mr4UnitReexpression,
    ];

    #[must_use]
    pub const fn stage_key(self) -> &'static str {
        match self {
            Self::Mr1Permutation => "GATE-COUP-04/M0/mr-1",
            Self::Mr2VintagePolicy => "GATE-COUP-04/M0/mr-2",
            Self::Mr3AdditiveSplit => "GATE-COUP-04/M0/mr-3",
            Self::Mr4UnitReexpression => "GATE-COUP-04/M0/mr-4",
        }
    }

    #[must_use]
    pub const fn short_code(self) -> &'static str {
        match self {
            Self::Mr1Permutation => "mr-1",
            Self::Mr2VintagePolicy => "mr-2",
            Self::Mr3AdditiveSplit => "mr-3",
            Self::Mr4UnitReexpression => "mr-4",
        }
    }
}

/// Deterministic seeded PRNG (`xorshift64*`) for reproducible permutation and split trials.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    #[must_use]
    pub const fn seeded(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Fisher–Yates shuffle using only this seeded state.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        if items.len() <= 1 {
            return;
        }
        for i in (1..items.len()).rev() {
            let j = (self.next_u64() as usize) % (i + 1);
            items.swap(i, j);
        }
    }

    /// Deterministically decompose an additive annual signed integer quantity into 4 quarterly
    /// increments whose exact sum equals `annual` (`sum == annual` unconditionally).
    pub fn split_additive_quarters(&mut self, annual: i128) -> [i128; 4] {
        let base = annual / 4;
        let rem = annual - base * 4;
        let span = (base.unsigned_abs() / 4).min(100_000) as u64;
        let jitter = |rng: &mut Self| -> i128 {
            if span == 0 {
                0
            } else {
                let raw = (rng.next_u64() % (span * 2 + 1)) as i128;
                raw - span as i128
            }
        };
        let d0 = jitter(self);
        let d1 = jitter(self);
        let d2 = jitter(self);
        let q1 = base + d0;
        let q2 = base + d1;
        let q3 = base + d2;
        let q4 = base + rem - d0 - d1 - d2;
        debug_assert_eq!(q1 + q2 + q3 + q4, annual);
        [q1, q2, q3, q4]
    }
}

/// Typed refusals defined by `BD-104` negative tests.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MetamorphicError {
    /// `FPLINE-REF-103`: attempting to split a quantity across mismatched supports.
    CrossSupportSplitRefused { left: String, right: String },
    /// `FPLINE-REF-105`: attempting to split a non-additive stock or ratio across quarters.
    NonAdditiveSplitRefused { quantity_kind: &'static str },
    /// `FPLINE-REF-180`: incompatible thermal/physical basis (e.g. BTU-IT vs BTU-59F, bbl + bbl·mi).
    BasisMismatchRefused { left: &'static str, right: &'static str },
    /// `FPLINE-REF-184`: bare/dropped unit cannot be combined or re-expressed.
    DroppedUnitRefused { field: &'static str },
    /// `FPLINE-REF-187`: unregistered or literal tolerance refused (`INV-COUP-05`).
    LiteralToleranceRefused { tolerance_id: String },
    /// `FPLINE-REF-221`: vintage selection policy omitted.
    VintagePolicyMissing,
    /// `FPLINE-REF-270`: recomposed quarterly series is missing one or more quarters.
    IncompleteQuarterSeries { present_quarters: Vec<u8> },
    /// Empty family or invalid manifest.
    InvalidHarness(&'static str),
}

impl MetamorphicError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::CrossSupportSplitRefused { .. } => 103,
            Self::NonAdditiveSplitRefused { .. } => 105,
            Self::BasisMismatchRefused { .. } => 180,
            Self::DroppedUnitRefused { .. } => 184,
            Self::LiteralToleranceRefused { .. } => 187,
            Self::VintagePolicyMissing => 221,
            Self::IncompleteQuarterSeries { .. } => 270,
            Self::InvalidHarness(_) => 201,
        }
    }
}

impl fmt::Display for MetamorphicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FPLINE-REF-{}: {self:?}", self.refusal_code())
    }
}
impl std::error::Error for MetamorphicError {}

/// Explicit vintage selection policy (`BD-104` `MR-2`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VintagePolicy {
    /// Latest `(published_unix, filing_id)` at or before `cut_unix` (KA-RB-04 rule).
    LatestByPublishedThenFilingId,
}

/// Minimal vintage record for the independent `MR-2` predictor & planted `MR-1` fault control.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VintageCandidate {
    pub key: String,
    pub filing_id: String,
    pub published_unix: i64,
    pub payload_value: i128,
}

/// Independent reference predictor for `MR-2` (zero shared production code).
/// Refuses `FPLINE-REF-221` if no explicit `VintagePolicy` is supplied.
pub fn predict_vintage_winners(
    candidates: &[VintageCandidate],
    cut_unix: i64,
    policy: Option<VintagePolicy>,
) -> Result<BTreeMap<String, VintageCandidate>, MetamorphicError> {
    let Some(VintagePolicy::LatestByPublishedThenFilingId) = policy else {
        return Err(MetamorphicError::VintagePolicyMissing);
    };
    let mut seen: BTreeMap<(&str, &str), &VintageCandidate> = BTreeMap::new();
    let mut best: BTreeMap<String, VintageCandidate> = BTreeMap::new();
    for cand in candidates {
        if cand.published_unix > cut_unix {
            continue;
        }
        // Detect conflicting duplicate (key, filing_id) regardless of arrival order (Pass 8A fix).
        if let Some(prev_same) = seen.insert((cand.key.as_str(), cand.filing_id.as_str()), cand) {
            if prev_same != cand {
                return Err(MetamorphicError::InvalidHarness(
                    "conflicting duplicate (key, filing_id) vintage candidate",
                ));
            }
            continue;
        }
        match best.get(&cand.key) {
            Some(prev)
                if (prev.published_unix, prev.filing_id.as_str())
                    >= (cand.published_unix, cand.filing_id.as_str()) => {}
            _ => {
                best.insert(cand.key.clone(), cand.clone());
            }
        }
    }
    Ok(best)
}

/// Pre-registered planted order-dependent fault (`BD-043` / `BD-104` control):
/// takes the FIRST matching vintage at or before `cut_unix` instead of sorting by
/// `(published_unix, filing_id)`. `MR-1` permutation trials MUST detect this fault!
#[must_use]
pub fn planted_first_match_join(
    candidates: &[VintageCandidate],
    cut_unix: i64,
) -> BTreeMap<String, VintageCandidate> {
    let mut chosen = BTreeMap::new();
    for cand in candidates {
        if cand.published_unix <= cut_unix && !chosen.contains_key(&cand.key) {
            chosen.insert(cand.key.clone(), cand.clone());
        }
    }
    chosen
}

/// Grain classification for `MR-3` additive split admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlowGrainKind {
    AdditiveFlow,
    Stock,
    Ratio,
}

/// Quarterly observation (direct increment or year-to-date cumulative) on an explicit support.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuarterObservation {
    pub quarter: u8,
    pub support_id: String,
    pub is_ytd: bool,
    pub value: i128,
}

/// Independent `MR-3` quarterly/YTD recomposition predictor.
/// - Refuses splitting `Stock` or `Ratio` (`105`).
/// - Refuses cross-support observations (`103`).
/// - Refuses omitted quarters (`270`).
pub fn predict_quarterly_recomposition(
    kind: FlowGrainKind,
    observations: &[QuarterObservation],
) -> Result<([i128; 4], i128), MetamorphicError> {
    match kind {
        FlowGrainKind::Stock => {
            return Err(MetamorphicError::NonAdditiveSplitRefused { quantity_kind: "stock" });
        }
        FlowGrainKind::Ratio => {
            return Err(MetamorphicError::NonAdditiveSplitRefused { quantity_kind: "ratio" });
        }
        FlowGrainKind::AdditiveFlow => {}
    }
    let Some(first) = observations.first() else {
        return Err(MetamorphicError::IncompleteQuarterSeries {
            present_quarters: Vec::new(),
        });
    };
    let expected_support = first.support_id.as_str();
    let mut by_q: BTreeMap<u8, &QuarterObservation> = BTreeMap::new();
    for obs in observations {
        if obs.support_id != expected_support {
            return Err(MetamorphicError::CrossSupportSplitRefused {
                left: expected_support.to_owned(),
                right: obs.support_id.clone(),
            });
        }
        if by_q.insert(obs.quarter, obs).is_some() {
            return Err(MetamorphicError::InvalidHarness(
                "duplicate quarter observation in quarterly recomposition",
            ));
        }
    }
    let present: Vec<u8> = by_q.keys().copied().collect();
    if present != [1, 2, 3, 4] {
        return Err(MetamorphicError::IncompleteQuarterSeries {
            present_quarters: present,
        });
    }
    let mut increments = [0i128; 4];
    let mut prev_ytd = 0i128;
    let mut saw_ytd_after_q1 = false;
    let mut saw_direct_after_q1 = false;
    for q in 1u8..=4 {
        let obs = by_q[&q];
        if q > 1 {
            if obs.is_ytd {
                saw_ytd_after_q1 = true;
            } else {
                saw_direct_after_q1 = true;
            }
            if saw_ytd_after_q1 && saw_direct_after_q1 {
                return Err(MetamorphicError::InvalidHarness(
                    "mixed direct and YTD grain across Q2..Q4",
                ));
            }
        }
        if obs.is_ytd {
            increments[(q - 1) as usize] = obs
                .value
                .checked_sub(prev_ytd)
                .ok_or(MetamorphicError::InvalidHarness("quarterly YTD overflow"))?;
            prev_ytd = obs.value;
        } else {
            increments[(q - 1) as usize] = obs.value;
            prev_ytd = prev_ytd
                .checked_add(obs.value)
                .ok_or(MetamorphicError::InvalidHarness("quarterly sum overflow"))?;
        }
    }
    let annual = increments[0]
        .checked_add(increments[1])
        .and_then(|v| v.checked_add(increments[2]))
        .and_then(|v| v.checked_add(increments[3]))
        .ok_or(MetamorphicError::InvalidHarness("annual recomposition overflow"))?;
    Ok((increments, annual))
}

/// Thermal & volume unit tags for independent `MR-4` basis-guard verification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThermalOrVolumeUnit {
    DthIt,
    MmbtuIt,
    Btu59F,
    Barrel,
    CubicMetre,
    BarrelMile,
}

impl ThermalOrVolumeUnit {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DthIt => "Dth(IT)",
            Self::MmbtuIt => "MMBtu(IT)",
            Self::Btu59F => "Btu(59F)",
            Self::Barrel => "bbl",
            Self::CubicMetre => "m3",
            Self::BarrelMile => "bbl*mi",
        }
    }
}

/// Independent `MR-4` thermal/volume compatibility & exact conversion guard.
/// - Refuses dropped unit (`184`).
/// - Refuses BTU-IT vs BTU-59F mixing (`180`) and `bbl` vs `bbl·mi` mixing (`180`).
/// - Returns exact numerator/denominator ratio `target_per_source` for `Dth ↔ MMBtu` (`1/1`)
///   and `bbl ↔ m³` (`BBL_TO_M3_NUM / BBL_TO_M3_DEN`).
pub fn check_unit_reexpression_factor(
    from: Option<ThermalOrVolumeUnit>,
    to: Option<ThermalOrVolumeUnit>,
) -> Result<(i128, i128), MetamorphicError> {
    let Some(src) = from else {
        return Err(MetamorphicError::DroppedUnitRefused { field: "from_unit" });
    };
    let Some(dst) = to else {
        return Err(MetamorphicError::DroppedUnitRefused { field: "to_unit" });
    };
    use ThermalOrVolumeUnit as U;
    match (src, dst) {
        (U::DthIt, U::DthIt)
        | (U::MmbtuIt, U::MmbtuIt)
        | (U::DthIt, U::MmbtuIt)
        | (U::MmbtuIt, U::DthIt)
        | (U::Barrel, U::Barrel)
        | (U::CubicMetre, U::CubicMetre)
        | (U::BarrelMile, U::BarrelMile) => Ok((1, 1)),
        (U::Barrel, U::CubicMetre) => Ok((BBL_TO_M3_NUM, BBL_TO_M3_DEN)),
        (U::CubicMetre, U::Barrel) => Ok((BBL_TO_M3_DEN, BBL_TO_M3_NUM)),
        _ => Err(MetamorphicError::BasisMismatchRefused {
            left: src.label(),
            right: dst.label(),
        }),
    }
}

/// Decision label logged on each metamorphic trial (`BD-104`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MrDecision {
    Invariant,
    KnownChange,
    Refused,
    FaultControlCaught,
    FaultControlMissed,
}

impl MrDecision {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Invariant => "invariant",
            Self::KnownChange => "known_change",
            Self::Refused => "refused",
            Self::FaultControlCaught => "control",
            Self::FaultControlMissed => "missed",
        }
    }
}

/// Single deterministic metamorphic trial record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MetamorphicCaseRecord {
    pub family: MrFamily,
    pub step_id: String,
    pub seed: u64,
    pub tolerance_id: Option<String>,
    pub decision: MrDecision,
    pub expected_refusal: Option<u16>,
    pub observed_refusal: Option<u16>,
    pub passed: bool,
    pub detail: String,
}

/// Completed per-family `[meta]` receipt (`GATE-COUP-04/M0/mr-1`..`mr-4`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MetamorphicFamilyReceipt {
    pub gate_id: &'static str,
    pub stage_key: &'static str,
    pub family: MrFamily,
    pub commit: String,
    pub anchor_id: String,
    pub passed_cases: u64,
    pub total_cases: u64,
    pub passed: bool,
    pub cases: Vec<MetamorphicCaseRecord>,
    pub receipt_digest: [u8; 32],
}

impl MetamorphicFamilyReceipt {
    /// Convert into a typed `GateChildReceipt` (`ClaimKind::KnownAnswer`) for `CompositeGateReceipt`.
    #[must_use]
    pub fn to_gate_child_receipt(&self) -> GateChildReceipt {
        let mut hex = String::with_capacity(16);
        for b in &self.receipt_digest[..8] {
            use std::fmt::Write as _;
            let _ = write!(&mut hex, "{b:02x}");
        }
        GateChildReceipt {
            gtr_id: format!("gtr_meta_{}_{hex}", self.family.short_code()),
            gate_id: self.stage_key.to_owned(),
            claim_kind: ClaimKind::KnownAnswer,
            oracle_id: Some(format!("spec:BD-104:{}", self.family.short_code())),
            oracle_version: Some(1),
            oracle_record_digest: Some(self.receipt_digest),
            passed: self.passed,
            measured_display: format!("{}/{} trials", self.passed_cases, self.total_cases),
            expected_display: format!("{}/{} trials", self.total_cases, self.total_cases),
            max_error_display: if self.passed { "0".into() } else { "FAILED".into() },
            denominator_passed: self.passed_cases,
            denominator_total: self.total_cases,
            is_target_placeholder: false,
        }
    }
}

/// Pinned M0 metamorphic runner enforcing `ToleranceTable` registration (`FPLINE-REF-187`)
/// and emitting canonical per-family receipts.
#[derive(Clone, Debug)]
pub struct MetamorphicRunner {
    commit: String,
    anchor_id: String,
    tolerances: ToleranceTable,
    cases: BTreeMap<MrFamily, Vec<MetamorphicCaseRecord>>,
}

impl MetamorphicRunner {
    pub fn new(
        commit: impl Into<String>,
        anchor_id: impl Into<String>,
        tolerances: ToleranceTable,
    ) -> Result<Self, MetamorphicError> {
        let commit = commit.into();
        let anchor_id = anchor_id.into();
        if commit.trim().is_empty() || anchor_id.trim().is_empty() {
            return Err(MetamorphicError::InvalidHarness(
                "commit and anchor_id must be non-empty",
            ));
        }
        Ok(Self {
            commit,
            anchor_id,
            tolerances,
            cases: BTreeMap::new(),
        })
    }

    /// Verify a tolerance ID is registered in `ToleranceTable`; refuse `FPLINE-REF-187` otherwise.
    pub fn require_registered_tolerance(&self, tolerance_id: &str) -> Result<(), MetamorphicError> {
        match self.tolerances.lookup(tolerance_id) {
            Ok(_) => Ok(()),
            Err(CouponError::ToleranceUnregistered { ka_id }) => {
                Err(MetamorphicError::LiteralToleranceRefused { tolerance_id: ka_id })
            }
            Err(_) => Err(MetamorphicError::LiteralToleranceRefused {
                tolerance_id: tolerance_id.to_owned(),
            }),
        }
    }

    /// Record an exact invariance or known-change check (no tolerance row required).
    pub fn record_exact(
        &mut self,
        family: MrFamily,
        step_id: impl Into<String>,
        seed: u64,
        decision: MrDecision,
        passed: bool,
        detail: impl Into<String>,
    ) {
        self.cases.entry(family).or_default().push(MetamorphicCaseRecord {
            family,
            step_id: step_id.into(),
            seed,
            tolerance_id: None,
            decision,
            expected_refusal: None,
            observed_refusal: None,
            passed,
            detail: detail.into(),
        });
    }

    /// Record a tolerance-bounded comparison; refuses `FPLINE-REF-187` if `tolerance_id` is not
    /// registered in `ToleranceTable` (test code holds zero literal tolerances!), normalizes
    /// `observed_scale` against `row.scale` with exact checked decimal scaling, and rejects
    /// negative absolute errors.
    #[allow(clippy::too_many_arguments)]
    pub fn record_with_tolerance(
        &mut self,
        family: MrFamily,
        step_id: impl Into<String>,
        seed: u64,
        tolerance_id: &str,
        decision: MrDecision,
        observed_abs_error_scaled: i128,
        observed_scale: u8,
        detail: impl Into<String>,
    ) -> Result<bool, MetamorphicError> {
        if observed_abs_error_scaled < 0 {
            return Err(MetamorphicError::InvalidHarness(
                "observed_abs_error_scaled must be non-negative",
            ));
        }
        let row = self.tolerances.lookup(tolerance_id).map_err(|_| {
            MetamorphicError::LiteralToleranceRefused {
                tolerance_id: tolerance_id.to_owned(),
            }
        })?;
        let passed = compare_scaled_le(
            observed_abs_error_scaled,
            observed_scale,
            row.max_abs_error_mantissa,
            row.scale,
        )?;
        self.cases.entry(family).or_default().push(MetamorphicCaseRecord {
            family,
            step_id: step_id.into(),
            seed,
            tolerance_id: Some(tolerance_id.to_owned()),
            decision,
            expected_refusal: None,
            observed_refusal: None,
            passed,
            detail: detail.into(),
        });
        Ok(passed)
    }

    /// Record a negative/refusal trial asserting exact `FPLINE-REF-<code>`.
    pub fn record_refusal(
        &mut self,
        family: MrFamily,
        step_id: impl Into<String>,
        seed: u64,
        expected_code: u16,
        observed_code: Option<u16>,
        detail: impl Into<String>,
    ) -> bool {
        let passed = observed_code == Some(expected_code);
        self.cases.entry(family).or_default().push(MetamorphicCaseRecord {
            family,
            step_id: step_id.into(),
            seed,
            tolerance_id: None,
            decision: MrDecision::Refused,
            expected_refusal: Some(expected_code),
            observed_refusal: observed_code,
            passed,
            detail: detail.into(),
        });
        passed
    }

    /// Record a planted fault-control trial (`MR-1` must catch the planted order-dependent join).
    pub fn record_fault_control(
        &mut self,
        family: MrFamily,
        step_id: impl Into<String>,
        seed: u64,
        fault_caught: bool,
        detail: impl Into<String>,
    ) {
        self.cases.entry(family).or_default().push(MetamorphicCaseRecord {
            family,
            step_id: step_id.into(),
            seed,
            tolerance_id: None,
            decision: if fault_caught {
                MrDecision::FaultControlCaught
            } else {
                MrDecision::FaultControlMissed
            },
            expected_refusal: None,
            observed_refusal: None,
            passed: fault_caught,
            detail: detail.into(),
        });
    }

    /// Finalize one `MrFamily` into a canonical digest-bound receipt.
    pub fn finalize_family(&self, family: MrFamily) -> Result<MetamorphicFamilyReceipt, MetamorphicError> {
        let cases = self
            .cases
            .get(&family)
            .cloned()
            .filter(|v| !v.is_empty())
            .ok_or(MetamorphicError::InvalidHarness("family has zero recorded trials"))?;
        let mut step_ids = BTreeSet::new();
        for c in &cases {
            if !step_ids.insert(c.step_id.as_str()) {
                return Err(MetamorphicError::InvalidHarness(
                    "duplicate step_id within metamorphic family",
                ));
            }
        }
        let total_cases = cases.len() as u64;
        let passed_cases = cases.iter().filter(|c| c.passed).count() as u64;
        let passed = passed_cases == total_cases;

        fn push_lp(h: &mut Hasher, s: &str) {
            h.update(&(s.len() as u64).to_le_bytes());
            h.update(s.as_bytes());
        }
        let mut h = Hasher::new();
        h.update(b"fpline.coupon.gate-coup-04.family/1\0");
        push_lp(&mut h, family.stage_key());
        push_lp(&mut h, &self.commit);
        push_lp(&mut h, &self.anchor_id);
        h.update(&passed_cases.to_le_bytes());
        h.update(&total_cases.to_le_bytes());
        for c in &cases {
            push_lp(&mut h, &c.step_id);
            h.update(&c.seed.to_le_bytes());
            push_lp(&mut h, c.decision.as_str());
            h.update(&[u8::from(c.passed)]);
            match &c.tolerance_id {
                Some(tid) => {
                    h.update(&[1]);
                    push_lp(&mut h, tid);
                }
                None => {
                    h.update(&[0]);
                }
            }
            match c.expected_refusal {
                Some(code) => {
                    h.update(&[1]);
                    h.update(&code.to_le_bytes());
                }
                None => {
                    h.update(&[0]);
                }
            }
            match c.observed_refusal {
                Some(code) => {
                    h.update(&[1]);
                    h.update(&code.to_le_bytes());
                }
                None => {
                    h.update(&[0]);
                }
            }
            push_lp(&mut h, &c.detail);
        }
        let receipt_digest = *h.finalize().as_bytes();
        // Bind canonical digest cleanly via core hash helper for domain separation.
        let final_digest = *hash(&receipt_digest).as_bytes();

        Ok(MetamorphicFamilyReceipt {
            gate_id: GATE_COUP_04_ID,
            stage_key: family.stage_key(),
            family,
            commit: self.commit.clone(),
            anchor_id: self.anchor_id.clone(),
            passed_cases,
            total_cases,
            passed,
            cases,
            receipt_digest: final_digest,
        })
    }
}

fn compare_scaled_le(
    obs_mantissa: i128,
    obs_scale: u8,
    tol_mantissa: i128,
    tol_scale: u8,
) -> Result<bool, MetamorphicError> {
    if obs_scale == tol_scale {
        return Ok(obs_mantissa <= tol_mantissa);
    }
    if obs_scale < tol_scale {
        let pow = 10i128
            .checked_pow(u32::from(tol_scale - obs_scale))
            .ok_or(MetamorphicError::InvalidHarness("tolerance scale diff overflow"))?;
        let lhs = obs_mantissa
            .checked_mul(pow)
            .ok_or(MetamorphicError::InvalidHarness("observed error scaling overflow"))?;
        Ok(lhs <= tol_mantissa)
    } else {
        let pow = 10i128
            .checked_pow(u32::from(obs_scale - tol_scale))
            .ok_or(MetamorphicError::InvalidHarness("tolerance scale diff overflow"))?;
        let rhs = tol_mantissa
            .checked_mul(pow)
            .ok_or(MetamorphicError::InvalidHarness("tolerance bound scaling overflow"))?;
        Ok(obs_mantissa <= rhs)
    }
}
