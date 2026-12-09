//! Population accounting over the actual Page 700 calculator. All admitted
//! filings and witnesses here are synthetic; these are not production gates.
mod common;
use common::*;
use fpline_claim::*;
use fpline_cos::*;
use fpline_money::{Ccy, Money};
use fpline_time::{AvailabilityTime, LegalTime, SupportedTime, TimeEvidence, TimeSource};
use std::collections::{BTreeMap, BTreeSet};

fn spec(fixtures: &[Fixture]) -> CohortSpec {
    CohortSpec {
        candidate_revision: scope("candidate-synthetic"),
        cohort_registry_sha256: SourceSha256::parse_hex(&"a".repeat(64)).unwrap(),
        rows: fixtures.iter().enumerate().map(|(index, fixture)| CohortRowDeclaration {
            id: scope(&format!("row-{index}")), rules: fixture.rules.clone(),
            source_snapshots: fixture.selections.iter()
                .flat_map(|selection| selection.material_source_sha256s().iter().copied()).collect(),
        }).collect(),
        admission: admission(3, 0), sender: Label::public(),
    }
}
fn inputs(fixtures: &[Fixture]) -> Vec<(ScopeId, Vec<FilingSelection>)> {
    fixtures.iter().enumerate().map(|(index, fixture)|
        (scope(&format!("row-{index}")), fixture.selections.clone())).collect()
}
fn report(
    declared: &CohortDeclaration, input: &[(ScopeId, Vec<FilingSelection>)], reader: &Disclosure,
) -> CohortReport {
    visible(declared.evaluate(input, &reader.context()).unwrap()).unwrap()
}
fn projected(report: &CohortReport, reader: &Disclosure) -> CohortReportView {
    visible(report.project(&reader.context()).unwrap()).unwrap()
}

#[test]
fn missing_rows_and_complete_exceptions_stay_in_the_declared_population() {
    let mut plus_one = MINOR; plus_one[6] = 6_400;
    let mut exception = MINOR; exception[6] = 6_701;
    let fixtures = vec![
        fixture_for("C000001", 2025, MINOR),
        fixture_for("C000002", 2025, plus_one),
        fixture_for("C000003", 2025, exception),
        fixture_for("C000004", 2025, MINOR),
    ];
    let declared = CohortDeclaration::from_admitted(spec(&fixtures)).unwrap();
    let mut input = inputs(&fixtures); input.pop(); input.reverse();
    let output = report(&declared, &input, &fixtures[0].reader);
    let view = projected(&output, &fixtures[0].reader);
    assert_eq!((view.total, view.complete, view.incomplete), (4, 3, 1));
    assert_eq!((view.within_one_dollar, view.exceptions), (2, 1));
    assert_eq!(view.threshold, CohortThreshold::BelowTarget);
    assert!(view.status().require_assured().is_err());
    assert_eq!(view.rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        vec!["row-0", "row-1", "row-2", "row-3"]);
    let residuals: Vec<_> = view.rows.iter().filter_map(|row| match &row.outcome {
        CohortRowOutcome::Complete(value) => Some(value.residual().minor()),
        _ => None,
    }).collect();
    assert_eq!(residuals, vec![-100, 100, -201]);
    match &view.rows[3].outcome {
        CohortRowOutcome::Incomplete(CosError::Incomplete { missing }) => assert_eq!(missing.len(), 7),
        other => panic!("missing filer was dropped or became usable: {other:?}"),
    }
    assert!(view.rows[3].selections.is_empty());
}

