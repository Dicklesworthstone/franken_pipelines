#[path = "ror_interval/common.rs"] mod common;
use common::*;
use fpline_claim::*;
use fpline_money::{Ccy, Money};
use fpline_regscreen::ror_interval::*;
use fpline_time::AvailabilityTime;
use fpline_units::{Rational, hash};

fn ratio(n: i128, d: u128) -> Rational { Rational::new(n, d).unwrap() }
fn result(view: &ReturnPopulationView, row: usize, kind: Construction) -> &ComputedReturn {
    view.rows[row].constructions[&kind].as_ref().unwrap()
}
fn change_binding(case: &mut Case, term: ReturnTerm, position: CellPosition,
    change: impl FnOnce(&mut ReturnCellBinding)) {
    case.remap(|spec| change(spec.members[0].cells.iter_mut()
        .find(|binding| binding.term == term && binding.position == position).unwrap()));
}

// Vary ADIT, working capital and the synthetic C3 worksheet independently,
// preserving one income and one filing vintage per filer across C1/C2/C3.
fn stability_case(size: usize, tops: [&[usize]; 3], income: i128) -> Case {
    scenario_with(&vec![income; size], |i, term, _, fact, _| {
        let base = |k: usize| if tops[k].contains(&i) { 8_000_000_000i128 } else { 12_000_000_000i128 };
        let value = match term {
            ReturnTerm::NetUtilityPlant => 2 * base(2),
            ReturnTerm::AdIt => 2 * base(2) - base(0),
            ReturnTerm::WorkingCapital => base(1) - base(0),
            _ => return,
        };
        fact.value = FilingValue::money(Money::new(Ccy::Usd, value));
        fact.raw_token = value.to_string();
    })
}

#[test]
fn t4_exact_half_is_inclusive_and_reports_pairwise_and_three_way_denominators() {
    let tops: [&[usize]; 3] = [&[0, 1, 2, 3], &[0, 1, 2, 4], &[0, 1, 2, 5]];
    let mut case = stability_case(40, tops, 900_000_000);
    let report = case.view().stability().unwrap();
    assert_eq!(report.population, 40);
    assert_eq!(report.top_counts, [4, 4, 4]);
    assert_eq!(report.all, stability::MembershipChange { intersection: 3, union: 6 });
    assert!(!report.all.exceeds_half());
    assert_eq!(report.pairs, [stability::MembershipChange { intersection: 3, union: 5 }; 3]);
    case.inputs.reverse();
    case.remap(|spec| {
        spec.members.reverse();
        spec.cards.push(card(Construction::C4));
    });
    assert_eq!(case.view().stability().unwrap(), report);
    assert_eq!(stability_case(40, tops, 1_800_000_000).view().stability().unwrap(), report);
}

#[test]
fn t4_boundary_ties_and_replacements_keep_actual_union_sizes() {
    let report = stability_case(20, [&[0, 1], &[0, 2], &[0, 1]], 1).view().stability().unwrap();
    assert_eq!(report.top_counts, [2, 2, 2]);
    assert_eq!(report.all, stability::MembershipChange { intersection: 1, union: 3 });
    assert!(report.all.exceeds_half());
    assert_eq!(report.pairs[1], stability::MembershipChange { intersection: 2, union: 2 });
    assert!(!report.pairs[1].exceeds_half());
    let tied = stability_case(20, [&[0, 1, 2], &[1, 2, 3], &[0, 2, 3]], 1).view().stability().unwrap();
    assert_eq!(tied.top_counts, [3, 3, 3]);
    assert!(tied.pairs.iter().all(|pair| !pair.exceeds_half()));
    assert_eq!(tied.all, stability::MembershipChange { intersection: 1, union: 4 });
    assert!(tied.all.exceeds_half());
    assert_eq!(tied.deciles[&scope("C000003")], stability::DecileRange { best: 1, worst: 2 });
    let single = scenario(&[1]).view().stability().unwrap();
    assert_eq!(single.deciles[&scope("C000001")], stability::DecileRange { best: 1, worst: 10 });
}

