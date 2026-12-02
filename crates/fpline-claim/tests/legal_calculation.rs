//! Current disclosure over actual LegalHistory interval selections. These
//! synthetic admitted histories are not official tariff or issuer oracles.
mod common;
mod records_common;

use common::{digest, interval, scope, time};
use fpline_claim::*;
use fpline_time::{AvailabilityTime, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::WorldId;
use records_common::{Disclosure, disclosure, known, legal_spec, version, visible};
use std::cell::Cell;
use std::collections::BTreeSet;

fn world() -> WorldId { WorldId::parse("shp.legalcalculation").unwrap() }
fn internal() -> Label { Label::new([Restriction::Internal]).unwrap() }
fn source(name: &str) -> SourceRights {
    SourceRights { source: digest(name), terms: digest(&format!("terms {name}")) }
}
fn restrictions(source: SourceRights) -> SourceRestrictions {
    SourceRestrictions { label: Label::public(), rights: RightsManifest::new([source]).unwrap() }
}
fn reader(internal_access: bool, sources: &[SourceRights]) -> Disclosure {
    let mut result = disclosure(&world(), internal_access);
    let entitlements = if internal_access { vec![EntitlementGrant {
        id: scope("legal-calculation-internal"), principal: scope("reviewer"), world: world(),
        compartments: internal(), purposes: BTreeSet::from([scope("fixture")]),
        access: EntitlementAccess::Content, validity: interval(0, 2000),
    }] } else { vec![] };
    let grants = sources.iter().enumerate().map(|(index, source)| {
        result.usage.sources.insert(*source, SourceUse::default());
        RightsGrant {
            id: scope(&format!("legal-calculation-rights-{index}")), source: *source,
            world: world(), recipients: BTreeSet::from([result.viewer.recipient().clone()]),
            purposes: BTreeSet::from([result.viewer.purpose().clone()]),
            venues: BTreeSet::from([result.usage.venue.clone()]),
            forms: BTreeSet::from([DisclosureForm::TypedValue]), fields: BTreeSet::new(),
            byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(), validity: interval(0, 2000),
        }
    }).collect();
    result.policy = DisclosurePolicy::new(2, vec![(world(), Label::public())], entitlements, grants).unwrap();
    result
}
fn spec(at: i64, span: TimeInterval) -> LegalFactSpec {
    let mut spec = legal_spec(&world(), at, LegalStatus::Final { judicial_review_pending: false });
    spec.time = LegalTime::new(SupportedTime::at(time(at)), span,
        AvailabilityTime::at(time(at + 1)),
        TimeEvidence::new(TimeSource::Filing, time(at + 1), Some(0)).unwrap());
    spec
}
fn select(history: &LegalHistory, reader: &Disclosure) -> LegalIntervalSelection {
    visible(history.project_interval(&world(), interval(100, 200), &known(3, 40),
        &reader.context()).unwrap()).unwrap()
}
fn public_selection() -> LegalIntervalSelection {
    let fact = LegalFact::from_admitted_act(spec(5, interval(100, 200)), &Label::public()).unwrap();
    let history = LegalHistory::from_admitted(vec![version(fact, 1, 6)]).unwrap();
    select(&history, &reader(false, &[]))
}

/// The correction removes A from [100,200) and moves its own payload to
/// [200,300). An independently admitted public C then wins [100,200). A and B
/// are still consumed selection evidence, though neither payload is returned.
fn nonwinning_revision(
    ancestor_label: Label, revision_rights: RightsManifest,
) -> (LegalHistory, LegalFact, LegalFactId, LegalFactId) {
    let mut original = spec(10, interval(100, 200));
    original.confidentiality = ancestor_label;
    let a = LegalFact::from_admitted_act(original, &Label::public()).unwrap();
    let mut correction = spec(20, interval(200, 300));
    correction.rights = revision_rights;
    let b = LegalFact::supersede(&a, correction, LegalChange::Correction,
        BTreeSet::new(), &Label::public()).unwrap();
    let c = LegalFact::from_admitted_act(spec(30, interval(100, 200)), &Label::public()).unwrap();
    let history = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11),
        version(b.clone(), 2, 21), version(c.clone(), 3, 31)]).unwrap();
    (history, c, a.id(), b.id())
}
fn evaluate(
    selections: &[&LegalIntervalSelection], extra: &[&SourceRestrictions], sender: &Label,
    reader: &Disclosure, ran: &Cell<bool>,
) -> Result<Projected<Result<Vec<LegalFactId>, RecordError>>, ClaimError> {
    project_legal_calculation(&world(), selections, extra, sender, &reader.context(), || {
        ran.set(true);
        Ok(selections.iter().flat_map(|selection| selection.segments().iter()
            .map(|segment| segment.view().id())).collect())
    })
}

