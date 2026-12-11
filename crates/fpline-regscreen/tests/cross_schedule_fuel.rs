#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-claim/tests/filing_common/mod.rs"] mod filing_common;
#[path = "../../fpline-claim/tests/quarter_common/mod.rs"] mod quarter_common;
#[path = "cross_schedule_fuel/explanations.rs"] mod explanations;

use common::{energy, scope};
use filing_common as fc;
use quarter_common as qc;
use fpline_claim::*;
use fpline_claim::filing_quarters::*;
use fpline_regscreen::cross_schedule_fuel::*;
use std::collections::BTreeMap;

fn annual_cell(page: &str, line: &str, value: i128) -> FilingQuarterSource {
    annual_value(page, line, FilingValue::quantity(&energy(value)).unwrap())
}
fn annual_value(page: &str, line: &str, value: FilingValue) -> FilingQuarterSource {
    let mut cell = fc::cell(page, line);
    cell.period = FilingPeriod::Duration(filing_ytd_period(1970, 4, 0).unwrap());
    qc::selected(cell, value, FilingVintage::OriginallyFiled, FilingReadMode::Operational)
}
fn citation() -> FuelCitation {
    FuelCitation { source: fc::source(), locator: "synthetic Page 508 caption, pinned source bytes".into() }
}
fn base() -> CrossScheduleSnapshot {
    CrossScheduleSnapshot {
        id: scope("gas-schedule-review"), mapping_source: fc::source(), tolerance_source: fc::source(),
        admission: qc::admission(), decision: qc::decision(), cut: qc::cut(), policy: qc::policy(),
        reporting_utc_offset_seconds: 0, energy_basis: energy(1).basis_row().clone(),
        cases: vec![CrossScheduleCase {
            key: FuelCaseKey { cid: scope("C000001"), year: 1970, system: scope("north") },
            system: FuelSystemScope::LegacyPageLines, family: FilingQuarterFamily::GasForm2,
            vintage: FilingVintage::OriginallyFiled, annual_filing_id: scope("filing-32000000"),
            annual_source: fc::source(), station_fuel: None, annual_quarters: Vec::new(), peak_day: None,
        }],
    }
}
fn stations(values: &[i128], p520: i128) -> CrossScheduleSnapshot {
    let mut input = base();
    input.cases[0].station_fuel = Some(StationFuelInputs {
        page520_fuel: annual_cell("520", "fuel", p520),
        stations: values.iter().enumerate().map(|(index, value)| StationFuelRow {
            id: scope(&format!("station-{index}")), role: StationRowRole::Fuel,
            source: annual_cell("508", &format!("station-{index}"), *value),
        }).collect(),
    });
    input
}
fn quarters(annual: i128, values: [i128; 4]) -> CrossScheduleSnapshot {
    let mut input = base();
    input.cases[0].annual_quarters.push(AnnualQuarterLine {
        id: scope("fuel"), line: Page520Line::Fuel, annual: qc::annual(annual),
        quarters: std::array::from_fn(|index| qc::direct(index as u8 + 1, values[index])),
    });
    input
}
fn run(input: &CrossScheduleSnapshot) -> Result<CrossScheduleView, CrossScheduleError> {
    let reader = qc::reader();
    match input.project(&Label::public(), &reader.context()).unwrap() {
        Projected::Visible(result) => result, other => panic!("expected a visible screen: {other:?}"),
    }
}
fn a(input: &CrossScheduleSnapshot) -> Result<StationFuelView, CrossScheduleError> {
    run(input)?.cases[&input.cases[0].key].station_fuel.clone().unwrap()
}
fn b(input: &CrossScheduleSnapshot) -> Result<AnnualQuarterView, CrossScheduleError> {
    run(input)?.cases[&input.cases[0].key].annual_quarters[&scope("fuel")].clone()
}
fn peak(input: &CrossScheduleSnapshot) -> PeakDayView {
    run(input).unwrap().cases[&input.cases[0].key].peak_day.clone().unwrap().unwrap()
}

