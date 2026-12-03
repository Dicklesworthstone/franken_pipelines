//! Synthetic 2018–2020 panel with real FilingHistory selection and 2021 cuts.
//! No fixture here authenticates a historical Monchy exception or source capture.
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
use common::{digest, energy, interval, scope, time};
use filing_common as fc;
use fpline_claim::boundary_coverage::*;
use fpline_claim::filing_quarters::*;
use fpline_claim::*;
use fpline_regscreen::cross_schedule_fuel::*;
use fpline_time::{AvailabilityTime, CivilDate, TimeInterval};
use fpline_units::{Digest, Rational, constants};
use quarter_common as qc;
use std::collections::{BTreeMap, BTreeSet};

const PUBLISHED: i64 = 1_612_137_600; // 2021-02-01 UTC, after the complete panel.
fn cut() -> QueryCut {
    records_common::known(10, PUBLISHED + 86_400)
}
fn policy() -> FilingVintagePolicy {
    FilingVintagePolicy::LatestAsKnownAt(cut().at())
}
fn cer_source(revised: bool) -> SourceSha256 {
    SourceSha256::parse_hex(if revised {
        "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"
    } else {
        "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"
    })
    .unwrap()
}
fn cer_right(revised: bool) -> SourceRights {
    SourceRights {
        source: Digest::from_bytes(*cer_source(revised).as_bytes()),
        terms: digest("synthetic Monchy capture terms"),
    }
}
fn admission(rights: impl IntoIterator<Item = SourceRights>) -> FilingAdmission {
    FilingAdmission {
        sequence: 1,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(time(PUBLISHED)),
        witness: digest("synthetic Monchy 2021 admission"),
        restrictions: SourceRestrictions {
            label: Label::public(),
            rights: RightsManifest::new(rights).unwrap(),
        },
    }
}
fn reader() -> records_common::Disclosure {
    let mut reader = bc::reader_with_sources([cer_right(false), cer_right(true)]);
    reader.viewer = ViewerContext::from_resolved(
        fc::world(),
        Recipient::Principal(scope("reviewer")),
        scope("fixture"),
        cut().at(),
    );
    let validity = interval(PUBLISHED - 86_400, PUBLISHED + 7 * 86_400);
    let grants = reader
        .usage
        .sources
        .iter()
        .enumerate()
        .map(|(index, (source, used))| RightsGrant {
            id: scope(&format!("monchy-2021-source-{index}")),
            source: *source,
            world: fc::world(),
            recipients: [reader.viewer.recipient().clone()].into(),
            purposes: [scope("fixture")].into(),
            venues: [reader.usage.venue.clone()].into(),
            forms: [DisclosureForm::TypedValue, DisclosureForm::FreeText].into(),
            fields: used.fields.clone(),
            byte_objects: BTreeSet::new(),
            reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(),
            validity,
        })
        .collect();
    reader.policy = DisclosurePolicy::new(
        1,
        vec![(fc::world(), Label::public())],
        vec![EntitlementGrant {
            id: scope("monchy-2021-internal"),
            principal: scope("reviewer"),
            world: fc::world(),
            compartments: Label::new([Restriction::Internal]).unwrap(),
            purposes: [scope("fixture")].into(),
            access: EntitlementAccess::Content,
            validity,
        }],
        grants,
    )
    .unwrap();
    reader
}

