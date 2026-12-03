//! Signed PCT arithmetic over actual selected Page 700 line 9 FilingFacts and
//! an opaque, guarded MovementCeiling. All source data here are synthetic.
mod movement_common;
mod pct_common;
use movement_common as movement;
use pct_common::*;
use fpline_claim::*;
use fpline_claim::rate_basis::RateBasisKind;
use fpline_money::{Ccy, Money};
use fpline_tariff::*;
use fpline_time::AvailabilityTime;
use fpline_units::{Digest, Rational, RuntimeId, WorldId};

#[test]
fn exact_signed_gaps_decide_before_identical_six_decimal_display() {
    for (later, numerator) in [
        (250_000_001, 24_999_999),
        (250_000_000, 25_000_000),
        (249_999_999, 25_000_001),
    ] {
        let f = fixture(250_000_000, later);
        let result = view(&f);
        assert_eq!(result.rate_change_percent(), Some(Rational::from_integer(10)));
        assert_eq!(result.gap_pp(), Some(Rational::new(numerator, 2_500_000).unwrap()));
        assert_eq!(result.display().unwrap().gap_pp, "10.000000");
        assert_eq!(result.display().unwrap().rounding_id(), "pct.six_decimal_half_even@1");
        assert_eq!(result.display().unwrap().gap_rounding().value, 10_000_000);
        if later > 250_000_000 {
            assert!(matches!(result.state(), PctState::BelowThreshold));
        } else if later < 250_000_000 {
            assert!(matches!(result.state(), PctState::AboveThreshold));
        } else {
            assert!(matches!(result.state(), PctState::Undecidable { reasons }
                if reasons.contains(&PctUndecidable::ThresholdTie)));
        }
        assert_eq!(result.status(), "screen-only");
        assert!(matches!(result.require_assured(), Err(PctError::ScreenOnly)));
    }
}

#[test]
fn a_large_negative_gap_is_not_an_absolute_value_trigger() {
    let mut source = movement::fixture();
    movement::set_index_amounts(&mut source, 20_000, 10_000, 1_000_000);
    movement::set_proposed(&mut source, 12_000, movement::due());
    let f = from_movement(source, 10_000, 14_000);
    let result = view(&f);
    assert_eq!(result.rate_change_percent(), Some(Rational::from_integer(20)));
    assert_eq!(result.cost_change_percent(), Some(Rational::from_integer(40)));
    assert_eq!(result.gap_pp(), Some(Rational::from_integer(-20)));
    assert_eq!(result.display().unwrap().gap_pp, "-20.000000");
    assert!(matches!(result.state(), PctState::BelowThreshold));
}

#[test]
fn pct_and_ceiling_decisions_remain_independent_without_revenue_above_cost_evidence() {
    // Only the two required L9 costs are provided. There is no revenue/COS
    // qualification input that can suppress a numerically above-threshold gap.
    let above = fixture(10_000, 9_900);
    let result = view(&above);
    assert_eq!(result.gap_pp(), Some(Rational::from_integer(11)));
    assert!(matches!(result.state(), PctState::AboveThreshold));
    assert_eq!(result.movement().comparison, CeilingComparison::WithinCeiling);
    assert!(result.movement().require_ceiling_rules().is_ok());

    let mut source = movement::fixture();
    movement::set_index_amounts(&mut source, 10_000, 10_000, 1_100_000);
    movement::set_proposed(&mut source, 12_000, movement::due());
    let below = from_movement(source, 10_000, 13_000);
    let result = view(&below);
    assert_eq!(result.gap_pp(), Some(Rational::from_integer(-10)));
    assert!(matches!(result.state(), PctState::BelowThreshold));
    assert_eq!(result.movement().comparison, CeilingComparison::AboveCeiling);
    assert_eq!(result.movement().require_ceiling_rules().unwrap_err().refusal_code(), Some(706));
}

