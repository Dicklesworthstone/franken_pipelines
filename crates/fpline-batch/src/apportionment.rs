//! Monthly nomination-and-apportionment (prorationing) rule family (`KA-LIQ-04`, §18.3.1),
//! multi-constraint atomic awards, history accrual with verification, identity-swap self-check
//! (`INV-LIQ-04`), jurisdictional basis enforcement (`INV-LIQ-06`), and segment-month
//! conservation (`INV-LIQ-01`, `FPLINE-REF-154`).
//!
//! All quantities are exact `fpline_units::Rational` — zero bare floats (`INV-CORE-13`).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, Hasher};
use fpline_time::business::NominationMonth;
use fpline_time::{CivilDate, Cycle as GasCycle, Month};
use fpline_units::Rational;

use crate::error::{BatchError, abs_rat, cmp_rat, hash_rat, hash_str, min_rat};

/// Jurisdictional regime governing a liquids pipeline service (`INV-LIQ-06`).
/// `IcaOil` (US FERC) NEVER qualifies a Canadian (`CerOil`) service.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum JurisdictionalBasis {
    IcaOil,
    CerOil,
}

impl JurisdictionalBasis {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IcaOil => "ICA-oil",
            Self::CerOil => "CER-oil",
        }
    }
}

/// Shipper historical status under a prorationing tariff (§18.2, §18.3.1).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ShipperStatus {
    Regular,
    New,
}

impl ShipperStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::New => "new",
        }
    }
}

/// Basis on which future shipper history accrues under the governing tariff.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryAccrualBasis {
    /// History accrues strictly from verified actual shipments (Platte / anti-inflation tariffs).
    Shipments,
    /// History accrues from verified accepted allocations.
    Allocations,
}

/// Monthly liquids nomination (`lnm_`, §18.2).
/// Keeps submitted, verified, accepted, and shipped quantities strictly separate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiquidsNomination {
    pub nomination_id: String,
    pub shipper_id: String,
    pub month: Month,
    pub nomination_month: Option<NominationMonth>,
    /// Gas `Cycle` is structurally forbidden on liquids nominations -> `FPLINE-REF-103`.
    pub forbidden_gas_cycle: Option<GasCycle>,
    pub origin: String,
    pub destination: String,
    /// Ordered segments traversed by this nomination.
    pub route_segments: Vec<String>,
    /// Optional receiving terminal constraint.
    pub receiving_terminal: Option<String>,
    pub grade: String,
    /// Raw submitted nomination volume (bbl/d or total monthly bbl on declared basis).
    pub submitted_volume: Rational,
    /// Verified volume after carrier verification (None = unverified; Some(0) = failed verification).
    pub verified_volume: Option<Rational>,
    pub committed: bool,
    pub jurisdictional_basis: JurisdictionalBasis,
    pub agreement_ref: Option<String>,
    pub tariff_ref: String,
    pub clause_citation: String,
    pub timestamp_unix_secs: i64,
    pub creditworthy: bool,
    pub in_spec: bool,
    pub rate_on_file: bool,
}

impl LiquidsNomination {
    /// Effective tender volume entering apportionment: uses `verified_volume` when provided,
    /// otherwise `submitted_volume`.
    #[must_use]
    pub fn effective_tender(&self) -> Rational {
        self.verified_volume.unwrap_or(self.submitted_volume)
    }
}

/// Shipper historical base-period record (`hst_`, §18.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShipperHistory {
    pub history_id: String,
    pub shipper_id: String,
    pub base_period: String,
    /// Historical volume `H_s` over the base period.
    pub shipments: Rational,
    pub status: ShipperStatus,
    pub status_change_date: Option<CivilDate>,
    /// True if the tariff prohibits transferring this history from another shipper.
    pub transfer_restricted: bool,
    /// Set if this history claim was received via transfer from another shipper.
    pub transferred_from: Option<String>,
    /// Explicit tariff approval reference if transfer is allowed.
    pub transfer_approved: bool,
}

impl ShipperHistory {
    /// Effective eligible regular status and history volume after enforcing transfer restrictions.
    #[must_use]
    pub fn effective_status_and_history(&self) -> (ShipperStatus, Rational) {
        if self.transferred_from.is_some() && self.transfer_restricted && !self.transfer_approved {
            return (ShipperStatus::New, Rational::ZERO);
        }
        match self.status {
            ShipperStatus::Regular if self.shipments.is_positive() => {
                (ShipperStatus::Regular, self.shipments)
            }
            _ => (ShipperStatus::New, Rational::ZERO),
        }
    }
}

/// Filed prorationing rule parameters on a constrained segment or terminal (§18.3.1).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApportionmentRule {
    pub rule_id: String,
    pub tariff_ref: String,
    pub clause_citation: String,
    pub jurisdictional_basis: JurisdictionalBasis,
    /// New-shipper pool fraction `φ` (e.g. `1/10` for Enbridge ND).
    pub phi: Rational,
    /// Per-new-shipper cap fraction `κ` of `C_m` (e.g. `25/1000` or `1/100` for Enbridge ND).
    pub kappa: Rational,
    /// Optional explicit new-shipper reserve volume override (e.g. `10` in the separate equal-share oracle).
    pub new_pool_volume_override: Option<Rational>,
    /// Optional explicit per-new-shipper cap volume override (e.g. `8` in the separate equal-share oracle).
    pub new_cap_volume_override: Option<Rational>,
    /// Whether unused new-shipper pool spills back to regular shippers per the filed rule.
    pub unused_new_to_regular: bool,
    /// Whether unused regular pool spills over to new shippers per the filed rule.
    pub unused_regular_to_new: bool,
    pub accrual_basis: HistoryAccrualBasis,
}

