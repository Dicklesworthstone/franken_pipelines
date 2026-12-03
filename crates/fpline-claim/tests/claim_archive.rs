//! Canonical bytes remain subject to current disclosure and numerical use.
mod common;
mod records_common;

use common::{cut, digest, domain, energy_dimension, facts, interval, reported, request, scope, time};
use records_common::{Disclosure, disclosure};
use fpline_claim::*;
use fpline_time::AvailabilityTime;
use fpline_units::{ClaimId, Digest, Rational, WorldId, hash};
use std::collections::{BTreeMap, BTreeSet};

type ArchiveResult = Result<Projected<Result<Rendered<RecordArchive>, RecordError>>, ClaimError>;

fn leaf(source_facts: StateFacts, view: ViewDecision, evidence: Evidence, meaning: Meaning) -> NumericClaim {
    let state = ClaimState::evaluate(&evidence, &source_facts, &cut(10), view);
    let input = ClaimInput::new(ClaimInputParts {
        evidence, state, coverage: Coverage::complete(domain("meter", 0, 10)).unwrap(),
        validity: source_facts.validity, dimension: energy_dimension(), role: InputRole::Series,
        world: WorldId::parse("shp.fixture").unwrap(), calibration: Calibration::Uncalibrated,
        origin: DataOrigin::Public, resolution: TemporalResolution::DailyOrCoarser,
    }).unwrap();
    NumericClaim::from_admitted_proposition(input, ScalarSemantics::IntervalTotal,
        vec![(SupportCell::new(scope("meter"), interval(0, 10)), Rational::from_integer(123_456_789))],
        ClaimId::parse("clm_source").unwrap(),
        RenderMetadata::new("CANARY-private-vintage", "CANARY-source-uncertainty").unwrap(),
        NumericProposition::new(meaning, PropositionBasis::NotApplicable)).unwrap()
}
fn record(numeric: NumericClaim, label: Label, sources: &[SourceRights], existence: Existence) -> Claim {
    let mut descriptor = records_common::descriptor();
    descriptor.existence = existence;
    Claim::from_numeric(numeric, descriptor, BTreeMap::from([(
        RecordInputId::Claim(ClaimId::parse("clm_source").unwrap()), SourceRestrictions {
            label, rights: RightsManifest::new(sources.iter().copied()).unwrap(),
        },
    )]), &Label::public()).unwrap()
}
fn ordinary(sources: &[SourceRights]) -> Claim {
    record(leaf(facts(), ViewDecision::Visible, reported(), Meaning::Other),
        Label::public(), sources, Existence::ContentOnly)
}
fn source(name: &str) -> SourceRights {
    SourceRights { source: digest(name), terms: digest(&format!("terms:{name}")) }
}
fn permitted(
    claim: &Claim, sources: &[SourceRights], forms: &[DisclosureForm], byte_objects: &[Digest],
) -> Disclosure {
    let reader = disclosure(claim.world(), false);
    let grants = sources.iter().enumerate().map(|(index, source)| RightsGrant {
        id: scope(&format!("claim-archive-grant-{index}")), source: *source, world: claim.world().clone(),
        recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
        purposes: BTreeSet::from([reader.viewer.purpose().clone()]),
        venues: BTreeSet::from([reader.usage.venue.clone()]), forms: forms.iter().copied().collect(),
        fields: BTreeSet::from([scope("value")]), byte_objects: byte_objects.iter().copied().collect(),
        reconstruction_inputs: BTreeSet::new(), required_conditions: BTreeSet::new(),
        validity: interval(0, 2000),
    }).collect();
    Disclosure {
        policy: DisclosurePolicy::new(2, vec![(claim.world().clone(), Label::public())], vec![], grants).unwrap(),
        ..reader
    }
}
fn rendered(result: ArchiveResult) -> Rendered<RecordArchive> {
    match result.unwrap() {
        Projected::Visible(Ok(value)) => value,
        other => panic!("expected a guarded numerical result: {other:?}"),
    }
}
fn archive(result: ArchiveResult) -> RecordArchive {
    match rendered(result) {
        Rendered::Value { value, .. } => value,
        other => panic!("expected archive bytes: {other:?}"),
    }
}
fn rights_refusal(result: ArchiveResult) {
    assert!(matches!(result, Err(ClaimError::Refused(Refusal {
        code: RefusalCode::GrantConditionsExceeded, ..
    }))));
}
fn record_refusal(result: ArchiveResult, code: u16) {
    match result.unwrap() {
        Projected::Visible(Err(error)) => assert_eq!(error.refusal_code(), Some(code)),
        other => panic!("expected refusal {code}: {other:?}"),
    }
}
fn display() -> UseRequest { request(Meaning::Other, Meaning::Other) }