#[test]
fn exact_ninety_five_percent_uses_complete_denominator_without_qualifying_assurance() {
    let fixtures: Vec<_> = (1..=21).map(|index| {
        let mut values = MINOR;
        if index == 20 { values[6] = 7_000; }
        fixture_for(&format!("C{index:06}"), 2025, values)
    }).collect();
    let declared = CohortDeclaration::from_admitted(spec(&fixtures)).unwrap();
    let mut input = inputs(&fixtures); input.pop();
    let view = projected(&report(&declared, &input, &fixtures[0].reader), &fixtures[0].reader);
    assert_eq!((view.total, view.complete, view.incomplete, view.within_one_dollar), (21, 20, 1, 19));
    assert_eq!(view.exceptions, 1);
    assert_eq!(view.threshold, CohortThreshold::MeetsTarget);
    assert!(view.status().require_assured().is_err(), "a computed threshold cannot stand in for either independent gate");
    // BD-074 Defect 1 regression: withholding one complete miss flips complete-denominator `threshold`
    // from BelowTarget (19/21) to MeetsTarget (19/20), while `declared_population_threshold()` stays
    // BelowTarget and `omission_flips_threshold()` explicitly exposes the omitted row id!
    assert_eq!(view.declared_population_threshold(), CohortThreshold::BelowTarget);
    assert!(view.omission_flips_threshold());
    assert_eq!(view.incomplete_row_ids(), vec![&scope("row-20")]);
}

#[test]
fn no_complete_filings_is_not_a_vacuous_pass() {
    let fixtures = vec![fixture()];
    let declared = CohortDeclaration::from_admitted(spec(&fixtures)).unwrap();
    let view = projected(&report(&declared, &[], &fixtures[0].reader), &fixtures[0].reader);
    assert_eq!((view.total, view.complete, view.incomplete), (1, 0, 1));
    assert_eq!((view.within_one_dollar, view.exceptions), (0, 0));
    assert_eq!(view.threshold, CohortThreshold::NoCompleteRows);
}

#[test]
fn input_and_declaration_order_do_not_change_identity_or_results() {
    let fixtures = vec![fixture_for("C000001", 2025, MINOR), fixture_for("C000002", 2025, MINOR)];
    let original = spec(&fixtures);
    let mut permuted = original.clone(); permuted.rows.reverse();
    let a = CohortDeclaration::from_admitted(original).unwrap();
    let b = CohortDeclaration::from_admitted(permuted).unwrap();
    assert_eq!(a.fingerprint(), b.fingerprint());
    let mut input = inputs(&fixtures);
    let first = projected(&report(&a, &input, &fixtures[0].reader), &fixtures[0].reader);
    input.reverse();
    for (_, selections) in &mut input { selections.reverse(); }
    let second = projected(&report(&b, &input, &fixtures[0].reader), &fixtures[0].reader);
    assert_eq!(first.fingerprint, second.fingerprint);
    assert_eq!(first.declaration_fingerprint, second.declaration_fingerprint);
    assert_eq!((first.total, first.complete, first.within_one_dollar),
        (second.total, second.complete, second.within_one_dollar));
}

#[test]
fn duplicate_or_injected_rows_cannot_change_either_denominator() {
    let fixtures = vec![fixture()];
    let declared = CohortDeclaration::from_admitted(spec(&fixtures)).unwrap();
    let mut duplicate = inputs(&fixtures); duplicate.push(duplicate[0].clone());
    assert!(matches!(visible(declared.evaluate(&duplicate, &fixtures[0].reader.context()).unwrap()),
        Err(CohortError::DuplicateInput(_))));
    let mut extra = inputs(&fixtures); extra.push((scope("unregistered"), fixtures[0].selections.clone()));
    assert!(matches!(visible(declared.evaluate(&extra, &fixtures[0].reader.context()).unwrap()),
        Err(CohortError::UndeclaredInput(_))));
    let mut duplicate_population = spec(&fixtures);
    let mut second = duplicate_population.rows[0].clone(); second.id = scope("another-row-id");
    duplicate_population.rows.push(second);
    assert!(CohortDeclaration::from_admitted(duplicate_population).is_err());
    let mut empty = spec(&fixtures); empty.rows.clear();
    assert!(CohortDeclaration::from_admitted(empty).is_err());
}