impl ApportionmentRule {
    /// Dated Enbridge North Dakota prorationing rule (`φ = 0.10`, `κ = 0.025` or `0.01`).
    pub fn enbridge_nd(
        kappa_num: i128,
        kappa_den: u128,
        clause_citation: impl Into<String>,
    ) -> Result<Self, BatchError> {
        Ok(Self {
            rule_id: format!("rule_enbridge_nd_k{kappa_num}_{kappa_den}"),
            tariff_ref: "ENBRIDGE-ND-FERC-SYNTH".into(),
            clause_citation: clause_citation.into(),
            jurisdictional_basis: JurisdictionalBasis::IcaOil,
            phi: Rational::new(1, 10)?,
            kappa: Rational::new(kappa_num, kappa_den)?,
            new_pool_volume_override: None,
            new_cap_volume_override: None,
            unused_new_to_regular: true,
            unused_regular_to_new: false,
            accrual_basis: HistoryAccrualBasis::Shipments,
        })
    }

    /// Separate equal-share reserve oracle (`reserve = 10`, `cap = 8`, zero spill).
    pub fn synthetic_equal_share_reserve(
        reserve: i128,
        per_shipper_cap: i128,
        clause_citation: impl Into<String>,
    ) -> Result<Self, BatchError> {
        Ok(Self {
            rule_id: format!("rule_eq_share_r{reserve}_c{per_shipper_cap}"),
            tariff_ref: "SYNTH-EQSHARE-TARIFF".into(),
            clause_citation: clause_citation.into(),
            jurisdictional_basis: JurisdictionalBasis::IcaOil,
            phi: Rational::ZERO,
            kappa: Rational::ZERO,
            new_pool_volume_override: Some(Rational::from_integer(reserve)),
            new_cap_volume_override: Some(Rational::from_integer(per_shipper_cap)),
            unused_new_to_regular: false,
            unused_regular_to_new: false,
            accrual_basis: HistoryAccrualBasis::Shipments,
        })
    }
}

/// Per-shipper allocation receipt inside an `ApportionmentEvent` (`apr_`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShipperAllocation {
    pub shipper_id: String,
    pub nomination_id: String,
    pub effective_status: ShipperStatus,
    pub submitted_volume: Rational,
    pub verified_volume: Rational,
    pub awarded_volume: Rational,
    pub clause_citation: String,
    pub limiting_resource: Option<String>,
}

/// Single-segment apportionment result (`apr_`, §18.2, `INV-LIQ-02`, `INV-LIQ-04`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApportionmentEvent {
    pub event_id: String,
    pub segment_id: String,
    pub month_label: String,
    pub capacity: Rational,
    pub regular_pool: Rational,
    pub new_pool: Rational,
    pub total_nominated: Rational,
    pub total_awarded: Rational,
    pub apportionment_pct: Rational,
    pub rule_id: String,
    pub clause_citation: String,
    pub allocations: BTreeMap<String, ShipperAllocation>,
    pub identity_swap_self_check_passed: bool,
    pub digest: Digest,
}

