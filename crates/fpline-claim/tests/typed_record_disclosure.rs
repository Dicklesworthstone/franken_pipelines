//! Actual full-record reads cannot borrow a narrower delivery-form grant.
//! Synthetic sources exercise the real record/history/Reported projections;
//! they do not authenticate production grants or qualify a disclosure gate.
mod common;
mod filing_common;
mod records_common;

use common::{digest, energy, interval, request, scope, time};
use filing_common as fc;
use fpline_claim::*;
use fpline_time::{AvailabilityTime, SupportedTime, TimeEvidence, TimeSource};
use fpline_units::{Rational, Registry, WorldId};
use records_common::{Disclosure, descriptor, disclosure, known, legal_spec, numeric, version};
use std::collections::BTreeSet;

fn source() -> SourceRights {
    SourceRights { source: digest("typed-record-source"), terms: digest("typed-record-terms") }
}
fn rights() -> RightsManifest { RightsManifest::new([source()]).unwrap() }
fn reader(forms: &[DisclosureForm], actual: DisclosureForm) -> Disclosure {
    let mut reader = disclosure(&fc::world(), false);
    let grant = RightsGrant {
        id: scope("typed-record-grant"), source: source(), world: fc::world(),
        recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
        purposes: BTreeSet::from([reader.viewer.purpose().clone()]),
        venues: BTreeSet::from([reader.usage.venue.clone()]),
        forms: forms.iter().copied().collect(), fields: BTreeSet::new(),
        byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
        required_conditions: BTreeSet::new(), validity: interval(0, 2000),
    };
    reader.policy = DisclosurePolicy::new(2, vec![(fc::world(), Label::public())],
        vec![], vec![grant]).unwrap();
    reader.usage.form = actual;
    reader.usage.sources.insert(source(), SourceUse::default());
    reader
}
fn claim(label: Label, existence: Existence) -> Claim {
    let mut inputs = records_common::source_restrictions(label);
    for restriction in inputs.values_mut() { restriction.rights = rights(); }
    let mut descriptor = descriptor();
    descriptor.existence = existence;
    Claim::from_numeric(numeric(123, Meaning::Other, "typed-record-canary", ViewDecision::Visible),
        descriptor, inputs, &Label::public()).unwrap()
}
fn legal(label: Label, existence: Existence) -> LegalFact {
    let mut spec = legal_spec(&fc::world(), 10, LegalStatus::Final { judicial_review_pending: false });
    spec.confidentiality = label;
    spec.existence = existence;
    spec.rights = rights();
    LegalFact::from_admitted_act(spec, &Label::public()).unwrap()
}
fn filing(label: Label, existence: Existence) -> FilingFact {
    let (mut spec, _) = fc::fixture(123, FilingVintage::OriginallyFiled, 11);
    let mut act_spec = fc::act_spec(11);
    act_spec.existence = existence.clone();
    let act = LegalFact::from_admitted_act(act_spec, &Label::public()).unwrap();
    spec.confidentiality = label;
    spec.existence = existence;
    spec.rights = rights();
    fc::build(spec, &act)
}
fn admission() -> FilingAdmission {
    FilingAdmission {
        sequence: 1, ordinal: 0, available_to_decider: AvailabilityTime::at(time(11)),
        witness: digest("typed-record-admission"), restrictions: fc::restrictions(),
    }
}
fn history(fact: FilingFact) -> FilingHistory {
    FilingHistory::from_admitted(FilingDecisionScope {
        world: fc::world(), context: scope("filing-context"), principal: scope("original-decider"),
        observation_policy: digest("original observation policy"),
    }, vec![AdmittedFilingFact { fact, admission: admission(), public_proof: None }],
        vec![], vec![]).unwrap()
}
fn query() -> FilingQuery {
    FilingQuery {
        cell: fc::cell("520", "synthetic-receipts"),
        policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(1000))),
        cut: known(10, 1000), parser: fc::parser("v1"),
        mode: FilingReadMode::Operational, require_fact: None,
    }
}
fn timing() -> FilingClaimTiming {
    FilingClaimTiming {
        collection_time: SupportedTime::at(time(12)),
        record_time: TimeEvidence::new(TimeSource::Filing, time(14), Some(0)).unwrap(),
        validity: interval(0, 2000), review_by: None,
    }
}
fn total(selected: &FilingSelection) -> FilingIntervalTotalAdmission {
    let mut admitted = admission();
    admitted.sequence = 2;
    admitted.witness = digest("typed-record-total-interpretation");
    FilingIntervalTotalAdmission { fact: selected.fact().id().clone(), admission: admitted }
}
fn visible<T, E>(result: Result<Projected<Result<T, E>>, ClaimError>) -> T {
    match result {
        Ok(Projected::Visible(Ok(value))) => value,
        _ => panic!("expected an authorized typed value"),
    }
}
fn refusal<T, E>(result: Result<Projected<Result<T, E>>, ClaimError>, expected: u16,
    code: fn(&E) -> Option<u16>) {
    match result {
        Err(ClaimError::Refused(error)) => assert_eq!(error.code.number(), expected),
        Ok(Projected::Visible(Err(error))) => assert_eq!(code(&error), Some(expected)),
        _ => panic!("projection released a value or returned the wrong suppression class"),
    }
}
fn not_found<T, E>(result: Result<Projected<Result<T, E>>, ClaimError>) {
    match result {
        Ok(projected @ Projected::NotFound) => {
            assert_eq!(projected.suppressed_json().as_deref(), Some("{\"t\":\"not_found\"}"));
            assert_eq!(projected.timing_class(), ProjectionTimingClass::Unavailable);
        }
        _ => panic!("hidden or wrong-world data changed the absence result"),
    }
}

