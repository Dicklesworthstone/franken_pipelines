mod common;
mod filing_common;
mod records_common;
use common::{digest, interval, scope};
use filing_common as fc;
use fpline_claim::*;
use fpline_units::{Digest, WorldId, hash};
use records_common::{Disclosure, disclosure, legal_spec, visible};
use std::collections::{BTreeMap, BTreeSet};

fn source(name: &str) -> SourceRights {
    SourceRights { source: digest(name), terms: digest(&format!("terms:{name}")) }
}
fn filing_with_rights(sources: &[SourceRights]) -> FilingFact {
    let (mut spec, act) = fc::fixture(123, FilingVintage::OriginallyFiled, 11);
    spec.rights = RightsManifest::new(sources.iter().copied()).unwrap();
    fc::build(spec, &act)
}
fn reader_with_grants(
    world: &WorldId, sources: &[SourceRights], forms: &[DisclosureForm], objects: &[Digest],
) -> Disclosure {
    let reader = disclosure(world, false);
    let grants = sources.iter().enumerate().map(|(index, source)| RightsGrant {
        id: scope(&format!("archive-grant-{index}")), source: *source, world: world.clone(),
        recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
        purposes: BTreeSet::from([reader.viewer.purpose().clone()]),
        venues: BTreeSet::from([reader.usage.venue.clone()]),
        forms: forms.iter().copied().collect(), fields: BTreeSet::from([scope("value")]),
        byte_objects: objects.iter().copied().collect(), reconstruction_inputs: BTreeSet::new(),
        required_conditions: BTreeSet::new(), validity: interval(0, 2000),
    }).collect();
    Disclosure {
        policy: DisclosurePolicy::new(2, vec![(world.clone(), Label::public())], vec![], grants).unwrap(),
        ..reader
    }
}
fn assert_rights_refusal(result: Result<Projected<Result<RecordArchive, RecordError>>, ClaimError>) {
    assert!(matches!(result, Err(ClaimError::Refused(Refusal {
        code: RefusalCode::GrantConditionsExceeded, ..
    }))));
}

#[test]
fn legal_and_filing_archives_bind_the_full_canonical_body_and_hide_debug() {
    let world = fc::world();
    let reader = disclosure(&world, false);
    let legal = LegalFact::from_admitted_act(
        legal_spec(&world, 10, LegalStatus::Final { judicial_review_pending: false }),
        &Label::public(),
    ).unwrap();
    let filing = fc::make_fact(123, FilingVintage::OriginallyFiled, 11);
    let archives = [
        visible(legal.project_archive(&reader.context()).unwrap()).unwrap(),
        visible(filing.project_archive(&reader.context()).unwrap()).unwrap(),
    ];
    assert_eq!(archives[0].kind(), RecordArchiveKind::LegalFact);
    assert_eq!(archives[0].id(), legal.id().to_string());
    assert_eq!(archives[1].kind(), RecordArchiveKind::FilingFact);
    assert_eq!(archives[1].id(), filing.id().as_str());
    for archive in archives {
        assert_eq!(archive.world(), &world);
        assert_eq!(hash(archive.body()), archive.digest());
        let debug = format!("{archive:?}");
        assert!(!debug.contains(archive.id()));
        assert!(!debug.contains("C000001"));
        assert!(!debug.contains("synthetic"));
        let bytes = archive.body().to_vec();
        assert_eq!(archive.clone().into_body(), bytes);
    }
}

#[test]
fn typed_value_permission_does_not_authorize_a_canonical_archive() {
    let input = source("licensed-source");
    let fact = filing_with_rights(&[input]);
    let mut reader = reader_with_grants(&fc::world(), &[input], &[DisclosureForm::TypedValue], &[]);
    reader.usage.sources.insert(input, SourceUse {
        fields: BTreeSet::from([scope("value")]), ..SourceUse::default()
    });
    assert!(matches!(fact.project(&reader.context()).unwrap(), Projected::Visible(Ok(_))));
    assert_rights_refusal(fact.project_archive(&reader.context()));
}

#[test]
fn artifact_permission_for_fields_alone_cannot_release_complete_bytes() {
    let input = source("licensed-source");
    let fact = filing_with_rights(&[input]);
    let mut reader = reader_with_grants(&fc::world(), &[input], &[DisclosureForm::Artifact], &[]);
    reader.usage.form = DisclosureForm::Artifact;
    reader.usage.sources.insert(input, SourceUse {
        fields: BTreeSet::from([scope("value")]), ..SourceUse::default()
    });
    assert_rights_refusal(fact.project_archive(&reader.context()));
}

