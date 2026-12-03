mod common;
mod records_common;
mod filing_common;
mod quarter_common;

use common::{energy, scope};
use fpline_claim::*;
use fpline_claim::filing_quarters::*;
use quarter_common as qc;

#[test]
fn direct_and_compatible_ytd_keep_exact_values_periods_and_source_lineage() {
    for quarter in 1..=4 {
        let request = qc::direct(quarter, 7);
        let view = qc::value(&request).unwrap();
        assert_eq!(view.value(), qc::rat(7));
        assert_eq!(view.period(), filing_quarter_period(1970, quarter, 0).unwrap());
        assert!(view.independent_of_annual());
        assert_eq!(view.request(), &request);
    }
    let request = FilingQuarterRequest { contract: qc::contract("fuel"), quarter: 3,
        inputs: FilingQuarterInputs::YtdDifference { current: qc::ytd(3, 275), previous: qc::ytd(2, 200) } };
    let view = qc::value(&request).unwrap();
    assert_eq!(view.value(), qc::rat(75));
    assert_eq!(view.construction(), FilingQuarterConstruction::CompatibleYtdDifference);
    assert_eq!(view.request().inputs.sources().len(), 2);
}

#[test]
fn annual_remainder_cannot_claim_independent_q4_evidence() {
    let request = FilingQuarterRequest { contract: qc::contract("fuel"), quarter: 4,
        inputs: FilingQuarterInputs::AnnualMinusYtd { annual: qc::annual(400), through_q3: qc::ytd(3, 300) } };
    let view = qc::value(&request).unwrap();
    assert_eq!(view.value(), qc::rat(100));
    assert!(!view.independent_of_annual());
    assert_eq!(view.construction(), FilingQuarterConstruction::AnnualMinusYtd);
}

#[test]
fn negative_quarter_differences_are_preserved_without_a_physical_interpretation() {
    let request = FilingQuarterRequest { contract: qc::contract("fuel"), quarter: 2,
        inputs: FilingQuarterInputs::YtdDifference { current: qc::ytd(2, 80), previous: qc::ytd(1, 100) } };
    assert_eq!(qc::value(&request).unwrap().value(), qc::rat(-20));
}

#[test]
fn civil_quarters_cover_leap_year_and_explicit_reporting_offset() {
    let a = filing_quarter_period(2024, 1, -18_000).unwrap();
    assert_eq!(a.end().unix_seconds() - a.start().unix_seconds(), 91 * 86_400);
    let b = filing_quarter_period(2024, 2, -18_000).unwrap();
    assert_eq!(a.end(), b.start());
    assert_eq!(a.start().unix_seconds() - filing_quarter_period(2024, 1, 0).unwrap().start().unix_seconds(), 18_000);
    assert!(filing_quarter_period(2024, 5, 0).is_err());
    assert!(filing_quarter_period(2024, 1, 1).is_err());
}

#[test]
fn annual_period_cannot_be_relabelled_direct_q4() {
    let mut request = qc::direct(4, 100);
    request.inputs = FilingQuarterInputs::Direct(qc::annual(100));
    assert_eq!(qc::value(&request), Err(FilingQuarterError::SourceMismatch));
}

#[test]
fn wrong_construction_quarter_and_missing_ytd_window_refuse() {
    let mut request = FilingQuarterRequest { contract: qc::contract("fuel"), quarter: 1,
        inputs: FilingQuarterInputs::YtdDifference { current: qc::ytd(2, 200), previous: qc::ytd(1, 100) } };
    assert!(matches!(qc::value(&request), Err(FilingQuarterError::Invalid(_))));
    request.quarter = 3;
    assert_eq!(qc::value(&request), Err(FilingQuarterError::SourceMismatch));
}

#[test]
fn absent_operand_is_not_zero_and_retains_its_reason() {
    let mut request = qc::direct(1, 100);
    let FilingQuarterInputs::Direct(source) = &mut request.inputs else { unreachable!() };
    source.selected = None;
    assert!(matches!(qc::value(&request), Err(FilingQuarterError::Unavailable {
        reason: FilingQuarterUnavailable::Absent, .. })));
}

#[test]
fn source_substitution_and_parser_drift_are_not_numeric_equivalence() {
    let mut request = qc::direct(1, 100);
    let FilingQuarterInputs::Direct(source) = &mut request.inputs else { unreachable!() };
    source.binding.extraction.parser_version = scope("v2");
    assert_eq!(qc::value(&request), Err(FilingQuarterError::SourceMismatch));
    let mut request = qc::direct(1, 100);
    let FilingQuarterInputs::Direct(source) = &mut request.inputs else { unreachable!() };
    source.binding.expected_fact = Some(FilingFactId::parse("ff_different").unwrap());
    assert_eq!(qc::value(&request), Err(FilingQuarterError::SourceMismatch));
}

