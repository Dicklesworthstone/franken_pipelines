use super::*;
use crate::census::{CensusPins, FiledDth, Page520Filing, run_page520};
use crate::retention::{FiledRetention, RetentionInput, TariffBasis, Zone, ledger};
use fpline_claim::{FilingDimensionValue, LegalFactId, SourceSha256};
use fpline_core::{Digest, hash::hash};
use fpline_time::Instant;

fn source(name: &str) -> SourceSha256 {
    SourceSha256::parse_hex(&hash(name.as_bytes()).to_hex()).unwrap()
}

fn value(n: i128, name: &str) -> FiledDth {
    FiledDth::Value {
        dth: Rational::from_integer(n),
        fact: hash(name.as_bytes()),
    }
}

/// Hand-specified synthetic filing and tariff: 1% of 50,000,000 = 500,000;
/// retained fuel 500,000 minus (fuel 450,000 + LAUF 30,000) = +20,000.
fn inputs(cid: &str, year: i32, system: &str) -> (Page520Filing, RetentionInput) {
    let key = CensusKey {
        cid: ScopeId::parse(cid).unwrap(),
        year,
        system: FilingDimensionValue::Typed(system.into()),
    };
    let id = format!("{cid}-{year}-{system}");
    let filing_id = ScopeId::parse(&id).unwrap();
    let published = Instant::from_unix_seconds(90);
    let source = source(&id);
    let cell = |n, role| value(n, &format!("{id}-{role}"));
    let receipts = cell(50_000_000, "receipts");
    let clause =
        LegalFactId::parse(&format!("lf_{}", hash(format!("{id}-clause").as_bytes()))).unwrap();
    let tariff = TariffBasis {
        key: key.clone(),
        cut: Instant::from_unix_seconds(100),
        component: ScopeId::parse("fuel-lauf").unwrap(),
        service: ScopeId::parse("service").unwrap(),
        clause,
        source,
        witness: hash(format!("{id}-witness").as_bytes()),
        terms: ClauseTerms::FixedRetention(BTreeMap::from([(
            ScopeId::parse("annual").unwrap(),
            Zone {
                rate_ref: clause,
                rate: Rational::new(1, 100).unwrap(),
                determinant: receipts,
            },
        )])),
    };
    let filing = Page520Filing {
        key,
        filing_id: filing_id.clone(),
        published,
        source,
        total_or_default_member: false,
        receipts_16: receipts,
        deliveries_30: cell(49_970_000, "deliveries"),
        lauf_32: cell(30_000, "lauf"),
        filed_total_34: cell(50_000_000, "total"),
    };
    let input = RetentionInput {
        filing_id,
        published,
        source,
        tariff: Some(tariff),
        filed: FiledRetention {
            fuel_used: cell(450_000, "fuel"),
            retained_fuel: cell(500_000, "retained-fuel"),
            retained_lauf: cell(0, "retained-lauf"),
        },
    };
    (filing, input)
}

fn build(rows: Vec<(Page520Filing, RetentionInput)>) -> FuelRetentionLedger {
    let filings: Vec<_> = rows.iter().map(|(filing, _)| filing.clone()).collect();
    let inputs = rows
        .into_iter()
        .map(|(filing, input)| (filing.key, input))
        .collect();
    let census = run_page520(
        &filings,
        Instant::from_unix_seconds(100),
        CensusPins {
            snapshot: source("snapshot"),
            linkbase: source("linkbase"),
            tolerance_row: source("tolerance"),
        },
    )
    .unwrap();
    ledger(&census, &inputs).unwrap()
}

fn first(report: &Report) -> &Case {
    report.cases.values().next().unwrap()
}

// The synthetic fixtures explicitly declare a combined comparison form. The
// production caller must instead supply its separately captured interpretation.
fn admitted_candidate(ledger: &FuelRetentionLedger) -> Result<Report, RetentionError> {
    let forms = ledger
        .rows
        .keys()
        .map(|key| (key.clone(), ComparisonForm::Combined))
        .collect();
    super::candidate(ledger, &forms)
}

