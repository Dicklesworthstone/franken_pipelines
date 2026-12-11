//! Descriptive paired forecast skill on a prospectively frozen schedule (§§33.7, 36.3).
//!
//! The schedule covers one observable family, enrolled candidate and reference. Each
//! slot freezes the exact (possibly seasonal) dated fallback and baseline laws and
//! their source vintages. Source owners must verify enrollment and the complete
//! submission census at each cutoff. Forecast values come from verified ledger replay.
//! An arm cannot omit its difficult dates, substitute a baseline after disclosure,
//! or earn a ratio from an incomplete schedule.

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::{CanonicalF64, pairwise_sum};
use fpline_core::hash::{Digest, Hasher};

use crate::{
    ForecastEstimand, ForecastRegistration, LossValue, ResolutionDisposition, Score, ScoreContract,
    ScoreError, numeric::{MAX_POINTS, canonical}, resolved_score::{ForecastResolutionRule, VerifiedForecastScore}, values::label,
};
pub use crate::ledger::ForecastScoreChannel as SkillChannel;

/// The two source-backed forecasts are frozen at enrollment. This supports climatologies
/// and other laws computable then. Future source vintages cannot supply their inputs.
/// The enrollment owner must check every source's as-of eligibility. Both forecasts must also
/// appear in the dated cutoff census and open to a verified resolution.
#[derive(Clone, Debug)]
pub struct SkillSlot {
    pub id: String,
    pub submission_deadline: i64,
    pub target_rule: ForecastResolutionRule,
    pub fallback: ForecastRegistration,
    pub reference: ForecastRegistration,
}

#[derive(Clone, Debug)]
pub struct SkillSchedule {
    slots: BTreeMap<String, SkillSlot>,
    contract: ScoreContract,
    channel: SkillChannel,
    digest: Digest,
    first_cutoff: i64,
}

fn present(digest: Digest) -> bool {
    digest.as_bytes() != &[0; 32]
}