#[test]
fn selected_costs_must_match_carrier_year_cell_extraction_scope_cut_and_policy() {
    for field in 0..10 {
        let mut f = fixture(10_000, 10_000);
        let mut input = filed_cost(movement::YEAR - 2, 10_000);
        match field {
            0 => input.cell.respondent = FilingRespondent::Cid(movement::scope("C001061")),
            1 => input.cell.period = FilingPeriod::Duration(annual_period(movement::YEAR - 3)),
            2 => input.cell.form = FilingForm::Form6Q,
            3 => input.cell.locator = FilingLocator::PageLine {
                page: "701".into(), line: "9".into(), column: Some("current-year".into()) },
            4 => input.cell.locator = FilingLocator::PageLine {
                page: "700".into(), line: "8".into(), column: Some("current-year".into()) },
            5 => input.cell.locator = FilingLocator::PageLine {
                page: "700".into(), line: "9".into(), column: Some("previous-year".into()) },
            6 => input.extraction.parser_version = movement::scope("different-line9-extractor"),
            7 => input.scope.context = movement::scope("different-decision-context"),
            8 => input.cut = QueryCut::new(RuntimeId::parse("anc_other").unwrap(),
                movement::cut().sequence(), movement::cut().at()).unwrap(),
            _ => input.policy = FilingVintagePolicy::AsOriginallyFiled,
        }
        f.request.earlier = Some(select_cost(&input, &f.reader));
        assert_eq!(error(&f).refusal_code(), Some(103), "source coordinate {field}");
    }
}

#[test]
fn the_line9_mapping_rejects_another_cell_or_calendar_year_even_before_arithmetic() {
    for field in 0..6 {
        let mut spec = cost_rules().spec().clone();
        match field {
            0 => spec.rules_version = movement::scope("pct-unregistered-version"),
            1 => spec.mapping_digest = Digest::from_bytes([0; 32]),
            2 => spec.earlier.cell.period = FilingPeriod::Duration(annual_period(movement::YEAR - 3)),
            3 => spec.later.cell.period = FilingPeriod::Duration(annual_period(movement::YEAR)),
            4 => spec.earlier.cell.locator = FilingLocator::PageLine {
                page: "700".into(), line: "8".into(), column: Some("current-year".into()) },
            _ => spec.respondent = FilingRespondent::Cid(movement::scope("C001061")),
        }
        assert!(PctCostRules::from_admitted(spec).is_err(), "mapping coordinate {field}");
    }
}

#[test]
fn a_valid_cost_mapping_cannot_be_rebound_to_another_movement_cut_or_carrier() {
    for field in 0..2 {
        let mut f = fixture(10_000, 10_000);
        let mut spec = f.request.cost_rules.spec().clone();
        if field == 0 {
            spec.cut = QueryCut::new(RuntimeId::parse("anc_other").unwrap(),
                movement::cut().sequence(), movement::cut().at()).unwrap();
        } else {
            let respondent = FilingRespondent::Cid(movement::scope("C001061"));
            spec.respondent = respondent.clone();
            spec.earlier.cell.respondent = respondent.clone();
            spec.later.cell.respondent = respondent;
        }
        f.request.cost_rules = PctCostRules::from_admitted(spec).unwrap();
        assert_eq!(error(&f).refusal_code(), Some(103));
    }
}

#[test]
fn a_mapping_admission_cannot_use_a_future_receipt_or_availability() {
    for field in 0..2 {
        let mut f = fixture(10_000, 10_000);
        let mut spec = f.request.cost_rules.spec().clone();
        if field == 0 {
            spec.admission.sequence = movement::cut().sequence() + 1;
        } else {
            spec.admission.available_to_decider =
                AvailabilityTime::at(movement::cut().at().checked_add_seconds(1).unwrap());
        }
        let rejected = match PctCostRules::from_admitted(spec) {
            Err(error) => error,
            Ok(rules) => { f.request.cost_rules = rules; error(&f) },
        };
        assert_eq!(rejected.refusal_code(), Some(208));
    }
}

