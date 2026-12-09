//! Actual LegalHistory selections retain their REG head while source-owner
//! interpretations use independent FIL sequences. All inputs are synthetic.
mod movement_common;
use movement_common::*;
use fpline_claim::{Projected, QueryCut, RightsManifest};
use fpline_tariff::{MovementError, movement::assess_movement_at};
use fpline_units::RuntimeId;

fn interpretation(sequence: u64) -> QueryCut {
    QueryCut::new(cut().anchor().clone(), sequence, cut().at()).unwrap()
}

#[test]
fn native_interpretation_and_legal_sequences_work_in_both_orderings() {
    for sequence in [2, 100] {
        let mut f = fixture();
        f.spec.admission.sequence = sequence;
        f.spec.notice.as_mut().unwrap().admission.sequence = sequence;
        let owner_cut = interpretation(sequence);
        let calculated = visible(assess_movement_at(&f.spec, &owner_cut, &f.reader.context()).unwrap()).unwrap();
        let view = visible(calculated.project(&f.reader.context()).unwrap()).unwrap();
        assert_eq!(view.cut, cut(), "actual legal selections stay at native REG 50");
        assert_eq!(view.interpretation_cut, owner_cut);
        assert_eq!(view.calculation.unwrap().single_value().unwrap().units(), 14_184);
        assert_eq!(f.spec.admission.sequence, sequence, "no admission sequence rebasing");
        assert_eq!(f.spec.notice.as_ref().unwrap().admission.sequence, sequence);
    }
}

#[test]
fn native_fil_caps_each_mapping_and_notice_admission_even_below_the_legal_head() {
    for notice in [false, true] {
        let mut f = fixture();
        f.spec.admission.sequence = 2;
        f.spec.notice.as_mut().unwrap().admission.sequence = 2;
        if notice { f.spec.notice.as_mut().unwrap().admission.sequence = 3; }
        else { f.spec.admission.sequence = 3; }
        let error = visible(assess_movement_at(&f.spec, &interpretation(2), &f.reader.context()).unwrap())
            .err().expect("an admission beyond native FIL must refuse");
        assert_eq!(error.refusal_code(), Some(208));
        assert!(view(&f).require_ceiling_rules().is_ok(),
            "the compatibility wrapper still represents a genuinely shared sequence domain");
    }
}

#[test]
fn same_anchor_and_time_are_required_without_replacing_legal_selections() {
    let f = fixture();
    let wrong_anchor = QueryCut::new(RuntimeId::parse("anc_other_movement").unwrap(), 100, cut().at()).unwrap();
    let wrong_time = QueryCut::new(cut().anchor().clone(), 100, cut().at().checked_add_seconds(1).unwrap()).unwrap();
    for owner_cut in [wrong_anchor, wrong_time] {
        let error = visible(assess_movement_at(&f.spec, &owner_cut, &f.reader.context()).unwrap())
            .err().expect("unrelated interpretation cut must refuse");
        assert!(matches!(error, MovementError::Invalid(
            "legal and interpretation cuts must share an anchor and decision time")));
    }
}

#[test]
fn changing_only_native_interpretation_head_changes_the_bound_result_identity() {
    let f = fixture();
    let first = visible(assess_movement_at(&f.spec, &interpretation(100), &f.reader.context()).unwrap()).unwrap();
    let second = visible(assess_movement_at(&f.spec, &interpretation(101), &f.reader.context()).unwrap()).unwrap();
    let first = visible(first.project(&f.reader.context()).unwrap()).unwrap();
    let second = visible(second.project(&f.reader.context()).unwrap()).unwrap();
    assert_eq!(first.cut, second.cut);
    assert_eq!(first.calculation.as_ref().unwrap().single_value().unwrap().units(),
        second.calculation.as_ref().unwrap().single_value().unwrap().units());
    assert_ne!(first.interpretation_cut, second.interpretation_cut);
    assert_ne!(first.fingerprint, second.fingerprint);
}

#[test]
fn current_source_permissions_precede_native_cut_diagnostics_and_cached_reads() {
    let source = rights_source("native-cut-owner-source");
    let mut f = fixture();
    f.spec.admission.restrictions.rights = RightsManifest::new([source]).unwrap();
    f.reader = reader(true, &[source]);
    let calculated = visible(assess_movement_at(&f.spec, &interpretation(100), &f.reader.context()).unwrap()).unwrap();
    let revoked = reader(true, &[]);
    let wrong_cut = QueryCut::new(RuntimeId::parse("anc_hidden_other").unwrap(), 100, cut().at()).unwrap();
    assert!(!matches!(assess_movement_at(&f.spec, &wrong_cut, &revoked.context()),
        Ok(Projected::Visible(_))), "a denied source cannot disclose native-cut diagnostics");
    assert!(!matches!(calculated.project(&revoked.context()), Ok(Projected::Visible(_))),
        "a cached movement is not a continuing source grant");
}