#[test]
fn t4_refuses_population_drift_and_different_income_definitions() {
    use stability::StabilityGap;
    let mut case = scenario(&[1, 2, 3]);
    let mut view = case.view();
    view.rows.pop();
    assert_eq!(view.stability(), Err(StabilityGap::CohortMismatch));
    case.remap(|spec| spec.cards[2].noi_definition = scope("different-income-definition"));
    assert_eq!(case.view().stability(), Err(StabilityGap::DifferentNumerator));

    let mut missing = scenario(&[1, 2, 3]);
    missing.inputs[1].selections.remove(&scope("WorkingCapital-Closing"));
    missing.remap(|spec| spec.cards.push(card(Construction::C4)));
    assert_eq!(missing.view().eligible_population, 3);
    assert_eq!(missing.view().stability(), Err(StabilityGap::IncompleteConstructions));
}

#[test]
fn three_constructions_emit_an_exact_labelled_total_capital_interval_and_input_ids() {
    let case = scenario(&[900_000_000]);
    let view = case.view();
    assert_eq!(result(&view, 0, Construction::C1).rate_base_usd_minor, ratio(10_000_000_000, 1));
    assert_eq!(result(&view, 0, Construction::C2).rate_base_usd_minor, ratio(12_000_000_000, 1));
    assert_eq!(result(&view, 0, Construction::C3).return_fraction, ratio(9, 100));
    assert_eq!(view.rows[0].interval, Some(ReturnInterval { lower: ratio(3, 40), upper: ratio(9, 100) }));
    assert_eq!(view.metric(), ReturnMetric::ReturnOnRateBase);
    assert_eq!(view.label(), "total-capital ROR screen");
    assert_eq!(view.status(), "screen-only");
    assert_eq!(view.require_assured(), Err(ReturnError::ScreenOnly));
    let c1 = result(&view, 0, Construction::C1);
    assert_eq!(c1.filing_facts.len(), 3);
    assert_eq!(c1.source_selections.len(), 3);
    assert_eq!(c1.card_digest, case.mapping.spec().cards[0].fingerprint().unwrap());
}

#[test]
fn median_crossing_is_inclusive_and_refuses_rank_with_271() {
    let view = scenario(&[300_000_000, 900_000_000, 1_800_000_000]).view();
    assert_eq!(view.medians[&Construction::C1].value, ratio(9, 100));
    assert_eq!(view.medians[&Construction::C2].value, ratio(3, 40));
    assert!(matches!(&view.rows[1].rank, Err(RankRefusal::SpansMedian { .. })));
    assert_eq!(view.rows[1].rank.as_ref().unwrap_err().refusal_code(), 271);
    for rank in view.rows[0].rank.as_ref().unwrap().values() {
        assert_eq!((rank.best_position, rank.worst_position, rank.population), (3, 3, 3));
    }
    for rank in view.rows[2].rank.as_ref().unwrap().values() {
        assert_eq!((rank.best_position, rank.worst_position, rank.population), (1, 1, 3));
    }
}

#[test]
fn even_population_uses_the_exact_midpoint_and_preserves_tie_spans() {
    let even = scenario(&[100_000_001, 200_000_000]).view();
    assert_eq!(even.medians[&Construction::C1].value, ratio(300_000_001, 20_000_000_000));
    assert_eq!(even.medians[&Construction::C2].value, ratio(300_000_001, 24_000_000_000));
    let ties = scenario(&[100_000_000, 100_000_000, 100_000_000, 900_000_000, 900_000_000]).view();
    for row in &ties.rows[3..] {
        for rank in row.rank.as_ref().unwrap().values() {
            assert_eq!((rank.best_position, rank.worst_position, rank.population), (1, 2, 5));
            assert_eq!((rank.best_decile, rank.worst_decile), (2, 4));
        }
    }
}

#[test]
fn optional_cwip_and_no_allowance_constructions_widen_the_interval() {
    let mut case = scenario(&[900_000_000]);
    let before = case.view().rows[0].interval.unwrap();
    case.remap(|spec| { spec.cards.push(card(Construction::C4)); spec.cards.push(card(Construction::C5)); });
    let view = case.view();
    assert_eq!(before, ReturnInterval { lower: ratio(3, 40), upper: ratio(9, 100) });
    assert_eq!(view.rows[0].interval, Some(ReturnInterval { lower: ratio(9, 200), upper: before.upper }));
    assert_eq!(result(&view, 0, Construction::C4).return_fraction, ratio(3, 50));
    assert_eq!(result(&view, 0, Construction::C5).rate_base_usd_minor, ratio(20_000_000_000, 1));
}