#[test]
fn a_public_winner_does_not_erase_hidden_ancestor_or_replacement_evidence() {
    let (history, winner, ancestor, revision) = nonwinning_revision(internal(), RightsManifest::default());
    let granted = reader(true, &[]);
    let selected = select(&history, &granted);
    assert_eq!(selected.segments().len(), 1);
    assert_eq!(selected.segments()[0].view().id(), winner.id());
    assert_eq!(selected.sources().iter().map(LegalSelectionSource::fact).collect::<BTreeSet<_>>(),
        BTreeSet::from([ancestor, revision, winner.id()]));
    let denied = reader(false, &[]);
    assert_eq!(visible(winner.project(&denied.context()).unwrap()).unwrap().id(), winner.id());

    let public = public_selection();
    let ran = Cell::new(false);
    assert_eq!(evaluate(&[&public, &selected], &[], &Label::public(), &granted, &ran).unwrap(),
        Projected::Visible(Ok(vec![public.segments()[0].view().id(), winner.id()])));
    assert!(ran.replace(false));
    let cached = selected.clone();
    let result = evaluate(&[&public, &cached], &[], &Label::public(), &denied, &ran).unwrap();
    assert_eq!(result, Projected::NotFound);
    assert_eq!(result.suppressed_json().as_deref(), Some("{\"t\":\"not_found\"}"));
    assert!(!ran.get(), "a visible winner cannot authorize its hidden selection evidence");
}

#[test]
fn a_nonwinning_revision_source_grant_is_rechecked_on_cached_selections() {
    let licensed = source("nonwinning correction");
    let (history, winner, _, revision) = nonwinning_revision(Label::public(),
        RightsManifest::new([licensed]).unwrap());
    let granted = reader(false, &[licensed]);
    let selected = select(&history, &granted);
    assert_eq!(selected.segments()[0].view().id(), winner.id());
    assert!(selected.sources().iter().any(|source| source.fact() == revision));
    assert_eq!(visible(winner.project(&reader(false, &[]).context()).unwrap()).unwrap().id(), winner.id());
    let ran = Cell::new(false);
    assert_eq!(evaluate(&[&selected], &[], &Label::public(), &granted, &ran).unwrap(),
        Projected::Visible(Ok(vec![winner.id()])));
    assert!(ran.replace(false));

    let mut revoked = reader(false, &[licensed]);
    revoked.policy = DisclosurePolicy::new(3, vec![(world(), Label::public())], vec![], vec![]).unwrap();
    for denied in [reader(false, &[]), revoked] {
        let result = evaluate(&[&selected], &[], &Label::public(), &denied, &ran);
        assert!(matches!(result, Err(ClaimError::Refused(Refusal {
            code: RefusalCode::GrantConditionsExceeded, ..
        }))));
        assert!(!ran.get(), "all influential source grants remain material after selection");
    }
}

#[test]
fn sender_taint_and_revoked_entitlement_hide_lazy_domain_errors() {
    let selected = public_selection();
    let sender = internal();
    let ran = Cell::new(false);
    let granted = reader(true, &[]);
    let expected = RecordError::Invalid("synthetic incompatible tariff interpretation");
    let result = project_legal_calculation(&world(), &[&selected], &[], &sender, &granted.context(), || {
        ran.set(true); Err::<(), _>(expected.clone())
    }).unwrap();
    assert_eq!(result, Projected::Visible(Err(expected)));
    assert!(ran.replace(false));
    let revoked = reader(false, &[]);
    let result = project_legal_calculation(&world(), &[&selected], &[], &sender, &revoked.context(), || {
        ran.set(true); Err::<(), _>(RecordError::Invalid("this error must stay undisclosed"))
    }).unwrap();
    assert_eq!(result, Projected::NotFound);
    assert!(!ran.get());
}