#[test]
fn archive_derives_exact_body_byte_use_and_requires_every_transitive_grant() {
    let inputs = [source("first-source"), source("second-source")];
    let fact = filing_with_rights(&inputs);
    let reader = reader_with_grants(&fc::world(), &inputs, &[DisclosureForm::Artifact], &[fact.digest()]);
    // No caller-declared SourceUse: the archive operation derives the actual
    // complete-byte requirements rather than trusting an empty request manifest.
    assert!(reader.usage.sources.is_empty());
    let archive = visible(fact.project_archive(&reader.context()).unwrap()).unwrap();
    assert_eq!(archive.digest(), fact.digest());
    let missing = reader_with_grants(&fc::world(), &inputs[..1], &[DisclosureForm::Artifact], &[fact.digest()]);
    assert_rights_refusal(fact.project_archive(&missing.context()));
    let other = reader_with_grants(&fc::world(), &inputs, &[DisclosureForm::Artifact], &[digest("other-body")]);
    assert_rights_refusal(fact.project_archive(&other.context()));
}

#[test]
fn archive_preserves_extra_source_uses_and_required_condition_evidence() {
    let input = source("licensed-source");
    let extra = source("additional-use");
    let fact = filing_with_rights(&[input]);
    let mut reader = reader_with_grants(&fc::world(), &[input], &[DisclosureForm::Artifact], &[fact.digest()]);
    reader.usage.sources.insert(extra, SourceUse::default());
    assert_rights_refusal(fact.project_archive(&reader.context()));
    reader.usage.sources.clear();
    let grant = RightsGrant {
        id: scope("conditional"), source: input, world: fc::world(),
        recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
        purposes: BTreeSet::from([reader.viewer.purpose().clone()]),
        venues: BTreeSet::from([reader.usage.venue.clone()]),
        forms: BTreeSet::from([DisclosureForm::Artifact]), fields: BTreeSet::new(),
        byte_objects: BTreeSet::from([fact.digest()]), reconstruction_inputs: BTreeSet::new(),
        required_conditions: BTreeSet::from([scope("attribution")]), validity: interval(0, 2000),
    };
    reader.policy = DisclosurePolicy::new(3, vec![(fc::world(), Label::public())], vec![], vec![grant]).unwrap();
    assert_rights_refusal(fact.project_archive(&reader.context()));
    reader.usage.sources.insert(input, SourceUse {
        conditions: BTreeMap::from([(scope("attribution"), digest("admitted-attribution-evidence"))]),
        ..SourceUse::default()
    });
    assert!(matches!(fact.project_archive(&reader.context()).unwrap(), Projected::Visible(Ok(_))));
}

#[test]
fn archive_rechecks_current_entitlements_and_world_before_materializing_bytes() {
    let (mut spec, act) = fc::fixture(123, FilingVintage::OriginallyFiled, 11);
    spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let fact = fc::build(spec, &act);
    let allowed = disclosure(&fc::world(), true);
    assert!(matches!(fact.project_archive(&allowed.context()).unwrap(), Projected::Visible(Ok(_))));
    let revoked = disclosure(&fc::world(), false);
    assert!(matches!(fact.project_archive(&revoked.context()).unwrap(), Projected::NotFound));
    let wrong_world = disclosure(&WorldId::parse("shp.foreign").unwrap(), true);
    assert!(matches!(fact.project_archive(&wrong_world.context()).unwrap(), Projected::NotFound));
}

#[test]
fn public_forms_cannot_be_downgraded_to_a_private_archive_audience() {
    let (mut spec, act) = fc::fixture(123, FilingVintage::OriginallyFiled, 11);
    spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let private = fc::build(spec, &act);
    for form in [DisclosureForm::PublicLeaderboard, DisclosureForm::PublicReplay,
        DisclosureForm::RobotDocs, DisclosureForm::UnnamedPublication] {
        let mut reader = disclosure(&fc::world(), true);
        reader.usage.form = form;
        assert!(matches!(private.project_archive(&reader.context()).unwrap(), Projected::NotFound));
    }
    let public = fc::make_fact(123, FilingVintage::OriginallyFiled, 11);
    let mut reader = disclosure(&fc::world(), false);
    reader.usage.venue = DisclosureVenue::Public(scope("public-output"));
    let refusal = visible(public.project_archive(&reader.context()).unwrap()).unwrap_err();
    assert_eq!(refusal.refusal_code(), Some(346));
}