#[test]
fn mixed_vintage_policy_cut_and_reporting_coordinate_refuse() {
    let mut request = qc::direct(1, 100);
    request.contract.vintage = FilingVintage::Amended(1);
    assert_eq!(qc::value(&request), Err(FilingQuarterError::SourceMismatch));
    request = qc::direct(1, 100); request.contract.policy = FilingVintagePolicy::AsOriginallyFiled;
    assert_eq!(qc::value(&request), Err(FilingQuarterError::SourceMismatch));
    request = qc::direct(1, 100); request.contract.cut = records_common::known(11, 32_000_001);
    assert_eq!(qc::value(&request), Err(FilingQuarterError::SourceMismatch));
    request = qc::direct(1, 100); request.contract.coordinate = qc::coordinate("different-line");
    assert_eq!(qc::value(&request), Err(FilingQuarterError::SourceMismatch));
}

#[test]
fn later_mapping_availability_refuses_even_if_fact_was_available() {
    let mut request = qc::direct(1, 100);
    request.contract.admission.available_to_decider = fpline_time::AvailabilityTime::at(common::time(32_000_002));
    assert_eq!(qc::value(&request), Err(FilingQuarterError::AvailabilityLookahead));
}

#[test]
fn all_declared_sources_and_current_rights_guard_missing_inputs_and_diagnostics() {
    let mut request = qc::direct(1, 100);
    let reader = qc::reader();
    assert!(matches!(request.project(&Label::public(), &reader.context()).unwrap(), Projected::Visible(Ok(_))));
    let revoked = records_common::disclosure(&filing_common::world(), true);
    assert!(matches!(request.project(&Label::public(), &revoked.context()),
        Err(ClaimError::Refused(refusal)) if refusal.code == RefusalCode::GrantConditionsExceeded));
    request.contract.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    request.quarter = 9;
    let public = records_common::disclosure(&filing_common::world(), false);
    assert!(matches!(request.project(&Label::public(), &public.context()).unwrap(), Projected::NotFound));
    request.contract.admission.restrictions.rights = RightsManifest::new([]).unwrap();
    assert!(matches!(request.project(&Label::public(), &reader.context()).unwrap(), Projected::NotFound));
}

#[test]
fn quantity_basis_remains_the_actual_admitted_basis() {
    let request = qc::direct(1, 100);
    assert_eq!(qc::value(&request).unwrap().request().contract.basis, energy(1).basis_row().clone());
    let mut request = request;
    request.contract.respondent = FilingRespondent::Cid(scope("C000002"));
    assert_eq!(qc::value(&request), Err(FilingQuarterError::SourceMismatch));
}

#[test]
fn mismapped_actual_source_without_rights_hides_binding_diagnostics() {
    let mut request = qc::direct(1, 100);
    let FilingQuarterInputs::Direct(source) = &mut request.inputs else { unreachable!() };
    let other = SourceSha256::parse_hex("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    source.selected = qc::selected_with_raw_source(source.binding.cell.clone(),
        FilingValue::quantity(&energy(100)).unwrap(), FilingVintage::OriginallyFiled,
        FilingReadMode::Operational, other, false).selected;
    let reader = qc::reader();
    assert!(matches!(request.project(&Label::public(), &reader.context()).unwrap(), Projected::NotFound));
    request.contract.admission.restrictions.rights = RightsManifest::new([qc::rights(), SourceRights {
        source: fpline_units::Digest::from_bytes(*other.as_bytes()), terms: common::digest("other terms"),
    }]).unwrap();
    assert!(matches!(request.project(&Label::public(), &reader.context()),
        Err(ClaimError::Refused(refusal)) if refusal.code == RefusalCode::GrantConditionsExceeded));
}

#[test]
fn intensive_temperature_cannot_be_subtracted_as_a_quarter_total() {
    use fpline_units::{BasisDefinition, BasisId, BasisRow, ExactQty, Registry, Source, TempAbsKind, Unit};
    let row = BasisRow::new(BasisId::parse("SI").unwrap(), Unit::Kelvin, BasisDefinition::AbsoluteTemperature,
        Source::new("synthetic temperature", common::digest("temperature basis")).unwrap()).unwrap();
    let registry = Registry::new(vec![row.clone()], vec![]).unwrap();
    let quantity = ExactQty::<TempAbsKind>::new(300, 0, 0, 0, row.id().clone(), &registry).unwrap();
    let mut request = qc::direct(1, 300);
    request.contract.basis = row;
    let FilingQuarterInputs::Direct(source) = &mut request.inputs else { unreachable!() };
    *source = qc::selected(source.binding.cell.clone(), FilingValue::quantity(&quantity).unwrap(),
        FilingVintage::OriginallyFiled, FilingReadMode::Operational);
    let error = qc::value(&request).unwrap_err();
    assert_eq!(error, FilingQuarterError::BasisMismatch);
    assert_eq!(error.refusal_code(), Some(184));
}
