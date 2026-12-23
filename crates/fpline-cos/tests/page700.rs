mod common;
use common::*;
use fpline_claim::*;
use fpline_cos::*;
use fpline_money::{Ccy, Money, MoneyError};
use fpline_time::{AvailabilityTime, CivilDate, SupportedTime};
use std::collections::BTreeMap;

#[test]
fn page700_selectors_bind_scope_year_rules_and_cut_independently_of_order() {
    use fpline_cos::selector::{Page700InputSet, validate_input_sets};
    let f = fixture();
    let mut spec = f.rules.spec().clone();
    spec.scope.context = scope("CELL-FIL");
    let anchor = spec.cut.anchor().as_str().to_owned();
    let owner = spec.scope.clone();
    let mut input = Page700InputSet {
        rules: Page700Rules::from_admitted(spec).unwrap(),
        fact_ids: f.versions.iter().map(|v| v.fact.id().clone()).collect(),
        sender_taint: Label::new([Restriction::Internal]).unwrap(),
    };
    let check = |inputs: &[Page700InputSet]| validate_input_sets(inputs, |s| s == &owner);
    assert!(input.matches_cut(&owner, "C000001", 2025, "p700-v1", &anchor));
    assert!(!input.matches_cut(&owner, "C000001", 2025, "p700-v2", &anchor));
    assert!(!input.matches_cut(&owner, "C000001", 2025, "p700-v1", "different"));
    assert!(!input.covers(&decision_scope(), "C000001", 2025));
    assert!(!input.covers(&owner, "C000002", 2025));
    assert!(!input.covers(&owner, "C000001", 2024));
    assert!(validate_input_sets(std::slice::from_ref(&input), |_| false).is_err());
    check(std::slice::from_ref(&input)).unwrap();
    let original = input.clone();
    input.fact_ids.reverse();
    check(std::slice::from_ref(&input)).unwrap();
    assert_eq!(check(&[input.clone(), original]), Err("duplicate Page 700 mapping for one scope, respondent, year, rules and anchor"));
    input.fact_ids[0] = input.fact_ids[1].clone();
    assert_eq!(check(&[input]), Err("Page 700 source selectors must contain at most seven distinct fact identities"));
}

#[test]
fn signed_p700_residual_retains_every_original_component() {
    let f = fixture();
    let calculation = calculate_fixture(&f).unwrap();
    let result = view(&f, &calculation);
    // Independent arithmetic: 10 + 20 + 3 - 2 + 30 + 4 - 66 = -1 USD.
    assert_eq!(result.computed_total().minor(), 6_500);
    assert_eq!(result.filed_total().minor(), 6_600);
    assert_eq!(result.residual().minor(), -100);
    assert_eq!(result.residual().ccy(), Ccy::Usd);
    assert_eq!(result.components().len(), 7);
    for (line, expected) in Page700Line::ALL.into_iter().zip(MINOR) {
        let component = &result.components()[&line];
        assert_eq!(component.amount().minor(), expected);
        let original = f.selections.iter().find(|selected|
            selected.fact().id() == component.selection().fact().id()).unwrap();
        assert_eq!(original, component.selection());
        assert_eq!(component.blank_rule(), None);
    }
    assert_eq!(result.components()[&Page700Line::DeferredEarningsAmortisation].amount().minor(), -200);
    assert_eq!(result.status().as_str(), "screen-only");
    assert_eq!(result.status().production_gate(), QualificationState::NotEvaluated);
    assert_eq!(result.status().row_oracle(), QualificationState::NotEvaluated);
    assert_eq!(result.require_assured(), Err(CosError::ScreenOnly));
    assert!(!format!("{calculation:?}").contains("6600"));
    assert!(!format!("{calculation:?}").contains("ff_"));
}

#[test]
fn every_pair_permutation_preserves_the_same_canonical_receipt() {
    let f = fixture();
    let original = view(&f, &calculate_fixture(&f).unwrap());
    for a in 0..7 {
        for b in 0..7 {
            let mut inputs = f.selections.clone();
            inputs.swap(a, b);
            let calculation = visible(cos(&f.rules, &inputs, &Label::public(), &f.reader.context()).unwrap()).unwrap();
            assert_eq!(view(&f, &calculation), original);
        }
    }
    let mut rules = f.rules.spec().clone();
    rules.bindings.reverse();
    assert_eq!(Page700Rules::from_admitted(rules).unwrap(), f.rules);
}