#[test]
fn missing_cost_inputs_remain_undecidable_and_are_not_zero_filled() {
    for role in [PctCostRole::Earlier, PctCostRole::Later] {
        let mut f = fixture(10_000, 10_000);
        match role {
            PctCostRole::Earlier => f.request.earlier = None,
            PctCostRole::Later => f.request.later = None,
        }
        let result = view(&f);
        assert!(matches!(result.state(), PctState::Undecidable { reasons }
            if reasons.contains(&PctUndecidable::MissingFiledCost(role))));
        assert!(result.gap_pp().is_none());
        assert!(result.display().is_none());
    }
}

#[test]
fn nil_costs_keep_the_source_reason_and_never_become_zero() {
    for role in [PctCostRole::Earlier, PctCostRole::Later] {
        let mut f = fixture(10_000, 10_000);
        let year = match role { PctCostRole::Earlier => movement::YEAR - 2, PctCostRole::Later => movement::YEAR - 1 };
        let reason = movement::scope("not-reported-in-source");
        let mut input = filed_cost(year, 10_000);
        input.value = FilingValue::nil(reason.clone());
        input.raw_token.clear();
        let selected = select_cost(&input, &f.reader);
        match role {
            PctCostRole::Earlier => f.request.earlier = Some(selected),
            PctCostRole::Later => f.request.later = Some(selected),
        }
        let result = view(&f);
        assert!(matches!(result.state(), PctState::Undecidable { reasons }
            if reasons.contains(&PctUndecidable::NilFiledCost { role, reason })));
        assert!(result.gap_pp().is_none());
    }
}

#[test]
fn withdrawn_costs_remain_a_distinct_undecidable_source_state() {
    let mut f = fixture(10_000, 10_000);
    let reason = movement::scope("source-withdrawn");
    let mut input = filed_cost(movement::YEAR - 1, 10_000);
    input.value = FilingValue::withdrawn(reason.clone());
    input.raw_token = "withdrawn".into();
    f.request.later = Some(select_cost(&input, &f.reader));
    let result = view(&f);
    assert!(matches!(result.state(), PctState::Undecidable { reasons }
        if reasons.contains(&PctUndecidable::WithdrawnFiledCost { role: PctCostRole::Later, reason })));
    assert!(result.gap_pp().is_none());
}

#[test]
fn a_zero_denominator_is_undecidable_but_a_filed_zero_later_cost_is_a_value() {
    let zero_earlier = fixture(0, 10_000);
    let result = view(&zero_earlier);
    assert!(matches!(result.state(), PctState::Undecidable { reasons }
        if reasons.contains(&PctUndecidable::ZeroEarlierCost)));
    assert!(result.gap_pp().is_none());

    let zero_later = fixture(10_000, 0);
    let result = view(&zero_later);
    assert_eq!(result.cost_change_percent(), Some(Rational::from_integer(-100)));
    assert_eq!(result.gap_pp(), Some(Rational::from_integer(110)));
    assert!(matches!(result.state(), PctState::AboveThreshold));
}

#[test]
fn zero_prior_rate_cannot_supply_a_percentage_denominator() {
    let mut source = movement::fixture();
    movement::set_index_amounts(&mut source, 20_000, 0, 1_000_000);
    movement::set_proposed(&mut source, 11_000, movement::due());
    let f = from_movement(source, 10_000, 10_000);
    let result = view(&f);
    assert!(matches!(result.state(), PctState::Undecidable { reasons }
        if reasons.contains(&PctUndecidable::ZeroPriorRate)));
    assert!(result.gap_pp().is_none());
}

#[test]
fn an_initial_movement_does_not_invent_prior_or_proposed_rates_for_pct() {
    let mut source = movement::fixture();
    source.spec.seed = MovementCeilingSeed::InitialRate { rate: source.spec.proposed_rate.take().unwrap() };
    source.spec.notice = None;
    let f = from_movement(source, 10_000, 10_000);
    let result = view(&f);
    assert!(matches!(result.state(), PctState::Undecidable { reasons }
        if reasons.contains(&PctUndecidable::MissingPriorRate)
            && reasons.contains(&PctUndecidable::MissingProposedRate)));
    assert!(result.gap_pp().is_none());
}