#[test]
fn interpretation_rights_are_checked_in_addition_to_every_legal_selection() {
    let selected = public_selection();
    let mapped = source("rate interpretation");
    let convention = source("movement convention");
    let mapping = restrictions(mapped);
    let rule = restrictions(convention);
    let ran = Cell::new(false);
    let granted = reader(false, &[mapped, convention]);
    assert_eq!(evaluate(&[&selected], &[&mapping, &rule], &Label::public(), &granted, &ran).unwrap(),
        Projected::Visible(Ok(vec![selected.segments()[0].view().id()])));
    assert!(ran.replace(false));
    for retained in [vec![mapped], vec![convention], vec![]] {
        let result = evaluate(&[&selected], &[&mapping, &rule], &Label::public(),
            &reader(false, &retained), &ran);
        assert!(matches!(result, Err(ClaimError::Refused(Refusal {
            code: RefusalCode::GrantConditionsExceeded, ..
        }))));
        assert!(!ran.get());
    }
}

#[test]
fn an_empty_legal_input_still_guards_its_missing_input_diagnostic() {
    let mapping = SourceRestrictions { label: internal(), rights: RightsManifest::default() };
    let ran = Cell::new(false);
    let denied = reader(false, &[]);
    let result = project_legal_calculation(&world(), &[], &[&mapping], &Label::public(), &denied.context(), || {
        ran.set(true); Err::<(), _>(RecordError::LegalStatusInsufficient)
    }).unwrap();
    assert_eq!(result, Projected::NotFound);
    assert!(!ran.get());
    let granted = reader(true, &[]);
    let result = project_legal_calculation(&world(), &[], &[&mapping], &Label::public(), &granted.context(), || {
        ran.set(true); Err::<(), _>(RecordError::LegalStatusInsufficient)
    }).unwrap();
    assert_eq!(result, Projected::Visible(Err(RecordError::LegalStatusInsufficient)));
    assert!(ran.get());
}

#[test]
fn foreign_worlds_and_combined_source_bounds_never_invoke_the_callback() {
    let selected = public_selection();
    let foreign = WorldId::parse("shp.otherlegalcalculation").unwrap();
    let foreign_reader = disclosure(&foreign, false);
    let ran = Cell::new(false);
    let result = project_legal_calculation(&foreign, &[&selected], &[], &Label::public(),
        &foreign_reader.context(), || { ran.set(true); Ok::<_, RecordError>(()) }).unwrap();
    assert_eq!(result, Projected::NotFound);
    assert!(!ran.get());
    let result = project_legal_calculation(&world(), &[&selected], &[], &Label::public(),
        &foreign_reader.context(), || { ran.set(true); Ok::<_, RecordError>(()) }).unwrap();
    assert_eq!(result, Projected::NotFound);
    assert!(!ran.get());
    let granted = reader(false, &[]);
    let many = vec![&selected; MAX_RECORD_ITEMS];
    let extra = SourceRestrictions { label: Label::public(), rights: RightsManifest::default() };
    assert_eq!(evaluate(&many, &[&extra], &Label::public(), &granted, &ran).unwrap(), Projected::NotFound);
    assert!(!ran.get(), "the bound covers legal selections and interpretation sources together");
}

#[test]
fn typed_legal_calculations_do_not_authorize_artifacts_or_named_publication() {
    let selected = public_selection();
    let mut granted = reader(false, &[]);
    let ran = Cell::new(false);
    let expected: Vec<_> = selected.segments().iter().map(|segment| segment.view().id()).collect();
    assert_eq!(evaluate(&[&selected], &[], &Label::public(), &granted, &ran).unwrap(),
        Projected::Visible(Ok(expected)));
    assert!(ran.replace(false));
    for form in [DisclosureForm::Artifact, DisclosureForm::FreeText, DisclosureForm::Identifier] {
        granted.usage.form = form;
        assert!(matches!(evaluate(&[&selected], &[], &Label::public(), &granted, &ran).unwrap(),
            Projected::Visible(Err(error)) if error.refusal_code() == Some(344)));
        assert!(!ran.get());
    }
    granted.usage.form = DisclosureForm::TypedValue;
    granted.usage.venue = DisclosureVenue::Public(scope("named-tariff-report"));
    assert!(matches!(evaluate(&[&selected], &[], &Label::public(), &granted, &ran).unwrap(),
        Projected::Visible(Err(error)) if error.refusal_code() == Some(346)));
    assert!(!ran.get());
}
