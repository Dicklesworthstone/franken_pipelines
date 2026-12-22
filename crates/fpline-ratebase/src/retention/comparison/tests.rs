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
    super::candidate(ledger, &forms, &BTreeMap::new())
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
    let report = super::candidate(&ledger, &BTreeMap::new(), &BTreeMap::new()).unwrap();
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
        super::candidate(&ledger, &BTreeMap::from([(key, ComparisonForm::Combined)]), &BTreeMap::new()),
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

fn tracker_ledger() -> FuelRetentionLedger {
    let (filing, mut input) = inputs("C000626", 2023, "main");
    let basis = input.tariff.as_mut().unwrap();
    let ClauseTerms::FixedRetention(zones) = &basis.terms else { unreachable!() };
    basis.terms = ClauseTerms::Tracker {
        zones: zones.clone(),
        opening: value(10, "tracker opening"),
        true_up_posted: value(3, "tracker settled credits"),
    };
    build(vec![(filing, input)])
}

/// Hand-specified private proof only for the pure arithmetic regression. Live
/// callers construct this type from a selected original LegalView; native
/// service tests exercise that separate authority/source admission.
fn coverage_fixture(ledger: &FuelRetentionLedger) -> TrueUpCoverage {
    let row = ledger.rows.values().next().unwrap();
    let year = row.filing.key.year;
    let boundary = |year| Instant::from_utc(fpline_time::CivilDate::new(year, 1, 1).unwrap(), 0, 0, 0).unwrap();
    TrueUpCoverage {
        key: row.filing.key.clone(),
        service: row.tariff.as_ref().unwrap().service.clone(),
        covered: TimeInterval::new(boundary(year), boundary(year + 1)).unwrap(),
        period: ScopeId::parse("synthetic-covered-period").unwrap(),
        cut: QueryCut::new(fpline_units::RuntimeId::parse(
            &format!("anc_{}", hash(b"synthetic coverage anchor"))).unwrap(), 1, ledger.cut).unwrap(),
        fact: LegalFactId::parse(&format!("lf_{}", hash(b"synthetic true-up filing"))).unwrap(),
        source: source("synthetic true-up original clause"),
        witness: hash(b"synthetic true-up status witness"),
    }
}

#[test]
fn a_cited_true_up_covers_the_filed_comparison_without_changing_the_account() {
    let ledger = tracker_ledger();
    let proof = coverage_fixture(&ledger);
    let forms = BTreeMap::from([(proof.key.clone(), ComparisonForm::Combined)]);
    let uncovered = candidate(&ledger, &forms, &BTreeMap::new()).unwrap();
    assert_eq!(first(&uncovered).disposition,
        Disposition::Unclassified(UnclassifiedCause::TrueUpCoverageRequired));
    let covered = candidate(&ledger, &forms,
        &BTreeMap::from([(proof.key.clone(), proof)])).unwrap();
    assert_eq!(first(&covered).disposition, Disposition::Accounted(AccountedCause::TrackerItem));
    assert_eq!(first(&covered).difference_dth, first(&uncovered).difference_dth);
    assert_eq!(first(&covered).used_dth, first(&uncovered).used_dth);
    assert_eq!(first(&covered).retained_dth, first(&uncovered).retained_dth);
    assert_eq!((covered.total.complete, covered.total.covered, covered.total.accounted,
        covered.total.pending_classification, covered.total.unclassified), (1, 1, 1, 0, 0));
    assert_eq!(first(&covered).tariff_consistency, TariffConsistency::NotEvaluated);
    let ClauseTerms::Tracker { opening, true_up_posted, .. } = &ledger.rows.values().next().unwrap().tariff.as_ref().unwrap().terms
        else { unreachable!() };
    assert_eq!(opening.amount(), Some(Rational::from_integer(10)));
    assert_eq!(true_up_posted.amount(), Some(Rational::from_integer(3)));
}

#[test]
fn true_up_evidence_cannot_supply_a_missing_form_or_filed_operand() {
    let mut ledger = tracker_ledger();
    let proof = coverage_fixture(&ledger);
    let forms = BTreeMap::from([(proof.key.clone(), ComparisonForm::Combined)]);
    let proofs = BTreeMap::from([(proof.key.clone(), proof)]);
    let report = candidate(&ledger, &BTreeMap::new(), &proofs).unwrap();
    assert_eq!(first(&report).disposition,
        Disposition::Unclassified(UnclassifiedCause::ComparisonFormUnresolved));
    assert_eq!(first(&report).difference_dth, None);
    ledger.rows.values_mut().next().unwrap().filed.retained_fuel = FiledDth::Absent;
    let report = candidate(&ledger, &forms, &proofs).unwrap();
    assert_eq!(first(&report).disposition,
        Disposition::Unsupported(UnsupportedCause::RetentionFiledUnderOtherElement));
    assert_eq!(first(&report).difference_dth, None);
}