#[test]
fn partial_amendment_keeps_unchanged_cell_vintages_and_the_revision_lineage() {
    let f = partial_amendment_fixture();
    let result = view(&f, &calculate_fixture(&f).unwrap());
    // Original component sum 65 USD, amended return adds 1 USD, filed total 66.
    assert_eq!(result.computed_total().minor(), 6600);
    assert_eq!(result.residual().minor(), 0);
    for line in Page700Line::ALL {
        let selected = result.components()[&line].selection();
        assert_eq!(selected.policy(), &FilingVintagePolicy::LatestAsKnownAt(time(CUT)));
        assert_eq!(selected.cut(), &cut());
        if line == Page700Line::Return {
            assert_eq!(selected.fact().key().vintage, FilingVintage::Resubmitted(1));
            assert!(!selected.revision_witnesses().is_empty());
            assert_ne!(selected.fact().source_sha256(), source());
        } else {
            assert_eq!(selected.fact().key().vintage, FilingVintage::OriginallyFiled);
            assert_eq!(selected.fact().source_sha256(), source());
        }
    }
}

#[test]
fn missing_return_is_incomplete_and_duplicate_join_is_not_a_substitute() {
    let mut f = fixture();
    f.selections.remove(4);
    let error = calculate_fixture(&f).unwrap_err();
    assert_eq!(error.refusal_code(), Some(270));
    assert_eq!(error, CosError::Incomplete { missing: vec![MissingComponent {
        line: Page700Line::Return, reason: MissingReason::Absent,
    }] });
    // Repeating a different filed amount cannot fill line 7c.
    f.selections.push(f.selections[0].clone());
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(207));
}

#[test]
fn every_missing_slot_and_entirely_missing_row_remain_explicit() {
    for index in 0..7 {
        let mut f = fixture();
        f.selections.remove(index);
        let CosError::Incomplete { missing } = calculate_fixture(&f).unwrap_err() else {
            panic!("expected incomplete record");
        };
        assert_eq!(missing, vec![MissingComponent { line: Page700Line::ALL[index], reason: MissingReason::Absent }]);
    }
    let mut f = fixture();
    f.selections.clear();
    let CosError::Incomplete { missing } = calculate_fixture(&f).unwrap_err() else {
        panic!("expected complete missing-field census");
    };
    assert_eq!(missing.len(), 7);
    assert_eq!(missing.iter().map(|missing| missing.line).collect::<Vec<_>>(), Page700Line::ALL.to_vec());
}

fn blank_fixture(token: &str) -> Fixture {
    fixture_with("C000001", 2025, MINOR, |line, fact, _| {
        if line == Page700Line::IncomeTax {
            fact.value = FilingValue::nil(scope("explicit-blank"));
            fact.raw_token = token.into();
        }
    })
}
fn with_blank_rule(f: &mut Fixture) {
    let mut spec = f.rules.spec().clone();
    spec.blank_zero_rules.push(BlankZeroRule {
        line: Page700Line::IncomeTax, rule: scope("synthetic-instruction-blank-zero"),
        nil_reason: scope("explicit-blank"), admission: admission(2, 1),
    });
    f.rules = Page700Rules::from_admitted(spec).unwrap();
}

#[test]
fn blank_zero_requires_a_source_fact_and_exact_admitted_rule() {
    let mut f = blank_fixture("");
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(270));
    with_blank_rule(&mut f);
    let result = view(&f, &calculate_fixture(&f).unwrap());
    assert_eq!(result.computed_total().minor(), 6_100);
    assert_eq!(result.residual().minor(), -500);
    let component = &result.components()[&Page700Line::IncomeTax];
    assert_eq!(component.amount().minor(), 0);
    assert_eq!(component.blank_rule().unwrap().rule.as_str(), "synthetic-instruction-blank-zero");
    assert!(matches!(component.selection().fact().value(), FilingValueView::Nil { .. }));
    f.selections.remove(5);
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(270));

    let mut explicit_nil = blank_fixture("nil");
    with_blank_rule(&mut explicit_nil);
    assert_eq!(calculate_fixture(&explicit_nil).unwrap_err().refusal_code(), Some(270));
    let mut wrong_reason = blank_fixture("");
    let mut spec = wrong_reason.rules.spec().clone();
    spec.blank_zero_rules.push(BlankZeroRule {
        line: Page700Line::IncomeTax, rule: scope("other-instruction"),
        nil_reason: scope("another-blank"), admission: admission(2, 1),
    });
    wrong_reason.rules = Page700Rules::from_admitted(spec).unwrap();
    assert_eq!(calculate_fixture(&wrong_reason).unwrap_err().refusal_code(), Some(270));
}