#[test]
fn nonincreases_and_nonindexed_movements_remain_explicitly_inapplicable() {
    for proposed in [10_000, 9_000] {
        let mut source = movement::fixture();
        movement::set_index_amounts(&mut source, 20_000, 10_000, 1_000_000);
        movement::set_proposed(&mut source, proposed, movement::due());
        let f = from_movement(source, 10_000, 10_000);
        assert!(matches!(view(&f).state(),
            PctState::NotApplicable { reason: PctNotApplicable::NoFiledIncrease }));
    }
    let mut source = movement::fixture();
    let current = source.spec.basis.handoff.movement().clone();
    source.spec.basis = movement::basis("nonindexed-pct", RateBasisKind::CostBased, &current,
        LegalStatus::Final { judicial_review_pending: false }, RightsManifest::default(), &source.reader);
    source.spec.notice = None;
    let f = from_movement(source, 10_000, 10_000);
    assert!(matches!(view(&f).state(),
        PctState::NotApplicable { reason: PctNotApplicable::NonIndexed }));
}

#[test]
fn cost_currency_and_nonmoney_source_values_are_checked() {
    let mut f = fixture(10_000, 10_000);
    let mut input = filed_cost(movement::YEAR - 1, 10_000);
    input.value = FilingValue::money(Money::new(Ccy::Cad, 10_000));
    f.request.later = Some(select_cost(&input, &f.reader));
    assert_eq!(error(&f).refusal_code(), Some(182));

    input.value = FilingValue::date_support(FilingDateSupport::Single(
        fpline_time::CivilDate::new(2024, 12, 31).unwrap())).unwrap();
    input.raw_token = "2024-12-31".into();
    f.request.later = Some(select_cost(&input, &f.reader));
    assert_eq!(error(&f).refusal_code(), Some(184));
}