#[test]
fn combined_uses_only_its_filed_element_and_never_the_broad_exception_list() {
    let (filing, mut input) = inputs("C000626", 2023, "main");
    input.filed.retained_fuel = value(480_000, "matching-retained-fuel");
    input.filed.retained_lauf = value(12_000_000, "unrelated-retained-lauf");
    let mut ledger = build(vec![(filing, input)]);
    assert_eq!(ledger.exceptions.len(), 1);
    let report = admitted_candidate(&ledger).unwrap();
    assert_eq!(first(&report).component, Component::Combined);
    assert_eq!(first(&report).difference_dth, Some(Rational::ZERO));
    assert_eq!(
        first(&report).disposition,
        Disposition::Accounted(AccountedCause::Foots)
    );
    assert_eq!((report.total.complete, report.total.covered), (1, 1));
    ledger.exceptions.clear();
    let assessment = &mut ledger.rows.values_mut().next().unwrap().assessment;
    assessment.filed_difference_dth = Some(Rational::from_integer(123));
    assessment.fuel_only_difference_dth = Some(Rational::from_integer(456));
    assessment.retained_dth = Some(Rational::from_integer(789));
    assert_eq!(admitted_candidate(&ledger).unwrap(), report);
}

#[test]
fn wrong_retention_element_keeps_reported_residual_but_withholds_identity() {
    let (mut filing, mut input) = inputs("C000118", 2021, "main");
    filing.lauf_32 = value(50_000, "alliance-lauf");
    input.filed.fuel_used = value(12_820_000, "alliance-fuel");
    input.filed.retained_fuel = FiledDth::Absent;
    input.filed.retained_lauf = value(12_140_000, "alliance-retained-lauf");
    let ledger = build(vec![(filing, input)]);
    let report = admitted_candidate(&ledger).unwrap();
    let case = first(&report);
    assert_eq!(
        case.disposition,
        Disposition::Unsupported(UnsupportedCause::RetentionFiledUnderOtherElement)
    );
    assert_eq!(case.difference_dth, None);
    assert_eq!(
        case.other_element_difference_dth,
        Some(Rational::from_integer(-730_000))
    );
    assert_eq!(
        (
            report.total.complete,
            report.total.unsupported,
            report.total.covered
        ),
        (1, 1, 0)
    );
    assert_eq!(report.total.filed_comparison_feasible, 0);
}

#[test]
fn retention_identity_precedes_missing_used_terms_and_nil_never_means_zero() {
    let (mut filing, mut input) = inputs("C000626", 2023, "main");
    filing.lauf_32 = FiledDth::Absent;
    input.filed.fuel_used = FiledDth::Absent;
    input.filed.retained_fuel = FiledDth::Nil {
        fact: hash(b"nil retained"),
    };
    input.filed.retained_lauf = FiledDth::Absent;
    let report = admitted_candidate(&build(vec![(filing.clone(), input.clone())])).unwrap();
    assert_eq!(
        first(&report).disposition,
        Disposition::Unsupported(UnsupportedCause::RetainedElementAbsent)
    );
    input.filed.retained_lauf = value(5, "other element");
    let report = admitted_candidate(&build(vec![(filing.clone(), input.clone())])).unwrap();
    assert_eq!(
        first(&report).disposition,
        Disposition::Unsupported(UnsupportedCause::RetentionFiledUnderOtherElement)
    );
    assert_eq!(first(&report).other_element_difference_dth, None);
    input.filed.retained_fuel = value(0, "explicit zero retained");
    let report = admitted_candidate(&build(vec![(filing, input)])).unwrap();
    assert_eq!(
        first(&report).disposition,
        Disposition::Unsupported(UnsupportedCause::RequiredLineMissing)
    );
    assert_eq!(first(&report).retained_dth, Some(Rational::ZERO));
    assert_eq!(first(&report).difference_dth, None);
}