#[test]
fn canonical_claim_archive_binds_identity_and_preserves_rendered_metadata() {
    let mut source_facts = facts();
    let window = CorrectionWindow {
        correction_deadline: time(30), governing_rule: scope("rule.synthetic-correction"),
    };
    source_facts.settlement = SettlementEvidence::Correctable(window.clone());
    let claim = record(leaf(source_facts, ViewDecision::Visible, reported(), Meaning::Other),
        Label::public(), &[], Existence::ContentOnly);
    let reader = disclosure(claim.world(), false);
    let original = records_common::visible(claim.project(&reader.context(), &display()).unwrap()).unwrap();
    let exported = rendered(claim.project_archive(&reader.context(), &display()));
    let (
        Rendered::Value { anchor, metadata, finality, qualification_restrictions, knowledge, ceiling, .. },
        Rendered::Value { value, anchor: saved_anchor, metadata: saved_metadata, finality: saved_finality,
            qualification_restrictions: saved_restrictions, knowledge: saved_knowledge, ceiling: saved_ceiling },
    ) = (original, exported) else { panic!("current provisional Claim did not export") };
    assert_eq!(saved_anchor, anchor);
    assert_eq!(saved_metadata, metadata);
    assert_eq!(saved_finality, finality);
    assert_eq!(saved_restrictions, qualification_restrictions);
    assert_eq!(saved_knowledge, knowledge);
    assert_eq!(saved_ceiling, ceiling);
    assert_eq!(saved_finality, Finality::Provisional { windows: BTreeSet::from([window]) });
    assert_eq!(value.kind(), RecordArchiveKind::Claim);
    assert_eq!(value.id(), claim.id().as_str());
    assert_eq!(value.world(), claim.world());
    assert_eq!(value.digest(), claim.digest());
    assert!(value.body().starts_with(b"fpline.claim-record/1\0"));
    assert_eq!(hash(value.body()), value.digest());
    assert_eq!(value.clone().into_body(), value.body());
    let debug = format!("{value:?}");
    assert!(!debug.contains("CANARY"));
    assert!(!debug.contains(claim.id().as_str()));
    assert!(!debug.contains("shp.fixture"));
}

#[test]
fn blocked_numeric_axes_never_release_canonical_payloads() {
    let mut uncollected = facts();
    uncollected.observation = Observation::NotObservable(NotObservableReason::NotCollected);
    let mut future = facts();
    future.availability = AvailabilityTime::at(time(11));
    let mut stale = facts();
    stale.validity = interval(-100, 10);
    let mut conflicted = facts();
    let tolerance = AbsoluteTolerance::from_registry(scope("TOL-archive"), Rational::ZERO,
        digest("synthetic conflict tolerance")).unwrap();
    conflicted.comparisons = vec![Disagreement::compare(
        ClaimId::parse("clm_left").unwrap(), Rational::ZERO,
        ClaimId::parse("clm_right").unwrap(), Rational::ONE, &tolerance,
    ).unwrap()];
    let mut unknown = facts();
    unknown.assessment = EvidenceAssessment::NoAdmissibleEvidence;
    for (source_facts, expected) in [
        (uncollected, RefusalCode::NotObservable), (future, RefusalCode::NotObservable),
        (stale, RefusalCode::Stale), (conflicted, RefusalCode::Conflicted),
        (unknown, RefusalCode::NoClaimInDomain),
    ] {
        let claim = record(leaf(source_facts, ViewDecision::Visible, reported(), Meaning::Other),
            Label::public(), &[], Existence::ContentOnly);
        let reader = disclosure(claim.world(), false);
        // This use would refuse 223 if the numerical state did not block first.
        let mut forbidden = display();
        forbidden.minimum_ceiling = Ceiling::Measured;
        let suppressed = rendered(claim.project_archive(&reader.context(), &forbidden));
        let debug = format!("{suppressed:?}");
        assert!(!debug.contains("CANARY"));
        assert!(!debug.contains(claim.id().as_str()));
        assert!(!debug.contains("123456789"));
        match suppressed {
            Rendered::State { blocking } => assert_eq!(blocking.refusal_code(), Some(expected)),
            other => panic!("blocked numeric Claim exposed an archive: {other:?}"),
        }
    }
}

