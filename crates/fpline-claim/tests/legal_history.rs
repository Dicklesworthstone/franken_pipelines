mod common;
mod records_common;
use common::*;
use records_common::*;
use fpline_claim::*;
use fpline_time::{AvailabilityTime, LegalTime, SupportedTime, TimeEvidence, TimeSource};
use fpline_units::{ClaimId, Digest, WorldId};
use std::collections::{BTreeMap, BTreeSet};

fn world() -> WorldId { WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap() }
fn root(status: LegalStatus) -> LegalFact {
    LegalFact::from_admitted_act(legal_spec(&world(),10,status),&Label::public()).unwrap()
}
fn next(previous:&LegalFact,at:i64,status:LegalStatus) -> LegalFact {
    LegalFact::supersede(previous,legal_spec(previous.world(),at,status),LegalChange::StatusTransition,
        BTreeSet::new(),&Label::public()).unwrap()
}
fn exposure(view:&LegalView,cut:&QueryCut) -> AdmittedLegalExposure {
    AdmittedLegalExposure::from_admitted(AdmittedExposureRef {
        claim:ClaimId::parse("clm_exposure").unwrap(),source:digest("admitted exposure"),
        world:view.world().clone(),cut:cut.clone(),support:interval(100,200),
        available:AvailabilityTime::at(time(0)),admitted_sequence:1,
    },BTreeSet::from([view.id()]),view.refund_conditions().clone()).unwrap()
}

#[test]
fn two_knowledge_cuts_retain_operative_remand_and_every_condition() {
    let filed=root(LegalStatus::Filed);
    let suspended=next(&filed,20,LegalStatus::Suspended);
    let effective=next(&suspended,30,LegalStatus::EffectiveSubjectToRefund);
    let final_review=next(&effective,40,LegalStatus::Final{judicial_review_pending:true});
    let remand=next(&final_review,50,LegalStatus::VacatedOrRemanded{vacatur:false});
    let original_id=effective.id();
    let history=LegalHistory::from_admitted(vec![
        version(remand.clone(),5,51),version(filed,1,11),version(final_review,4,41),
        version(suspended,2,21),version(effective.clone(),3,31),
    ]).unwrap();
    let reader=disclosure(&world(),false);
    let old_cut=known(3,35);
    let old=visible(history.project_at(&world(),time(150),&old_cut,&reader.context()).unwrap()).unwrap();
    assert_eq!(old.id(),original_id);
    assert_eq!(old.status(),LegalStatus::EffectiveSubjectToRefund);
    let later_cut=known(5,60);
    let later=visible(history.project_at(&world(),time(150),&later_cut,&reader.context()).unwrap()).unwrap();
    assert_eq!(later.id(),remand.id());
    assert!(later.status().operative());
    assert_eq!(later.refund_conditions(),old.refund_conditions());
    assert_eq!(later.conditions(),old.conditions());
    assert_eq!(later.require_use(LegalUse::GymBilling,None).unwrap_err().refusal_code(),Some(222));
    let bound=exposure(&later,&later_cut);
    let accepted=later.require_use(LegalUse::GymBilling,Some(&bound)).unwrap();
    assert_eq!(accepted.refund_conditions,later.refund_conditions().clone());
    assert_eq!(accepted.conditions,later.conditions().clone());
    assert!(effective.verify_identity());
    assert_eq!(effective.id(),original_id);
    assert_eq!(later.status_witness().unwrap().fact.id().as_str(),later.id().to_string());
    assert_eq!(later.status_witness().unwrap().cut,later_cut);
}

#[test]
fn vacatur_refuses_billing_even_with_an_admitted_exposure() {
    let initial=root(LegalStatus::Final{judicial_review_pending:true});
    let vacated=next(&initial,20,LegalStatus::VacatedOrRemanded{vacatur:true});
    let history=LegalHistory::from_admitted(vec![version(initial,1,11),version(vacated,2,21)]).unwrap();
    let cut=known(2,30);
    let reader=disclosure(&world(),false);
    let view=visible(history.project_at(&world(),time(150),&cut,&reader.context()).unwrap()).unwrap();
    assert!(!view.status().operative());
    assert_eq!(view.require_use(LegalUse::GymBilling,Some(&exposure(&view,&cut))).unwrap_err().refusal_code(),Some(222));
}

