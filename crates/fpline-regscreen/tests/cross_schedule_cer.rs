#[path = "../../fpline-claim/tests/boundary_common/mod.rs"]
mod boundary_common;
#[path = "../../fpline-claim/tests/common/mod.rs"]
mod common;
#[path = "../../fpline-claim/tests/filing_common/mod.rs"]
mod filing_common;
#[path = "../../fpline-claim/tests/quarter_common/mod.rs"]
mod quarter_common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"]
mod records_common;

use boundary_common as bc;
use common::{digest, interval, scope};
use filing_common as fc;
use fpline_claim::boundary_coverage::*;
use fpline_claim::filing_quarters::*;
use fpline_claim::*;
use fpline_regscreen::cross_schedule_fuel::*;
use fpline_units::Rational;
use quarter_common as qc;
use std::collections::{BTreeMap, BTreeSet};

fn rat(n: i128, d: u128) -> Rational {
    Rational::new(n, d).unwrap()
}
fn screen(boundary: &BoundaryCoverageRequest) -> CrossScheduleSnapshot {
    let year = boundary.last_complete_year;
    let annual = boundary.annual_receipts[&year].selected.as_ref().unwrap();
    CrossScheduleSnapshot {
        id: scope("synthetic-cer-cross-schedule"),
        mapping_source: boundary.mapping_source,
        tolerance_source: boundary.mapping_source,
        admission: boundary.admission.clone(),
        decision: boundary.decision.clone(),
        cut: boundary.cut.clone(),
        policy: boundary.policy.clone(),
        reporting_utc_offset_seconds: boundary.reporting_utc_offset_seconds,
        energy_basis: boundary.energy_basis.clone(),
        cases: vec![CrossScheduleCase {
            key: FuelCaseKey {
                cid: boundary.cid.clone(),
                year,
                system: boundary.system.clone(),
            },
            system: FuelSystemScope::LegacyPageLines,
            family: boundary.family,
            vintage: annual.fact().key().vintage.clone(),
            annual_filing_id: annual.fact().filing_id().clone(),
            annual_source: annual.fact().source_sha256(),
            station_fuel: None,
            annual_quarters: vec![],
            peak_day: None,
        }],
    }
}
fn inputs(boundary: BoundaryCoverageRequest) -> CerComparisonInputs {
    CerComparisonInputs {
        boundary,
        explanations: BTreeMap::new(),
    }
}
fn run(screen: &CrossScheduleSnapshot, input: CerComparisonInputs) -> CrossScheduleView {
    let reader = bc::reader();
    match screen
        .project_with_cer(
            &BTreeMap::from([(screen.cases[0].key.clone(), input)]),
            &Label::public(),
            &reader.context(),
        )
        .unwrap()
    {
        Projected::Visible(Ok(value)) => value,
        other => panic!("expected visible screen: {other:?}"),
    }
}
fn compare(input: CerComparisonInputs) -> CerComparisonView {
    let screen = screen(&input.boundary);
    let view = run(&screen, input);
    match view.cases[&screen.cases[0].key].cer_comparison.clone() {
        CerComparison::Compared(value) => *value,
        other => panic!("expected CER comparison: {other:?}"),
    }
}
fn class(input: CerComparisonInputs) -> CerWindowClass {
    compare(input).windows[&BoundaryWindowKey::Annual(1970)]
        .class
        .clone()
}
fn refused(screen: &CrossScheduleSnapshot, input: CerComparisonInputs) -> CrossScheduleError {
    match run(screen, input).cases[&screen.cases[0].key]
        .cer_comparison
        .clone()
    {
        CerComparison::Refused(error) => error,
        other => panic!("expected source-bound refusal: {other:?}"),
    }
}

#[test]
fn comparison_reuses_the_exact_owner_ratio_and_keeps_the_full_required_panel() {
    let request = bc::qualified_request();
    let owner = bc::value(&request).unwrap();
    let compared = compare(inputs(request));
    assert_eq!(compared.coverage, owner);
    assert_eq!(compared.coverage.windows().len(), 15);
    assert_eq!(compared.windows.len(), 5);
    for (key, window) in &compared.windows {
        assert_eq!(window.boundary, owner.windows()[key]);
        assert_eq!(window.boundary.share(), Some(rat(9, 10)));
        assert_eq!(window.relative_delta, Some(rat(-1, 10)));
        assert_eq!(window.class, CerWindowClass::Coverage);
    }
}