#[test]
fn annual_only_determinants_do_not_erase_the_feasible_filed_comparison() {
    let (filing, mut input) = inputs("C000626", 2023, "main");
    let basis = input.tariff.as_mut().unwrap();
    basis.terms = ClauseTerms::FixedRetention(BTreeMap::from([
        (
            ScopeId::parse("first-period").unwrap(),
            Zone {
                rate_ref: basis.clause,
                rate: Rational::new(1, 100).unwrap(),
                determinant: FiledDth::Absent,
            },
        ),
        (
            ScopeId::parse("second-period").unwrap(),
            Zone {
                rate_ref: basis.clause,
                rate: Rational::new(2, 100).unwrap(),
                determinant: FiledDth::Absent,
            },
        ),
    ]));
    let report = admitted_candidate(&build(vec![(filing, input)])).unwrap();
    let case = first(&report);
    assert_eq!(case.difference_dth, Some(Rational::from_integer(20_000)));
    assert_eq!(case.tariff_consistency, TariffConsistency::MissingBasis);
    assert_eq!(
        case.disposition,
        Disposition::Accounted(AccountedCause::FixedRetention)
    );
    assert_eq!(
        (
            report.total.complete,
            report.total.covered,
            report.total.unsupported,
            report.total.filed_comparison_feasible
        ),
        (1, 1, 0, 1)
    );
}

#[test]
fn arithmetic_cannot_invent_registered_tolerances_or_documentary_cleaning_causes() {
    for (retained, expected_tariff_difference, expected_absolute_difference) in [
        (500_000, 0, 0),
        (650_000, 150_000, 150_000),
        (500, -499_500, 499_500),
    ] {
        let (filing, mut input) = inputs("C000626", 2023, "main");
        input.filed.retained_fuel = value(retained, "retained observation");
        let report = admitted_candidate(&build(vec![(filing, input)])).unwrap();
        let case = first(&report);
        assert_eq!(
            case.disposition,
            Disposition::Unclassified(UnclassifiedCause::RegisteredToleranceRequired)
        );
        assert_eq!(
            case.tariff_consistency,
            TariffConsistency::Unqualified {
                retained_dth: Rational::from_integer(500_000),
                difference_dth: Rational::from_integer(expected_tariff_difference),
                absolute_difference_dth: Rational::from_integer(expected_absolute_difference),
            }
        );
        assert_eq!(
            (
                report.total.covered,
                report.total.unclassified,
                report.total.filed_comparison_feasible
            ),
            (1, 1, 1)
        );
        assert_eq!(report.total.pending_classification, 1);
        assert_eq!(report.total.unresolved_form, 0);
    }
}

#[test]
fn a_posted_credit_is_not_a_true_up_filing_with_period_coverage() {
    let (filing, mut input) = inputs("C000626", 2023, "main");
    let basis = input.tariff.as_mut().unwrap();
    let ClauseTerms::FixedRetention(zones) = basis.terms.clone() else {
        unreachable!()
    };
    basis.terms = ClauseTerms::Tracker {
        zones,
        opening: value(10_000, "tracker opening"),
        true_up_posted: value(30_000, "settled credit"),
    };
    let ledger = build(vec![(filing, input)]);
    assert_eq!(
        ledger
            .rows
            .values()
            .next()
            .unwrap()
            .assessment
            .tracker_balance_dth,
        Some(Rational::ZERO)
    );
    let report = admitted_candidate(&ledger).unwrap();
    assert_eq!(
        first(&report).difference_dth,
        Some(Rational::from_integer(20_000))
    );
    assert_eq!(
        first(&report).disposition,
        Disposition::Unclassified(UnclassifiedCause::TrueUpCoverageRequired)
    );
    assert_eq!(
        first(&report).tariff_consistency,
        TariffConsistency::NotEvaluated
    );
}

