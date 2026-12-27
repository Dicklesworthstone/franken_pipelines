#[path = "common/verified.rs"]
mod verified;

use std::collections::BTreeMap;

use fpline_core::CanonicalF64;
use fpline_core::hash::{Digest, hash};
use fpline_forecast::{LossValue, resolved_score::VerifiedForecastScore, skill::*};
use verified::Case;

const DEADLINE: i64 = 1200;

fn anchor() -> Digest { hash(b"comparison cut") }
fn enrollment() -> Digest { hash(b"prospective enrollment evidence") }
fn number(value: f64) -> CanonicalF64 { CanonicalF64::new(value).unwrap() }
fn score(value: f64) -> LossValue { LossValue::Finite(number(value)) }

// Frozen, independent synthetic owner records. The verifier checks the payload,
// evidence identity, proof domain and cut. Changing a slot does not change these records.
struct Owner { records: Vec<(SkillEvidenceKind, Digest, Digest, i64)> }

impl SkillEvidenceOwner for Owner {
    fn verified_latest_time(
        &self, kind: SkillEvidenceKind, cut: Digest, payload: Digest, evidence: Digest,
    ) -> Option<i64> {
        if cut != anchor() { return None; }
        self.records.iter().find(|(k, body, proof, _)|
            *k == kind && *body == payload && *proof == evidence).map(|v| v.3)
    }
}

impl Owner {
    fn pin(&mut self, kind: SkillEvidenceKind, payload: Digest, evidence: Digest, time: i64) {
        self.records.push((kind, payload, evidence, time));
    }

    fn new(schedule: &SkillSchedule, rows: &BTreeMap<String, SkillInputs<'_>>) -> Self {
        let mut owner = Self { records: Vec::new() };
        owner.pin(SkillEvidenceKind::Enrollment, schedule.digest(), enrollment(), 300);
        for (id, row) in rows {
            owner.pin(SkillEvidenceKind::CutoffCensus, row.census.payload(schedule.digest(), id),
                row.census.evidence, DEADLINE + 1);
        }
        owner
    }
}

fn slot(fallback: &Case, reference: &Case) -> SkillSlot {
    SkillSlot {
        id: fallback.registration.question_id.clone(), target_rule: fallback.rule.clone(),
        fallback: fallback.registration.clone(), reference: reference.registration.clone(),
        submission_deadline: DEADLINE,
    }
}

fn inputs<'a>(
    primary: Option<&'a VerifiedForecastScore>, fallback: &'a VerifiedForecastScore,
    reference: &'a VerifiedForecastScore,
) -> SkillInputs<'a> {
    SkillInputs {
        census: CutoffCensus {
            information_anchor: fallback.registration().anchor_id.clone(),
            primary: primary.map(|p| p.resolution().commitment_digest),
            fallback: Some(fallback.resolution().commitment_digest),
            reference: Some(reference.resolution().commitment_digest),
            evidence: hash(fallback.registration().question_id.as_bytes()),
        },
        primary_rejection: None, primary, fallback: Some(fallback), reference: Some(reference),
    }
}

#[test]
fn one_shared_denominator_with_visible_primary_fallback_and_common_source_void() {
    let f1 = Case::binary("q1", "candidate", 0.5, true);
    let r1 = Case::binary("q1", "reference", 0.5, true);
    let f2 = Case::binary("q2", "candidate", 0.25, false);
    let r2 = Case::binary("q2", "reference", 0.5, false);
    let f3 = Case::binary("q3", "candidate", 0.25, false).source_void("release withdrawn");
    let r3 = Case::binary("q3", "reference", 0.5, false).source_void("release withdrawn");
    let slots = vec![slot(&f3,&r3), slot(&f1,&r1), slot(&f2,&r2)];
    let schedule = SkillSchedule::freeze("binary-family", SkillChannel::Primary, slots.clone()).unwrap();
    assert_eq!(schedule.digest(), SkillSchedule::freeze("binary-family", SkillChannel::Primary,
        slots.into_iter().rev().collect()).unwrap().digest());
    let primary = Case::binary("q1", "candidate", 1.0, true).verify().unwrap();
    let (f1,r1) = (f1.verify().unwrap(),r1.verify().unwrap());
    let (f2,r2) = (f2.verify().unwrap(),r2.verify().unwrap());
    let (f3,r3) = (f3.verify().unwrap(),r3.verify().unwrap());
    let rows = BTreeMap::from([
        ("q1".into(), inputs(Some(&primary),&f1,&r1)),
        ("q2".into(), inputs(None,&f2,&r2)),
        ("q3".into(), inputs(None,&f3,&r3)),
    ]);
    let owner = Owner::new(&schedule,&rows);
    let report = schedule.compare(anchor(),enrollment(),&rows,&owner).unwrap();
    assert_eq!((report.primary_count, report.fallback_count, report.void_count, report.withheld_count), (1,1,1,0));
    assert_eq!(report.candidate_mean, Some(score(0.03125)));
    assert_eq!(report.reference_mean, Some(score(0.25)));
    assert_eq!(report.skill, SkillValue::Finite(number(0.875)));
    assert_eq!(report.slots["q3"].result, SlotResult::SourceVoid);
    assert_eq!(report.slots["q2"].fallback_history_tip, Some(f2.history_tip()));
    assert_eq!(report.slots["q1"].observation, Some(primary.observation_digest()));
}