#[test]
fn coverage_heat_threshold_equality_and_true_excess_are_distinct() {
    let cases = [
        (rat(4, 5), CerWindowClass::Coverage),
        (Rational::ONE, CerWindowClass::Coverage),
        (rat(101, 100), CerWindowClass::WithinHeatBound),
        (rat(1_010_001, 1_000_000), CerWindowClass::IssuerDiscrepancy),
    ];
    for (share, expected) in cases {
        let mut boundary = bc::qualified_request();
        bc::set_share(&mut boundary, share);
        assert_eq!(class(inputs(boundary)), expected);
    }
}

#[test]
fn fixed_factor_without_independent_bound_never_becomes_an_issuer_finding() {
    let mut boundary = bc::request();
    bc::set_share(&mut boundary, rat(6, 5));
    assert_eq!(
        class(inputs(boundary.clone())),
        CerWindowClass::ExplainedUnboundedFixedHeat
    );
    boundary.series.heat_basis = BoundaryHeatBasis::Daily {
        source: fc::source(),
    };
    assert_eq!(
        class(inputs(boundary)),
        CerWindowClass::UndecidableHeatBasis
    );
}

#[test]
fn missing_and_duplicate_days_cannot_cancel_by_preserving_row_count() {
    let mut boundary = bc::qualified_request();
    let missing = boundary
        .series
        .days
        .iter()
        .position(|day| day.date.to_string() == "1970-01-01")
        .unwrap();
    let removed = boundary.series.days.remove(missing);
    let duplicate = boundary.series.days[missing].clone();
    boundary.series.days.push(duplicate.clone());
    let view = compare(inputs(boundary));
    assert_eq!(view.windows.len(), 5);
    for key in [
        BoundaryWindowKey::Annual(1970),
        BoundaryWindowKey::Quarter {
            year: 1970,
            quarter: 1,
        },
    ] {
        let window = &view.windows[&key];
        assert_eq!(
            window.class,
            CerWindowClass::Refused(BoundaryError::IncompleteDailySeries)
        );
        assert_eq!(window.boundary.missing_days(), &[removed.date]);
        assert_eq!(window.boundary.duplicate_days(), &[duplicate.date]);
        assert_eq!(window.delta_dth, None);
        assert_eq!(window.relative_delta, None);
    }
    assert_eq!(
        view.windows[&BoundaryWindowKey::Quarter {
            year: 1970,
            quarter: 2
        }]
            .class,
        CerWindowClass::Coverage
    );
}

#[test]
fn absent_quarter_retains_its_refusal_without_shrinking_the_comparison() {
    let mut boundary = bc::qualified_request();
    boundary.quarterly_receipts.remove(&(1970, 3));
    let view = compare(inputs(boundary));
    assert_eq!(view.windows.len(), 5);
    assert_eq!(
        view.windows[&BoundaryWindowKey::Quarter {
            year: 1970,
            quarter: 3
        }]
            .class,
        CerWindowClass::Refused(BoundaryError::MissingQuarterReceipts)
    );
    assert_eq!(view.coverage.state(), BoundaryState::Failed);
}

#[test]
fn incompatible_system_cut_and_annual_filing_identity_cannot_supply_c() {
    let boundary = bc::qualified_request();
    let original = screen(&boundary);
    let mut changed = boundary.clone();
    changed.system = scope("other-system");
    assert_eq!(
        refused(&original, inputs(changed)),
        CrossScheduleError::CerSupportMismatch
    );
    let mut changed = boundary.clone();
    changed.cut = records_common::known(11, 32_000_002);
    assert_eq!(
        refused(&original, inputs(changed)),
        CrossScheduleError::CerSupportMismatch
    );
    let mut changed_screen = original;
    changed_screen.cases[0].annual_filing_id = scope("another-filing-with-the-same-numbers");
    assert_eq!(
        refused(&changed_screen, inputs(boundary)),
        CrossScheduleError::SourceMismatch
    );
}