fn receipts(form: FilingForm, period: TimeInterval) -> FilingQuarterSource {
    let value = bc::days(period) * 10;
    let (mut spec, _) = fc::fixture(value, FilingVintage::OriginallyFiled, PUBLISHED);
    let mut cell = fc::cell("520", "16");
    cell.form = form;
    cell.period = FilingPeriod::Duration(period);
    let admission = admission([qc::rights()]);
    let mut act_spec = fc::act_spec(PUBLISHED);
    act_spec.input_restrictions = BTreeMap::from([(
        RecordInputId::Source(fc::source()),
        admission.restrictions.clone(),
    )]);
    let act = LegalFact::from_admitted_act(act_spec, &Label::public()).unwrap();
    spec.key.cell = cell.clone();
    spec.rights = admission.restrictions.rights.clone();
    let fact = FilingFact::from_admitted_act(spec, &act, &admission.restrictions, &Label::public())
        .unwrap();
    let history = FilingHistory::from_admitted(
        qc::decision(),
        vec![AdmittedFilingFact {
            fact,
            admission,
            public_proof: None,
        }],
        vec![],
        vec![],
    )
    .unwrap();
    let query = FilingQuery {
        cell: cell.clone(),
        policy: Some(policy()),
        cut: cut(),
        parser: fc::parser("v1"),
        mode: FilingReadMode::Operational,
        require_fact: None,
    };
    let reader = reader();
    let Projected::Visible(Ok(selected)) = history.project(&query, &reader.context()).unwrap()
    else {
        panic!("expected actual 2021 FilingHistory selection");
    };
    let binding = FilingQuarterBinding {
        cell,
        extraction: fc::parser("v1"),
        source_sha256s: selected.material_source_sha256s().clone(),
        expected_fact: Some(selected.fact().id().clone()),
    };
    FilingQuarterSource {
        binding,
        selected: Some(selected),
    }
}