#[test]
fn reporting_subset_cannot_improve_skill_or_turn_a_committed_primary_into_a_miss() {
    let f = Case::binary("q", "candidate", 1.0, true);
    let r = Case::binary("q", "reference", 0.5, true);
    let schedule = SkillSchedule::freeze("family", SkillChannel::Primary, vec![slot(&f,&r)]).unwrap();
    let (f,r) = (f.verify().unwrap(),r.verify().unwrap());
    let bad = Case::binary("q","candidate",0.0,true).verify().unwrap();
    let mut rows = BTreeMap::from([("q".into(), inputs(Some(&bad),&f,&r))]);
    let mut owner = Owner::new(&schedule,&rows);
    assert_eq!(schedule.compare(anchor(),enrollment(),&rows,&owner).unwrap().skill, SkillValue::Finite(number(-3.0)));
    rows.get_mut("q").unwrap().primary = None;
    let report = schedule.compare(anchor(),enrollment(),&rows,&owner).unwrap();
    assert_eq!(report.reference_mean, None);
    assert_eq!(report.slots["q"].result, SlotResult::Withheld(WithholdReason::MissingPrimaryResolution));
    let rejected = hash(b"verified failure to open by deadline");
    rows.get_mut("q").unwrap().primary_rejection = Some(rejected);
    assert!(schedule.compare(anchor(),enrollment(),&rows,&owner).is_err());
    let payload = rows["q"].census.payload(schedule.digest(), "q");
    owner.pin(SkillEvidenceKind::InvalidPrimary, payload, rejected, 2700);
    let report = schedule.compare(anchor(),enrollment(),&rows,&owner).unwrap();
    assert_eq!(report.fallback_count, 1);
    assert_eq!(report.slots["q"].primary_rejection, Some(rejected));
    rows.get_mut("q").unwrap().census.primary = None;
    assert!(schedule.compare(anchor(),enrollment(),&rows,&owner).is_err());
    rows.clear();
    let report = schedule.compare(anchor(),enrollment(),&rows,&owner).unwrap();
    assert_eq!(report.skill, SkillValue::Incomplete);
    assert_eq!(report.withheld_count, 1);
}

#[test]
fn every_slot_needs_its_dated_fallback_even_if_a_primary_arrives() {
    let f = Case::binary("q","candidate",0.5,true);
    let r = Case::binary("q","reference",0.25,true);
    let schedule = SkillSchedule::freeze("family", SkillChannel::Primary, vec![slot(&f,&r)]).unwrap();
    let (f,r) = (f.verify().unwrap(),r.verify().unwrap());
    let good = Case::binary("q","candidate",1.0,true).verify().unwrap();
    let mut rows = BTreeMap::from([("q".into(), inputs(Some(&good),&f,&r))]);
    let owner = Owner::new(&schedule,&rows);
    rows.get_mut("q").unwrap().fallback = None;
    let report = schedule.compare(anchor(),enrollment(),&rows,&owner).unwrap();
    assert_eq!(report.slots["q"].result, SlotResult::Withheld(WithholdReason::MissingFallback));
    assert_eq!(report.candidate_mean, None);
    rows.get_mut("q").unwrap().fallback = Some(&f);
    rows.get_mut("q").unwrap().reference = None;
    let report = schedule.compare(anchor(),enrollment(),&rows,&owner).unwrap();
    assert_eq!(report.slots["q"].result, SlotResult::Withheld(WithholdReason::MissingReference));
}