#[test]
fn c1_domain_floor_is_strictly_greater_than_fifty_million_dollars() {
    for (base, eligible) in [(5_000_000_000, false), (5_000_000_001, true)] {
        let case = scenario_with(&[900_000_000], |_, term, _, fact, _| {
            if *term == ReturnTerm::NetUtilityPlant { fact.value = FilingValue::money(Money::new(Ccy::Usd, 10_000_000_000 + base)); }
        });
        let view = case.view();
        assert_eq!(view.rows[0].interval.is_some(), eligible);
        if !eligible { assert_eq!(view.rows[0].eligibility, ReturnEligibility::ExcludedC1AtOrBelowFloor); }
    }
}

#[test]
fn a_nonpositive_base_is_retained_and_three_remaining_constructions_are_required() {
    let mut case = scenario_with(&[900_000_000], |_, term, _, fact, _| {
        if *term == ReturnTerm::WorkingCapital { fact.value = FilingValue::money(Money::new(Ccy::Usd, -10_000_000_000)); }
    });
    let before = case.view();
    assert_eq!(before.rows[0].eligibility, ReturnEligibility::UndecidableConstructionsBelowThree);
    assert_eq!(before.rows[0].interval, None);
    assert_eq!(before.rows[0].rank, Err(RankRefusal::IntervalUnavailable));
    assert!(matches!(&before.rows[0].constructions[&Construction::C2],
        Err(ConstructionUnavailable::NonpositiveRateBase { usd_minor }) if *usd_minor == Rational::ZERO));
    case.remap(|spec| spec.cards.push(card(Construction::C4)));
    let after = case.view();
    assert_eq!(after.rows[0].eligibility, ReturnEligibility::Eligible);
    assert_eq!(after.rows[0].interval, Some(ReturnInterval { lower: ratio(3, 50), upper: ratio(9, 100) }));
    assert_eq!(after.rows[0].rank, Err(RankRefusal::IncompletePopulation));
}

#[test]
fn missing_required_values_are_not_zero_or_a_two_construction_interval() {
    let mut case = scenario(&[900_000_000]);
    case.inputs[0].selections.remove(&scope("WorkingCapital-Closing"));
    let view = case.view();
    assert_eq!(view.rows[0].eligibility, ReturnEligibility::RefusedIncomplete);
    assert_eq!(view.rows[0].eligibility.refusal_code(), Some(270));
    assert_eq!(view.rows[0].interval, None);
    assert!(matches!(&view.rows[0].constructions[&Construction::C2], Err(ConstructionUnavailable::MissingCell(_))));
    assert!(view.rows[0].constructions[&Construction::C1].is_ok());
}

#[test]
fn a_missing_declared_member_does_not_silently_shrink_the_rank_population() {
    let mut case = scenario(&[100_000_000, 900_000_000, 1_800_000_000]);
    case.inputs.remove(1);
    let view = case.view();
    assert_eq!((view.declared_population, view.eligible_population, view.unavailable_population), (3, 2, 1));
    assert_eq!(view.rows[1].eligibility, ReturnEligibility::RefusedIncomplete);
    assert_eq!(view.rows[0].rank, Err(RankRefusal::IncompletePopulation));
    assert_eq!(view.rows[2].rank, Err(RankRefusal::IncompletePopulation));
    assert_eq!(view.medians[&Construction::C1].population, 2);
}

#[test]
fn missing_concept_terms_and_unqualified_receipts_have_explicit_causes() {
    let mut missing = scenario(&[900_000_000]);
    missing.inputs[0].selections.remove(&scope("WorkingCapital-Closing"));
    missing.remap(|spec| spec.members[0].cells.retain(|cell| cell.id != scope("WorkingCapital-Closing")));
    assert!(matches!(&missing.view().rows[0].constructions[&Construction::C2],
        Err(ConstructionUnavailable::MissingTerm { term: ReturnTerm::WorkingCapital, .. })));
    let mut unqualified = scenario(&[900_000_000]);
    change_binding(&mut unqualified, ReturnTerm::WorkingCapital, CellPosition::Closing, |binding| binding.concept_receipt = None);
    assert!(matches!(&unqualified.view().rows[0].constructions[&Construction::C2],
        Err(ConstructionUnavailable::ConceptNotQualified(_))));
}