#[test]
fn receipts_b_and_c_must_share_every_actual_source_slot() {
    let boundary = bc::qualified_request();
    let mut screen = screen(&boundary);
    screen.cases[0].annual_quarters.push(AnnualQuarterLine {
        id: scope("receipts"),
        line: Page520Line::Receipts,
        annual: boundary.annual_receipts[&1970].clone(),
        quarters: std::array::from_fn(|index| {
            boundary.quarterly_receipts[&(1970, index as u8 + 1)].clone()
        }),
    });
    let normal = run(&screen, inputs(boundary.clone()));
    assert!(matches!(
        normal.cases[&screen.cases[0].key].cer_comparison,
        CerComparison::Compared(_)
    ));
    let mut changed = boundary.clone();
    let FilingQuarterInputs::Direct(source) = &mut changed
        .quarterly_receipts
        .get_mut(&(1970, 1))
        .unwrap()
        .inputs
    else {
        unreachable!()
    };
    source.binding.expected_fact = None;
    assert_eq!(
        refused(&screen, inputs(changed.clone())),
        CrossScheduleError::SourceMismatch
    );
    changed.annual_receipts.remove(&1970);
    assert_eq!(
        refused(&screen, inputs(changed)),
        CrossScheduleError::SourceMismatch
    );
}

fn explanation(boundary: &BoundaryCoverageRequest) -> CerExplanation {
    CerExplanation {
        cause: CerExplanationCause::CalendarConvention,
        boundary_fingerprint: bc::value(boundary).unwrap().fingerprint(),
        source: fc::source(),
        locator: "synthetic admitted calendar interpretation, exact panel".into(),
        admission: qc::admission(),
        affected_days: BTreeMap::new(),
    }
}

#[test]
fn cited_explanation_applies_only_to_its_exact_window_and_boundary_identity() {
    let mut boundary = bc::qualified_request();
    bc::set_share(&mut boundary, rat(6, 5));
    let explanation = explanation(&boundary);
    let mut input = inputs(boundary);
    input
        .explanations
        .insert(BoundaryWindowKey::Annual(1970), explanation);
    let view = compare(input.clone());
    assert_eq!(
        view.windows[&BoundaryWindowKey::Annual(1970)].class,
        CerWindowClass::Explained(CerExplanationCause::CalendarConvention)
    );
    assert_eq!(
        view.windows[&BoundaryWindowKey::Quarter {
            year: 1970,
            quarter: 1
        }]
            .class,
        CerWindowClass::IssuerDiscrepancy
    );
    input.boundary.series.days[0]
        .locator
        .push_str(" changed source coordinate");
    let screen = screen(&input.boundary);
    assert_eq!(
        refused(&screen, input),
        CrossScheduleError::CerSupportMismatch
    );
}

#[test]
fn blanket_or_unrelated_monchy_exception_is_not_an_explanation() {
    let mut boundary = bc::qualified_request();
    bc::set_share(&mut boundary, rat(6, 5));
    let mut explanation = explanation(&boundary);
    explanation.cause = CerExplanationCause::Monchy2020Exception;
    let mut input = inputs(boundary);
    input
        .explanations
        .insert(BoundaryWindowKey::Annual(1970), explanation);
    let screen = screen(&input.boundary);
    assert_eq!(
        refused(&screen, input.clone()),
        CrossScheduleError::CerSupportMismatch
    );
    let day = &input.boundary.series.days[0];
    input
        .explanations
        .get_mut(&BoundaryWindowKey::Annual(1970))
        .unwrap()
        .affected_days
        .insert(
            day.date,
            CerDayCitation {
                source: day.source,
                locator: day.locator.clone(),
            },
        );
    assert_eq!(
        refused(&screen, input),
        CrossScheduleError::CerSupportMismatch
    );
}

