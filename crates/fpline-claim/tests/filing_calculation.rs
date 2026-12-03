//! Real filing history/selection and disclosure paths over synthetic source
//! handoffs. These are regression tests, not qualified official filing inputs.
mod common;
mod records_common;
mod filing_common;

use common::{digest, interval, scope, time};
use filing_common as fc;
use records_common::{Disclosure, disclosure, known};
use fpline_claim::*;
use fpline_claim::filing_calculation::{AvailabilityTime, Digest, WorldId};
use fpline_time::SupportedTime;
use std::cell::Cell;
use std::collections::BTreeSet;

fn internal() -> Label { Label::new([Restriction::Internal]).unwrap() }
fn decision_scope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: fc::world(), context: scope("calculation-fixture"),
        principal: scope("original-decider"),
        observation_policy: digest("synthetic frozen calculation policy"),
    }
}
fn admission(sequence: u64, restrictions: SourceRestrictions) -> FilingAdmission {
    FilingAdmission {
        sequence, ordinal: 0, available_to_decider: AvailabilityTime::at(time(30)),
        witness: digest(&format!("synthetic admission {sequence}")), restrictions,
    }
}
fn source(name: &str) -> SourceRights {
    SourceRights { source: digest(name), terms: digest(&format!("terms {name}")) }
}
fn restrictions(source: SourceRights) -> SourceRestrictions {
    SourceRestrictions { label: Label::public(), rights: RightsManifest::new([source]).unwrap() }
}
fn reader(internal_access: bool, sources: &[SourceRights]) -> Disclosure {
    let mut result = disclosure(&fc::world(), internal_access);
    let entitlements = if internal_access { vec![EntitlementGrant {
        id: scope("calculation-internal"), principal: scope("reviewer"), world: fc::world(),
        compartments: internal(), purposes: BTreeSet::from([scope("fixture")]),
        access: EntitlementAccess::Content, validity: interval(0, 2000),
    }] } else { vec![] };
    let rights = sources.iter().enumerate().map(|(index, source)| {
        result.usage.sources.insert(*source, SourceUse::default());
        RightsGrant {
            id: scope(&format!("calculation-rights-{index}")), source: *source,
            world: fc::world(), recipients: BTreeSet::from([result.viewer.recipient().clone()]),
            purposes: BTreeSet::from([result.viewer.purpose().clone()]),
            venues: BTreeSet::from([result.usage.venue.clone()]),
            forms: BTreeSet::from([DisclosureForm::TypedValue]),
            fields: BTreeSet::new(), byte_objects: BTreeSet::new(),
            reconstruction_inputs: BTreeSet::new(), required_conditions: BTreeSet::new(),
            validity: interval(0, 2000),
        }
    }).collect();
    result.policy = DisclosurePolicy::new(2, vec![(fc::world(), Label::public())], entitlements, rights).unwrap();
    result
}
fn select(
    line: &str, value: i128, source: SourceRestrictions, reader: &Disclosure,
) -> FilingSelection {
    let (mut spec, act) = fc::fixture(value, FilingVintage::OriginallyFiled, 11);
    spec.key.cell = fc::cell("700", line);
    let cell = spec.key.cell.clone();
    let fact = fc::build(spec, &act);
    let history = FilingHistory::from_admitted(decision_scope(), vec![AdmittedFilingFact {
        fact, admission: admission(1, source), public_proof: None,
    }], vec![], vec![]).unwrap();
    let query = FilingQuery {
        cell, policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(30))),
        cut: known(1, 30), parser: fc::parser("v1"),
        mode: FilingReadMode::Operational, require_fact: None,
    };
    match history.project(&query, &reader.context()).unwrap() {
        Projected::Visible(Ok(selection)) => selection,
        other => panic!("fixture must be selected through disclosure: {other:?}"),
    }
}
fn evaluate(
    selections: &[&FilingSelection], extra: &[&SourceRestrictions], sender: &Label,
    reader: &Disclosure, ran: &Cell<bool>,
) -> Result<Projected<Result<i128, RecordError>>, ClaimError> {
    project_filing_calculation(&fc::world(), selections, extra, sender, &reader.context(), || {
        ran.set(true);
        Ok(selections.iter().map(|selection| fc::amount(selection.fact())).sum())
    })
}

