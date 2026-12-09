//! Each authority retains its own sequence at one common anchor and decision time.
use super::*;

fn cut(sequence: u64) -> QueryCut {
    QueryCut::new(ff::cut().anchor().clone(), sequence, ff::cut().at()).unwrap()
}

fn selected_rate_at(
    role: PctRole,
    cut: &QueryCut,
    admitted_sequence: u64,
    restrictions: SourceRestrictions,
    reader: &Reader,
) -> LegalIntervalSelection {
    let (name, price, interval, kind, status) = match role {
        PctRole::PriorFiledRate => (
            "prior-rate", price(100, 2), span(2025), LegalKind::RateComponent,
            LegalStatus::Final { judicial_review_pending: false },
        ),
        PctRole::ProposedRate => (
            "proposed-rate", price(110, 2), span(2026), LegalKind::TariffRecord,
            LegalStatus::Filed,
        ),
        _ => panic!("a legal rate role is required"),
    };
    let history = rate_history(name, price, interval, kind, status, restrictions, admitted_sequence);
    visible(history.project_interval(&ff::world(), interval, cut, &reader.context()).unwrap()).unwrap()
}

fn selected_total_at(
    fixture: &ff::Fixture,
    cut: &QueryCut,
    admitted_sequence: u64,
    restrictions: SourceRestrictions,
    reader: &Reader,
) -> FilingSelection {
    let binding = total_binding(fixture);
    let mut version = fixture.versions.iter()
        .find(|version| version.fact.id() == total(fixture).fact().id()).unwrap().clone();
    version.admission.sequence = admitted_sequence;
    version.admission.restrictions = restrictions;
    let history = FilingHistory::from_admitted(ff::decision_scope(), vec![version], vec![], vec![]).unwrap();
    visible(history.project(&FilingQuery {
        cell: binding.cell, parser: binding.extraction,
        policy: Some(FilingVintagePolicy::LatestAsKnownAt(cut.at())), cut: cut.clone(),
        mode: FilingReadMode::Operational, require_fact: None,
    }, &reader.context()).unwrap()).unwrap()
}

fn scenario_at(filing_sequence: u64, legal_sequence: u64) -> Scenario {
    let mut scenario = scenario();
    let filing_cut = cut(filing_sequence);
    let legal_cut = cut(legal_sequence);
    let mut spec = scenario.mapping.spec().clone();
    spec.cut = filing_cut.clone();
    spec.legal_cut = legal_cut.clone();
    // The interpretation is actually admitted at the filing head, even when
    // that sequence is greater than the entire independent legal history.
    spec.admission.sequence = filing_sequence;
    for role in [PctRole::PriorFiledRate, PctRole::ProposedRate] {
        let selection = selected_rate_at(role, &legal_cut, legal_sequence,
            public_restrictions(), &scenario.reader);
        match role {
            PctRole::PriorFiledRate => {
                spec.prior_rate.as_mut().unwrap().selection_fingerprint = selection.fingerprint();
                scenario.inputs.prior_filed_rate = Some(selection);
            },
            _ => {
                spec.proposed_rate.as_mut().unwrap().selection_fingerprint = selection.fingerprint();
                scenario.inputs.proposed_rate = Some(selection);
            },
        }
    }
    scenario.inputs.earlier_filed_cos = Some(selected_total_at(&scenario.earlier,
        &filing_cut, filing_sequence, public_restrictions(), &scenario.reader));
    scenario.inputs.later_filed_cos = Some(selected_total_at(&scenario.later,
        &filing_cut, filing_sequence, public_restrictions(), &scenario.reader));
    scenario.mapping = PctSourceMapping::from_admitted(spec).unwrap();
    scenario
}

#[test]
fn filing_and_legal_heads_select_native_sequences_in_either_order() {
    for (filing_sequence, legal_sequence) in [(100, 2), (2, 100)] {
        let scenario = scenario_at(filing_sequence, legal_sequence);
        let result = view(&scenario);
        assert_eq!(result.arithmetic().gap_percentage_points(), Some(Rational::from_integer(5)));
        assert_eq!(result.arithmetic().disposition(), PctDisposition::BelowThreshold);
        assert_eq!(result.mapping().spec().cut, cut(filing_sequence));
        assert_eq!(result.mapping().spec().legal_cut, cut(legal_sequence));
        for selected in [&result.inputs().prior_filed_rate, &result.inputs().proposed_rate]
            .into_iter().flatten()
        {
            assert_eq!(selected.cut(), &cut(legal_sequence));
            assert!(selected.sources().iter().all(|source| source.admitted_sequence() == legal_sequence));
        }
        for selected in [&result.inputs().earlier_filed_cos, &result.inputs().later_filed_cos]
            .into_iter().flatten()
        {
            assert_eq!(selected.cut(), &cut(filing_sequence));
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
            assert_eq!(PctSourceMapping::from_admitted(spec).unwrap_err(),
                PctSourceError::SupportMismatch("legal and filing cuts must share an anchor and decision time"));
        }
    }
}