#[test]
fn complete_stations_compare_actual_values_and_do_not_delete_a_large_true_station() {
    let input = stations(&[100, 200, 300], 600);
    let view = a(&input).unwrap();
    assert_eq!(view.raw_station_sum, Some(qc::rat(600)));
    assert_eq!(view.raw_delta, Some(qc::rat(0)));
    assert_eq!(view.subtotal_candidates, vec![scope("station-2")]);
    assert_eq!(view.excluded_subtotal, None);
    assert_eq!(view.adjusted_station_sum, Some(qc::rat(600)));
    assert_eq!(view.class, FuelScreenClass::Consistent);
}

#[test]
fn cited_subtotal_reports_the_raw_double_count_then_recomputes_the_correct_sum() {
    let mut input = stations(&[100, 200, 300, 600], 600);
    input.cases[0].station_fuel.as_mut().unwrap().stations[3].role = StationRowRole::DeclaredSubtotal(citation());
    let view = a(&input).unwrap();
    assert_eq!(view.raw_station_sum, Some(qc::rat(1200)));
    assert_eq!(view.raw_relative_delta, Some(qc::rat(1)));
    assert_eq!(view.adjusted_station_sum, Some(qc::rat(600)));
    assert_eq!(view.adjusted_delta, Some(qc::rat(0)));
    assert_eq!(view.class, FuelScreenClass::ExplainedSubtotal);
    assert_eq!(view.excluded_subtotal, Some(scope("station-3")));
}

#[test]
fn arithmetic_candidate_without_source_interpretation_is_not_a_license_to_drop_a_row() {
    let input = stations(&[100, 200, 300, 600], 600);
    let view = a(&input).unwrap();
    assert_eq!(view.raw_relative_delta, Some(qc::rat(1)));
    assert_eq!(view.excluded_subtotal, None);
    assert_eq!(view.class, FuelScreenClass::Unsupported(FuelUnsupported::AmbiguousSubtotal));
}

#[test]
fn multiple_candidates_and_false_declared_subtotals_remain_unsupported() {
    let view = a(&stations(&[100, 100], 100)).unwrap();
    assert_eq!(view.subtotal_candidates.len(), 2);
    assert_eq!(view.class, FuelScreenClass::Unsupported(FuelUnsupported::AmbiguousSubtotal));
    let mut input = stations(&[100, 200, 250], 300);
    input.cases[0].station_fuel.as_mut().unwrap().stations[2].role = StationRowRole::DeclaredSubtotal(citation());
    let view = a(&input).unwrap();
    assert_eq!(view.adjusted_station_sum, None);
    assert_eq!(view.class, FuelScreenClass::Unsupported(FuelUnsupported::SubtotalNotEstablished));
}

#[test]
fn all_zero_station_and_declared_total_rows_produce_no_false_discrepancy() {
    let mut input = stations(&[0, 0, 0], 0);
    input.cases[0].station_fuel.as_mut().unwrap().stations[2].role = StationRowRole::DeclaredSubtotal(citation());
    let view = a(&input).unwrap();
    assert_eq!(view.class, FuelScreenClass::Consistent);
    assert_eq!(view.adjusted_delta, Some(qc::rat(0)));
    assert_eq!(view.raw_relative_delta, None);
    assert!(view.subtotal_candidates.is_empty());
}

#[test]
fn nonfuel_rows_stay_in_the_roster_and_do_not_contribute_numbers() {
    let mut input = stations(&[100, 200, 999_999], 300);
    input.cases[0].station_fuel.as_mut().unwrap().stations[2].role = StationRowRole::NonFuel(citation());
    let view = a(&input).unwrap();
    assert_eq!(view.stations.len(), 3);
    assert_eq!(view.stations[2].observation, FuelObservation::NonFuel);
    assert_eq!(view.raw_station_sum, Some(qc::rat(300)));
    assert_eq!(view.class, FuelScreenClass::Consistent);
}