#[test]
fn availability_and_sequence_are_independent_and_future_successors_do_not_hide_the_past() {
    let initial=root(LegalStatus::Filed);
    let effective=next(&initial,20,LegalStatus::EffectiveSubjectToRefund);
    let history=LegalHistory::from_admitted(vec![version(initial.clone(),1,11),version(effective.clone(),2,90)]).unwrap();
    let reader=disclosure(&world(),false);
    for cut in [known(1,100),known(2,50)] {
        let view=visible(history.project_at(&world(),time(150),&cut,&reader.context()).unwrap()).unwrap();
        assert_eq!(view.id(),initial.id());
    }
    let view=visible(history.project_at(&world(),time(150),&known(2,100),&reader.context()).unwrap()).unwrap();
    assert_eq!(view.id(),effective.id());
}

#[test]
fn unknown_availability_never_wins_and_a_raw_record_view_is_not_a_status_query() {
    let initial=root(LegalStatus::Filed);
    let effective=next(&initial,20,LegalStatus::EffectiveSubjectToRefund);
    let mut unknown=version(effective.clone(),2,21);
    unknown.available_to_decider=AvailabilityTime::Unknown;
    let history=LegalHistory::from_admitted(vec![version(initial.clone(),1,11),unknown]).unwrap();
    let reader=disclosure(&world(),false);
    let view=visible(history.project_at(&world(),time(150),&known(2,100),&reader.context()).unwrap()).unwrap();
    assert_eq!(view.id(),initial.id());
    let raw=visible(effective.project(&reader.context()).unwrap()).unwrap();
    assert!(raw.query_cut().is_none());
    assert_eq!(raw.status_witness().unwrap_err().refusal_code(),Some(222));
    assert_eq!(raw.require_use(LegalUse::GymBilling,None).unwrap_err().refusal_code(),Some(222));
}

#[test]
fn unresolved_forks_refuse_and_an_invalidated_witness_is_cut_sensitive() {
    let initial=root(LegalStatus::Filed);
    let left=next(&initial,20,LegalStatus::EffectiveSubjectToRefund);
    let right=next(&initial,30,LegalStatus::Final{judicial_review_pending:false});
    let mut same_batch_right=version(right,2,31);
    same_batch_right.ordinal=1;
    let forks=LegalHistory::from_admitted(vec![version(initial.clone(),1,11),version(left.clone(),2,21),same_batch_right]).unwrap();
    let reader=disclosure(&world(),false);
    let error=visible(forks.project_at(&world(),time(150),&known(2,40),&reader.context()).unwrap()).unwrap_err();
    assert_eq!(error.refusal_code(),Some(222));

    let mut invalidated=version(left,2,21);
    invalidated.witness.invalidated_at_sequence=Some(3);
    let history=LegalHistory::from_admitted(vec![version(initial,1,11),invalidated]).unwrap();
    assert!(visible(history.project_at(&world(),time(150),&known(2,40),&reader.context()).unwrap()).is_ok());
    assert_eq!(visible(history.project_at(&world(),time(150),&known(3,40),&reader.context()).unwrap())
        .unwrap_err().refusal_code(),Some(561));
}