#[test]
fn a_self_citing_check_or_rebound_concept_receipt_cannot_qualify_a_construction() {
    let mut case = scenario(&[900_000_000]);
    change_binding(&mut case, ReturnTerm::NetUtilityPlant, CellPosition::Closing, |binding|
        binding.concept_receipt.as_mut().unwrap().independent_check_sha256 = source());
    let view = case.view();
    assert!(view.rows[0].constructions[&Construction::C1].is_ok());
    assert!(matches!(&view.rows[0].constructions[&Construction::C3], Err(ConstructionUnavailable::ConceptNotQualified(_))));
    let mut rebound = scenario(&[900_000_000]);
    change_binding(&mut rebound, ReturnTerm::NetUtilityPlant, CellPosition::Closing, |binding|
        binding.part_201_account = scope("substituted-account"));
    assert!(matches!(&rebound.view().rows[0].constructions[&Construction::C3],
        Err(ConstructionUnavailable::ConceptBindingMismatch(_))));
}

#[test]
fn annual_opening_and_closing_balances_are_averaged_without_rounding() {
    let mut case = scenario_with(&[900_000_000], |_, term, position, fact, _| {
        if *term == ReturnTerm::NetUtilityPlant && position == CellPosition::Opening {
            fact.value = FilingValue::money(Money::new(Ccy::Usd, 18_000_000_001));
        }
    });
    case.remap(|spec| for card in &mut spec.cards { card.base_timing = BaseTiming::MeanOpeningClosing; });
    let view = case.view();
    assert_eq!(result(&view, 0, Construction::C1).rate_base_usd_minor, ratio(18_000_000_001, 2));
    assert_eq!(result(&view, 0, Construction::C1).return_fraction, ratio(1_800_000_000, 18_000_000_001));
    assert_eq!(result(&view, 0, Construction::C1).filing_facts.len(), 5);
}

#[test]
fn a_representable_average_does_not_overflow_by_adding_two_full_width_balances_first() {
    let mut case = scenario_with(&[1], |_, term, _, fact, _| {
        let value = match term { ReturnTerm::NetUtilityPlant => Some(i128::MAX),
            ReturnTerm::AdIt | ReturnTerm::WorkingCapital | ReturnTerm::RegulatoryAssets | ReturnTerm::RegulatoryLiabilities => Some(0),
            _ => None };
        if let Some(value) = value { fact.value = FilingValue::money(Money::new(Ccy::Usd, value)); }
    });
    case.remap(|spec| for card in &mut spec.cards { card.base_timing = BaseTiming::MeanOpeningClosing; });
    let view = case.view();
    assert_eq!(result(&view, 0, Construction::C1).rate_base_usd_minor, Rational::from_integer(i128::MAX));
    assert_eq!(result(&view, 0, Construction::C1).return_fraction, ratio(1, i128::MAX as u128));
}

#[test]
fn nil_withdrawal_and_unknown_accuracy_never_become_zero_income() {
    for mode in 0..3 {
        let case = scenario_with(&[0], |_, term, _, fact, _| {
            if *term == ReturnTerm::OperatingIncome {
                fact.value = match mode { 0 => FilingValue::nil(scope("not-reported")),
                    1 => FilingValue::withdrawn(scope("withdrawn")),
                    _ => FilingValue::money(Money::new(Ccy::Usd, 0)).with_xbrl_accuracy(
                        FilingAccuracy::from_xbrl(None, Some("0")).unwrap()).unwrap() };
            }
        });
        let view = case.view();
        let reason = view.rows[0].constructions[&Construction::C1].as_ref().unwrap_err();
        assert_eq!(reason.refusal_code(), Some(270));
        assert_eq!(view.rows[0].interval, None);
    }
    let zero = scenario(&[0]).view();
    assert_eq!(zero.rows[0].interval, Some(ReturnInterval { lower: Rational::ZERO, upper: Rational::ZERO }));
}

