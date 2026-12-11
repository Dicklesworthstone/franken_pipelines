//! Native filing and legal sequences meet only at a common anchor and time.
use super::*;
use fpline_units::RuntimeId;
use std::collections::BTreeSet;

fn native_cut(sequence: u64) -> QueryCut {
    QueryCut::new(cut().anchor().clone(), sequence, cut().at()).unwrap()
}

fn handoff_at(value: &RateBasisHandoff, cut: &QueryCut) -> RateBasisHandoff {
    RateBasisHandoff::new(value.world().clone(), value.movement().clone(),
        RateBasisKnowledgeCut { anchor: cut.anchor().clone(), sequence: cut.sequence(),
            at_unix_seconds: cut.at().unix_seconds() },
        value.disposition().clone(), value.evidence().to_vec()).unwrap()
}

fn bind_handoffs(spec: &mut RevenueCosMappingSpec) {
    for row in &mut spec.basis {
        row.handoff = handoff_at(&row.handoff, &spec.legal_cut);
    }
}

fn scenario_at(filing_sequence: u64, legal_sequence: u64) -> Scenario {
    let mut scenario = scenario_for_cuts("synthetic-rev-cos-filing", money(84_000), money(100_000),
        negotiated(Some(84_000)), native_cut(filing_sequence), native_cut(legal_sequence),
        legal_sequence, |_, _, admitted| admitted.sequence = filing_sequence);
    // This interpretation is admitted in CELL-FIL, including when its sequence
    // is greater than the independently selected entire CELL-REG history.
    scenario.remap(|spec| spec.admission.sequence = filing_sequence);
    scenario
}

#[test]
fn filing_and_legal_heads_select_native_sequences_in_either_order() {
    for (filing_sequence, legal_sequence) in [(100, 2), (2, 100)] {
        let scenario = scenario_at(filing_sequence, legal_sequence);
        let view = scenario.view();
        assert_eq!(view.ratio(), &RevenueRatio::Exact(Rational::new(21, 25).unwrap()));
        assert_eq!(view.state(), RevenueCosState::ExplainedNonIndexed);
        assert_eq!(view.coverage().as_ref().unwrap().confirmed_shares[&RateBasisKind::Negotiated], Rational::ONE);
        assert_eq!(view.mapping().spec().cut, native_cut(filing_sequence));
        assert_eq!(view.mapping().spec().legal_cut, native_cut(legal_sequence));
        for selected in view.inputs().revenue.iter().chain(view.inputs().filed_cos.iter())
            .chain(view.inputs().basis.iter().filter_map(|row| row.revenue.as_ref()))
        {
            assert_eq!(selected.cut(), &native_cut(filing_sequence));
        }
        for row in &view.inputs().basis {
            for selected in &row.legal_sources {
                assert_eq!(selected.cut(), &native_cut(legal_sequence));
                assert!(selected.sources().iter().all(|source| source.admitted_sequence() == legal_sequence));
            }
        }
        for binding in &view.mapping().spec().basis {
            assert_eq!(binding.handoff.cut().sequence, legal_sequence);
        }
    }
}

#[test]
fn mapping_cuts_require_one_anchor_and_decision_time() {
    let scenario = scenario_at(100, 2);
    for change_legal in [true, false] {
        for change_anchor in [true, false] {
            let mut spec = scenario.mapping.spec().clone();
            let target = if change_legal { &mut spec.legal_cut } else { &mut spec.cut };
            *target = QueryCut::new(
                if change_anchor { RuntimeId::parse("anc_unrelated").unwrap() } else { target.anchor().clone() },
                target.sequence(),
                if change_anchor { target.at() } else { target.at().checked_add_seconds(1).unwrap() },
            ).unwrap();
            assert_eq!(RevenueCosMapping::from_admitted(spec).unwrap_err(),
                RevenueCosError::SupportMismatch("legal and filing cuts must share an anchor and decision time"));
        }
    }
}

#[test]
fn handoff_must_use_the_declared_legal_authority_cut() {
    for (filing_sequence, legal_sequence) in [(100, 2), (2, 100)] {
        let scenario = scenario_at(filing_sequence, legal_sequence);
        let legal = native_cut(legal_sequence);
        for different in [
            native_cut(filing_sequence),
            QueryCut::new(RuntimeId::parse("anc_other_basis").unwrap(), legal_sequence, legal.at()).unwrap(),
            QueryCut::new(legal.anchor().clone(), legal_sequence, legal.at().checked_add_seconds(1).unwrap()).unwrap(),
        ] {
            let mut spec = scenario.mapping.spec().clone();
            spec.basis[0].handoff = handoff_at(&spec.basis[0].handoff, &different);
            assert_eq!(RevenueCosMapping::from_admitted(spec).unwrap_err(),
                RevenueCosError::SupportMismatch("basis carrier, world or knowledge cut"));
        }
    }
}

#[test]
fn a_larger_filing_head_cannot_replay_or_admit_legal_evidence_at_its_sequence() {
    // Both the same already-admitted fact and a future admission are real
    // LegalHistory selections at 100. Neither is a selection at native REG2.
    for admitted_sequence in [2, 3] {
        let mut scenario = scenario_at(100, 2);
        let (_, selected) = basis_at(planned("negotiated", RateBasisKind::Negotiated, None),
            &scenario.reader, &native_cut(100), admitted_sequence);
        scenario.inputs.basis[0].legal_sources = selected.legal_sources;
        assert_eq!(scenario.calculate().unwrap_err(),
            RevenueCosError::SupportMismatch("basis legal world, cut or interval"));
    }
}