fn panel() -> BoundaryCoverageRequest {
    let mut request = bc::request();
    request.last_complete_year = 2020;
    request.cut = cut();
    request.policy = policy();
    request.admission = admission([qc::rights()]);
    request.series_key.point = "Monchy".into();
    request.series.key = request.series_key.clone();
    request.series.cut = cut();
    request.series.publication = AvailabilityTime::at(time(PUBLISHED));
    request.series.retrieved_at = time(PUBLISHED);
    request.series.admission = admission([cer_right(false)]);
    request.series.selection_digest = digest("synthetic Monchy CER revision 1");
    request.series.material_sequence = request.series.admission.sequence;
    request.series.material_availability = request.series.admission.available_to_decider;
    request.series.material_witnesses = [request.series.admission.witness].into();
    request.series.sources = [cer_source(false)].into();
    request.series.heat_basis = BoundaryHeatBasis::Fixed {
        gigajoules_per_thousand_cubic_metres: Rational::new(189, 5).unwrap(),
        source: cer_source(false),
    };
    request.series.days.clear();
    request.annual_receipts.clear();
    request.quarterly_receipts.clear();
    let mut date = CivilDate::new(2018, 1, 1).unwrap();
    while date < CivilDate::new(2021, 1, 1).unwrap() {
        request.series.days.push(BoundaryEnergyDay {
            date,
            energy_gj: Some(
                constants::dth_it_gigajoules()
                    .checked_mul(Rational::new(103, 10).unwrap())
                    .unwrap(),
            ),
            source: cer_source(false),
            locator: format!("synthetic Monchy revision 1, row {date}"),
        });
        date = date.checked_add_days(1).unwrap();
    }
    for year in 2018..=2020 {
        request.annual_receipts.insert(
            year,
            receipts(FilingForm::Form2, filing_ytd_period(year, 4, 0).unwrap()),
        );
        for quarter in 1..=4 {
            let mut contract = qc::contract("16");
            contract.year = year;
            contract.cut = cut();
            contract.policy = policy();
            contract.admission = admission([qc::rights()]);
            let form = if quarter == 4 {
                FilingForm::Form2
            } else {
                FilingForm::Form3Q
            };
            request.quarterly_receipts.insert(
                (year, quarter),
                FilingQuarterRequest {
                    contract,
                    quarter,
                    inputs: FilingQuarterInputs::Direct(receipts(
                        form,
                        filing_quarter_period(year, quarter, 0).unwrap(),
                    )),
                },
            );
        }
    }
    let mut bound = bc::bound(&request, Rational::new(1, 100).unwrap());
    bound.admission = admission([bc::heat_rights()]);
    request.adverse_heat = Some(bound);
    request
}
fn coverage(request: &BoundaryCoverageRequest) -> BoundaryCoverageView {
    match request
        .project(&Label::public(), &reader().context())
        .unwrap()
    {
        Projected::Visible(Ok(view)) => view,
        other => panic!("expected complete synthetic Monchy panel: {other:?}"),
    }
}
fn fixture() -> (CrossScheduleSnapshot, CerComparisonInputs) {
    let boundary = panel();
    let annual = boundary.annual_receipts[&2020].selected.as_ref().unwrap();
    assert_eq!(annual.cut(), &cut());
    let screen = CrossScheduleSnapshot {
        id: scope("synthetic-monchy-exception-review"),
        mapping_source: fc::source(),
        tolerance_source: fc::source(),
        admission: admission([qc::rights()]),
        decision: boundary.decision.clone(),
        cut: cut(),
        policy: policy(),
        reporting_utc_offset_seconds: 0,
        energy_basis: energy(1).basis_row().clone(),
        cases: vec![CrossScheduleCase {
            key: FuelCaseKey {
                cid: boundary.cid.clone(),
                year: 2020,
                system: boundary.system.clone(),
            },
            system: FuelSystemScope::LegacyPageLines,
            family: FilingQuarterFamily::GasForm2,
            vintage: FilingVintage::OriginallyFiled,
            annual_filing_id: annual.fact().filing_id().clone(),
            annual_source: annual.fact().source_sha256(),
            station_fuel: None,
            annual_quarters: vec![],
            peak_day: None,
        }],
    };
    let day = boundary
        .series
        .days
        .iter()
        .find(|day| day.date == CivilDate::new(2020, 4, 5).unwrap())
        .unwrap();
    let explanation = CerExplanation {
        cause: CerExplanationCause::Monchy2020Exception,
        boundary_fingerprint: coverage(&boundary).fingerprint(),
        source: fc::source(),
        locator: "synthetic exception roster: Monchy 2020-04-05, exact revision 1".into(),
        admission: admission([qc::rights()]),
        affected_days: BTreeMap::from([(
            day.date,
            CerDayCitation {
                source: day.source,
                locator: day.locator.clone(),
            },
        )]),
    };
    (
        screen,
        CerComparisonInputs {
            boundary,
            explanations: BTreeMap::from([
                (BoundaryWindowKey::Annual(2020), explanation.clone()),
                (q(2), explanation),
            ]),
        },
    )
}
fn q(quarter: u8) -> BoundaryWindowKey {
    BoundaryWindowKey::Quarter {
        year: 2020,
        quarter,
    }
}
fn project(screen: &CrossScheduleSnapshot, input: CerComparisonInputs) -> CerComparison {
    let key = screen.cases[0].key.clone();
    match screen
        .project_with_cer(
            &BTreeMap::from([(key.clone(), input)]),
            &Label::public(),
            &reader().context(),
        )
        .unwrap()
    {
        Projected::Visible(Ok(view)) => view.cases[&key].cer_comparison.clone(),
        other => panic!("expected authorized synthetic screen: {other:?}"),
    }
}
fn compared(screen: &CrossScheduleSnapshot, input: CerComparisonInputs) -> CerComparisonView {
    match project(screen, input) {
        CerComparison::Compared(view) => *view,
        other => panic!("expected comparison: {other:?}"),
    }
}

#[test]
fn dated_monchy_exception_explains_only_its_annual_and_actual_quarter_window() {
    let (screen, input) = fixture();
    let view = compared(&screen, input);
    assert_eq!(view.coverage.windows().len(), 15);
    assert_eq!(view.coverage.state(), BoundaryState::Qualified);
    for key in [BoundaryWindowKey::Annual(2020), q(2)] {
        let window = &view.windows[&key];
        assert_eq!(
            window.boundary.share(),
            Some(Rational::new(103, 100).unwrap())
        );
        assert_eq!(
            window.discrepancy_threshold,
            Some(Rational::new(101, 100).unwrap())
        );
        assert_eq!(
            window.class,
            CerWindowClass::Explained(CerExplanationCause::Monchy2020Exception)
        );
    }
    assert_eq!(
        view.windows[&BoundaryWindowKey::Annual(2020)].delta_dth,
        Some(Rational::new(549, 5).unwrap())
    );
    for quarter in [1, 3, 4] {
        assert_eq!(
            view.windows[&q(quarter)].class,
            CerWindowClass::IssuerDiscrepancy
        );
    }
}