#[test]
fn source_visibility_is_absorbing_before_public_naming_or_byte_right_diagnostics() {
    let source_right = source("hidden-source");
    let hidden = record(leaf(facts(), ViewDecision::HideExistence, reported(), Meaning::Other),
        Label::new([Restriction::Internal]).unwrap(), &[source_right],
        Existence::Under(Label::public()));
    let mut public = disclosure(hidden.world(), false);
    public.usage.venue = DisclosureVenue::Public(scope("public-output"));
    assert!(matches!(hidden.project_archive(&public.context(), &display()).unwrap(), Projected::NotFound));
    let reader = disclosure(hidden.world(), true);
    assert!(matches!(hidden.project_archive(&reader.context(), &display()).unwrap(), Projected::NotFound));

    let redacted = record(leaf(facts(), ViewDecision::Redacted { lane: scope("source-lane") },
        reported(), Meaning::Other), Label::public(), &[], Existence::ContentOnly);
    let reader = disclosure(redacted.world(), false);
    let mut forbidden = display();
    forbidden.minimum_ceiling = Ceiling::Measured;
    assert!(matches!(rendered(redacted.project_archive(&reader.context(), &forbidden)),
        Rendered::State { blocking: BlockingAxis::Visibility(_) }));
}

#[test]
fn raw_archives_cannot_bypass_actual_proposition_qualification_or_resolution_guards() {
    let reader = disclosure(&WorldId::parse("shp.fixture").unwrap(), false);
    let scheduled = record(leaf(facts(), ViewDecision::Visible, reported(), Meaning::Scheduled),
        Label::public(), &[], Existence::ContentOnly);
    record_refusal(scheduled.project_archive(&reader.context(),
        &request(Meaning::Measured, Meaning::Measured)), 223);

    let claim = ordinary(&[]);
    let mut measured = display();
    measured.minimum_ceiling = Ceiling::Measured;
    record_refusal(claim.project_archive(&reader.context(), &measured), 223);
    let mut intraday = display();
    intraday.target_resolution = TemporalResolution::Intraday;
    intraday.minimum_ceiling = Ceiling::Reported;
    intraday.public_data = false;
    intraday.source_resolution = TemporalResolution::Intraday;
    record_refusal(claim.project_archive(&reader.context(), &intraday), 209);

    let restriction = QualificationRestriction {
        gate: "GATE-CORE-01".into(), disposition: GateDisposition::Failed, purpose: Purpose::AsFiled,
    };
    let screen = record(leaf(facts(), ViewDecision::Visible,
        reported().restricted(restriction.clone()).unwrap(), Meaning::Other),
        Label::public(), &[], Existence::ContentOnly);
    let mut qualified = display();
    qualified.requirement = UseRequirement::QualifiedConclusion;
    record_refusal(screen.project_archive(&reader.context(), &qualified), 223);
    let Rendered::Value { qualification_restrictions, .. } =
        rendered(screen.project_archive(&reader.context(), &display()))
        else { panic!("screen-only archival use was unexpectedly suppressed") };
    assert!(qualification_restrictions.contains(&restriction));
}

#[test]
fn permitted_proxy_use_preserves_its_lowered_ceiling_and_knowledge() {
    let claim = record(leaf(facts(), ViewDecision::Visible, reported(), Meaning::Scheduled),
        Label::public(), &[], Existence::ContentOnly);
    let reader = disclosure(claim.world(), false);
    let proxy = request(Meaning::Scheduled, Meaning::FlowEstimate);
    assert!(matches!(rendered(claim.project_archive(&reader.context(), &proxy)),
        Rendered::Value { ceiling: Ceiling::Uncalibrated, knowledge: Knowledge::Estimated, .. }));
}

#[test]
fn typed_or_field_only_artifact_permissions_do_not_grant_the_raw_body() {
    let input = source("licensed-source");
    let claim = ordinary(&[input]);
    let mut typed = permitted(&claim, &[input], &[DisclosureForm::TypedValue], &[]);
    typed.usage.sources.insert(input, SourceUse {
        fields: BTreeSet::from([scope("value")]), ..SourceUse::default()
    });
    assert!(matches!(claim.project(&typed.context(), &display()).unwrap(),
        Projected::Visible(Ok(Rendered::Value { .. }))));
    rights_refusal(claim.project_archive(&typed.context(), &display()));

    let mut fields = permitted(&claim, &[input], &[DisclosureForm::Artifact], &[]);
    fields.usage.form = DisclosureForm::Artifact;
    fields.usage.sources.insert(input, SourceUse {
        fields: BTreeSet::from([scope("value")]), ..SourceUse::default()
    });
    rights_refusal(claim.project_archive(&fields.context(), &display()));
}