fn typed_only_reader() -> records_common::Disclosure {
    let mut reader = bc::reader();
    let fields: BTreeSet<_> = [scope("cer.gas.series"), scope("cer.comparison.explanation")].into();
    reader.policy = DisclosurePolicy::new(
        2,
        vec![(fc::world(), Label::public())],
        vec![EntitlementGrant {
            id: scope("typed-only-internal"),
            principal: scope("reviewer"),
            world: fc::world(),
            compartments: Label::new([Restriction::Internal]).unwrap(),
            purposes: [scope("fixture")].into(),
            access: EntitlementAccess::Content,
            validity: interval(-100_000, 40_000_000),
        }],
        [qc::rights(), bc::heat_rights()]
            .into_iter()
            .enumerate()
            .map(|(index, source)| RightsGrant {
                id: scope(&format!("typed-only-{index}")),
                source,
                world: fc::world(),
                recipients: [reader.viewer.recipient().clone()].into(),
                purposes: [scope("fixture")].into(),
                venues: [reader.usage.venue.clone()].into(),
                forms: [DisclosureForm::TypedValue].into(),
                fields: fields.clone(),
                byte_objects: BTreeSet::new(),
                reconstruction_inputs: BTreeSet::new(),
                required_conditions: BTreeSet::new(),
                validity: interval(-100_000, 40_000_000),
            })
            .collect(),
    )
    .unwrap();
    reader
}

#[test]
fn current_text_or_field_rights_denial_suppresses_the_entire_screen_before_diagnostics() {
    let boundary = bc::qualified_request();
    let screen = screen(&boundary);
    let mut input = inputs(boundary);
    // Deliberately invalid domain metadata must not escape denied disclosure.
    input.boundary.system = scope("wrong-system");
    let inputs = BTreeMap::from([(screen.cases[0].key.clone(), input)]);
    assert!(matches!(
        screen.project_with_cer(&inputs, &Label::public(), &typed_only_reader().context()),
        Ok(Projected::NotFound)
    ));
    let mut reader = bc::reader();
    reader
        .usage
        .sources
        .get_mut(&qc::rights())
        .unwrap()
        .fields
        .remove(&scope("cer.gas.series"));
    assert!(matches!(
        screen.project_with_cer(&inputs, &Label::public(), &reader.context()),
        Ok(Projected::NotFound)
    ));
}

#[test]
fn hidden_explanation_and_unmatched_case_cannot_leak_a_partial_screen() {
    let boundary = bc::qualified_request();
    let screen = screen(&boundary);
    let mut input = inputs(boundary);
    let mut interpretation = explanation(&input.boundary);
    let hidden_source =
        SourceSha256::parse_hex("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc")
            .unwrap();
    interpretation.source = hidden_source;
    interpretation.admission.restrictions.rights = RightsManifest::new([SourceRights {
        source: fpline_units::Digest::from_bytes(*hidden_source.as_bytes()),
        terms: digest("hidden-terms"),
    }])
    .unwrap();
    input
        .explanations
        .insert(BoundaryWindowKey::Annual(1970), interpretation);
    let reader = bc::reader();
    let inputs = BTreeMap::from([(screen.cases[0].key.clone(), input)]);
    assert!(matches!(
        screen.project_with_cer(&inputs, &Label::public(), &reader.context()),
        Ok(Projected::NotFound)
    ));
}

#[test]
fn physical_claims_remain_non_identifiable_with_complete_boundary_coverage() {
    let boundary = bc::qualified_request();
    let screen = screen(&boundary);
    let inputs = BTreeMap::from([(screen.cases[0].key.clone(), inputs(boundary))]);
    let reader = bc::reader();
    for purpose in [
        CrossSchedulePurpose::MeterBias,
        CrossSchedulePurpose::LaufBehavior,
        CrossSchedulePurpose::PhysicalCapacity,
    ] {
        assert!(matches!(
            screen.project_for_with_cer(purpose, &inputs, &Label::public(), &reader.context()),
            Ok(Projected::Visible(Err(CrossScheduleError::NonIdentifiable)))
        ));
    }
}

#[test]
fn input_order_does_not_change_source_bound_ratios_or_identity() {
    let boundary = bc::qualified_request();
    let expected = compare(inputs(boundary.clone()));
    let mut reversed = boundary;
    reversed.series.days.reverse();
    assert_eq!(compare(inputs(reversed)), expected);
}