#[test]
fn missing_nil_withdrawn_and_unknown_accuracy_never_supply_zero_fuel() {
    let mut absent = stations(&[100, 200], 300);
    absent.cases[0].station_fuel.as_mut().unwrap().stations[0].source.selected = None;
    let view = a(&absent).unwrap();
    assert_eq!(view.stations.len(), 2);
    assert_eq!(view.class.refusal_code(), Some(270));
    assert_eq!(view.raw_station_sum, None);
    let values = [
        FilingValue::nil(scope("source-blank")),
        FilingValue::withdrawn(scope("withdrawn-cell")),
        FilingValue::quantity(&energy(100)).unwrap().with_xbrl_accuracy(
            FilingAccuracy::from_xbrl(None, Some("0")).unwrap()).unwrap(),
    ];
    for value in values {
        let mut input = stations(&[100, 200], 300);
        input.cases[0].station_fuel.as_mut().unwrap().stations[0].source = annual_value("508", "station-0", value);
        let view = a(&input).unwrap();
        assert_eq!(view.class, FuelScreenClass::MissingInputs);
        assert_eq!(view.raw_delta, None);
    }
}

#[test]
fn empty_roster_and_negative_fuel_are_explicitly_unsupported() {
    assert_eq!(a(&stations(&[], 0)).unwrap().class,
        FuelScreenClass::Unsupported(FuelUnsupported::EmptyStationRoster));
    let view = a(&stations(&[-10, 20], 10)).unwrap();
    assert_eq!(view.raw_delta, Some(qc::rat(0)));
    assert_eq!(view.class, FuelScreenClass::Unsupported(FuelUnsupported::NegativeFuel));
    let mut total_only = stations(&[0], 0);
    total_only.cases[0].station_fuel.as_mut().unwrap().stations[0].role = StationRowRole::DeclaredSubtotal(citation());
    assert_eq!(a(&total_only).unwrap().class, FuelScreenClass::Unsupported(FuelUnsupported::EmptyStationRoster));
}

#[test]
fn fixed_tolerance_boundary_and_real_residual_are_distinct() {
    let boundary = a(&stations(&[100, 210, 300], 611)).unwrap();
    assert_eq!(boundary.tolerance_dth, Some(qc::rat(1)));
    assert_eq!(boundary.class, FuelScreenClass::Consistent);
    let outside = a(&stations(&[100, 200, 400], 600)).unwrap();
    assert_eq!(outside.class, FuelScreenClass::IssuerDiscrepancy);
    assert_eq!(outside.raw_delta, Some(qc::rat(100)));
}

#[test]
fn duplicate_station_cells_and_population_aliases_refuse() {
    let mut input = stations(&[100, 200], 300);
    let first = input.cases[0].station_fuel.as_ref().unwrap().stations[0].source.clone();
    input.cases[0].station_fuel.as_mut().unwrap().stations[1].source = first;
    assert_eq!(a(&input), Err(CrossScheduleError::Duplicate));
    let mut input = stations(&[100, 200], 300);
    let mut other = input.cases[0].clone(); other.key.system = scope("renamed-north");
    input.cases.push(other);
    assert_eq!(run(&input), Err(CrossScheduleError::Duplicate));
}

#[test]
fn source_operand_swaps_same_numbers_and_wrong_filing_identity_refuse() {
    let mut input = stations(&[100, 200], 300);
    let wrong = annual_cell("520", "different-role", 100).selected;
    input.cases[0].station_fuel.as_mut().unwrap().stations[0].source.selected = wrong;
    assert_eq!(a(&input), Err(CrossScheduleError::SourceMismatch));
    let mut input = stations(&[100, 200], 300);
    input.cases[0].annual_filing_id = scope("another-filing");
    assert_eq!(a(&input), Err(CrossScheduleError::SourceMismatch));
}