#[test]
fn narrowed_correction_cannot_resurrect_invalidated_applicability() {
    let initial=root(LegalStatus::Final{judicial_review_pending:false});
    let mut spec=legal_spec(&world(),20,initial_status());
    spec.time=LegalTime::new(SupportedTime::at(time(20)),interval(100,150),
        AvailabilityTime::at(time(21)),TimeEvidence::new(TimeSource::Filing,time(21),Some(0)).unwrap());
    let corrected=LegalFact::supersede(&initial,spec,LegalChange::Correction,BTreeSet::new(),&Label::public()).unwrap();
    let history=LegalHistory::from_admitted(vec![version(initial.clone(),1,11),version(corrected.clone(),2,21)]).unwrap();
    let reader=disclosure(&world(),false);
    let old=visible(history.project_at(&world(),time(175),&known(1,30),&reader.context()).unwrap()).unwrap();
    assert_eq!(old.id(),initial.id());
    assert_eq!(visible(history.project_at(&world(),time(175),&known(2,30),&reader.context()).unwrap())
        .unwrap_err().refusal_code(),Some(222));
    let new=visible(history.project_at(&world(),time(125),&known(2,30),&reader.context()).unwrap()).unwrap();
    assert_eq!(new.id(),corrected.id());
}
fn initial_status()->LegalStatus { LegalStatus::Final{judicial_review_pending:false} }

#[test]
fn a_future_effective_status_transition_preserves_the_prior_period() {
    let mut spec=legal_spec(&world(),10,LegalStatus::Final{judicial_review_pending:true});
    spec.time=LegalTime::new(SupportedTime::at(time(10)),interval(0,200),
        AvailabilityTime::at(time(11)),TimeEvidence::new(TimeSource::Filing,time(11),Some(0)).unwrap());
    let initial=LegalFact::from_admitted_act(spec,&Label::public()).unwrap();
    let successor=next(&initial,20,LegalStatus::VacatedOrRemanded{vacatur:true});
    let history=LegalHistory::from_admitted(vec![version(initial.clone(),1,11),version(successor,2,21)]).unwrap();
    let reader=disclosure(&world(),false);
    let before=visible(history.project_at(&world(),time(50),&known(2,30),&reader.context()).unwrap()).unwrap();
    assert_eq!(before.id(),initial.id());
    let after=visible(history.project_at(&world(),time(150),&known(2,30),&reader.context()).unwrap()).unwrap();
    assert!(!after.status().operative());
}

#[test]
fn hidden_corrections_and_conflicts_render_exactly_like_absence() {
    let initial=root(LegalStatus::Final{judicial_review_pending:false});
    let mut spec=legal_spec(&world(),20,initial_status());
    spec.confidentiality=Label::new([Restriction::Internal]).unwrap();
    spec.time=LegalTime::new(SupportedTime::at(time(20)),interval(100,150),
        AvailabilityTime::at(time(21)),TimeEvidence::new(TimeSource::Filing,time(21),Some(0)).unwrap());
    let corrected=LegalFact::supersede(&initial,spec,LegalChange::Correction,BTreeSet::new(),&Label::public()).unwrap();
    let history=LegalHistory::from_admitted(vec![version(initial,1,11),version(corrected,2,21)]).unwrap();
    let reader=disclosure(&world(),false);
    let hidden=history.project_at(&world(),time(175),&known(2,30),&reader.context()).unwrap();
    let absent=history.project_at(&world(),time(500),&known(2,30),&reader.context()).unwrap();
    assert_eq!(hidden,Projected::NotFound);
    assert_eq!(hidden,absent);
    assert_eq!(hidden.suppressed_json(),absent.suppressed_json());
}

#[test]
fn records_require_real_or_simulated_act_consistency_and_exact_payload_identity() {
    let sim=world();
    let mut act=IssuerAct{actor:scope("actor"),role:scope("role"),world:sim.clone(),
        at:time(10),receipt:digest("receipt"),origin:IssuerActOrigin::Ingested};
    assert_eq!(RecordedIssuerAct::from_admitted(act.clone(),SupportedTime::at(time(10))).unwrap_err().refusal_code(),Some(305));
    act.origin=IssuerActOrigin::Simulated; act.receipt=Digest::from_bytes([0;32]);
    assert!(RecordedIssuerAct::from_admitted(act,SupportedTime::at(time(10))).is_err());
    let initial=root(LegalStatus::Filed);
    let mut changed=legal_spec(&sim,10,LegalStatus::Filed);
    changed.payload=LegalPayload::quantity(&energy(500_001)).unwrap();
    let changed=LegalFact::from_admitted_act(changed,&Label::public()).unwrap();
    assert_ne!(initial.id(),changed.id());
    assert!(initial.verify_identity()&&changed.verify_identity());
    assert!(LegalFactId::parse(&initial.id().to_string()).is_ok());
    assert!(LegalFactId::parse("lf_short").is_err());
}