#[test]
fn foreign_currency_and_untyped_text_cannot_supply_return_operands() {
    let foreign = scenario_with(&[900_000_000], |_, term, _, fact, _| {
        if *term == ReturnTerm::OperatingIncome { fact.value = FilingValue::money(Money::new(Ccy::Cad, 900_000_000)); }
    }).view();
    assert_eq!(foreign.rows[0].constructions[&Construction::C1].as_ref().unwrap_err().refusal_code(), Some(182));
    let text = scenario_with(&[900_000_000], |_, term, _, fact, _| {
        if *term == ReturnTerm::OperatingIncome { fact.value = FilingValue::text("900000000").unwrap(); }
    });
    assert_eq!(text.view().rows[0].constructions[&Construction::C1].as_ref().unwrap_err().refusal_code(), Some(184));
    // Obtaining a selection under FreeText permission is not a continuing grant.
    // A later typed-only calculation must refuse before inspecting the text.
    let typed_only = reader(&[source(), receipt_source(), card_source()], true);
    assert!(matches!(screen(&text.mapping, &text.inputs, &Label::public(), &typed_only.context()).unwrap(),
        Projected::Visible(Err(error)) if error.refusal_code() == Some(344)));
}

#[test]
fn signed_income_remains_a_signed_interval() {
    let view = scenario(&[-900_000_000]).view();
    assert_eq!(view.rows[0].interval, Some(ReturnInterval { lower: ratio(-9, 100), upper: ratio(-3, 40) }));
}

#[test]
fn exact_cell_parser_and_source_bindings_are_checked_before_arithmetic() {
    let mut case = scenario(&[900_000_000]);
    change_binding(&mut case, ReturnTerm::AdIt, CellPosition::Closing, |binding| {
        binding.extraction.parser_version = scope("not-the-selected-parser");
        let digest = binding.binding_digest(); binding.concept_receipt.as_mut().unwrap().binding_digest = digest;
    });
    assert!(matches!(&case.view().rows[0].constructions[&Construction::C1], Err(ConstructionUnavailable::SourceBindingMismatch(_))));
    let mut extra = scenario(&[900_000_000]);
    change_binding(&mut extra, ReturnTerm::AdIt, CellPosition::Closing, |binding| {
        binding.source_sha256s.insert(receipt_source());
        let digest = binding.binding_digest(); binding.concept_receipt.as_mut().unwrap().binding_digest = digest;
    });
    assert!(matches!(&extra.view().rows[0].constructions[&Construction::C1], Err(ConstructionUnavailable::SourceBindingMismatch(_))));
}

#[test]
fn a_foreign_filer_selection_is_not_accepted_under_a_declared_cell_id() {
    let mut case = scenario(&[900_000_000, 1_000_000_000]);
    let substitute = case.inputs[1].selections[&scope("AdIt-Closing")].clone();
    case.inputs[0].selections.insert(scope("AdIt-Closing"), substitute);
    assert!(matches!(&case.view().rows[0].constructions[&Construction::C1], Err(ConstructionUnavailable::SourceBindingMismatch(_))));
}

#[test]
fn metric_swaps_and_uncovered_regime_periods_are_refused() {
    let case = scenario(&[900_000_000]);
    let mut spec = case.mapping.spec().clone(); spec.cards[0].metric = ReturnMetric::EarnedEquityReturn;
    assert_eq!(ReturnPopulationMapping::from_admitted(spec).unwrap_err(), ReturnError::MetricBasisMismatch);
    let mut spec = case.mapping.spec().clone();
    spec.cards[0].effective = fpline_time::TimeInterval::new(time(span().start().unix_seconds() + 1), span().end()).unwrap();
    assert!(matches!(ReturnPopulationMapping::from_admitted(spec), Err(ReturnError::SupportMismatch(_))));
}

#[test]
fn no_allowance_cards_cannot_retain_adit_or_a_tax_allowance() {
    let case = scenario(&[900_000_000]);
    for adit in [true, false] {
        let mut spec = case.mapping.spec().clone(); let mut variant = card(Construction::C5);
        if adit { variant.rate_base.insert(ReturnTerm::AdIt, Rational::from_integer(-1)); }
        else { variant.operating_income.insert(ReturnTerm::IncomeTaxAllowance, Rational::ONE); }
        spec.cards.push(variant);
        assert!(matches!(ReturnPopulationMapping::from_admitted(spec), Err(ReturnError::Invalid(_))));
    }
}