#[test]
fn direct_quarters_reconcile_exact_annual_arithmetic() {
    let input = quarters(400, [100, 100, 100, 100]);
    let view = b(&input).unwrap();
    assert_eq!(view.quarters.len(), 4);
    assert_eq!(view.quarter_sum, Some(qc::rat(400)));
    assert_eq!(view.delta, Some(qc::rat(0)));
    assert_eq!(view.class, FuelScreenClass::Consistent);
    assert!(view.quarters.values().all(|quarter| quarter.as_ref().unwrap().independent_of_annual()));
    assert_eq!(b(&quarters(500, [100, 100, 100, 100])).unwrap().class, FuelScreenClass::IssuerDiscrepancy);
}

#[test]
fn ytd_difference_is_usable_but_derived_q4_is_always_non_independent() {
    let mut input = quarters(400, [100, 100, 100, 100]);
    let line = &mut input.cases[0].annual_quarters[0];
    line.quarters[1].inputs = FilingQuarterInputs::YtdDifference { current: qc::ytd(2, 200), previous: qc::ytd(1, 100) };
    line.quarters[2].inputs = FilingQuarterInputs::YtdDifference { current: qc::ytd(3, 300), previous: qc::ytd(2, 200) };
    assert_eq!(b(&input).unwrap().class, FuelScreenClass::Consistent);
    let line = &mut input.cases[0].annual_quarters[0];
    line.quarters[3].inputs = FilingQuarterInputs::AnnualMinusYtd { annual: line.annual.clone(), through_q3: qc::ytd(3, 300) };
    let view = b(&input).unwrap();
    assert_eq!(view.delta, Some(qc::rat(0)));
    assert_eq!(view.class, FuelScreenClass::Unsupported(FuelUnsupported::ConstructionIdentity));
    assert_eq!(view.quarters[&4].as_ref().unwrap().construction(), FilingQuarterConstruction::AnnualMinusYtd);
}

#[test]
fn remainder_using_a_different_annual_source_value_cannot_enter_comparison_b() {
    let mut input = quarters(400, [100, 100, 100, 100]);
    input.cases[0].annual_quarters[0].quarters[3].inputs = FilingQuarterInputs::AnnualMinusYtd {
        annual: qc::annual(500), through_q3: qc::ytd(3, 300),
    };
    assert_eq!(b(&input), Err(CrossScheduleError::SourceMismatch));
}

#[test]
fn absent_quarter_retains_all_four_slots_and_refuses_a_complete_sum() {
    let mut input = quarters(400, [100, 100, 100, 100]);
    let FilingQuarterInputs::Direct(source) = &mut input.cases[0].annual_quarters[0].quarters[1].inputs else { unreachable!() };
    source.selected = None;
    let view = b(&input).unwrap();
    assert_eq!(view.quarters.len(), 4);
    assert!(matches!(view.quarters[&2], Err(FilingQuarterError::Unavailable { .. })));
    assert_eq!(view.class.refusal_code(), Some(270));
    assert_eq!(view.delta, None);
}

#[test]
fn quarter_calendar_vintage_and_policy_cannot_be_mixed() {
    let mut input = quarters(400, [100, 100, 100, 100]);
    input.cases[0].annual_quarters[0].quarters[1].contract.reporting_utc_offset_seconds = 3600;
    assert_eq!(b(&input), Err(CrossScheduleError::SourceMismatch));
    let mut input = quarters(400, [100, 100, 100, 100]);
    input.cases[0].annual_quarters[0].quarters[1].contract.vintage = FilingVintage::Amended(1);
    assert_eq!(b(&input), Err(CrossScheduleError::SourceMismatch));
    let mut input = quarters(400, [100, 100, 100, 100]);
    input.cases[0].annual_quarters[0].quarters[1].contract.policy = FilingVintagePolicy::AsOriginallyFiled;
    assert_eq!(b(&input), Err(CrossScheduleError::SourceMismatch));
}