#[test]
fn establish_clause_and_form_before_any_residual_or_foots_classification() {
    let (filing, mut input) = inputs("C000626", 2023, "main");
    input.filed.retained_fuel = value(480_000, "foots but no comparison form");
    let mut no_clause = input.clone();
    no_clause.tariff = None;
    let report = admitted_candidate(&build(vec![(filing.clone(), no_clause)])).unwrap();
    assert_eq!(first(&report).component, Component::Unresolved);
    assert_eq!(
        first(&report).disposition,
        Disposition::Unsupported(UnsupportedCause::NoCapturedClause)
    );
    assert_eq!(first(&report).difference_dth, None);
    input.tariff.as_mut().unwrap().terms = ClauseTerms::NonInKind;
    let report = admitted_candidate(&build(vec![(filing.clone(), input.clone())])).unwrap();
    assert_eq!(first(&report).component, Component::Unresolved);
    assert_eq!(
        first(&report).disposition,
        Disposition::Unsupported(UnsupportedCause::NonInKindClause)
    );
    assert_eq!(first(&report).used_dth, None);
    for terms in [ClauseTerms::Ambiguous, ClauseTerms::NotOperative] {
        input.tariff.as_mut().unwrap().terms = terms;
        let report = admitted_candidate(&build(vec![(filing.clone(), input.clone())])).unwrap();
        assert_eq!(
            first(&report).disposition,
            Disposition::Unclassified(UnclassifiedCause::ComparisonFormUnresolved)
        );
        assert_eq!(first(&report).difference_dth, None);
    }
    let (filing, mut input) = inputs("C000626", 2023, "main");
    input.tariff.as_mut().unwrap().component = ScopeId::parse("fuel").unwrap();
    let report = admitted_candidate(&build(vec![(filing, input)])).unwrap();
    assert_eq!(first(&report).component, Component::Unresolved);
    assert_eq!(
        first(&report).disposition,
        Disposition::Unclassified(UnclassifiedCause::ComparisonFormUnresolved)
    );
    assert_eq!(first(&report).used_dth, None);
}

#[test]
fn full_population_partition_preserves_zero_receipts_multiple_systems_and_years() {
    let (mut filing, mut input) = inputs("C000626", 2023, "a");
    filing.receipts_16 = value(0, "zero receipts");
    filing.lauf_32 = value(-30_000, "negative lauf");
    input.filed.retained_fuel = value(420_000, "foots with negative lauf");
    let ClauseTerms::FixedRetention(zones) = &mut input.tariff.as_mut().unwrap().terms else {
        unreachable!()
    };
    zones.values_mut().next().unwrap().determinant = filing.receipts_16;
    let a = (filing, input);
    let (filing, mut input) = inputs("C000626", 2023, "b");
    input.tariff = None;
    let b = (filing, input);
    let c = inputs("C000118", 2024, "a");
    let mut rows = vec![a, b, c];
    let report = admitted_candidate(&build(rows.clone())).unwrap();
    assert_eq!(
        (
            report.total.filers,
            report.total.complete,
            report.total.covered,
            report.total.unsupported,
            report.total.unclassified,
            report.total.filed_comparison_feasible
        ),
        (2, 3, 2, 1, 1, 2)
    );
    assert_eq!(
        report.total.complete,
        report.total.covered + report.total.unsupported + report.total.unresolved_form
    );
    assert_eq!(
        report.total.covered,
        report.total.accounted + report.total.pending_classification
    );
    assert_eq!(
        (report.years[&2023].filers, report.years[&2023].complete),
        (1, 2)
    );
    assert_eq!(
        (report.years[&2024].filers, report.years[&2024].complete),
        (1, 1)
    );
    rows.reverse();
    assert_eq!(admitted_candidate(&build(rows)).unwrap(), report);
}