#[test]
fn source_snapshots_and_declaration_admission_are_bound_before_opening_residuals() {
    let fixtures = vec![fixture()];
    let original = spec(&fixtures);
    let old = CohortDeclaration::from_admitted(original.clone()).unwrap();
    let mut changed = original.clone();
    changed.rows[0].source_snapshots = BTreeSet::from([SourceSha256::parse_hex(&"b".repeat(64)).unwrap()]);
    let changed = CohortDeclaration::from_admitted(changed).unwrap();
    assert_ne!(old.fingerprint(), changed.fingerprint());
    assert!(matches!(visible(changed.evaluate(&inputs(&fixtures), &fixtures[0].reader.context()).unwrap()),
        Err(CohortError::SnapshotMismatch(_))));
    let mut late = original.clone(); late.admission.sequence = cut().sequence() + 1;
    assert!(matches!(CohortDeclaration::from_admitted(late), Err(CohortError::AvailabilityLookahead)));
    let mut late = original.clone();
    late.admission.available_to_decider = fpline_time::AvailabilityTime::at(time(CUT + 1));
    assert!(matches!(CohortDeclaration::from_admitted(late), Err(CohortError::AvailabilityLookahead)));
    let mut candidate = original.clone(); candidate.candidate_revision = scope("different-candidate");
    assert_ne!(old.fingerprint(), CohortDeclaration::from_admitted(candidate).unwrap().fingerprint());
    let mut registry = original;
    registry.cohort_registry_sha256 = SourceSha256::parse_hex(&"c".repeat(64)).unwrap();
    assert_ne!(old.fingerprint(), CohortDeclaration::from_admitted(registry).unwrap().fingerprint());
}

#[test]
fn pinning_only_the_winning_filing_bytes_does_not_pin_its_revision_evidence() {
    let mut fixture = fixture();
    let cell = fixture.selections[0].fact().key().cell.clone();
    let revision_bytes = SourceSha256::parse_hex(&"1a".repeat(32)).unwrap();
    let period = annual_period(2025, 0).unwrap();
    let mut facts = Vec::new();
    for (offset, minor, vintage, version) in [
        (0, MINOR[0], FilingVintage::OriginallyFiled, "original"),
        (2, MINOR[0] + 100, FilingVintage::Amended(1), "amended"),
    ] {
        let published = PUBLICATION + offset;
        let instrument = scope(&format!("synthetic-revision-{version}"));
        let issuer = RecordedIssuerAct::from_admitted(IssuerAct {
            actor: scope("synthetic-filer"), role: scope("filing-officer"), world: world(),
            at: time(published), receipt: digest(&format!("synthetic issuer {version}")),
            origin: IssuerActOrigin::Ingested,
        }, SupportedTime::at(time(published))).unwrap();
        let act = LegalFact::from_admitted_act(LegalFactSpec {
            kind: LegalKind::FilingAct, issuer: Issuer::Transporter(scope("C000001")),
            instrument: LegalInstrument { identity: instrument.clone(), version: scope(version),
                locator: "synthetic partial amendment".into() },
            act: issuer, payload: LegalPayload::clause("synthetic filing bytes".into(), source()).unwrap(),
            time: LegalTime::new(SupportedTime::at(time(published)), period,
                AvailabilityTime::at(time(published)),
                TimeEvidence::new(TimeSource::Filing, time(published), Some(0)).unwrap()),
            status: LegalStatus::Filed, retroactivity: Retroactivity::None, jurisdiction: Jurisdiction::Ica,
            record_support: None, conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance { sources: BTreeSet::from([source()]), ..RecordProvenance::default() },
            input_restrictions: BTreeMap::from([(RecordInputId::Source(source()), restrictions())]),
            confidentiality: Label::public(), rights: rights(), existence: Existence::ContentOnly,
        }, &Label::public()).unwrap();
        facts.push(FilingFact::from_admitted_act(FilingFactSpec {
            key: FilingKey { cell: cell.clone(), vintage }, world: world(), filing_id: instrument,
            value: FilingValue::money(Money::new(Ccy::Usd, minor)),
            publication_time: AvailabilityTime::at(time(published)), raw_token: (minor / 100).to_string(),
            source_sha256: source(), extraction: parser(), confidentiality: Label::public(),
            rights: rights(), existence: Existence::ContentOnly,
        }, &act, &restrictions(), &Label::public()).unwrap());
    }
    let mut revision_admission = admission(6, 0);
    revision_admission.available_to_decider = AvailabilityTime::at(time(PUBLICATION + 3));
    let revision = FilingRevision {
        predecessor: facts[0].id().clone(), successor: facts[1].id().clone(),
        source_sha256: revision_bytes, admission: revision_admission, public_proof: None,
    };
    let history = FilingHistory::from_admitted(decision_scope(), facts.into_iter().enumerate().map(|(index, fact)| {
        let mut admitted = admission(4 + u64::try_from(index).unwrap(), 0);
        admitted.available_to_decider = AvailabilityTime::at(time(PUBLICATION + 2));
        AdmittedFilingFact { fact, admission: admitted, public_proof: None }
    }).collect(), vec![revision], vec![]).unwrap();
    fixture.selections[0] = visible(history.project(&FilingQuery {
        cell, policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(CUT))), cut: cut(),
        parser: parser(), mode: FilingReadMode::Operational, require_fact: None,
    }, &fixture.reader.context()).unwrap()).unwrap();
    assert_eq!(fixture.selections[0].fact().key().vintage, FilingVintage::Amended(1));
    assert_eq!(fixture.selections[0].material_source_sha256s(), &BTreeSet::from([source(), revision_bytes]));

    let fixtures = vec![fixture];
    let complete_spec = spec(&fixtures);
    let mut final_fact_only = complete_spec.clone();
    final_fact_only.rows[0].source_snapshots = fixtures[0].selections.iter()
        .map(|selection| selection.fact().source_sha256()).collect();
    assert_eq!(final_fact_only.rows[0].source_snapshots, BTreeSet::from([source()]));
    let incomplete_pins = CohortDeclaration::from_admitted(final_fact_only).unwrap();
    assert!(matches!(visible(incomplete_pins.evaluate(&inputs(&fixtures), &fixtures[0].reader.context()).unwrap()),
        Err(CohortError::SnapshotMismatch(row)) if row == scope("row-0")),
        "a winning raw value does not pin the source that selected its issuer vintage");

    let all_pins = CohortDeclaration::from_admitted(complete_spec).unwrap();
    let view = projected(&report(&all_pins, &inputs(&fixtures), &fixtures[0].reader), &fixtures[0].reader);
    assert_eq!((view.total, view.complete, view.within_one_dollar), (1, 1, 1));
    match &view.rows[0].outcome {
        CohortRowOutcome::Complete(value) => assert_eq!(value.residual().minor(), 0),
        other => panic!("fully pinned partial amendment should calculate: {other:?}"),
    }
}