#[test]
fn illegal_transitions_and_refund_removal_are_refused() {
    assert!(!legal_transition_shape(LegalKind::TariffRecord,LegalStatus::Suspended,
        LegalStatus::Final{judicial_review_pending:false}));
    assert!(!legal_transition_shape(LegalKind::FilingAct,LegalStatus::Filed,LegalStatus::EffectiveSubjectToRefund));
    assert!(legal_transition_shape(LegalKind::FilingAct,LegalStatus::Filed,LegalStatus::Superseded));
    let initial=root(LegalStatus::EffectiveSubjectToRefund);
    let mut cleared=legal_spec(&world(),20,LegalStatus::Final{judicial_review_pending:false});
    cleared.refund_conditions.clear();
    assert!(LegalFact::supersede(&initial,cleared,LegalChange::StatusTransition,BTreeSet::new(),&Label::public()).is_err());
}

#[test]
fn exposure_for_another_fact_or_cut_cannot_discharge_the_refund_condition() {
    let history=LegalHistory::from_admitted(vec![version(root(LegalStatus::EffectiveSubjectToRefund),1,11)]).unwrap();
    let cut=known(1,30);
    let reader=disclosure(&world(),false);
    let view=visible(history.project_at(&world(),time(150),&cut,&reader.context()).unwrap()).unwrap();
    let good=exposure(&view,&cut);
    let unrelated=AdmittedLegalExposure::from_admitted(good.reference().clone(),
        BTreeSet::from([LegalFactId::parse(&format!("lf_{}",digest("unrelated"))).unwrap()]),
        view.refund_conditions().clone()).unwrap();
    assert_eq!(view.require_use(LegalUse::GymBilling,Some(&unrelated)).unwrap_err().refusal_code(),Some(222));
    let wrong_cut=exposure(&view,&known(2,30));
    assert_eq!(view.require_use(LegalUse::GymBilling,Some(&wrong_cut)).unwrap_err().refusal_code(),Some(222));
}

#[test]
fn every_material_citation_requires_a_label_and_rights_binding() {
    let mut spec=legal_spec(&world(),10,LegalStatus::Filed);
    let input=ClaimId::parse("clm_restricted_input").unwrap();
    spec.provenance.claims.insert(input.clone());
    assert!(LegalFact::from_admitted_act(spec.clone(),&Label::public()).is_err());
    spec.input_restrictions=BTreeMap::from([(RecordInputId::Claim(input),SourceRestrictions{
        label:Label::new([Restriction::Internal]).unwrap(),rights:rights(),
    })]);
    let fact=LegalFact::from_admitted_act(spec,&Label::public()).unwrap();
    let reader=disclosure(&world(),false);
    assert_eq!(fact.project(&reader.context()).unwrap(),Projected::NotFound);
}

#[test]
fn operative_remand_requires_review_exposure_even_without_a_refund_condition() {
    let mut spec=legal_spec(&world(),10,LegalStatus::VacatedOrRemanded{vacatur:false});
    spec.refund_conditions.clear();
    let fact=LegalFact::from_admitted_act(spec,&Label::public()).unwrap();
    let history=LegalHistory::from_admitted(vec![version(fact,1,11)]).unwrap();
    let reader=disclosure(&world(),false);
    let cut=known(1,30);
    let view=visible(history.project_at(&world(),time(150),&cut,&reader.context()).unwrap()).unwrap();
    assert!(view.status().operative());
    assert_eq!(view.require_use(LegalUse::GymBilling,None).unwrap_err().refusal_code(),Some(222));
    assert!(view.require_use(LegalUse::GymBilling,Some(&exposure(&view,&cut))).is_ok());
}