#[test]
fn narrower_grants_cannot_release_claim_legal_or_filing_record_contents() {
    let claim = claim(Label::public(), Existence::ContentOnly);
    let legal = legal(Label::public(), Existence::ContentOnly);
    let filing = filing(Label::public(), Existence::ContentOnly);
    for form in [DisclosureForm::Identifier, DisclosureForm::Log, DisclosureForm::Artifact,
        DisclosureForm::FreeText, DisclosureForm::JobMetadata, DisclosureForm::Receipt,
        DisclosureForm::WorldChallenge] {
        let reader = reader(&[form], form);
        refusal(claim.project(&reader.context(), &request(Meaning::Other, Meaning::Other)),
            344, RecordError::refusal_code);
        refusal(legal.project(&reader.context()), 344, RecordError::refusal_code);
        refusal(filing.project(&reader.context()), 344, RecordError::refusal_code);
    }
    // Declaring the correct form also cannot enlarge an Identifier/Log grant.
    for allowed in [DisclosureForm::Identifier, DisclosureForm::Log] {
        let reader = reader(&[allowed], DisclosureForm::TypedValue);
        refusal(claim.project(&reader.context(), &request(Meaning::Other, Meaning::Other)),
            344, RecordError::refusal_code);
        refusal(legal.project(&reader.context()), 344, RecordError::refusal_code);
        refusal(filing.project(&reader.context()), 344, RecordError::refusal_code);
    }
    let reader = reader(&[DisclosureForm::TypedValue], DisclosureForm::TypedValue);
    assert_eq!(visible(legal.project(&reader.context())).id(), legal.id());
    assert_eq!(fc::amount(&visible(filing.project(&reader.context()))), 123);
    match visible(claim.project(&reader.context(), &request(Meaning::Other, Meaning::Other))) {
        Rendered::Value { value, .. } => assert_eq!(value.values().values().copied().collect::<Vec<_>>(),
            vec![Rational::from_integer(123)]),
        _ => panic!("authorized current Claim lost its value"),
    }
}

#[test]
fn histories_and_reported_conversion_recheck_their_actual_typed_form() {
    let legal = legal(Label::public(), Existence::ContentOnly);
    let legal_history = LegalHistory::from_admitted(vec![version(legal, 1, 11)]).unwrap();
    let filing_history = history(filing(Label::public(), Existence::ContentOnly));
    let typed = reader(&[DisclosureForm::TypedValue], DisclosureForm::TypedValue);
    let selected = visible(filing_history.project(&query(), &typed.context()));
    let total = total(&selected);
    let units = Registry::new(vec![energy(0).basis_row().clone()], vec![]).unwrap();
    // The earlier successful selection grants no continuing use under another
    // form: both numerical conversion and full Claim conversion recheck it.
    for form in [DisclosureForm::Identifier, DisclosureForm::Log] {
        let reader = reader(&[form], form);
        refusal(legal_history.project_at(&fc::world(), time(150), &known(10, 1000), &reader.context()),
            344, RecordError::refusal_code);
        refusal(legal_history.project_interval(&fc::world(), interval(100, 200), &known(10, 1000), &reader.context()),
            344, RecordError::refusal_code);
        refusal(filing_history.project(&query(), &reader.context()), 344, FilingQueryError::refusal_code);
        refusal(selected.project_reported_numeric(&timing(), &total, &units, &reader.context()),
            344, FilingQueryError::refusal_code);
        refusal(selected.project_reported_claim(&timing(), &total, &units, &reader.context()),
            344, FilingQueryError::refusal_code);
    }
    assert_eq!(visible(legal_history.project_interval(&fc::world(), interval(100, 200),
        &known(10, 1000), &typed.context())).segments().len(), 1);
    let claim = visible(selected.project_reported_claim(&timing(), &total, &units, &typed.context()));
    assert!(claim.verify_identity());
}