#[test]
fn negative_lauf_is_not_itself_a_discrepancy_or_a_balance_plug() {
    let mut input = quarters(-10, [-1, -2, -3, -4]);
    let line = &mut input.cases[0].annual_quarters[0];
    line.line = Page520Line::Lauf;
    line.annual = annual_cell("520", "32", -10);
    for (index, quarter) in line.quarters.iter_mut().enumerate() {
        quarter.contract.coordinate = qc::coordinate("32");
        quarter.inputs = FilingQuarterInputs::Direct(qc::source(
            if index == 3 { FilingForm::Form2 } else { FilingForm::Form3Q },
            filing_quarter_period(1970, index as u8 + 1, 0).unwrap(), "32", -(index as i128 + 1)));
    }
    let view = b(&input).unwrap();
    assert_eq!(view.annual, FuelObservation::Exact(qc::rat(-10)));
    assert_eq!(view.class, FuelScreenClass::Consistent);
}

#[test]
fn peak_day_discrepancy_retains_reported_values_and_forbids_capacity_inference() {
    let mut input = base();
    input.cases[0].peak_day = Some(PeakDayInputs {
        page520_deliveries_including_fuel: annual_cell("520", "30", 365_000),
        page518_reported_peak_day: annual_cell("518", "peak", 900),
    });
    let view = peak(&input);
    assert_eq!(view.average_daily_deliveries, Some(qc::rat(1000)));
    assert_eq!(view.reported_peak_day, FuelObservation::Exact(qc::rat(900)));
    assert_eq!(view.class, FuelScreenClass::IssuerDiscrepancy);
    assert_eq!(view.capacity, CapacityInference::UnsupportedReportedNumbersOnly);
    assert_eq!(view.divisor_days, 365);
}

#[test]
fn deliveries_already_include_fuel_and_are_not_reduced_by_station_fuel() {
    let mut input = stations(&[100, 200, 300], 600);
    input.cases[0].peak_day = Some(PeakDayInputs {
        page520_deliveries_including_fuel: annual_cell("520", "30", 365_000),
        page518_reported_peak_day: annual_cell("518", "peak", 999),
    });
    assert_eq!(peak(&input).average_daily_deliveries, Some(qc::rat(1000)));
    assert_eq!(peak(&input).class, FuelScreenClass::IssuerDiscrepancy);
}

#[test]
fn comparison_c_cannot_bypass_the_unimplemented_boundary_coverage_owner() {
    let input = base();
    assert_eq!(run(&input).unwrap().cases[&input.cases[0].key].cer_comparison,
        CerComparison::NoMatchedSeries);
}

#[test]
fn physical_meter_lauf_and_capacity_questions_refuse_104_after_authorization() {
    let input = stations(&[100, 200], 300);
    let reader = qc::reader();
    for purpose in [CrossSchedulePurpose::MeterBias, CrossSchedulePurpose::LaufBehavior, CrossSchedulePurpose::PhysicalCapacity] {
        let Projected::Visible(Err(error)) = input.project_for(purpose, &Label::public(), &reader.context()).unwrap()
            else { panic!("expected a typed physical-attribution refusal"); };
        assert_eq!(error.refusal_code(), Some(104));
    }
}

#[test]
fn current_rights_and_hidden_roster_guard_all_diagnostics_and_repeated_reads() {
    let mut input = stations(&[100, 200], 300);
    assert!(a(&input).is_ok());
    let revoked = records_common::disclosure(&fc::world(), true);
    assert!(matches!(input.project(&Label::public(), &revoked.context()),
        Err(ClaimError::Refused(refusal)) if refusal.code == RefusalCode::GrantConditionsExceeded));
    input.cases[0].annual_filing_id = scope("incorrect-hidden-filing");
    let public = records_common::disclosure(&fc::world(), false);
    assert!(matches!(input.project(&Label::public(), &public.context()).unwrap(), Projected::NotFound));
    input.admission.restrictions.rights = RightsManifest::new([]).unwrap();
    let reader = qc::reader();
    assert!(matches!(input.project(&Label::public(), &reader.context()).unwrap(), Projected::NotFound));
}