#[test]
fn a_larger_legal_head_cannot_admit_future_filing_totals_determinants_or_mapping() {
    let future = scenario_for_cuts("synthetic-rev-cos-filing", money(84_000), money(100_000),
        negotiated(Some(84_000)), native_cut(100), native_cut(100), 100,
        |_, _, admitted| admitted.sequence = 3);
    for role in 0..3 {
        let mut scenario = scenario_at(2, 100);
        match role {
            0 => scenario.inputs.revenue = future.inputs.revenue.clone(),
            1 => scenario.inputs.filed_cos = future.inputs.filed_cos.clone(),
            _ => scenario.inputs.basis[0].revenue = future.inputs.basis[0].revenue.clone(),
        }
        assert_eq!(scenario.calculate().unwrap_err(),
            RevenueCosError::SupportMismatch("filing scope, cut or vintage policy"));
    }
    let mut scenario = scenario_at(2, 100);
    scenario.remap(|spec| spec.admission.sequence = 3);
    assert_eq!(scenario.calculate().unwrap_err(), RevenueCosError::AvailabilityLookahead);
}

#[test]
fn actual_legal_selection_anchor_time_and_sequence_must_match_its_declared_cut() {
    for field in 0..3 {
        let mut scenario = scenario_at(100, 2);
        let different = QueryCut::new(
            if field == 0 { RuntimeId::parse("anc_other_legal").unwrap() } else { cut().anchor().clone() },
            if field == 1 { 3 } else { 2 },
            if field == 2 { cut().at().checked_add_seconds(1).unwrap() } else { cut().at() },
        ).unwrap();
        let (_, selected) = basis_at(planned("negotiated", RateBasisKind::Negotiated, None),
            &scenario.reader, &different, 2);
        scenario.inputs.basis[0].legal_sources = selected.legal_sources;
        assert_eq!(scenario.calculate().unwrap_err(),
            RevenueCosError::SupportMismatch("basis legal world, cut or interval"));
    }
}

#[test]
fn mapping_identity_binds_both_native_sequences_and_the_common_anchor_and_time() {
    let scenario = scenario_at(100, 2);
    let mut fingerprints = BTreeSet::from([scenario.mapping.fingerprint()]);
    for field in 0..4 {
        let mut spec = scenario.mapping.spec().clone();
        match field {
            0 => spec.cut = native_cut(101),
            1 => spec.legal_cut = native_cut(3),
            _ => {
                let anchor = if field == 2 { RuntimeId::parse("anc_next").unwrap() }
                    else { spec.cut.anchor().clone() };
                let at = if field == 3 { spec.cut.at().checked_add_seconds(1).unwrap() }
                    else { spec.cut.at() };
                spec.cut = QueryCut::new(anchor.clone(), 100, at).unwrap();
                spec.legal_cut = QueryCut::new(anchor, 2, at).unwrap();
            },
        }
        bind_handoffs(&mut spec);
        assert!(fingerprints.insert(RevenueCosMapping::from_admitted(spec).unwrap().fingerprint()));
    }
    let mut swapped = scenario.mapping.spec().clone();
    std::mem::swap(&mut swapped.cut, &mut swapped.legal_cut);
    bind_handoffs(&mut swapped);
    assert!(fingerprints.insert(RevenueCosMapping::from_admitted(swapped).unwrap().fingerprint()));
}

#[test]
fn distinct_cut_calculations_recheck_current_disclosure_before_cut_diagnostics() {
    let mut protected = planned("negotiated", RateBasisKind::Negotiated, Some(84_000));
    protected.confidential = true;
    let mut scenario = scenario_for_cuts("synthetic-rev-cos-filing", money(84_000), money(100_000),
        vec![protected], native_cut(100), native_cut(2), 2,
        |_, _, admitted| admitted.sequence = 100);
    scenario.remap(|spec| spec.admission.sequence = 100);
    let calculation = scenario.calculate().unwrap();
    assert_eq!(visible(calculation.project(&scenario.reader.context()).unwrap()).unwrap().ratio(),
        &RevenueRatio::Exact(Rational::new(21, 25).unwrap()));

    let revoked = reader(true, false);
    assert!(matches!(calculation.project(&revoked.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    let no_entitlement = reader(false, true);
    assert!(matches!(calculation.project(&no_entitlement.context()), Ok(Projected::NotFound)));

    scenario.remap(|spec| {
        spec.legal_cut = native_cut(3);
        bind_handoffs(spec);
    });
    assert_eq!(scenario.calculate().unwrap_err(),
        RevenueCosError::SupportMismatch("basis legal world, cut or interval"));
    assert!(matches!(screen(&scenario.mapping, &scenario.inputs, &Label::public(), &revoked.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    assert!(matches!(screen(&scenario.mapping, &scenario.inputs, &Label::public(), &no_entitlement.context()),
        Ok(Projected::NotFound)));
}