#[test]
fn post_audit_exclusions_and_late_primaries_use_anchored_fallbacks() {
    let f = Case::binary("q","candidate",0.5,true);
    let r = Case::binary("q","reference",0.5,true);
    let schedule = SkillSchedule::freeze("family", SkillChannel::Primary, vec![slot(&f,&r)]).unwrap();
    let (f,r) = (f.verify().unwrap(),r.verify().unwrap());
    for invalid in [
        Case::binary("q","candidate",1.0,true).at_receipt(2000),
        Case::binary("q","candidate",1.0,true).exclude("leak confirmed"),
    ] {
        let invalid = invalid.verify().unwrap();
        let rows = BTreeMap::from([("q".into(), inputs(Some(&invalid),&f,&r))]);
        let owner = Owner::new(&schedule,&rows);
        let result = schedule.compare(anchor(),enrollment(),&rows,&owner).unwrap();
        assert_eq!(result.slots["q"].result, SlotResult::Paired {
            selected: SelectedForecast::FallbackInvalidPrimary, candidate_loss: score(0.25),
            reference_loss: score(0.25),
        });
        assert_eq!(result.skill, SkillValue::Finite(number(0.0)));
    }
}

#[test]
fn infinite_log_and_zero_reference_preserve_raw_losses_and_undefined_ratio() {
    for (primary_p, reference_p, channel, expected) in [
        (0.0, 0.5, SkillChannel::Log, SkillValue::InfiniteLoss),
        (0.5, 1.0, SkillChannel::Primary, SkillValue::NonpositiveReference),
    ] {
        let f = Case::binary("q","candidate",0.25,true);
        let r = Case::binary("q","reference",reference_p,true);
        let schedule = SkillSchedule::freeze("family",channel,vec![slot(&f,&r)]).unwrap();
        let (f,r) = (f.verify().unwrap(),r.verify().unwrap());
        let p = Case::binary("q","candidate",primary_p,true).verify().unwrap();
        let rows = BTreeMap::from([("q".into(),inputs(Some(&p),&f,&r))]);
        let owner = Owner::new(&schedule,&rows);
        let result = schedule.compare(anchor(),enrollment(),&rows,&owner).unwrap();
        assert_eq!(result.skill, expected);
        if channel == SkillChannel::Log {
            assert_eq!(result.candidate_mean, Some(LossValue::PositiveInfinity));
            assert_eq!(result.reference_mean, Some(r.resolution().secondary_log_score.as_ref().unwrap().loss()));
        } else {
            assert_eq!(result.candidate_mean, Some(score(0.25)));
            assert_eq!(result.reference_mean, Some(score(0.0)));
        }
    }
}

#[test]
fn different_observations_or_blinded_openings_cannot_be_paired() {
    let f = Case::binary("q","candidate",0.25,true);
    let r = Case::binary("q","reference",0.5,true);
    let schedule = SkillSchedule::freeze("family", SkillChannel::Primary, vec![slot(&f,&r)]).unwrap();
    let (f,r) = (f.verify().unwrap(),r.verify().unwrap());
    let p = Case::binary("q","candidate",1.0,false).verify().unwrap();
    let mut rows = BTreeMap::from([("q".into(),inputs(Some(&p),&f,&r))]);
    let owner = Owner::new(&schedule,&rows);
    assert!(schedule.compare(anchor(),enrollment(),&rows,&owner).is_err());
    rows.get_mut("q").unwrap().primary = Some(&f);
    assert!(schedule.compare(anchor(),enrollment(),&rows,&owner).is_err());
}