fn field(hash: &mut Hasher, bytes: &[u8]) {
    hash.update(&(bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

fn same_slot(a: &ForecastRegistration, b: &ForecastRegistration) -> bool {
    a.world == b.world && a.question_id == b.question_id && a.respondent_id == b.respondent_id
        && a.target_start_unix_secs == b.target_start_unix_secs
        && a.estimand == b.estimand && a.disclosure_search_rule == b.disclosure_search_rule
}

impl SkillSchedule {
    /// Before any forecast is selected, validate the enrolled arms and scoring
    /// schema on every target. The digest also fixes the infinite-loss policy:
    /// keep the raw infinite mean and withhold the ratio. All slots have equal weight.
    pub fn freeze(
        family: &str, channel: SkillChannel, slots: Vec<SkillSlot>,
    ) -> Result<Self, ScoreError> {
        label(family)?;
        if slots.is_empty() || slots.len() > MAX_POINTS {
            return Err(ScoreError::Invalid("skill schedule count outside supported bounds"));
        }
        let first = &slots[0];
        let world = first.reference.world.clone();
        let candidate = first.fallback.author_principal.clone();
        let reference = first.reference.author_principal.clone();
        label(&candidate)?;
        label(&reference)?;
        if candidate == reference {
            return Err(ScoreError::Invalid("candidate and reference require distinct identities"));
        }
        let contract = first.reference.law.score_contract(channel)?;
        let mut by_id = BTreeMap::new();
        let mut targets = BTreeSet::new();
        let mut first_cutoff = i64::MAX;
        for slot in slots {
            label(&slot.id)?;
            let f = &slot.fallback;
            let r = &slot.reference;
            if !same_slot(f, r) || r.world != world || f.author_principal != candidate
                || r.author_principal != reference || r.estimand != ForecastEstimand::Observable
                || f.is_nowcast_at_issue || r.is_nowcast_at_issue
                || slot.target_rule.information_cutoff_unix_secs > slot.submission_deadline
                || slot.submission_deadline >= r.target_start_unix_secs
            {
                return Err(ScoreError::Incompatible("inconsistent enrolled arms, target or cutoff"));
            }
            for registration in [f, r] {
                if !registration.anchor_id.starts_with("anc_") || registration.anchor_id.len() == 4 {
                    return Err(ScoreError::Invalid("enrolled law needs its training anchor"));
                }
                slot.target_rule.validate(registration)
                    .map_err(|_| ScoreError::Incompatible("enrolled law differs from its declared target rule"))?;
                if !registration.source_digests.iter().any(|digest| *digest != slot.target_rule.digest())
                    || !registration.source_digests.iter().copied().all(present)
                {
                    return Err(ScoreError::Invalid("each enrolled law needs pinned source inputs"));
                }
                registration.law.validate().map_err(|_| ScoreError::Invalid("invalid enrolled law"))?;
                contract.ensure_same_rule(&registration.law.score_contract(channel)?)?;
            }
            let target = (r.question_id.clone(), r.respondent_id.clone(), r.target_start_unix_secs);
            first_cutoff = first_cutoff.min(slot.target_rule.information_cutoff_unix_secs);
            if !targets.insert(target) || by_id.insert(slot.id.clone(), slot).is_some() {
                return Err(ScoreError::Invalid("duplicate schedule slot or forecast target"));
            }
        }
        let mut h = Hasher::new();
        h.update(b"fpline.forecast.skill.schedule.v1\0");
        field(&mut h, family.as_bytes());
        h.update(&[match channel { SkillChannel::Primary => 1, SkillChannel::Log => 2 }]);
        for slot in by_id.values() {
            field(&mut h, slot.id.as_bytes());
            h.update(&slot.submission_deadline.to_le_bytes());
            h.update(slot.target_rule.digest().as_bytes());
            h.update(slot.fallback.record_digest().as_bytes());
            h.update(slot.reference.record_digest().as_bytes());
        }
        Ok(Self { slots: by_id, channel, contract, digest: h.finalize(), first_cutoff })
    }

    pub fn digest(&self) -> Digest { self.digest }

    pub fn contract(&self) -> &ScoreContract { &self.contract }
}

/// Authority-supplied evidence. The verifier must authenticate the evidence,
/// including the latest supported time, against the indicated retained history
/// anchor and payload. For a cutoff census it must attest completeness through
/// the declared submission deadline under the authority's submission policy.
/// For enrollment it must establish source/arm eligibility and prospective
/// registration. InvalidPrimary must certify an objectively failed or unavailable
/// reveal under the registered submission policy at the requested history cut.
/// Applications install this owner independently of the forecast author.
pub trait SkillEvidenceOwner {
    fn verified_latest_time(
        &self, kind: SkillEvidenceKind, history_anchor: Digest, payload: Digest, evidence: Digest,
    ) -> Option<i64>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SkillEvidenceKind { Enrollment, CutoffCensus, InvalidPrimary }

/// Original blinded commitments of submissions in the dated source census.
/// Absence and presence are part of the signed payload. Supplying fewer opened
/// resolutions later cannot turn a committed primary into a missed submission.
#[derive(Clone, Debug)]
pub struct CutoffCensus {
    /// Actual anchor of the dated information set. The owner certifies its
    /// correspondence to the slot's information cutoff when sealing the census.
    pub information_anchor: String,
    pub primary: Option<Digest>,
    pub fallback: Option<Digest>,
    pub reference: Option<Digest>,
    pub evidence: Digest,
}

impl CutoffCensus {
    pub fn payload(&self, schedule: Digest, slot: &str) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.forecast.skill.census.v1\0");
        h.update(schedule.as_bytes());
        field(&mut h, slot.as_bytes());
        field(&mut h, self.information_anchor.as_bytes());
        for commitment in [self.primary, self.fallback, self.reference] {
            match commitment {
                Some(digest) => { h.update(&[1]); h.update(digest.as_bytes()); }
                None => { h.update(&[0]); }
            }
        }
        h.finalize()
    }
}

pub struct SkillInputs<'a> {
    pub census: CutoffCensus,
    /// Owner evidence at the selected history cut that the committed primary
    /// failed its registered reveal or verification policy. Omitting a usable
    /// opening is not such evidence.
    pub primary_rejection: Option<Digest>,
    pub primary: Option<&'a VerifiedForecastScore>,
    pub fallback: Option<&'a VerifiedForecastScore>,
    pub reference: Option<&'a VerifiedForecastScore>,
}

/// One result per enrolled slot, including every excluded or unscored target.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SlotResult {
    Paired {
        selected: SelectedForecast, candidate_loss: LossValue, reference_loss: LossValue,
    },
    SourceVoid,
    Withheld(WithholdReason),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectedForecast { Primary, FallbackMissingPrimary, FallbackInvalidPrimary }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WithholdReason {
    MissingSlot, MissingFallback, MissingReference, MissingPrimaryResolution,
    IneligibleFallback, IneligibleReference,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SlotScore {
    pub result: SlotResult,
    pub census_evidence: Option<Digest>,
    pub census_payload: Option<Digest>,
    pub primary_rejection: Option<Digest>,
    pub primary_history_tip: Option<Digest>,
    pub fallback_history_tip: Option<Digest>,
    pub reference_history_tip: Option<Digest>,
    pub observation: Option<Digest>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SkillValue {
    Finite(CanonicalF64),
    AllVoid,
    Incomplete,
    InfiniteLoss,
    NonpositiveReference,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PairedSkill {
    pub schedule: Digest,
    pub history_anchor: Digest,
    pub enrollment: Digest,
    pub slots: BTreeMap<String, SlotScore>,
    pub primary_count: usize,
    pub fallback_count: usize,
    pub void_count: usize,
    pub withheld_count: usize,
    pub candidate_mean: Option<LossValue>,
    pub reference_mean: Option<LossValue>,
    pub skill: SkillValue,
}

fn check_opening(
    expected: Option<Digest>, verified: Option<&VerifiedForecastScore>, anchor: Digest,
) -> Result<(), ScoreError> {
    if expected.is_some_and(|digest| !present(digest)) {
        return Err(ScoreError::Invalid("cutoff census contains an empty commitment"));
    }
    if let Some(report) = verified
        && (Some(report.resolution().commitment_digest) != expected || report.history_anchor() != anchor)
    {
        return Err(ScoreError::Incompatible("resolution differs from cutoff census or comparison anchor"));
    }
    Ok(())
}

impl SkillSlot {
    fn eligible_binding(&self, report: &VerifiedForecastScore, author: &str, dated_anchor: &str) -> bool {
        let registration = report.registration();
        same_slot(registration, &self.reference) && registration.author_principal == author
            && registration.anchor_id == dated_anchor
            && report.target_rule_digest() == self.target_rule.digest()
            && report.information_cutoff_unix_secs() == self.target_rule.information_cutoff_unix_secs
            && report.receipt_latest_unix_secs() <= self.submission_deadline
    }
}

fn selected_score(report: &VerifiedForecastScore, channel: SkillChannel) -> Option<&Score> {
    match channel {
        SkillChannel::Primary => report.resolution().primary_score.as_ref(),
        SkillChannel::Log => report.resolution().secondary_log_score.as_ref(),
    }
}

fn evaluate_slot(
    slot: &SkillSlot, inputs: &SkillInputs<'_>, channel: SkillChannel,
    contract: &ScoreContract, sealed_at: i64,
) -> Result<SlotResult, ScoreError> {
    let Some(fallback) = inputs.fallback else {
        return Ok(SlotResult::Withheld(WithholdReason::MissingFallback));
    };
    let Some(reference) = inputs.reference else {
        return Ok(SlotResult::Withheld(WithholdReason::MissingReference));
    };
    for (report, frozen) in [(fallback, &slot.fallback), (reference, &slot.reference)] {
        // Training vintages and the entire law are fixed at enrollment. The
        // actual information anchor exists only when its dated cutoff arrives.
        // No other registered field may change between enrollment and issue.
        let mut dated = frozen.clone();
        dated.anchor_id.clone_from(&inputs.census.information_anchor);
        if report.registration() != &dated
            || !slot.eligible_binding(report, &frozen.author_principal, &inputs.census.information_anchor)
        {
            return Err(ScoreError::Incompatible("dated fallback or baseline differs from its enrolled law or target"));
        }
        if sealed_at >= report.disclosure().earliest_public_disclosure_unix_secs {
            return Err(ScoreError::Incompatible("cutoff census was not sealed before disclosure"));
        }
    }
    if reference.observation_digest() != fallback.observation_digest() {
        return Err(ScoreError::Incompatible("baseline and fallback use different source observations"));
    }
    if let Some(primary) = inputs.primary
        && (primary.registration().author_principal != slot.fallback.author_principal
            || !same_slot(primary.registration(), &slot.fallback)
            || primary.target_rule_digest() != slot.target_rule.digest()
            || primary.observation_digest() != reference.observation_digest())
    {
        return Err(ScoreError::Incompatible("primary resolution concerns another target, source or principal"));
    }
    if matches!((&reference.resolution().disposition, &fallback.resolution().disposition),
        (ResolutionDisposition::Void { reason: r }, ResolutionDisposition::Void { reason: f }) if r == f)
        && reference.effective_disposition() == &reference.resolution().disposition
        && fallback.effective_disposition() == &fallback.resolution().disposition
    {
        return Ok(SlotResult::SourceVoid);
    }
    if !matches!(reference.effective_disposition(), ResolutionDisposition::Counted) {
        return Ok(SlotResult::Withheld(WithholdReason::IneligibleReference));
    }
    if !matches!(fallback.effective_disposition(), ResolutionDisposition::Counted) {
        return Ok(SlotResult::Withheld(WithholdReason::IneligibleFallback));
    }
    let baseline = selected_score(reference, channel)
        .ok_or(ScoreError::Incompatible("missing enrolled reference score"))?;
    contract.ensure_same_rule(baseline.contract())?;
    let substitute = selected_score(fallback, channel)
        .ok_or(ScoreError::Incompatible("missing enrolled fallback score"))?;
    baseline.ensure_compatible_with(substitute)?;
    let (selected, candidate) = match inputs.primary {
        Some(report) => {
            // A different target or cohort is an input mismatch. A same-target
            // disclosure or score contract failure cannot be counted as a primary.
            let accepted = selected_score(report, channel).filter(|score|
                slot.eligible_binding(report, &slot.fallback.author_principal, &inputs.census.information_anchor)
                    && matches!(report.effective_disposition(), ResolutionDisposition::Counted)
                    && score.ensure_compatible_with(baseline).is_ok());
            match accepted {
                Some(score) => (SelectedForecast::Primary, score),
                None => (SelectedForecast::FallbackInvalidPrimary, substitute),
            }
        }
        None if inputs.primary_rejection.is_some() => (SelectedForecast::FallbackInvalidPrimary, substitute),
        None if inputs.census.primary.is_some() => {
            return Ok(SlotResult::Withheld(WithholdReason::MissingPrimaryResolution));
        }
        None => (SelectedForecast::FallbackMissingPrimary, substitute),
    };
    Ok(SlotResult::Paired {
        selected, candidate_loss: candidate.loss(), reference_loss: baseline.loss(),
    })
}

// A nonzero raw mean too small for the public number type must not masquerade
// as an exactly-zero reference or a perfect candidate.
fn checked_mean(sum: f64, n: f64, scale: f64) -> Result<CanonicalF64, ScoreError> {
    let mean = (sum / n) * scale;
    if sum != 0.0 && mean == 0.0 {
        return Err(ScoreError::Invalid("nonzero skill mean outside representable range"));
    }
    canonical(mean)
}

fn mean(values: &[LossValue]) -> Result<LossValue, ScoreError> {
    if values.contains(&LossValue::PositiveInfinity) { return Ok(LossValue::PositiveInfinity); }
    // Preserve the normal calculation on small losses. For a large finite sum,
    // scale by the largest magnitude before taking the mean, then restore its
    // units. An underflow that erases an operand is an explicit range failure.
    let finite: Vec<_> = values.iter().filter_map(|loss| loss.finite().map(|n| n.get())).collect();
    let n_u32 = u32::try_from(finite.len())
        .map_err(|_| ScoreError::Invalid("skill arm count exceeds exact f64 integer range"))?;
    let n = f64::from(n_u32);
    let value = match pairwise_sum(&finite) {
        Ok(sum) => checked_mean(sum, n, 1.0)?,
        Err(_) => {
            let magnitude = finite.iter().copied().map(f64::abs).fold(0.0, f64::max);
            let normalized: Vec<_> = finite.iter().map(|x| x / magnitude).collect();
            if normalized.iter().zip(&finite).any(|(unit, raw)| *unit == 0.0 && *raw != 0.0) {
                return Err(ScoreError::Invalid("skill mean lost a finite contribution during scaling"));
            }
            checked_mean(pairwise_sum(&normalized)?, n, magnitude)?
        }
    };
    Ok(LossValue::Finite(value))
}

impl SkillSchedule {
    /// Compute raw equal-weight mean losses and SS = 1 - mean(candidate)/mean(reference).
    /// A missing required registration withholds the comparison for the entire arm.
    /// All submitted, fallback, source-void and unscored slots remain in the result.
    /// The caller supplies the current admissible history cut and evidence-owner
    /// verification. This is a descriptive score, without independence or rank qualification.
    pub fn compare(
        &self, history_anchor: Digest, enrollment: Digest,
        inputs: &BTreeMap<String, SkillInputs<'_>>, owner: &impl SkillEvidenceOwner,
    ) -> Result<PairedSkill, ScoreError> {
        if !present(history_anchor) || !present(enrollment)
            || inputs.keys().any(|key| !self.slots.contains_key(key)) {
            return Err(ScoreError::Invalid("invalid evidence or unscheduled skill input"));
        }
        let enrolled = owner.verified_latest_time(
            SkillEvidenceKind::Enrollment, history_anchor, self.digest, enrollment,
        ).filter(|time| *time > 0 && *time < self.first_cutoff)
            .ok_or(ScoreError::Incompatible("enrollment was not verified before the cohort cutoff"))?;
        let mut result = PairedSkill {
            schedule: self.digest, history_anchor, enrollment, slots: BTreeMap::new(),
            primary_count: 0, fallback_count: 0, void_count: 0, withheld_count: 0,
            candidate_mean: None, reference_mean: None, skill: SkillValue::Incomplete,
        };
        let mut candidates = Vec::new();
        let mut references = Vec::new();
        for (id, slot) in &self.slots {
            let inputs = inputs.get(id);
            let mut row = SlotScore {
                result: SlotResult::Withheld(WithholdReason::MissingSlot),
                census_evidence: None, census_payload: None, primary_rejection: None,
                primary_history_tip: None, fallback_history_tip: None, reference_history_tip: None,
                observation: None,
            };
            if let Some(inputs) = inputs {
                let census = &inputs.census;
                if !census.information_anchor.starts_with("anc_") || census.information_anchor.len() == 4
                    || census.information_anchor.len() > 256 {
                    return Err(ScoreError::Invalid("missing or malformed dated information anchor"));
                }
                let payload = census.payload(self.digest, id);
                let sealed_at = owner.verified_latest_time(
                    SkillEvidenceKind::CutoffCensus, history_anchor, payload, census.evidence,
                ).filter(|time| *time >= slot.submission_deadline && *time < slot.reference.target_start_unix_secs);
                let sealed_at = sealed_at.filter(|_| present(census.evidence))
                    .ok_or(ScoreError::Incompatible("unverified or late cutoff census"))?;
                let records = [
                    (census.fallback, inputs.fallback), (census.reference, inputs.reference),
                    (census.primary, inputs.primary),
                ];
                let mut used = BTreeSet::new();
                for (commitment, report) in records {
                    check_opening(commitment, report, history_anchor)?;
                    if commitment.is_some_and(|digest| !used.insert(digest)) {
                        return Err(ScoreError::Incompatible("one commitment supplied in multiple roles"));
                    }
                    if report.is_some_and(|r| r.receipt_latest_unix_secs() < enrolled) {
                        return Err(ScoreError::Incompatible("submission predates prospectively verified enrollment"));
                    }
                }
                if let Some(rejection) = inputs.primary_rejection {
                    if census.primary.is_none() || inputs.primary.is_some() || !present(rejection)
                        || !owner.verified_latest_time(
                            SkillEvidenceKind::InvalidPrimary, history_anchor, payload, rejection,
                        ).is_some_and(|time| time >= slot.submission_deadline)
                    {
                        return Err(ScoreError::Incompatible("unverified rejection of a committed primary"));
                    }
                }
                row.primary_rejection = inputs.primary_rejection;
                row.census_evidence = Some(census.evidence);
                row.census_payload = Some(payload);
                row.primary_history_tip = inputs.primary.map(VerifiedForecastScore::history_tip);
                row.fallback_history_tip = inputs.fallback.map(VerifiedForecastScore::history_tip);
                row.reference_history_tip = inputs.reference.map(VerifiedForecastScore::history_tip);
                row.observation = inputs.reference.map(VerifiedForecastScore::observation_digest);
                row.result = evaluate_slot(slot, inputs, self.channel, &self.contract, sealed_at)?;
            }
            match row.result {
                SlotResult::Paired { selected, candidate_loss, reference_loss } => {
                    if selected == SelectedForecast::Primary { result.primary_count += 1; }
                    else { result.fallback_count += 1; }
                    candidates.push(candidate_loss);
                    references.push(reference_loss);
                }
                SlotResult::SourceVoid => result.void_count += 1,
                SlotResult::Withheld(_) => result.withheld_count += 1,
            }
            result.slots.insert(id.clone(), row);
        }
        if result.withheld_count > 0 { return Ok(result); }
        if candidates.is_empty() {
            result.skill = SkillValue::AllVoid;
            return Ok(result);
        }
        let candidate = mean(&candidates)?;
        let reference = mean(&references)?;
        result.candidate_mean = Some(candidate);
        result.reference_mean = Some(reference);
        result.skill = match (candidate, reference) {
            (LossValue::Finite(c), LossValue::Finite(r)) if r.get() > 0.0 => {
                SkillValue::Finite(canonical(1.0 - c.get() / r.get())?)
            }
            (LossValue::Finite(_), LossValue::Finite(_)) => SkillValue::NonpositiveReference,
            _ => SkillValue::InfiniteLoss,
        };
        Ok(result)
    }
}