#[test]
fn duplicate_same_or_different_input_is_always_ambiguous() {
    let mut f = fixture();
    f.selections[6] = f.selections[0].clone();
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(207));
    let mut f = fixture();
    f.selections.push(f.selections[0].clone());
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(207));
}

#[test]
fn wrong_currency_value_shape_form_and_period_do_not_enter_the_formula() {
    let f = fixture_with("C000001", 2025, MINOR, |line, fact, _| {
        if line == Page700Line::Return { fact.value = FilingValue::money(Money::new(Ccy::Cad, 3000)); }
    });
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(182));

    let f = fixture_with("C000001", 2025, MINOR, |line, fact, _| {
        if line == Page700Line::Return {
            fact.value = FilingValue::date_support(FilingDateSupport::Single(CivilDate::new(2025, 1, 1).unwrap())).unwrap();
        }
    });
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(184));

    let f = fixture_with("C000001", 2025, MINOR, |line, fact, _| {
        if line == Page700Line::Return { fact.key.cell.form = FilingForm::Form2; }
    });
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(103));

    let mut f = fixture();
    f.rules = fixture_for("C000001", 2024, MINOR).rules;
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(103));
    let mut f = fixture();
    f.rules = fixture_for("C000002", 2025, MINOR).rules;
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(103));
}

#[test]
fn decision_scope_cut_policy_and_parser_cannot_be_rebound() {
    for field in 0..5 {
        let mut f = fixture();
        let mut spec = f.rules.spec().clone();
        match field {
            0 => spec.scope.principal = scope("another-decider"),
            1 => spec.scope.observation_policy = digest("another observation policy"),
            2 => spec.cut = QueryCut::new(fpline_units::RuntimeId::parse("anc_other").unwrap(), 10, time(CUT)).unwrap(),
            3 => spec.vintage_policy = FilingVintagePolicy::AsOriginallyFiled,
            _ => spec.bindings[4].extraction.parser_version = scope("another-parser"),
        }
        f.rules = Page700Rules::from_admitted(spec).unwrap();
        let expected = if field == 4 { 242 } else { 103 };
        assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(expected));
    }
}

#[test]
fn mapping_and_blank_interpretations_must_be_available_at_the_original_cut() {
    for field in 0..4 {
        let mut f = fixture();
        let mut spec = f.rules.spec().clone();
        match field {
            0 => spec.admission.sequence = 11,
            1 => spec.admission.available_to_decider = AvailabilityTime::at(time(CUT + 1)),
            2 => spec.admission.available_to_decider = AvailabilityTime::Unknown,
            _ => spec.admission.available_to_decider =
                AvailabilityTime::Supported(SupportedTime::new(time(CUT - 1), time(CUT + 1)).unwrap()),
        }
        f.rules = Page700Rules::from_admitted(spec).unwrap();
        assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(208));
    }
    let mut f = blank_fixture("");
    with_blank_rule(&mut f);
    let mut spec = f.rules.spec().clone();
    spec.blank_zero_rules[0].admission.sequence = 11;
    f.rules = Page700Rules::from_admitted(spec).unwrap();
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(208));
}

#[test]
fn xbrl_equivalents_need_the_exact_pinned_mapping_and_one_dimensional_scope() {
    let mut f = fixture_with("C000001", 2025, MINOR, |line, fact, _| {
        fact.key.cell.locator = FilingLocator::Xbrl {
            element: FilingQName { namespace: "https://example.invalid/p700".into(),
                local_name: format!("Line{}", line.printed_line()) },
            context: "annual".into(), dimensions: BTreeMap::new(),
        };
    });
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(242));
    let mut spec = f.rules.spec().clone();
    for (binding, selected) in spec.bindings.iter_mut().zip(&f.selections) {
        binding.cell = selected.fact().key().cell.clone();
    }
    f.rules = Page700Rules::from_admitted(spec.clone()).unwrap();
    assert_eq!(view(&f, &calculate_fixture(&f).unwrap()).residual().minor(), -100);
    if let FilingLocator::Xbrl { element, .. } = &mut spec.bindings[4].cell.locator {
        element.local_name = "SimilarButUnadmittedReturn".into();
    }
    f.rules = Page700Rules::from_admitted(spec).unwrap();
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(242));
}