#[test]
fn duplicate_population_cells_and_inputs_do_not_silently_overwrite() {
    let mut case = scenario(&[900_000_000]);
    let mut spec = case.mapping.spec().clone(); spec.members.push(spec.members[0].clone());
    assert!(matches!(ReturnPopulationMapping::from_admitted(spec), Err(ReturnError::Duplicate(_))));
    let mut spec = case.mapping.spec().clone();
    let duplicate = spec.members[0].cells[0].clone(); spec.members[0].cells.push(duplicate);
    assert!(matches!(ReturnPopulationMapping::from_admitted(spec), Err(ReturnError::Duplicate(_))));
    case.inputs.push(case.inputs[0].clone());
    assert!(matches!(case.calculate(), Err(ReturnError::Duplicate(_))));
}

#[test]
fn missing_cells_keep_source_permissions_and_cached_calculations_recheck_rights() {
    let mut case = scenario(&[900_000_000]); let calculated = case.calculate().unwrap();
    let denied = reader(&[source(), card_source()], true);
    assert!(matches!(calculated.project(&denied.context()),
        Err(ClaimError::Refused(refusal)) if refusal.code == RefusalCode::GrantConditionsExceeded));
    case.inputs.clear();
    assert!(matches!(screen(&case.mapping, &case.inputs, &Label::public(), &denied.context()),
        Err(ClaimError::Refused(refusal)) if refusal.code == RefusalCode::GrantConditionsExceeded));
    case.remap(|spec| spec.admission.restrictions = restrictions(&[source()], false));
    assert!(matches!(screen(&case.mapping, &case.inputs, &Label::public(), &case.reader.context()).unwrap(), Projected::NotFound));
}

#[test]
fn hidden_inputs_do_not_disclose_malformed_population_diagnostics() {
    let mut case = scenario_with(&[900_000_000], |_, term, _, _, admission| {
        if *term == ReturnTerm::OperatingIncome { admission.restrictions = restrictions(&[source()], true); }
    });
    case.inputs.push(case.inputs[0].clone());
    let denied = reader(&[source(), receipt_source(), card_source()], false);
    assert!(matches!(screen(&case.mapping, &case.inputs, &Label::public(), &denied.context()).unwrap(), Projected::NotFound));
}

#[test]
fn mapping_admission_and_selected_cut_cannot_look_ahead() {
    let mut case = scenario(&[900_000_000]);
    case.remap(|spec| spec.admission.available_to_decider = AvailabilityTime::at(time(cut().at().unix_seconds() + 1)));
    assert!(matches!(case.calculate(), Err(ReturnError::AvailabilityLookahead)));
    let mut case = scenario(&[900_000_000]);
    case.remap(|spec| spec.cut = QueryCut::new(cut().anchor().clone(), cut().sequence(), time(cut().at().unix_seconds() + 1)).unwrap());
    assert!(matches!(case.calculate(), Err(ReturnError::SupportMismatch(_))));
}

#[test]
fn permutation_and_replay_are_stable_but_source_method_changes_rekey_the_calculation() {
    let mut case = scenario(&[300_000_000, 900_000_000, 1_800_000_000]);
    let original = case.view(); case.inputs.reverse();
    case.remap(|spec| { spec.members.reverse(); spec.cards.reverse(); for member in &mut spec.members { member.cells.reverse(); } });
    assert_eq!(case.view(), original);
    assert_eq!(case.view(), original);
    case.remap(|spec| spec.cards[0].method = scope("another-source-admitted-method"));
    let changed = case.view();
    assert_ne!(changed.fingerprint, original.fingerprint);
    assert_eq!(changed.rows[0].interval, original.rows[0].interval);
    assert_ne!(changed.mapping.fingerprint(), original.mapping.fingerprint());
    assert_ne!(changed.fingerprint, hash(b"synthetic ROR recipe"));
}

#[test]
fn nonmajor_form_2a_facts_are_accepted_in_ror_interval_screen() {
    let mut case = scenario_with(&[900_000_000], |_, _, _, fact, _| {
        fact.key.cell.form = FilingForm::Form2A;
    });
    case.remap(|spec| {
        for member in &mut spec.members {
            for cell in &mut member.cells {
                cell.cell.form = FilingForm::Form2A;
            }
        }
    });
    let view = case.view();
    assert_eq!(view.rows[0].eligibility, ReturnEligibility::Eligible);
    assert_eq!(view.rows[0].interval, Some(ReturnInterval { lower: ratio(3, 40), upper: ratio(9, 100) }));
}