#[test]
fn cached_pct_rechecks_actual_legal_source_grants() {
    let licensed = movement::rights_source("pct legal basis source");
    let mut source = movement::fixture();
    movement::set_proposed(&mut source, 3_300, movement::due());
    source.reader = movement::reader(true, &[licensed]);
    let current = source.spec.basis.handoff.movement().clone();
    source.spec.basis = movement::basis("licensed-pct-current-basis", RateBasisKind::Index, &current,
        LegalStatus::Final { judicial_review_pending: false },
        RightsManifest::new([licensed]).unwrap(), &source.reader);
    let f = from_movement(source, 10_000, 10_000);
    let receipt = assess(&f);
    assert!(movement::visible(receipt.project(&f.reader.context()).unwrap()).is_ok());
    let denied = movement::reader(true, &[]);
    assert!(matches!(receipt.project(&denied.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
}

#[test]
fn a_public_filing_amendment_does_not_erase_its_material_predecessor_rights() {
    let licensed = movement::rights_source("pct influential filing predecessor");
    let mut f = fixture(10_000, 10_000);
    f.reader = movement::reader(true, &[licensed]);
    f.request.earlier = Some(select_revised_cost(movement::YEAR - 2, 10_000, licensed, &f.reader));
    let receipt = assess(&f);
    let result = movement::visible(receipt.project(&f.reader.context()).unwrap()).unwrap();
    assert!(!result.earlier().unwrap().revision_witnesses().is_empty());
    assert_eq!(result.earlier().unwrap().fact().value().exact_money().unwrap().0.minor(), 10_000);
    let denied = movement::reader(true, &[]);
    assert!(matches!(receipt.project(&denied.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
}

#[test]
fn each_actual_filing_operand_remains_covered_by_current_rights() {
    for earlier in [true, false] {
        let licensed = movement::rights_source("pct filed line9 source");
        let mut f = fixture(10_000, 10_000);
        f.reader = movement::reader(true, &[licensed]);
        let mut input = filed_cost(if earlier { movement::YEAR - 2 } else { movement::YEAR - 1 }, 10_000);
        input.restrictions.rights = RightsManifest::new([licensed]).unwrap();
        let selected = select_cost(&input, &f.reader);
        if earlier { f.request.earlier = Some(selected); } else { f.request.later = Some(selected); }
        let receipt = assess(&f);
        let denied = movement::reader(true, &[]);
        assert!(matches!(receipt.project(&denied.context()),
            Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    }
}

#[test]
fn pct_mapping_and_retained_notice_admission_rights_are_material() {
    for mapping in [true, false] {
        let licensed = movement::rights_source("pct admitted interpretation");
        let mut source = movement::fixture();
        movement::set_proposed(&mut source, 3_300, movement::due());
        source.reader = movement::reader(true, &[licensed]);
        if !mapping {
            source.spec.notice.as_mut().unwrap().admission.restrictions.rights =
                RightsManifest::new([licensed]).unwrap();
        }
        let mut f = from_movement(source, 10_000, 10_000);
        if mapping {
            let mut spec = f.request.cost_rules.spec().clone();
            spec.admission.restrictions.rights = RightsManifest::new([licensed]).unwrap();
            f.request.cost_rules = PctCostRules::from_admitted(spec).unwrap();
        }
        let receipt = assess(&f);
        let denied = movement::reader(true, &[]);
        assert!(matches!(receipt.project(&denied.context()),
            Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    }
}

#[test]
fn a_hidden_filing_compartment_suppresses_cached_output_and_new_semantic_diagnostics() {
    let private = Label::new([Restriction::Restricted(movement::scope("pct-source"))]).unwrap();
    let mut f = fixture(10_000, 10_000);
    f.reader = reader_with(movement::world(), &[], &private);
    let mut input = filed_cost(movement::YEAR - 2, 10_000);
    input.restrictions.label = private;
    f.request.earlier = Some(select_cost(&input, &f.reader));
    let receipt = assess(&f);
    let denied = movement::reader(true, &[]);
    assert!(matches!(receipt.project(&denied.context()).unwrap(), Projected::NotFound));
    input.extraction.parser_version = movement::scope("mismatched-extraction");
    f.request.earlier = Some(select_cost(&input, &f.reader));
    assert!(matches!(screen_pct(&f.request, &denied.context()).unwrap(), Projected::NotFound));
    assert_eq!(error(&f).refusal_code(), Some(103));
}

#[test]
fn replay_is_stable_and_admitted_mapping_or_source_identity_changes_the_fingerprint() {
    let mut f = fixture(10_000, 9_900);
    let first = view(&f);
    let second = view(&f);
    assert_eq!(first.fingerprint(), second.fingerprint());
    assert_eq!(first.gap_pp(), second.gap_pp());
    assert_eq!(first.display().unwrap().gap_pp, second.display().unwrap().gap_pp);

    let mut spec = f.request.cost_rules.spec().clone();
    spec.mapping_digest = movement::digest("different admitted line9 interpretation");
    f.request.cost_rules = PctCostRules::from_admitted(spec).unwrap();
    let remapped = view(&f);
    assert_eq!(first.gap_pp(), remapped.gap_pp());
    assert_ne!(first.fingerprint(), remapped.fingerprint());

    let mut same_value_new_source = filed_cost(movement::YEAR - 1, 9_900);
    same_value_new_source.raw_token = "99.0".into();
    f.request.later = Some(select_cost(&same_value_new_source, &f.reader));
    let respelled = view(&f);
    assert_eq!(remapped.gap_pp(), respelled.gap_pp());
    assert_ne!(remapped.fingerprint(), respelled.fingerprint());
    assert_eq!(respelled.later().unwrap().fact().raw_token(), "99.0");
}

#[test]
fn signed_filed_costs_are_used_without_absolute_value_or_positivity_repair() {
    for (later, gap) in [(-11_000, 0), (-9_000, 20)] {
        let f = fixture(-10_000, later);
        let result = view(&f);
        assert_eq!(result.gap_pp(), Some(Rational::from_integer(gap)));
        assert!(matches!((gap, result.state()),
            (0, PctState::BelowThreshold) | (20, PctState::AboveThreshold)));
    }
}

#[test]
fn unknown_precision_is_not_a_numeric_pct_cost_and_known_accuracy_is_retained() {
    let mut f = fixture(10_000, 9_900);
    let mut input = filed_cost(movement::YEAR - 2, 10_000);
    let accuracy = FilingAccuracy::from_xbrl(Some(" -2 "), None).unwrap();
    input.value = FilingValue::money(Money::new(Ccy::Usd, 10_000))
        .with_xbrl_accuracy(accuracy.clone()).unwrap();
    f.request.earlier = Some(select_cost(&input, &f.reader));
    let result = view(&f);
    let (amount, retained) = result.earlier().unwrap().fact().value().exact_money().unwrap();
    assert_eq!(amount.minor(), 10_000);
    assert_eq!(retained, Some(&accuracy));
    assert_eq!(retained.unwrap().raw(), " -2 ");
    assert_eq!(result.gap_pp(), Some(Rational::from_integer(11)));

    input.value = FilingValue::money(Money::new(Ccy::Usd, 10_000))
        .with_xbrl_accuracy(FilingAccuracy::from_xbrl(None, Some("0")).unwrap()).unwrap();
    f.request.earlier = Some(select_cost(&input, &f.reader));
    assert_eq!(error(&f).refusal_code(), Some(202));
}

#[test]
fn a_hidden_movement_compartment_protects_cached_pct_and_even_missing_cost_diagnostics() {
    let private = Label::new([Restriction::Restricted(movement::scope("pct-movement"))]).unwrap();
    let mut source = movement::fixture();
    movement::set_proposed(&mut source, 3_300, movement::due());
    source.reader = reader_with(movement::world(), &[], &private);
    source.spec.sender = private;
    let mut f = from_movement(source, 10_000, 10_000);
    let receipt = assess(&f);
    let denied = movement::reader(true, &[]);
    assert!(matches!(receipt.project(&denied.context()).unwrap(), Projected::NotFound));
    f.request.earlier = None;
    assert!(matches!(screen_pct(&f.request, &denied.context()).unwrap(), Projected::NotFound));
    assert!(matches!(view(&f).state(), PctState::Undecidable { reasons }
        if reasons.contains(&PctUndecidable::MissingFiledCost(PctCostRole::Earlier))));
}

#[test]
fn a_real_filing_selection_from_another_world_suppresses_the_whole_mixed_domain_result() {
    let mut f = fixture(10_000, 10_000);
    let mut input = filed_cost(movement::YEAR - 2, 10_000);
    input.scope.world = WorldId::parse("shp.otherpct").unwrap();
    let foreign_reader = reader_with(input.scope.world.clone(), &[], &Label::public());
    f.request.earlier = Some(select_cost(&input, &foreign_reader));
    assert!(matches!(screen_pct(&f.request, &f.reader.context()).unwrap(), Projected::NotFound));
}

#[test]
fn overflowing_combined_labels_suppress_the_result_before_semantic_diagnostics() {
    for mismatched_cost in [false, true] {
        let mut f = fixture(10_000, 10_000);
        f.request.sender = Label::new((0..MAX_LABEL_RESTRICTIONS).map(|index|
            Restriction::Restricted(movement::scope(&format!("pct-compartment-{index}"))))).unwrap();
        if mismatched_cost {
            let mut input = filed_cost(movement::YEAR - 2, 10_000);
            input.extraction.parser_version = movement::scope("mismatched-before-bound");
            f.request.earlier = Some(select_cost(&input, &f.reader));
        }
        assert!(matches!(screen_pct(&f.request, &f.reader.context()).unwrap(), Projected::NotFound));
    }
}