#[test]
fn exact_footing_remains_the_primary_disposition_with_a_cited_true_up() {
    let mut ledger = tracker_ledger();
    ledger.rows.values_mut().next().unwrap().filed.retained_fuel = value(480_000, "exact tracker retention");
    let proof = coverage_fixture(&ledger);
    let forms = BTreeMap::from([(proof.key.clone(), ComparisonForm::Combined)]);
    let report = candidate(&ledger, &forms, &BTreeMap::from([(proof.key.clone(), proof)])).unwrap();
    assert_eq!(first(&report).disposition, Disposition::Accounted(AccountedCause::Foots));
    assert_eq!(first(&report).difference_dth, Some(Rational::ZERO));
}

#[test]
fn a_true_up_handoff_cannot_cross_scope_service_cut_or_mechanism() {
    let ledger = tracker_ledger();
    let original = coverage_fixture(&ledger);
    let key = original.key.clone();
    let forms = BTreeMap::from([(key.clone(), ComparisonForm::Combined)]);
    let run = |proof| candidate(&ledger, &forms, &BTreeMap::from([(key.clone(), proof)]));
    let mut proof = original.clone();
    proof.key.year -= 1;
    assert_eq!(run(proof), Err(RetentionError::SourceMismatch));
    let mut proof = original.clone();
    proof.service = ScopeId::parse("another-service").unwrap();
    assert_eq!(run(proof), Err(RetentionError::SourceMismatch));
    let mut proof = original.clone();
    proof.cut = QueryCut::new(proof.cut.anchor().clone(), proof.cut.sequence(), Instant::from_unix_seconds(101)).unwrap();
    assert_eq!(run(proof), Err(RetentionError::AvailabilityLookahead));
    let mut proof = original.clone();
    proof.cut = QueryCut::new(proof.cut.anchor().clone(), proof.cut.sequence(), Instant::from_unix_seconds(99)).unwrap();
    assert_eq!(run(proof), Err(RetentionError::SourceMismatch));
    let mut proof = original.clone();
    proof.witness = Digest::from_bytes([0; 32]);
    assert_eq!(run(proof), Err(RetentionError::SourceMismatch));
    let mut other_key = key.clone();
    other_key.year -= 1;
    assert_eq!(candidate(&ledger, &forms, &BTreeMap::from([(other_key, original.clone())])),
        Err(RetentionError::SourceMismatch));
    let fixed = build(vec![inputs("C000626", 2023, "main")]);
    assert_eq!(candidate(&fixed, &forms, &BTreeMap::from([(key, original)])),
        Err(RetentionError::SourceMismatch));
}

#[test]
fn true_up_coverage_requires_the_complete_matching_source_calendar_year() {
    let ledger = tracker_ledger();
    let original = coverage_fixture(&ledger);
    let key = original.key.clone();
    let forms = BTreeMap::from([(key.clone(), ComparisonForm::Combined)]);
    let date = |year, month, day| Instant::from_utc(
        fpline_time::CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap();
    let run = |proof| candidate(&ledger, &forms, &BTreeMap::from([(key.clone(), proof)]));
    for covered in [
        TimeInterval::new(date(2022, 1, 1), date(2023, 1, 1)).unwrap(),
        TimeInterval::new(date(2023, 1, 1), date(2023, 7, 1)).unwrap(),
        TimeInterval::new(date(2023, 1, 2), date(2024, 1, 2)).unwrap(),
        TimeInterval::new(date(2023, 1, 1).checked_add_seconds(1).unwrap(),
            date(2024, 1, 1).checked_add_seconds(1).unwrap()).unwrap(),
        TimeInterval::new(date(2023, 1, 1), date(2024, 1, 1).checked_add_seconds(60).unwrap()).unwrap(),
        TimeInterval::new(date(2023, 1, 1).checked_add_seconds(15 * 3600).unwrap(),
            date(2024, 1, 1).checked_add_seconds(15 * 3600).unwrap()).unwrap(),
    ] {
        let mut proof = original.clone();
        proof.covered = covered;
        assert_eq!(run(proof), Err(RetentionError::SourceMismatch));
    }
    // Preserve the source owner's admitted civil offset instead of substituting UTC.
    let mut proof = original;
    proof.covered = TimeInterval::new(date(2023, 1, 1).checked_add_seconds(5 * 3600).unwrap(),
        date(2024, 1, 1).checked_add_seconds(5 * 3600).unwrap()).unwrap();
    assert_eq!(first(&run(proof).unwrap()).disposition,
        Disposition::Accounted(AccountedCause::TrackerItem));
}