#[test]
fn counts_exceptions_and_errors_are_rechecked_after_access_revocation() {
    let fixtures = vec![fixture()];
    let declared = CohortDeclaration::from_admitted(spec(&fixtures)).unwrap();
    let output = report(&declared, &inputs(&fixtures), &fixtures[0].reader);
    let denied = DisclosurePolicy::new(2, vec![(world(), Label::public())], vec![], vec![]).unwrap();
    let context = ViewContext {
        viewer: &fixtures[0].reader.viewer, policy: &denied, usage: &fixtures[0].reader.usage,
    };
    assert!(matches!(output.project(&context).unwrap(), Projected::NotFound));
    let injected = vec![(scope("unregistered"), fixtures[0].selections.clone())];
    assert!(matches!(declared.evaluate(&injected, &context).unwrap(), Projected::NotFound),
        "row diagnostics must not reveal information before the aggregate guard");
}

#[test]
fn mapping_and_declaration_restrictions_protect_all_missing_diagnostics() {
    let fixtures = vec![fixture()];
    let mut protected = spec(&fixtures);
    protected.admission.restrictions.label = Label::new([Restriction::Ceii(scope("special-purpose"))]).unwrap();
    let declared = CohortDeclaration::from_admitted(protected).unwrap();
    assert!(matches!(declared.evaluate(&[], &fixtures[0].reader.context()).unwrap(), Projected::NotFound));
}