#[test]
fn xbrl_return_and_income_tax_bind_at_the_year_end_instant_as_ferc_files_them() {
    // FERC's Form 6 taxonomies declare ReturnOnRateBase (7c) and IncomeTaxAllowance (8)
    // with periodType instant, and filers report both at the end of the calendar year:
    // the same moment the annual duration ends. Every other line stays a duration.
    let period = annual_period(2025, 0).unwrap();
    let year_end = FilingPeriod::Instant(period.end());
    let mut f = fixture_with("C000001", 2025, MINOR, |line, fact, _| {
        fact.key.cell.locator = FilingLocator::Xbrl {
            element: FilingQName { namespace: "https://example.invalid/p700".into(),
                local_name: format!("Line{}", line.printed_line()) },
            context: if line.xbrl_year_end_instant() { "year-end" } else { "annual" }.into(),
            dimensions: BTreeMap::new(),
        };
        if line.xbrl_year_end_instant() { fact.key.cell.period = year_end.clone(); }
    });
    let mut spec = f.rules.spec().clone();
    for (binding, selected) in spec.bindings.iter_mut().zip(&f.selections) {
        binding.cell = selected.fact().key().cell.clone();
    }
    assert_eq!([&spec.bindings[4].cell.period, &spec.bindings[5].cell.period], [&year_end, &year_end]);
    f.rules = Page700Rules::from_admitted(spec.clone()).unwrap();
    assert_eq!(view(&f, &calculate_fixture(&f).unwrap()).residual().minor(), -100);

    // Any other instant, even the start of the same year, is outside the calendar year.
    let mut other = spec.clone();
    other.bindings[4].cell.period = FilingPeriod::Instant(period.start());
    assert!(Page700Rules::from_admitted(other).is_err());
    // A duration line cannot be bound at the instant.
    let mut other = spec.clone();
    other.bindings[0].cell.period = year_end.clone();
    assert!(Page700Rules::from_admitted(other).is_err());
    // Page-line (DBF) bindings stay annual durations on every line.
    let mut page = fixture().rules.spec().clone();
    page.bindings[4].cell.period = year_end.clone();
    assert!(Page700Rules::from_admitted(page).is_err());
    // An instant fact does not satisfy a duration binding for the same line.
    let mut duration_bound = spec;
    duration_bound.bindings[4].cell.period = FilingPeriod::Duration(period);
    f.rules = Page700Rules::from_admitted(duration_bound).unwrap();
    assert_eq!(calculate_fixture(&f).unwrap_err().refusal_code(), Some(242));
}

#[test]
fn invalid_mappings_cannot_hide_missing_roles_or_mix_representations() {
    let f = fixture();
    let mut spec = f.rules.spec().clone();
    spec.bindings[6] = spec.bindings[0].clone();
    assert!(Page700Rules::from_admitted(spec).is_err());
    let mut spec = f.rules.spec().clone();
    spec.bindings[4].cell.locator = FilingLocator::PageLine { page: "700".into(),
        line: "7b".into(), column: Some("current-year".into()) };
    assert!(Page700Rules::from_admitted(spec).is_err());
    let mut spec = f.rules.spec().clone();
    spec.bindings[4].cell.locator = FilingLocator::Xbrl {
        element: FilingQName { namespace: "https://example.invalid/p700".into(), local_name: "Return".into() },
        context: "annual".into(), dimensions: BTreeMap::new(),
    };
    assert!(Page700Rules::from_admitted(spec).is_err());
}

#[test]
fn source_precision_is_retained_while_arithmetic_stays_exact() {
    let f = fixture_with("C000001", 2025, MINOR, |line, fact, _| {
        if line == Page700Line::Return {
            fact.value = FilingValue::money(Money::new(Ccy::Usd, 3000))
                .with_xbrl_accuracy(FilingAccuracy::from_xbrl(Some("-3"), None).unwrap()).unwrap();
        }
    });
    let result = view(&f, &calculate_fixture(&f).unwrap());
    assert_eq!(result.residual().minor(), -100);
    let (_, accuracy) = result.components()[&Page700Line::Return].selection().fact().value().exact_money().unwrap();
    assert_eq!(accuracy.unwrap().raw(), "-3");
}