#[test]
fn reject_future_or_mismatched_scope_and_invalid_fact_witnesses() {
    let original = build(vec![inputs("C000626", 2023, "main")]);
    let mut changed = original.clone();
    changed.rows.values_mut().next().unwrap().filing.published = Instant::from_unix_seconds(101);
    assert_eq!(
        admitted_candidate(&changed),
        Err(RetentionError::AvailabilityLookahead)
    );
    let mut changed = original.clone();
    changed
        .rows
        .values_mut()
        .next()
        .unwrap()
        .tariff
        .as_mut()
        .unwrap()
        .key
        .year = 2022;
    assert_eq!(
        admitted_candidate(&changed),
        Err(RetentionError::SourceMismatch)
    );
    let mut changed = original.clone();
    changed
        .rows
        .values_mut()
        .next()
        .unwrap()
        .filed
        .retained_fuel = FiledDth::Nil {
        fact: Digest::from_bytes([0; 32]),
    };
    assert_eq!(
        admitted_candidate(&changed),
        Err(RetentionError::SourceMismatch)
    );
    let mut changed = original.clone();
    let row = changed.rows.values_mut().next().unwrap();
    row.filed.retained_fuel = row.filing.receipts_16;
    assert_eq!(
        admitted_candidate(&changed),
        Err(RetentionError::SourceMismatch)
    );
    let mut changed = original;
    changed
        .rows
        .values_mut()
        .next()
        .unwrap()
        .tariff
        .as_mut()
        .unwrap()
        .witness = Digest::from_bytes([0; 32]);
    assert_eq!(
        admitted_candidate(&changed),
        Err(RetentionError::InvalidTariff)
    );
}

#[test]
fn no_rounding_or_saturation_in_a_filed_comparison() {
    let mut ledger = build(vec![inputs("C000626", 2023, "main")]);
    let row = ledger.rows.values_mut().next().unwrap();
    row.filed.fuel_used = value(i128::MAX, "largest exact fuel");
    row.filing.lauf_32 = value(1, "one extra Dth");
    assert_eq!(
        admitted_candidate(&ledger),
        Err(RetentionError::ArithmeticOverflow)
    );
}

#[test]
fn generic_component_never_supplies_the_missing_comparison_form() {
    let ledger = build(vec![inputs("C000626", 2023, "main")]);
    let report = super::candidate(&ledger, &BTreeMap::new()).unwrap();
    assert_eq!(first(&report).component, Component::Unresolved);
    assert_eq!(first(&report).difference_dth, None);
    assert_eq!(
        first(&report).disposition,
        Disposition::Unclassified(UnclassifiedCause::ComparisonFormUnresolved)
    );
    assert_eq!(
        (
            report.total.complete,
            report.total.covered,
            report.total.unsupported,
            report.total.unresolved_form,
            report.total.pending_classification
        ),
        (1, 0, 0, 1, 0)
    );
    let mut key = ledger.rows.keys().next().unwrap().clone();
    key.year = 2022;
    assert_eq!(
        super::candidate(&ledger, &BTreeMap::from([(key, ComparisonForm::Combined)])),
        Err(RetentionError::SourceMismatch)
    );
}

#[test]
fn absolute_tariff_difference_is_checked_without_saturation() {
    let mut ledger = build(vec![inputs("C000626", 2023, "main")]);
    let row = ledger.rows.values_mut().next().unwrap();
    row.filed.retained_fuel = value(i128::MIN, "minimum signed retained value");
    row.filed.fuel_used = value(0, "zero actual fuel");
    row.filing.lauf_32 = value(0, "zero actual lauf");
    let ClauseTerms::FixedRetention(zones) = &mut row.tariff.as_mut().unwrap().terms else {
        unreachable!()
    };
    zones.values_mut().next().unwrap().rate = Rational::ZERO;
    assert_eq!(
        admitted_candidate(&ledger),
        Err(RetentionError::ArithmeticOverflow)
    );
}