impl ClassifiedOutput for ApportionmentEvent {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Canonical effect key grammar for gym/shadow apportionment commits (§18.5):
/// `fpline1:sim.<scenario>.<seal8>:apr:<system>:<segment>:NM<YYYY>-<MM>:g0`.
#[must_use]
pub fn apportionment_effect_key(
    scenario: &str,
    seal8: &str,
    system_id: &str,
    segment_id: &str,
    month: Month,
) -> String {
    format!(
        "fpline1:sim.{scenario}.{seal8}:apr:{system_id}:{segment_id}:NM{:04}-{:02}:g0",
        month.year(),
        month.month()
    )
}

/// Validate a single nomination against `INV-LIQ-06`, `FPLINE-REF-103`, `767`, and `761`.
pub fn admit_tender(
    nom: &LiquidsNomination,
    service_jurisdiction: JurisdictionalBasis,
    available_capacity: Rational,
    carrier_refused_without_cause: bool,
) -> Result<(), BatchError> {
    if nom.forbidden_gas_cycle.is_some() {
        return Err(BatchError::SupportMismatch {
            detail: format!(
                "liquids nomination `{}` cannot carry a gas Cycle; use NominationMonth",
                nom.nomination_id
            ),
        });
    }
    if nom.clause_citation.trim().is_empty() || nom.tariff_ref.trim().is_empty() {
        return Err(BatchError::ProrationNotFiled {
            segment_id: nom
                .route_segments
                .first()
                .cloned()
                .unwrap_or_else(|| "UNKNOWN".into()),
            detail: format!("nomination `{}` is missing tariff_ref or clause_citation", nom.nomination_id),
        });
    }
    if !nom.rate_on_file {
        return Err(BatchError::MovementNotOnFile {
            detail: format!(
                "nomination `{}` ({} -> {}) has no rate on file under ICA §6 / governing tariff",
                nom.nomination_id, nom.origin, nom.destination
            ),
        });
    }
    // INV-LIQ-06: ICA-oil never qualifies a Canadian CER service, and committed service needs agreement.
    if nom.jurisdictional_basis != service_jurisdiction {
        return Err(BatchError::MovementNotOnFile {
            detail: format!(
                "INV-LIQ-06: nomination `{}` jurisdictional basis `{}` does not match service `{}`",
                nom.nomination_id,
                nom.jurisdictional_basis.as_str(),
                service_jurisdiction.as_str()
            ),
        });
    }
    if nom.committed && nom.agreement_ref.as_deref().is_none_or(|s| s.trim().is_empty()) {
        return Err(BatchError::MovementNotOnFile {
            detail: format!(
                "INV-LIQ-06: committed nomination `{}` requires an explicit agreement_ref",
                nom.nomination_id
            ),
        });
    }
    if nom.submitted_volume.numerator() < 0 {
        return Err(BatchError::InvalidInput {
            field: "submitted_volume",
            detail: "submitted volume must be non-negative".into(),
        });
    }
    if let Some(v) = nom.verified_volume
        && v.numerator() < 0
    {
        return Err(BatchError::InvalidInput {
            field: "verified_volume",
            detail: "verified volume must be non-negative".into(),
        });
    }
    // ICA §1(4) / CER s.239(1): refusing a feasible, creditworthy, in-spec tender -> REF-761!
    if carrier_refused_without_cause
        && nom.creditworthy
        && nom.in_spec
        && nom.effective_tender().is_positive()
        && cmp_rat(available_capacity, Rational::ZERO)? == Ordering::Greater
    {
        return Err(BatchError::TenderRefused {
            shipper_id: nom.shipper_id.clone(),
            detail: format!(
                "feasible, creditworthy, in-spec tender `{}` refused despite available capacity",
                nom.nomination_id
            ),
        });
    }
    Ok(())
}

/// Compute single-segment monthly apportionment (`KA-LIQ-04`, §18.3.1) using exact `Rational`
/// water-filling for both the capped equal-share new-shipper pool and the history-weighted
/// regular pool, then run the §18.5 identity-swap equivariance self-check (`INV-LIQ-04`).
pub fn apportion_segment(
    segment_id: &str,
    month: Month,
    capacity: Rational,
    rule: &ApportionmentRule,
    nominations: &[LiquidsNomination],
    histories: &BTreeMap<String, ShipperHistory>,
) -> Result<ApportionmentEvent, BatchError> {
    let mut ev = apportion_segment_core(segment_id, month, capacity, rule, nominations, histories)?;
    let self_ok = verify_identity_swap_equivariance(segment_id, month, capacity, rule, nominations, histories, &ev)?;
    ev.identity_swap_self_check_passed = self_ok;
    Ok(ev)
}

fn apportion_segment_core(
    segment_id: &str,
    month: Month,
    capacity: Rational,
    rule: &ApportionmentRule,
    nominations: &[LiquidsNomination],
    histories: &BTreeMap<String, ShipperHistory>,
) -> Result<ApportionmentEvent, BatchError> {
    if segment_id.trim().is_empty() {
        return Err(BatchError::InvalidInput {
            field: "segment_id",
            detail: "segment_id must be non-empty".into(),
        });
    }
    if rule.clause_citation.trim().is_empty() {
        return Err(BatchError::ProrationNotFiled {
            segment_id: segment_id.to_owned(),
            detail: "apportionment rule must cite its filed tariff clause".into(),
        });
    }
    if capacity.numerator() < 0 {
        return Err(BatchError::InvalidInput {
            field: "capacity",
            detail: "segment capacity must be non-negative".into(),
        });
    }
    if cmp_rat(rule.phi, Rational::ZERO)? == Ordering::Less
        || cmp_rat(rule.phi, Rational::ONE)? == Ordering::Greater
    {
        return Err(BatchError::InvalidInput {
            field: "phi",
            detail: "phi must be in [0, 1]".into(),
        });
    }

    // Validate & sort nominations by shipper_id so input ordering never alters results.
    let mut by_shipper: BTreeMap<String, &LiquidsNomination> = BTreeMap::new();
    for nom in nominations {
        admit_tender(nom, rule.jurisdictional_basis, capacity, false)?;
        if nom.month != month {
            return Err(BatchError::InvalidInput {
                field: "month",
                detail: format!("nomination `{}` month does not match target month", nom.nomination_id),
            });
        }
        if by_shipper.insert(nom.shipper_id.clone(), nom).is_some() {
            return Err(BatchError::InvalidInput {
                field: "shipper_id",
                detail: format!("duplicate nomination for shipper `{}` in month", nom.shipper_id),
            });
        }
    }

    let mut total_nominated = Rational::ZERO;
    let mut regular_tenders: BTreeMap<String, (Rational, Rational)> = BTreeMap::new(); // (n_s, H_s)
    let mut new_tenders: BTreeMap<String, Rational> = BTreeMap::new();
    let mut eff_status_map: BTreeMap<String, ShipperStatus> = BTreeMap::new();

    for (sid, nom) in &by_shipper {
        let tender = nom.effective_tender();
        total_nominated = total_nominated.checked_add(tender)?;
        let (st, hist_vol) = histories
            .get(sid)
            .map_or((ShipperStatus::New, Rational::ZERO), ShipperHistory::effective_status_and_history);
        eff_status_map.insert(sid.clone(), st);
        match st {
            ShipperStatus::Regular => {
                regular_tenders.insert(sid.clone(), (tender, hist_vol));
            }
            ShipperStatus::New => {
                new_tenders.insert(sid.clone(), tender);
            }
        }
    }

    let new_pool = match rule.new_pool_volume_override {
        Some(v) => min_rat(v, capacity)?,
        None => rule.phi.checked_mul(capacity)?,
    };
    let regular_pool = capacity.checked_sub(new_pool)?;
    let new_cap = match rule.new_cap_volume_override {
        Some(v) => v,
        None => rule.kappa.checked_mul(capacity)?,
    };

    let mut awards: BTreeMap<String, Rational> = BTreeMap::new();
    for sid in by_shipper.keys() {
        awards.insert(sid.clone(), Rational::ZERO);
    }

    if cmp_rat(total_nominated, capacity)? != Ordering::Greater
        && rule.new_pool_volume_override.is_none()
        && rule.new_cap_volume_override.is_none()
    {
        // Unconstrained month: every shipper gets full verified tender.
        for (sid, nom) in &by_shipper {
            awards.insert(sid.clone(), nom.effective_tender());
        }
    } else {
        // 1. Capped equal-share new-shipper pool (§18.3.1):
        //    b_s = min(n_s, new_cap); water-fill equal share λ until Σ a_s = min(N_m, Σ b_s).
        let (new_awards, new_used) = waterfill_equal_share(&new_tenders, new_pool, new_cap)?;
        for (sid, a) in new_awards {
            awards.insert(sid, a);
        }
        let unused_new = new_pool.checked_sub(new_used)?;
        let eff_regular_pool = if rule.unused_new_to_regular {
            regular_pool.checked_add(unused_new)?
        } else {
            regular_pool
        };

        // 2. Iterative history-weighted regular-shipper pool with shortfall redistribution:
        let (reg_awards, reg_used) = waterfill_pro_rata(&regular_tenders, eff_regular_pool)?;
        for (sid, a) in reg_awards {
            awards.insert(sid, a);
        }

        // 3. Optional spill of unused regular capacity back to new shippers ONLY if filed rule permits.
        if rule.unused_regular_to_new {
            let unused_reg = eff_regular_pool.checked_sub(reg_used)?;
            if unused_reg.is_positive() {
                let mut rem_new: BTreeMap<String, Rational> = BTreeMap::new();
                for (sid, tender) in &new_tenders {
                    let already = awards[sid];
                    let cap_rem = min_rat(*tender, new_cap)?.checked_sub(already)?;
                    if cap_rem.is_positive() {
                        rem_new.insert(sid.clone(), cap_rem);
                    }
                }
                let (extra, _) = waterfill_equal_share(&rem_new, unused_reg, new_cap)?;
                for (sid, add) in extra {
                    let cur = awards[&sid];
                    awards.insert(sid, cur.checked_add(add)?);
                }
            }
        }
    }

    // Verify INV-LIQ-02: Σ a_s <= C_m!
    let mut total_awarded = Rational::ZERO;
    for a in awards.values() {
        total_awarded = total_awarded.checked_add(*a)?;
    }
    if cmp_rat(total_awarded, capacity)? == Ordering::Greater {
        return Err(BatchError::ApportionedAboveCapacity {
            resource_id: segment_id.to_owned(),
            detail: "internal invariant breach: Σ a_s exceeded capacity".into(),
        });
    }

    let apportionment_pct = if total_nominated.is_positive()
        && cmp_rat(total_nominated, capacity)? == Ordering::Greater
    {
        total_nominated.checked_sub(capacity)?.checked_div(total_nominated)?
    } else {
        Rational::ZERO
    };

    let month_label = format!("NM{:04}-{:02}", month.year(), month.month());
    let mut allocations = BTreeMap::new();
    for (sid, nom) in &by_shipper {
        let awarded = awards[sid];
        let limiting = if cmp_rat(awarded, nom.effective_tender())? == Ordering::Less {
            Some(segment_id.to_owned())
        } else {
            None
        };
        allocations.insert(
            sid.clone(),
            ShipperAllocation {
                shipper_id: sid.clone(),
                nomination_id: nom.nomination_id.clone(),
                effective_status: eff_status_map[sid],
                submitted_volume: nom.submitted_volume,
                verified_volume: nom.effective_tender(),
                awarded_volume: awarded,
                clause_citation: rule.clause_citation.clone(),
                limiting_resource: limiting,
            },
        );
    }

    let mut h = Hasher::new();
    h.update(b"fpline.batch.apr.v1\0");
    hash_str(&mut h, segment_id);
    hash_str(&mut h, &month_label);
    hash_str(&mut h, &rule.rule_id);
    hash_str(&mut h, &rule.clause_citation);
    hash_rat(&mut h, capacity);
    hash_rat(&mut h, total_nominated);
    hash_rat(&mut h, total_awarded);
    for (sid, alloc) in &allocations {
        hash_str(&mut h, sid);
        hash_str(&mut h, alloc.effective_status.as_str());
        hash_rat(&mut h, alloc.awarded_volume);
        hash_str(&mut h, &alloc.clause_citation);
    }
    let digest = h.finalize();
    let event_id = format!("apr_{}", &digest.to_hex()[..16]);

    Ok(ApportionmentEvent {
        event_id,
        segment_id: segment_id.to_owned(),
        month_label,
        capacity,
        regular_pool,
        new_pool,
        total_nominated,
        total_awarded,
        apportionment_pct,
        rule_id: rule.rule_id.clone(),
        clause_citation: rule.clause_citation.clone(),
        allocations,
        identity_swap_self_check_passed: false,
        digest,
    })
}

/// Exact water-filling for capped equal-share new-shipper pool:
/// `b_s = min(n_s, cap)`, `a_s = min(b_s, λ)` such that `Σ a_s = min(pool, Σ b_s)`.
fn waterfill_equal_share(
    tenders: &BTreeMap<String, Rational>,
    pool: Rational,
    cap: Rational,
) -> Result<(BTreeMap<String, Rational>, Rational), BatchError> {
    let mut awards: BTreeMap<String, Rational> = BTreeMap::new();
    let mut caps: BTreeMap<String, Rational> = BTreeMap::new();
    let mut sum_caps = Rational::ZERO;
    for (sid, n_s) in tenders {
        let b_s = min_rat(*n_s, cap)?;
        awards.insert(sid.clone(), Rational::ZERO);
        if b_s.is_positive() {
            sum_caps = sum_caps.checked_add(b_s)?;
            caps.insert(sid.clone(), b_s);
        }
    }
    let mut rem_pool = min_rat(pool, sum_caps)?;
    let mut total_used = Rational::ZERO;

    while rem_pool.is_positive() && !caps.is_empty() {
        let count = Rational::from_integer(i128::try_from(caps.len()).map_err(|_| {
            BatchError::InvalidInput {
                field: "shippers",
                detail: "shipper count overflow".into(),
            }
        })?);
        let eq = rem_pool.checked_div(count)?;
        let mut capped_out = Vec::new();
        for (sid, b_s) in &caps {
            if cmp_rat(*b_s, eq)? != Ordering::Greater {
                capped_out.push((sid.clone(), *b_s));
            }
        }
        if capped_out.is_empty() {
            for sid in caps.keys() {
                awards.insert(sid.clone(), eq);
                total_used = total_used.checked_add(eq)?;
            }
            break;
        }
        for (sid, b_s) in capped_out {
            caps.remove(&sid);
            awards.insert(sid, b_s);
            rem_pool = rem_pool.checked_sub(b_s)?;
            total_used = total_used.checked_add(b_s)?;
        }
    }
    Ok((awards, total_used))
}

/// Exact iterative pro-rata water-filling for regular shippers by history `H_s`.
fn waterfill_pro_rata(
    tenders: &BTreeMap<String, (Rational, Rational)>,
    pool: Rational,
) -> Result<(BTreeMap<String, Rational>, Rational), BatchError> {
    let mut awards: BTreeMap<String, Rational> = BTreeMap::new();
    let mut active: BTreeMap<String, (Rational, Rational)> = BTreeMap::new();
    for (sid, &(n_s, h_s)) in tenders {
        awards.insert(sid.clone(), Rational::ZERO);
        if n_s.is_positive() && h_s.is_positive() {
            active.insert(sid.clone(), (n_s, h_s));
        }
    }
    let mut rem_pool = pool;
    let mut total_used = Rational::ZERO;

    while rem_pool.is_positive() && !active.is_empty() {
        let mut sum_h = Rational::ZERO;
        for &(_, h_s) in active.values() {
            sum_h = sum_h.checked_add(h_s)?;
        }
        if !sum_h.is_positive() {
            break;
        }
        let mut capped_out = Vec::new();
        for (sid, &(n_s, h_s)) in &active {
            let share = rem_pool.checked_mul(h_s)?.checked_div(sum_h)?;
            if cmp_rat(n_s, share)? != Ordering::Greater {
                capped_out.push((sid.clone(), n_s));
            }
        }
        if capped_out.is_empty() {
            for (sid, &(_, h_s)) in &active {
                let share = rem_pool.checked_mul(h_s)?.checked_div(sum_h)?;
                awards.insert(sid.clone(), share);
                total_used = total_used.checked_add(share)?;
            }
            break;
        }
        for (sid, n_s) in capped_out {
            active.remove(&sid);
            awards.insert(sid, n_s);
            rem_pool = rem_pool.checked_sub(n_s)?;
            total_used = total_used.checked_add(n_s)?;
        }
    }
    Ok((awards, total_used))
}

/// §18.5 identity-swap equivariance self-check (`INV-LIQ-04`):
/// Relabels every shipper `s -> swap(s)` (reversing sorted shipper IDs) across both nominations
/// and histories, recomputes apportionment, and verifies `award_swapped[swap(s)] == award[s]`
/// for every shipper!
pub fn verify_identity_swap_equivariance(
    segment_id: &str,
    month: Month,
    capacity: Rational,
    rule: &ApportionmentRule,
    nominations: &[LiquidsNomination],
    histories: &BTreeMap<String, ShipperHistory>,
    baseline: &ApportionmentEvent,
) -> Result<bool, BatchError> {
    let ids: Vec<String> = baseline.allocations.keys().cloned().collect();
    if ids.len() < 2 {
        return Ok(true);
    }
    let mut perm: BTreeMap<String, String> = BTreeMap::new();
    for (i, id) in ids.iter().enumerate() {
        perm.insert(id.clone(), ids[ids.len() - 1 - i].clone());
    }
    let swapped_noms: Vec<LiquidsNomination> = nominations
        .iter()
        .map(|n| {
            let mut c = n.clone();
            if let Some(mapped) = perm.get(&n.shipper_id) {
                c.shipper_id = mapped.clone();
            }
            c
        })
        .collect();
    let mut swapped_hists = BTreeMap::new();
    for (sid, h) in histories {
        let mapped = perm.get(sid).cloned().unwrap_or_else(|| sid.clone());
        let mut hc = h.clone();
        hc.shipper_id = mapped.clone();
        swapped_hists.insert(mapped, hc);
    }
    let swapped_ev =
        apportion_segment_core(segment_id, month, capacity, rule, &swapped_noms, &swapped_hists)?;
    for (orig_id, mapped_id) in &perm {
        let orig_award = baseline.allocations[orig_id].awarded_volume;
        let swapped_award = swapped_ev.allocations[mapped_id].awarded_volume;
        if orig_award != swapped_award {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Resource constraint (segment or receiving terminal) in a multi-constraint apportionment problem.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResourceConstraint {
    pub resource_id: String,
    pub capacity: Rational,
    pub rule: ApportionmentRule,
}

/// Atomic multi-constraint apportionment outcome (`KA-LIQ-04`):
/// Every nomination crossing multiple segments and/or a receiving terminal receives ONE atomic
/// award naming its exact `limiting_resource`, with `Σ a_s <= C_r` on every constrained resource.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MultiConstraintResult {
    pub month_label: String,
    pub atomic_awards: BTreeMap<String, ShipperAllocation>,
    pub per_resource_used: BTreeMap<String, Rational>,
    pub digest: Digest,
}

impl ClassifiedOutput for MultiConstraintResult {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// The nominations that use `resource_id`, each cut to what its other resources let through.
/// The shipper in `uncut`, if any, enters at its full tender instead.
fn nominations_entering(
    resource_id: &str,
    nominations: &[LiquidsNomination],
    shipper_resources: &BTreeMap<String, Vec<String>>,
    per_res_cap: &BTreeMap<(String, String), Rational>,
    uncut: Option<&str>,
) -> Result<Vec<LiquidsNomination>, BatchError> {
    let mut entering = Vec::new();
    for n in nominations {
        let Some(used) = shipper_resources
            .get(&n.shipper_id)
            .filter(|used| used.iter().any(|r| r == resource_id))
        else {
            continue;
        };
        let mut cap = n.effective_tender();
        if uncut != Some(n.shipper_id.as_str()) {
            for other in used.iter().filter(|r| r.as_str() != resource_id) {
                cap = min_rat(cap, per_res_cap[&(other.clone(), n.shipper_id.clone())])?;
            }
        }
        let mut cut = n.clone();
        cut.verified_volume = Some(cap);
        entering.push(cut);
    }
    Ok(entering)
}

/// Compute one atomic award per nomination across shared route segments and receiving terminals.
/// Uses iterative bottleneck clamping (max-min / progressive filling under each resource's filed
/// rule) so no nomination ever gets split per-segment awards, every constraint satisfies
/// `Σ a_s <= C_r`, and freed upstream slack is redistributed cleanly under the filed rule!
pub fn apportion_multi_constraint(
    month: Month,
    constraints: &[ResourceConstraint],
    nominations: &[LiquidsNomination],
    histories: &BTreeMap<String, ShipperHistory>,
) -> Result<MultiConstraintResult, BatchError> {
    if constraints.is_empty() {
        return Err(BatchError::InvalidInput {
            field: "constraints",
            detail: "at least one resource constraint is required".into(),
        });
    }
    let mut constraint_map: BTreeMap<String, &ResourceConstraint> = BTreeMap::new();
    for c in constraints {
        constraint_map.insert(c.resource_id.clone(), c);
    }

    // Track per-(resource, shipper) award caps, initialized to verified tender.
    // When evaluating resource `r`, each shipper `s` enters with `min_{r' != r} per_res_cap[(r', s)]`
    // so downstream bottlenecks release upstream slack cleanly to unconstrained shippers!
    let mut per_res_cap: BTreeMap<(String, String), Rational> = BTreeMap::new();
    let mut shipper_resources: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut clause_by_shipper: BTreeMap<String, String> = BTreeMap::new();
    for n in nominations {
        let tender = n.effective_tender();
        let mut rlist = Vec::new();
        for c in constraints {
            let uses = n.route_segments.iter().any(|s| s == &c.resource_id)
                || n.receiving_terminal.as_deref() == Some(c.resource_id.as_str());
            if uses {
                per_res_cap.insert((c.resource_id.clone(), n.shipper_id.clone()), tender);
                rlist.push(c.resource_id.clone());
            }
        }
        shipper_resources.insert(n.shipper_id.clone(), rlist);
        clause_by_shipper.insert(n.shipper_id.clone(), n.clause_citation.clone());
    }

    // Progressive fixed-point convergence across all constrained segments & receiving terminals.
    for _ in 0..=(constraints.len() + nominations.len()) * 2 + 4 {
        let mut changed = false;
        for c in constraints {
            let sub_noms = nominations_entering(
                &c.resource_id,
                nominations,
                &shipper_resources,
                &per_res_cap,
                None,
            )?;
            if sub_noms.is_empty() {
                continue;
            }
            let ev = apportion_segment_core(
                &c.resource_id,
                month,
                c.capacity,
                &c.rule,
                &sub_noms,
                histories,
            )?;
            for (sid, alloc) in &ev.allocations {
                let key = (c.resource_id.clone(), sid.clone());
                if per_res_cap[&key] != alloc.awarded_volume {
                    per_res_cap.insert(key, alloc.awarded_volume);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }

    // Derive ONE atomic award per shipper = min across its traversed resources.
    let mut current_cap: BTreeMap<String, Rational> = BTreeMap::new();
    let mut limiting_res: BTreeMap<String, Option<String>> = BTreeMap::new();
    for n in nominations {
        let tender = n.effective_tender();
        let mut award = tender;
        for r_id in &shipper_resources[&n.shipper_id] {
            award = min_rat(award, per_res_cap[&(r_id.clone(), n.shipper_id.clone())])?;
        }
        current_cap.insert(n.shipper_id.clone(), award);
        limiting_res.insert(n.shipper_id.clone(), None);
    }

    // Verify Σ a_s <= C_r on EVERY constrained resource and name the one that limits each cut award.
    // A full resource limits a shipper only if it would award no more even with the shipper's whole
    // tender entering it. Otherwise it is full with other shippers' barrels, freed by a tighter
    // resource elsewhere on this shipper's route.
    let mut full_only: BTreeMap<String, &ResourceConstraint> = BTreeMap::new();
    let mut per_resource_used: BTreeMap<String, Rational> = BTreeMap::new();
    for c in constraints {
        let mut used = Rational::ZERO;
        for n in nominations {
            let uses = shipper_resources
                .get(&n.shipper_id)
                .is_some_and(|rs| rs.iter().any(|r| r == &c.resource_id));
            if uses {
                used = used.checked_add(current_cap[&n.shipper_id])?;
            }
        }
        if cmp_rat(used, c.capacity)? == Ordering::Greater {
            return Err(BatchError::ApportionedAboveCapacity {
                resource_id: c.resource_id.clone(),
                detail: "multi-constraint award sum exceeds resource capacity".into(),
            });
        }
        per_resource_used.insert(c.resource_id.clone(), used);
        if used == c.capacity {
            for n in nominations {
                let uses = shipper_resources
                    .get(&n.shipper_id)
                    .is_some_and(|rs| rs.iter().any(|r| r == &c.resource_id));
                if uses
                    && cmp_rat(current_cap[&n.shipper_id], n.effective_tender())? == Ordering::Less
                    && limiting_res[&n.shipper_id].is_none()
                {
                    let entering = nominations_entering(
                        &c.resource_id,
                        nominations,
                        &shipper_resources,
                        &per_res_cap,
                        Some(&n.shipper_id),
                    )?;
                    let whole = apportion_segment_core(
                        &c.resource_id,
                        month,
                        c.capacity,
                        &c.rule,
                        &entering,
                        histories,
                    )?;
                    let offered = whole.allocations[&n.shipper_id].awarded_volume;
                    if cmp_rat(offered, current_cap[&n.shipper_id])? == Ordering::Greater {
                        full_only.entry(n.shipper_id.clone()).or_insert(c);
                    } else {
                        limiting_res.insert(n.shipper_id.clone(), Some(c.resource_id.clone()));
                        clause_by_shipper
                            .insert(n.shipper_id.clone(), c.rule.clause_citation.clone());
                    }
                }
            }
        }
    }
    // Several resources can hold an award together with none of them holding it alone. Name the first
    // full one, so a cut award always names a resource and its clause.
    for (shipper, c) in full_only {
        if limiting_res[&shipper].is_none() {
            limiting_res.insert(shipper.clone(), Some(c.resource_id.clone()));
            clause_by_shipper.insert(shipper, c.rule.clause_citation.clone());
        }
    }

    let mut atomic_awards = BTreeMap::new();
    for n in nominations {
        let (st, _) = histories
            .get(&n.shipper_id)
            .map_or((ShipperStatus::New, Rational::ZERO), ShipperHistory::effective_status_and_history);
        atomic_awards.insert(
            n.shipper_id.clone(),
            ShipperAllocation {
                shipper_id: n.shipper_id.clone(),
                nomination_id: n.nomination_id.clone(),
                effective_status: st,
                submitted_volume: n.submitted_volume,
                verified_volume: n.effective_tender(),
                awarded_volume: current_cap[&n.shipper_id],
                clause_citation: clause_by_shipper[&n.shipper_id].clone(),
                limiting_resource: limiting_res[&n.shipper_id].clone(),
            },
        );
    }

    let month_label = format!("NM{:04}-{:02}", month.year(), month.month());
    let mut h = Hasher::new();
    h.update(b"fpline.batch.multi_apr.v1\0");
    hash_str(&mut h, &month_label);
    for (sid, alloc) in &atomic_awards {
        hash_str(&mut h, sid);
        hash_rat(&mut h, alloc.awarded_volume);
        if let Some(ref lim) = alloc.limiting_resource {
            hash_str(&mut h, lim);
        }
    }

    Ok(MultiConstraintResult {
        month_label,
        atomic_awards,
        per_resource_used,
        digest: h.finalize(),
    })
}

/// Separate quantity ledger row for history accrual (submitted vs verified vs accepted vs shipped).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShipperMonthOutcome {
    pub shipper_id: String,
    pub submitted: Rational,
    pub verified: Rational,
    pub accepted: Rational,
    pub shipped: Rational,
}

/// Accrue next period's history strictly from frozen verified/shipped quantities — NEVER from
/// raw submitted nominations! An inflating nomination that fails verification (`verified = 0`,
/// `shipped = 0`) earns exact ZERO history.
pub fn accrue_shipper_history(
    prior: &ShipperHistory,
    outcome: &ShipperMonthOutcome,
    accrual_basis: HistoryAccrualBasis,
) -> Result<Rational, BatchError> {
    if prior.shipper_id != outcome.shipper_id {
        return Err(BatchError::InvalidInput {
            field: "shipper_id",
            detail: "prior history and month outcome shipper_id mismatch".into(),
        });
    }
    let delta = match accrual_basis {
        HistoryAccrualBasis::Shipments => min_rat(outcome.verified, outcome.shipped)?,
        HistoryAccrualBasis::Allocations => min_rat(outcome.verified, outcome.accepted)?,
    };
    let delta_nonneg = if delta.is_positive() {
        delta
    } else {
        Rational::ZERO
    };
    let (_, base_hist) = prior.effective_status_and_history();
    Ok(base_hist.checked_add(delta_nonneg)?)
}

/// Verify an externally supplied (potentially hand-edited) allocation table against capacity
/// (`FPLINE-REF-158`) and against the filed prorationing rule (`FPLINE-REF-760`).
#[allow(clippy::too_many_arguments)]
pub fn verify_filed_apportionment(
    segment_id: &str,
    month: Month,
    capacity: Rational,
    rule: &ApportionmentRule,
    nominations: &[LiquidsNomination],
    histories: &BTreeMap<String, ShipperHistory>,
    proposed_awards: &BTreeMap<String, Rational>,
    proposed_clause_citation: Option<&str>,
) -> Result<ApportionmentEvent, BatchError> {
    let mut sum = Rational::ZERO;
    for a in proposed_awards.values() {
        if a.numerator() < 0 {
            return Err(BatchError::InvalidInput {
                field: "proposed_awards",
                detail: "negative allocation".into(),
            });
        }
        sum = sum.checked_add(*a)?;
    }
    if cmp_rat(sum, capacity)? == Ordering::Greater {
        return Err(BatchError::ApportionedAboveCapacity {
            resource_id: segment_id.to_owned(),
            detail: format!("proposed allocation sum exceeds binding capacity on `{segment_id}`"),
        });
    }
    if proposed_clause_citation.is_none_or(|c| c.trim().is_empty()) {
        return Err(BatchError::ProrationNotFiled {
            segment_id: segment_id.to_owned(),
            detail: "proposed allocation lacks a tariff clause citation".into(),
        });
    }
    let expected = apportion_segment(segment_id, month, capacity, rule, nominations, histories)?;
    let exp_keys: BTreeSet<&String> = expected.allocations.keys().collect();
    let prop_keys: BTreeSet<&String> = proposed_awards.keys().collect();
    if exp_keys != prop_keys {
        return Err(BatchError::ProrationNotFiled {
            segment_id: segment_id.to_owned(),
            detail: "proposed allocation shipper set disagrees with filed prorationing rule".into(),
        });
    }
    for (sid, alloc) in &expected.allocations {
        if proposed_awards[sid] != alloc.awarded_volume {
            return Err(BatchError::ProrationNotFiled {
                segment_id: segment_id.to_owned(),
                detail: format!(
                    "proposed award for `{sid}` disagrees with filed rule `{}` ({})",
                    rule.rule_id, rule.clause_citation
                ),
            });
        }
    }
    Ok(expected)
}

/// Segment-month volume balance closing check (`INV-LIQ-01`, `FPLINE-REF-154`):
/// `residual = Σ tendered - Σ delivered - ΔLinefill - ΔTank`.
/// Note: tariff loss allowances are settlement deductions ONLY and never hide physical imbalance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SegmentMonthBalance {
    pub segment_id: String,
    pub month_label: String,
    pub sum_tendered_bbl: Rational,
    pub sum_delivered_bbl: Rational,
    pub delta_linefill_bbl: Rational,
    pub delta_tank_bbl: Rational,
    pub residual_bbl: Rational,
    pub meter_uncertainty_band_bbl: Rational,
    pub closed: bool,
}

impl SegmentMonthBalance {
    pub fn close(
        segment_id: impl Into<String>,
        month_label: impl Into<String>,
        sum_tendered_bbl: Rational,
        sum_delivered_bbl: Rational,
        delta_linefill_bbl: Rational,
        delta_tank_bbl: Rational,
        meter_uncertainty_band_bbl: Rational,
    ) -> Result<Self, BatchError> {
        let segment_id = segment_id.into();
        let month_label = month_label.into();
        if meter_uncertainty_band_bbl.numerator() < 0 {
            return Err(BatchError::InvalidInput {
                field: "meter_uncertainty_band_bbl",
                detail: "uncertainty band must be non-negative".into(),
            });
        }
        let residual_bbl = sum_tendered_bbl
            .checked_sub(sum_delivered_bbl)?
            .checked_sub(delta_linefill_bbl)?
            .checked_sub(delta_tank_bbl)?;
        let abs_res = abs_rat(residual_bbl)?;
        if cmp_rat(abs_res, meter_uncertainty_band_bbl)? == Ordering::Greater {
            return Err(BatchError::SegmentMonthUnbalanced {
                segment_id,
                month: month_label,
                detail: "INV-LIQ-01 conservation residual exceeds registered meter-uncertainty band".into(),
            });
        }
        Ok(Self {
            segment_id,
            month_label,
            sum_tendered_bbl,
            sum_delivered_bbl,
            delta_linefill_bbl,
            delta_tank_bbl,
            residual_bbl,
            meter_uncertainty_band_bbl,
            closed: true,
        })
    }
}