#[test]
fn different_filing_scopes_keep_their_values_and_have_one_disclosure_decision() {
    let authorized = reader(true, &[]);
    let a = select("1", 10, fc::restrictions(), &authorized);
    let b = select("2", 20, SourceRestrictions { label: internal(), rights: RightsManifest::default() }, &authorized);
    assert_ne!(a.fact().reporting_scope(), b.fact().reporting_scope());
    let ran = Cell::new(false);
    let denied = evaluate(&[&a, &b], &[], &Label::public(), &reader(false, &[]), &ran).unwrap();
    assert_eq!(denied, Projected::NotFound);
    assert!(!ran.get(), "one visible input must not yield a partial result or diagnostic");
    assert_eq!(evaluate(&[&a, &b], &[], &Label::public(), &authorized, &ran).unwrap(), Projected::Visible(Ok(30)));
    assert!(ran.replace(false));
    assert_eq!(evaluate(&[&b, &a], &[], &Label::public(), &authorized, &ran).unwrap(), Projected::Visible(Ok(30)));
    assert!(ran.get());
    assert_eq!(fc::amount(a.fact()), 10);
    assert_eq!(fc::amount(b.fact()), 20);
}

#[test]
fn cached_selections_do_not_bypass_revoked_entitlements_or_sender_taint() {
    let granted = reader(true, &[]);
    let selected = select("1", 10, fc::restrictions(), &granted);
    let ran = Cell::new(false);
    assert_eq!(evaluate(&[&selected], &[], &internal(), &granted, &ran).unwrap(), Projected::Visible(Ok(10)));
    assert!(ran.replace(false));
    assert_eq!(evaluate(&[&selected], &[], &internal(), &reader(false, &[]), &ran).unwrap(), Projected::NotFound);
    assert!(!ran.get());
}

#[test]
fn mapping_and_blank_rule_rights_are_both_material() {
    let map = restrictions(source("mapping-source"));
    let blank = restrictions(source("blank-instruction-source"));
    let all_sources = [source("mapping-source"), source("blank-instruction-source")];
    let authorized = reader(false, &all_sources);
    let selected = select("8", 0, fc::restrictions(), &reader(false, &[]));
    let ran = Cell::new(false);
    assert_eq!(evaluate(&[&selected], &[&map, &blank], &Label::public(), &authorized, &ran).unwrap(), Projected::Visible(Ok(0)));
    assert!(ran.replace(false));
    for retained in [vec![all_sources[0]], vec![all_sources[1]], vec![]] {
        let result = evaluate(&[&selected], &[&map, &blank], &Label::public(), &reader(false, &retained), &ran);
        assert!(matches!(result, Err(ClaimError::Refused(refusal)) if refusal.code == RefusalCode::GrantConditionsExceeded));
        assert!(!ran.get(), "a missing interpretation grant must prevent the calculation");
    }
}

#[test]
fn revision_evidence_rights_survive_selection_of_a_different_final_fact() {
    let a = fc::make_fact(10, FilingVintage::OriginallyFiled, 11);
    let b = fc::make_fact(12, FilingVintage::Amended(1), 21);
    let revision_source = source("revision-order-source");
    let revision_bytes = SourceSha256::parse_hex(&"1a".repeat(32)).unwrap();
    let revision = FilingRevision {
        predecessor: a.id().clone(), successor: b.id().clone(), source_sha256: revision_bytes,
        admission: admission(3, restrictions(revision_source)), public_proof: None,
    };
    let history = FilingHistory::from_admitted(decision_scope(), vec![
        AdmittedFilingFact { fact: a, admission: admission(1, fc::restrictions()), public_proof: None },
        AdmittedFilingFact { fact: b.clone(), admission: admission(2, fc::restrictions()), public_proof: None },
    ], vec![revision], vec![]).unwrap();
    let query = FilingQuery {
        cell: fc::cell("520", "synthetic-receipts"),
        policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(30))),
        cut: known(3, 30), parser: fc::parser("v1"), mode: FilingReadMode::Operational, require_fact: None,
    };
    let granted = reader(false, &[revision_source]);
    let selected = match history.project(&query, &granted.context()).unwrap() {
        Projected::Visible(Ok(selection)) => selection,
        other => panic!("expected a selected revision: {other:?}"),
    };
    assert_eq!(selected.fact().id(), b.id());
    assert_eq!(selected.material_source_sha256s(), &BTreeSet::from([fc::source(), revision_bytes]));
    let ran = Cell::new(false);
    assert_eq!(evaluate(&[&selected], &[], &Label::public(), &granted, &ran).unwrap(), Projected::Visible(Ok(12)));
    assert!(ran.replace(false));
    let denied = evaluate(&[&selected], &[], &Label::public(), &reader(false, &[]), &ran);
    assert!(matches!(denied, Err(ClaimError::Refused(refusal)) if refusal.code == RefusalCode::GrantConditionsExceeded));
    assert!(!ran.get(), "rights belong to the entire selection, not only its winning FilingFact");
}