#[test]
fn combined_regulatory_calculation_rejects_narrow_forms_before_its_callback() {
    let typed = reader(&[DisclosureForm::TypedValue], DisclosureForm::TypedValue);
    let legal_history = LegalHistory::from_admitted(vec![version(
        legal(Label::public(), Existence::ContentOnly), 1, 11)]).unwrap();
    let legal = visible(legal_history.project_interval(&fc::world(), interval(100, 200),
        &known(10, 1000), &typed.context()));
    let filing_history = history(filing(Label::public(), Existence::ContentOnly));
    let filing = visible(filing_history.project(&query(), &typed.context()));
    for form in [DisclosureForm::Identifier, DisclosureForm::Log] {
        let reader = reader(&[form], form);
        let ran = std::cell::Cell::new(false);
        refusal(project_regulatory_calculation(&fc::world(), &[&legal], &[&filing], &[],
            &Label::public(), &reader.context(), || {
                ran.set(true);
                Ok::<_, RecordError>(fc::amount(filing.fact()))
            }), 344, RecordError::refusal_code);
        assert!(!ran.get());
    }
    assert_eq!(visible(project_regulatory_calculation(&fc::world(), &[&legal], &[&filing],
        &[], &Label::public(), &typed.context(), || Ok::<_, RecordError>(fc::amount(filing.fact())))), 123);
}

#[test]
fn hidden_and_wrong_world_records_stay_absent_before_form_diagnostics() {
    let label = Label::new([Restriction::Internal]).unwrap();
    let claim = claim(label.clone(), Existence::ContentOnly);
    let legal = legal(label.clone(), Existence::ContentOnly);
    let filing = filing(label, Existence::ContentOnly);
    let legal_history = LegalHistory::from_admitted(vec![version(legal.clone(), 1, 11)]).unwrap();
    let filing_history = history(filing.clone());
    let mut reader = reader(&[DisclosureForm::Identifier], DisclosureForm::Identifier);
    for wrong_world in [false, true] {
        if wrong_world {
            reader.viewer = ViewerContext::from_resolved(WorldId::parse("shp.otherworld").unwrap(),
                reader.viewer.recipient().clone(), reader.viewer.purpose().clone(), reader.viewer.at());
        }
        not_found(claim.project(&reader.context(), &request(Meaning::Other, Meaning::Other)));
        not_found(legal.project(&reader.context()));
        not_found(filing.project(&reader.context()));
        not_found(legal_history.project_at(&fc::world(), time(150), &known(10, 1000), &reader.context()));
        not_found(legal_history.project_interval(&fc::world(), interval(100, 200), &known(10, 1000), &reader.context()));
        not_found(filing_history.project(&query(), &reader.context()));
    }
}

#[test]
fn existence_only_views_keep_their_digest_only_redaction() {
    let label = Label::new([Restriction::Internal]).unwrap();
    let claim = claim(label.clone(), Existence::Under(Label::public()));
    let legal = legal(label.clone(), Existence::Under(Label::public()));
    let filing = filing(label, Existence::Under(Label::public()));
    let reader = reader(&[DisclosureForm::Identifier], DisclosureForm::Identifier);
    let outputs = [
        claim.project(&reader.context(), &request(Meaning::Other, Meaning::Other)).unwrap().suppressed_json(),
        legal.project(&reader.context()).unwrap().suppressed_json(),
        filing.project(&reader.context()).unwrap().suppressed_json(),
    ];
    for output in outputs {
        let output = output.expect("an existence-only read must stay suppressed");
        assert!(output.starts_with("{\"t\":\"redacted\""));
        assert!(!output.contains("typed-record-canary"));
        assert!(!output.contains("C000001"));
        assert!(!output.contains("synthetic"));
    }
}

#[test]
fn public_naming_keeps_precedence_over_a_wrong_form() {
    // No source grant is needed for these public synthetic records. The result
    // must still be the naming refusal, never a full typed or archive payload.
    let legal = LegalFact::from_admitted_act(legal_spec(&fc::world(), 10,
        LegalStatus::Final { judicial_review_pending: false }), &Label::public()).unwrap();
    let filing = fc::make_fact(123, FilingVintage::OriginallyFiled, 11);
    for form in [DisclosureForm::PublicLeaderboard, DisclosureForm::PublicReplay,
        DisclosureForm::RobotDocs, DisclosureForm::UnnamedPublication] {
        let mut reader = disclosure(&fc::world(), false);
        reader.usage.form = form;
        refusal(legal.project(&reader.context()), 346, RecordError::refusal_code);
        refusal(filing.project(&reader.context()), 346, RecordError::refusal_code);
    }
}