#[test]
fn wrong_raw_source_locator_or_adjacent_quarter_cannot_reuse_a_monchy_exception() {
    let (screen, input) = fixture();
    for mutation in 0..3 {
        let mut changed = input.clone();
        match mutation {
            0 => {
                changed
                    .explanations
                    .get_mut(&q(2))
                    .unwrap()
                    .affected_days
                    .values_mut()
                    .next()
                    .unwrap()
                    .source = fc::source()
            }
            1 => changed
                .explanations
                .get_mut(&q(2))
                .unwrap()
                .affected_days
                .values_mut()
                .next()
                .unwrap()
                .locator
                .push_str(" wrong row"),
            _ => {
                let explanation = changed.explanations.remove(&q(2)).unwrap();
                changed.explanations.insert(q(3), explanation);
            }
        }
        assert_eq!(
            project(&screen, changed),
            CerComparison::Refused(CrossScheduleError::CerSupportMismatch)
        );
    }
}

#[test]
fn numerically_identical_revision_requires_both_new_result_identity_and_new_row_citations() {
    let (screen, input) = fixture();
    let original = coverage(&input.boundary);
    let mut revised = input;
    let series = &mut revised.boundary.series;
    series.selection_digest = digest("synthetic Monchy CER revision 2");
    series.sources.insert(cer_source(true));
    series.admission = admission([cer_right(false), cer_right(true)]);
    series.admission.sequence = 2;
    series.admission.witness = digest("synthetic Monchy revision 2 receipt");
    series.material_sequence = 2;
    series.material_witnesses.insert(series.admission.witness);
    for day in &mut series.days {
        day.source = cer_source(true);
        day.locator = format!("synthetic Monchy revision 2, row {}", day.date);
    }
    // Re-admit the independent bound for this exact revision before isolating
    // stale explanation identity and citations. The old bound cannot be reused.
    let mut bound = bc::bound(&revised.boundary, Rational::new(1, 100).unwrap());
    bound.admission = admission([bc::heat_rights()]);
    bound.admission.sequence = 3;
    bound.admission.witness = digest("synthetic Monchy revision 2 independent heat admission");
    revised.boundary.adverse_heat = Some(bound);
    let current = coverage(&revised.boundary);
    assert_ne!(current.fingerprint(), original.fingerprint());
    assert_eq!(
        current.windows()[&q(2)].share(),
        original.windows()[&q(2)].share()
    );
    assert_eq!(
        project(&screen, revised.clone()),
        CerComparison::Refused(CrossScheduleError::CerSupportMismatch)
    );
    for explanation in revised.explanations.values_mut() {
        explanation.boundary_fingerprint = current.fingerprint();
    }
    // Prior revision rights remain valid; exact raw rows, rather than grants or
    // equal numbers, must reject these stale citations after identity rebinding.
    assert_eq!(
        project(&screen, revised.clone()),
        CerComparison::Refused(CrossScheduleError::CerSupportMismatch)
    );
    for explanation in revised.explanations.values_mut() {
        for (date, citation) in &mut explanation.affected_days {
            let day = revised
                .boundary
                .series
                .days
                .iter()
                .find(|day| day.date == *date)
                .unwrap();
            *citation = CerDayCitation {
                source: day.source,
                locator: day.locator.clone(),
            };
        }
    }
    assert_eq!(
        compared(&screen, revised).windows[&q(2)].class,
        CerWindowClass::Explained(CerExplanationCause::Monchy2020Exception)
    );
}