#[test]
fn all_missing_diagnostics_still_require_mapping_and_world_disclosure() {
    let extra = SourceRestrictions { label: internal(), rights: RightsManifest::default() };
    let ran = Cell::new(false);
    assert_eq!(evaluate(&[], &[&extra], &Label::public(), &reader(false, &[]), &ran).unwrap(), Projected::NotFound);
    assert!(!ran.get());
    let result = project_filing_calculation(&fc::world(), &[], &[&extra], &Label::public(), &reader(true, &[]).context(), || {
        ran.set(true);
        Err::<(), _>(RecordError::Invalid("synthetic missing-fields result"))
    }).unwrap();
    assert_eq!(result, Projected::Visible(Err(RecordError::Invalid("synthetic missing-fields result"))));
    assert!(ran.get());
}

#[test]
fn foreign_world_and_exhausted_bounds_do_not_materialize_or_identify_a_row() {
    let original = reader(false, &[]);
    let selected = select("1", 10, fc::restrictions(), &original);
    let other_world = WorldId::parse("shp.othercalculation").unwrap();
    let other = disclosure(&other_world, false);
    let ran = Cell::new(false);
    let result = project_filing_calculation(&other_world, &[&selected], &[], &Label::public(), &other.context(), || {
        ran.set(true); Ok::<_, RecordError>(())
    }).unwrap();
    assert_eq!(result, Projected::NotFound);
    assert_eq!(result.suppressed_json().as_deref(), Some("{\"t\":\"not_found\"}"));
    assert!(!ran.get());
    let too_many = vec![&selected; MAX_RECORD_ITEMS + 1];
    assert_eq!(evaluate(&too_many, &[], &Label::public(), &original, &ran).unwrap(), Projected::NotFound);
    assert!(!ran.get());
}

#[test]
fn typed_value_projection_cannot_be_used_as_a_body_export_or_other_surface() {
    let mut reader = reader(false, &[]);
    let selected = select("1", 10, fc::restrictions(), &reader);
    for form in [
        DisclosureForm::Artifact, DisclosureForm::FreeText, DisclosureForm::Identifier,
        DisclosureForm::JobMetadata, DisclosureForm::Receipt, DisclosureForm::Log,
        DisclosureForm::WorldChallenge, DisclosureForm::PublicLeaderboard,
        DisclosureForm::PublicReplay, DisclosureForm::RobotDocs, DisclosureForm::UnnamedPublication,
    ] {
        reader.usage.form = form;
        let ran = Cell::new(false);
        assert!(matches!(evaluate(&[&selected], &[], &Label::public(), &reader, &ran).unwrap(), Projected::Visible(Err(_))));
        assert!(!ran.get(), "{form:?} must use its own owning projection");
    }
}

#[test]
fn public_sources_do_not_authorize_named_pipeline_publication() {
    let mut reader = reader(false, &[]);
    let selected = select("1", 10, fc::restrictions(), &reader);
    reader.usage.venue = DisclosureVenue::Public(scope("public-report"));
    let ran = Cell::new(false);
    assert!(matches!(evaluate(&[&selected], &[], &Label::public(), &reader, &ran).unwrap(),
        Projected::Visible(Err(error)) if error.refusal_code() == Some(346)));
    assert!(!ran.get());
}

#[test]
fn admission_fingerprint_binds_all_coordinates_and_restrictions() {
    let base = admission(1, restrictions(source("file")));
    let original = base.fingerprint().unwrap();
    let mut variants = Vec::new();
    let mut changed = base.clone(); changed.sequence = 2; variants.push(changed);
    let mut changed = base.clone(); changed.ordinal = 2; variants.push(changed);
    let mut changed = base.clone(); changed.witness = digest("other witness"); variants.push(changed);
    let mut changed = base.clone(); changed.available_to_decider = AvailabilityTime::Unknown; variants.push(changed);
    let mut changed = base.clone();
    changed.available_to_decider = AvailabilityTime::Supported(SupportedTime::new(time(29), time(30)).unwrap());
    variants.push(changed);
    let mut changed = base.clone(); changed.restrictions.label = internal(); variants.push(changed);
    let mut changed = base.clone(); changed.restrictions.rights = RightsManifest::default(); variants.push(changed);
    let mut changed = base.clone(); changed.restrictions.rights = RightsManifest::new([source("different-file")]).unwrap(); variants.push(changed);
    let mut seen = BTreeSet::from([original]);
    for variant in variants { assert!(seen.insert(variant.fingerprint().unwrap())); }
    assert_eq!(base.fingerprint().unwrap(), original);

    let a = source("a"); let b = source("b");
    let mut left = base.clone(); left.restrictions.rights = RightsManifest::new([a, b]).unwrap();
    let mut right = base; right.restrictions.rights = RightsManifest::new([b, a]).unwrap();
    assert_eq!(left.fingerprint().unwrap(), right.fingerprint().unwrap());
    let mut invalid = left.clone(); invalid.sequence = 0;
    assert!(invalid.fingerprint().is_err());
    invalid = left; invalid.witness = Digest::parse_hex(&"0".repeat(64)).unwrap();
    assert!(invalid.fingerprint().is_err());
}