#[test]
fn enrollment_binds_forecasts_sources_policies_and_prospective_timing() {
    let f = Case::binary("q","candidate",0.25,true);
    let r = Case::binary("q","reference",0.5,true);
    let slot = slot(&f,&r);
    assert!(SkillSchedule::freeze("family",SkillChannel::Primary,vec![slot.clone(),slot.clone()]).is_err());
    let mut changed_rule = slot.clone();
    changed_rule.target_rule.source_policy = hash(b"other verifier");
    assert!(SkillSchedule::freeze("family",SkillChannel::Primary,vec![changed_rule]).is_err());
    let mut no_inputs = slot.clone();
    no_inputs.fallback.source_digests = vec![no_inputs.target_rule.digest()];
    assert!(SkillSchedule::freeze("family",SkillChannel::Primary,vec![no_inputs]).is_err());
    let schedule = SkillSchedule::freeze("family",SkillChannel::Primary,vec![slot.clone()]).unwrap();
    let rows = BTreeMap::new();
    let mut owner = Owner::new(&schedule,&rows);
    assert!(schedule.compare(hash(b"other cut"),enrollment(),&rows,&owner).is_err());
    let mut new_slot = slot;
    new_slot.submission_deadline += 1;
    let other = SkillSchedule::freeze("family",SkillChannel::Primary,vec![new_slot]).unwrap();
    assert!(other.compare(anchor(),enrollment(),&rows,&owner).is_err());
    owner.records[0].3 = 500;
    assert!(schedule.compare(anchor(),enrollment(),&rows,&owner).is_err());
}

#[test]
fn future_dated_anchors_need_not_exist_at_enrollment_but_cannot_be_substituted_at_issue() {
    let fallback = Case::binary("q", "candidate", 0.25, true);
    let reference = Case::binary("q", "reference", 0.5, true);
    let mut template = slot(&fallback, &reference);
    template.fallback.anchor_id = "anc_historical_training_data".into();
    template.reference.anchor_id = "anc_prior_climatology_release".into();
    let schedule = SkillSchedule::freeze("family", SkillChannel::Primary, vec![template]).unwrap();
    let (fallback, reference) = (fallback.verify().unwrap(), reference.verify().unwrap());
    let mut rows = BTreeMap::from([("q".into(), inputs(None, &fallback, &reference))]);
    let owner = Owner::new(&schedule, &rows);
    let result = schedule.compare(anchor(), enrollment(), &rows, &owner).unwrap();
    assert_eq!(result.fallback_count, 1);
    rows.get_mut("q").unwrap().census.information_anchor = "anc_another_cut".into();
    assert!(schedule.compare(anchor(), enrollment(), &rows, &owner).is_err());
    let other_owner = Owner::new(&schedule, &rows);
    assert!(schedule.compare(anchor(), enrollment(), &rows, &other_owner).is_err());
}

#[test]
fn void_exclusions_must_concern_the_same_captured_outcome_even_for_a_submitted_primary() {
    let f = Case::binary("q","candidate",0.25,true).source_void("source withdrawn");
    let r = Case::binary("q","reference",0.5,true).source_void("source withdrawn");
    let schedule = SkillSchedule::freeze("family",SkillChannel::Primary,vec![slot(&f,&r)]).unwrap();
    let (f,r) = (f.verify().unwrap(),r.verify().unwrap());
    let observed = Case::binary("q","candidate",1.0,true).verify().unwrap();
    let rows = BTreeMap::from([("q".into(),inputs(Some(&observed),&f,&r))]);
    let owner = Owner::new(&schedule,&rows);
    assert!(schedule.compare(anchor(),enrollment(),&rows,&owner).is_err());
}

#[test]
fn positive_subnormal_reference_mean_cannot_be_reported_as_an_exact_zero() {
    let probability = f64::from_bits(((1023 - 537) as u64) << 52); // 2^-537 exactly: biased exponent 486, zero mantissa
    let f1 = Case::binary("one","candidate",1.0,false);
    let r1 = Case::binary("one","reference",probability,false);
    let f2 = Case::binary("two","candidate",1.0,false);
    let r2 = Case::binary("two","reference",0.0,false);
    let schedule = SkillSchedule::freeze("family", SkillChannel::Primary, vec![slot(&f1,&r1),slot(&f2,&r2)]).unwrap();
    let (f1,r1) = (f1.verify().unwrap(),r1.verify().unwrap());
    let (f2,r2) = (f2.verify().unwrap(),r2.verify().unwrap());
    assert_eq!(r1.resolution().primary_score.as_ref().unwrap().loss(),score(f64::from_bits(1)));
    let rows = BTreeMap::from([("one".into(),inputs(None,&f1,&r1)),("two".into(),inputs(None,&f2,&r2))]);
    let owner = Owner::new(&schedule,&rows);
    assert!(schedule.compare(anchor(),enrollment(),&rows,&owner).is_err());
}