#[test]
fn a_larger_filing_head_cannot_admit_a_future_legal_rate() {
    let mut scenario = scenario_at(100, 2);
    // A real legal selection at sequence 100 includes admission 3. Its matching
    // price and explicitly rebound fingerprint cannot make it eligible at 2.
    let future = selected_rate_at(PctRole::ProposedRate, &cut(100), 3,
        public_restrictions(), &scenario.reader);
    bind_rate(&mut scenario, PctRole::ProposedRate, future);
    assert_eq!(calculate(&scenario, &scenario.reader).unwrap_err(),
        PctSourceError::SupportMismatch("legal world, cut or interval"));
}

#[test]
fn a_larger_legal_head_cannot_admit_a_future_filing_or_mapping() {
    let mut scenario = scenario_at(2, 100);
    scenario.inputs.later_filed_cos = Some(selected_total_at(&scenario.later,
        &cut(100), 3, public_restrictions(), &scenario.reader));
    assert_eq!(calculate(&scenario, &scenario.reader).unwrap_err(),
        PctSourceError::SupportMismatch("filing scope, cut or vintage policy"));

    let mut scenario = scenario_at(2, 100);
    let mut spec = scenario.mapping.spec().clone();
    spec.admission.sequence = 3;
    scenario.mapping = PctSourceMapping::from_admitted(spec).unwrap();
    assert_eq!(calculate(&scenario, &scenario.reader).unwrap_err(), PctSourceError::AvailabilityLookahead);
}

#[test]
fn legal_selection_anchor_time_and_sequence_must_match_the_declared_legal_cut() {
    for role in [PctRole::PriorFiledRate, PctRole::ProposedRate] {
        for field in 0..3 {
            let mut scenario = scenario_at(100, 2);
            let different = QueryCut::new(
                if field == 0 { RuntimeId::parse("anc_other_legal").unwrap() } else { cut(2).anchor().clone() },
                if field == 1 { 3 } else { 2 },
                if field == 2 { ff::cut().at().checked_add_seconds(1).unwrap() } else { ff::cut().at() },
            ).unwrap();
            let selected = selected_rate_at(role, &different, 2,
                public_restrictions(), &scenario.reader);
            bind_rate(&mut scenario, role, selected);
            assert_eq!(calculate(&scenario, &scenario.reader).unwrap_err(),
                PctSourceError::SupportMismatch("legal world, cut or interval"));
        }
    }
}

#[test]
fn mapping_identity_binds_both_native_sequences_and_the_common_anchor_and_time() {
    let scenario = scenario_at(100, 2);
    let mut fingerprints = BTreeSet::from([scenario.mapping.fingerprint()]);
    for field in 0..4 {
        let mut spec = scenario.mapping.spec().clone();
        match field {
            0 => spec.cut = cut(101),
            1 => spec.legal_cut = cut(3),
            _ => {
                let anchor = if field == 2 { RuntimeId::parse("anc_next").unwrap() }
                    else { spec.cut.anchor().clone() };
                let at = if field == 3 { spec.cut.at().checked_add_seconds(1).unwrap() }
                    else { spec.cut.at() };
                spec.cut = QueryCut::new(anchor.clone(), 100, at).unwrap();
                spec.legal_cut = QueryCut::new(anchor, 2, at).unwrap();
            },
        }
        assert!(fingerprints.insert(PctSourceMapping::from_admitted(spec).unwrap().fingerprint()));
    }
    // Swapping native heads cannot collide even though their anchor and time agree.
    let mut swapped = scenario.mapping.spec().clone();
    std::mem::swap(&mut swapped.cut, &mut swapped.legal_cut);
    assert!(fingerprints.insert(PctSourceMapping::from_admitted(swapped).unwrap().fingerprint()));
}

#[test]
fn distinct_cut_calculations_recheck_current_disclosure_before_cut_diagnostics() {
    let mut scenario = scenario_at(100, 2);
    let legal_right = extra_right("distinct-cut-legal");
    let filing_right = extra_right("distinct-cut-filing");
    let all = reader(vec![secret()], &[legal_right, filing_right], true);
    let protected = selected_rate_at(PctRole::PriorFiledRate, &cut(2), 2,
        restrictions(Label::new([secret()]).unwrap(), &[legal_right]), &all);
    bind_rate(&mut scenario, PctRole::PriorFiledRate, protected);
    scenario.inputs.later_filed_cos = Some(selected_total_at(&scenario.later, &cut(100), 100,
        restrictions(Label::public(), &[filing_right]), &all));
    let calculation = calculate(&scenario, &all).unwrap();
    assert_eq!(visible(calculation.project(&all.context()).unwrap()).unwrap()
        .arithmetic().gap_percentage_points(), Some(Rational::from_integer(5)));

    for retained_right in [legal_right, filing_right] {
        let revoked = reader(vec![secret()], &[retained_right], true);
        assert!(calculation.project(&revoked.context()).is_err());
    }
    let hidden = reader(vec![], &[legal_right, filing_right], true);
    assert!(matches!(calculation.project(&hidden.context()), Ok(Projected::NotFound)));

    let mut spec = scenario.mapping.spec().clone();
    spec.legal_cut = cut(3);
    scenario.mapping = PctSourceMapping::from_admitted(spec).unwrap();
    assert_eq!(calculate(&scenario, &all).unwrap_err(),
        PctSourceError::SupportMismatch("legal world, cut or interval"));
    assert!(matches!(assess_pct(&scenario.mapping, &scenario.inputs,
        &Label::public(), &hidden.context()), Ok(Projected::NotFound)));
}