#[test]
fn unlicensed_actual_source_substitution_suppresses_the_entire_population() {
    let mut input = stations(&[100, 200], 300);
    let row = &mut input.cases[0].station_fuel.as_mut().unwrap().stations[0];
    let actual = SourceSha256::parse_hex("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb").unwrap();
    row.source.selected = qc::selected_with_raw_source(row.source.binding.cell.clone(),
        FilingValue::quantity(&energy(100)).unwrap(), FilingVintage::OriginallyFiled,
        FilingReadMode::Operational, actual, false).selected;
    let reader = qc::reader();
    assert!(matches!(input.project(&Label::public(), &reader.context()).unwrap(), Projected::NotFound));
}

#[test]
fn label_union_overflow_is_hidden_before_even_malformed_case_diagnostics() {
    let mut input = stations(&[100, 200], 300);
    input.cases[0].key.year = 0;
    let sender = Label::new((0..MAX_LABEL_RESTRICTIONS).map(|index|
        Restriction::Restricted(scope(&format!("fuel-scope-{index}"))))).unwrap();
    let reader = qc::reader();
    assert!(matches!(input.project(&sender, &reader.context()).unwrap(), Projected::NotFound));
}

#[test]
fn declared_population_and_quarter_permutations_do_not_change_visible_results() {
    let mut input = quarters(400, [100, 100, 100, 100]);
    input.cases[0].station_fuel = stations(&[100, 200, 100], 400).cases[0].station_fuel.clone();
    let expected = run(&input).unwrap();
    input.cases[0].station_fuel.as_mut().unwrap().stations.reverse();
    input.cases[0].annual_quarters[0].quarters.reverse();
    assert_eq!(run(&input).unwrap(), expected);
}

#[test]
fn xbrl_system_and_station_members_are_bound_and_unmapped_dimensions_refuse() {
    let q = |name: &str| FilingQName { namespace: "urn:synthetic:gas".into(), local_name: name.into() };
    let axis = q("SystemAxis");
    let station_axis = q("StationAxis");
    let system = FilingDimensionValue::Typed("north".into());
    let make = |page: &str, member: Option<&str>, value| {
        let mut cell = fc::cell(page, "fuel");
        cell.period = FilingPeriod::Duration(filing_ytd_period(1970, 4, 0).unwrap());
        let mut dimensions = BTreeMap::from([(axis.clone(), system.clone())]);
        if let Some(member) = member { dimensions.insert(station_axis.clone(), FilingDimensionValue::Typed(member.into())); }
        cell.locator = FilingLocator::Xbrl { element: q(if page == "508" { "StationFuel" } else { "SystemFuel" }),
            context: member.unwrap_or("annual").into(), dimensions };
        qc::selected(cell, FilingValue::quantity(&energy(value)).unwrap(), FilingVintage::OriginallyFiled, FilingReadMode::Operational)
    };
    let mut input = base();
    input.cases[0].system = FuelSystemScope::Xbrl { system_axis: axis.clone(), system_member: system.clone(), station_axis: station_axis.clone() };
    input.cases[0].station_fuel = Some(StationFuelInputs {
        page520_fuel: make("520", None, 300),
        stations: vec![StationFuelRow { id: scope("station-a"), role: StationRowRole::Fuel, source: make("508", Some("a"), 100) },
            StationFuelRow { id: scope("station-b"), role: StationRowRole::Fuel, source: make("508", Some("b"), 200) }],
    });
    assert_eq!(a(&input).unwrap().class, FuelScreenClass::Consistent);
    let FuelSystemScope::Xbrl { system_member, .. } = &mut input.cases[0].system else { unreachable!() };
    *system_member = FilingDimensionValue::Typed("south".into());
    assert_eq!(a(&input), Err(CrossScheduleError::SourceMismatch));
}