#[test]
fn checked_cancellation_accepts_representable_extremes_and_refuses_true_overflow() {
    let f = fixture_for("C000001", 2025, [i128::MAX, i128::MAX, -i128::MAX, 0, 0, 0, i128::MAX]);
    let result = view(&f, &calculate_fixture(&f).unwrap());
    assert_eq!(result.computed_total().minor(), i128::MAX);
    assert_eq!(result.residual().minor(), 0);
    let f = fixture_for("C000001", 2025, [i128::MIN, i128::MAX, 1, 0, 0, 0, 0]);
    assert_eq!(view(&f, &calculate_fixture(&f).unwrap()).computed_total().minor(), 0);
    let f = fixture_for("C000001", 2025, [i128::MAX, 1, 0, 0, 0, 0, 0]);
    assert_eq!(calculate_fixture(&f).unwrap_err(), CosError::Money(MoneyError::Overflow));
    let f = fixture_for("C000001", 2025, [0, 0, 0, 0, 0, 0, i128::MIN]);
    assert_eq!(calculate_fixture(&f).unwrap_err(), CosError::Money(MoneyError::Overflow));
}

#[test]
fn calendar_year_is_exact_and_the_reporting_offset_is_explicit() {
    assert_eq!(annual_period(2024, 0).unwrap().seconds(), 366 * 86_400);
    assert_eq!(annual_period(2025, 0).unwrap().seconds(), 365 * 86_400);
    assert_eq!(annual_period(2025, -18_000).unwrap().start().unix_seconds(),
        annual_period(2025, 0).unwrap().start().unix_seconds() + 18_000);
    for (year, offset) in [(0, 0), (9999, 0), (2025, 50_401), (2025, 1)] {
        assert!(annual_period(year, offset).is_err());
    }
}

#[test]
fn current_internal_entitlement_is_required_before_values_or_completeness_are_examined() {
    let mut f = fixture();
    let calculation = calculate_fixture(&f).unwrap();
    f.reader.policy = DisclosurePolicy::new(2, vec![(world(), Label::public())], vec![], vec![]).unwrap();
    assert!(matches!(cos(&f.rules, &f.selections, &Label::public(), &f.reader.context()).unwrap(), Projected::NotFound));
    assert!(matches!(cos(&f.rules, &[], &Label::public(), &f.reader.context()).unwrap(), Projected::NotFound));
    assert!(matches!(calculation.project(&f.reader.context()).unwrap(), Projected::NotFound));
}

#[test]
fn mapping_restrictions_and_sender_taint_cannot_be_removed() {
    let mut f = fixture();
    let mut spec = f.rules.spec().clone();
    spec.admission.restrictions.label = Label::new([Restriction::Restricted(scope("mapping-compartment"))]).unwrap();
    f.rules = Page700Rules::from_admitted(spec).unwrap();
    assert!(matches!(cos(&f.rules, &f.selections, &Label::public(), &f.reader.context()).unwrap(), Projected::NotFound));

    let f = fixture();
    let sender = Label::new([Restriction::Restricted(scope("sender-compartment"))]).unwrap();
    assert!(matches!(cos(&f.rules, &f.selections, &sender, &f.reader.context()).unwrap(), Projected::NotFound));
}

#[test]
fn external_or_public_output_is_never_an_internal_receipt() {
    let mut f = fixture();
    let calculation = calculate_fixture(&f).unwrap();
    f.reader.usage.venue = DisclosureVenue::External(scope("outside"));
    let error = visible(calculation.project(&f.reader.context()).unwrap()).unwrap_err();
    assert_eq!(error, CosError::InternalOnly);
    f.reader.usage.venue = DisclosureVenue::Public(scope("publication"));
    assert!(matches!(calculation.project(&f.reader.context()).unwrap(), Projected::NotFound));
}

#[test]
fn mapping_identity_commits_to_authority_restrictions_and_every_coordinate() {
    let f = fixture();
    let original = f.rules.fingerprint();
    for field in 0..7 {
        let mut spec = f.rules.spec().clone();
        match field {
            0 => spec.mapping_digest = digest("changed mapping"),
            1 => spec.construction = scope("another-construction"),
            2 => spec.admission.witness = digest("changed admission witness"),
            3 => spec.admission.ordinal = 5,
            4 => spec.admission.available_to_decider = AvailabilityTime::at(time(PUBLICATION)),
            5 => spec.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap(),
            _ => spec.scope.observation_policy = digest("changed observation policy"),
        }
        assert_ne!(Page700Rules::from_admitted(spec).unwrap().fingerprint(), original);
    }
}