#[test]
fn every_transitive_source_must_authorize_the_actual_canonical_body_digest() {
    let inputs = [source("primary"), source("auxiliary")];
    let claim = ordinary(&inputs);
    let reader = permitted(&claim, &inputs, &[DisclosureForm::Artifact], &[claim.digest()]);
    assert!(reader.usage.sources.is_empty());
    assert_eq!(archive(claim.project_archive(&reader.context(), &display())).digest(), claim.digest());
    let missing = permitted(&claim, &inputs[..1], &[DisclosureForm::Artifact], &[claim.digest()]);
    rights_refusal(claim.project_archive(&missing.context(), &display()));
    let wrong_body = permitted(&claim, &inputs, &[DisclosureForm::Artifact], &[digest("another-body")]);
    rights_refusal(claim.project_archive(&wrong_body.context(), &display()));
    let revoked = permitted(&claim, &[], &[DisclosureForm::Artifact], &[claim.digest()]);
    rights_refusal(claim.project_archive(&revoked.context(), &display()));
}

#[test]
fn archive_retains_caller_source_uses_and_enforces_required_conditions() {
    let input = source("conditional-source");
    let claim = ordinary(&[input]);
    let mut reader = permitted(&claim, &[input], &[DisclosureForm::Artifact], &[claim.digest()]);
    reader.usage.sources.insert(source("extra-use"), SourceUse::default());
    rights_refusal(claim.project_archive(&reader.context(), &display()));
    reader.usage.sources.clear();
    let condition = scope("attribution");
    reader.policy = DisclosurePolicy::new(3, vec![(claim.world().clone(), Label::public())], vec![],
        vec![RightsGrant {
            id: scope("conditional-archive"), source: input, world: claim.world().clone(),
            recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
            purposes: BTreeSet::from([reader.viewer.purpose().clone()]),
            venues: BTreeSet::from([reader.usage.venue.clone()]),
            forms: BTreeSet::from([DisclosureForm::Artifact]), fields: BTreeSet::new(),
            byte_objects: BTreeSet::from([claim.digest()]), reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::from([condition.clone()]), validity: interval(0, 2000),
        }]).unwrap();
    rights_refusal(claim.project_archive(&reader.context(), &display()));
    reader.usage.sources.insert(input, SourceUse {
        conditions: BTreeMap::from([(condition, digest("admitted attribution evidence"))]),
        ..SourceUse::default()
    });
    assert_eq!(archive(claim.project_archive(&reader.context(), &display())).id(), claim.id().as_str());
}

#[test]
fn current_world_and_compartment_checks_precede_numeric_diagnostics() {
    let mut stale = facts();
    stale.validity = interval(-100, 10);
    let private = record(leaf(stale, ViewDecision::Visible, reported(), Meaning::Scheduled),
        Label::new([Restriction::Internal]).unwrap(), &[], Existence::ContentOnly);
    let outsider = disclosure(private.world(), false);
    assert!(matches!(private.project_archive(&outsider.context(),
        &request(Meaning::Measured, Meaning::Measured)).unwrap(), Projected::NotFound));
    let wrong_world = disclosure(&WorldId::parse("shp.foreign").unwrap(), true);
    assert!(matches!(private.project_archive(&wrong_world.context(), &display()).unwrap(), Projected::NotFound));
    let authorized = disclosure(private.world(), true);
    assert!(matches!(rendered(private.project_archive(&authorized.context(), &display())),
        Rendered::State { blocking: BlockingAxis::Freshness(_) }));
}

#[test]
fn originally_public_forms_cannot_be_reinterpreted_as_a_private_archive() {
    let private = record(leaf(facts(), ViewDecision::Visible, reported(), Meaning::Other),
        Label::new([Restriction::Internal]).unwrap(), &[], Existence::ContentOnly);
    let public = ordinary(&[]);
    for form in [DisclosureForm::PublicLeaderboard, DisclosureForm::PublicReplay,
        DisclosureForm::RobotDocs, DisclosureForm::UnnamedPublication] {
        let mut reader = disclosure(private.world(), true);
        reader.usage.form = form;
        assert!(!reader.usage.venue.is_public());
        assert!(matches!(private.project_archive(&reader.context(), &display()).unwrap(), Projected::NotFound));
        record_refusal(public.project_archive(&reader.context(), &display()), 346);
    }
}
