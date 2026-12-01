mod common;
mod records_common;
use common::*;
use records_common::*;
use fpline_claim::*;
use fpline_units::{ClaimId, RuntimeId, WorldId};
use std::collections::BTreeMap;

fn make(value: i128, meaning: Meaning, vintage: &str, descriptor: ClaimDescriptor) -> Claim {
    let mut inputs=source_restrictions(Label::public());
    for id in &descriptor.provenance.claims {
        inputs.insert(RecordInputId::Claim(id.clone()),SourceRestrictions { label:Label::public(),rights:rights() });
    }
    for source in &descriptor.provenance.sources {
        inputs.insert(RecordInputId::Source(*source),SourceRestrictions { label:Label::public(),rights:rights() });
    }
    Claim::from_numeric(numeric(value, meaning, vintage, ViewDecision::Visible), descriptor,
        inputs, &Label::public()).unwrap()
}

#[test]
fn content_identity_commits_material_numeric_and_header_fields() {
    let original = make(17, Meaning::Other, "vintage-one", descriptor());
    assert!(original.verify_identity());
    assert_eq!(original.id(), make(17, Meaning::Other, "vintage-one", descriptor()).id());
    for alternate in [
        make(18, Meaning::Other, "vintage-one", descriptor()),
        make(17, Meaning::Energy, "vintage-one", descriptor()),
        make(17, Meaning::Other, "vintage-two", descriptor()),
        make(17, Meaning::Other, "vintage-one", {
            let mut value = descriptor();
            value.authority = ClaimAuthority::Attested { role: scope("signer"), person: scope("person"),
                scope: scope("fixture"), receipt: digest("attestation") }; value
        }),
        make(17, Meaning::Other, "vintage-one", {
            let mut value = descriptor();
            value.forecast = Some(RuntimeId::parse("fc_registered").unwrap()); value
        }),
        make(17, Meaning::Other, "vintage-one", {
            let mut value = descriptor();
            value.subject.kind = RecordSubjectKind::System; value
        }),
        make(17, Meaning::Other, "vintage-one", {
            let mut value = descriptor();
            value.provenance.sources.insert(SourceSha256::parse_hex(&"19".repeat(32)).unwrap()); value
        }),
    ] { assert_ne!(original.id(), alternate.id()); }
}

#[test]
fn canonical_source_sets_ignore_insertion_order_and_reject_missing_lane_handoffs() {
    let mut a = descriptor();
    a.provenance.claims.insert(ClaimId::parse("clm_first").unwrap());
    a.provenance.claims.insert(ClaimId::parse("clm_second").unwrap());
    let mut b = descriptor();
    b.provenance.claims.insert(ClaimId::parse("clm_second").unwrap());
    b.provenance.claims.insert(ClaimId::parse("clm_first").unwrap());
    assert_eq!(make(1, Meaning::Other, "v", a).id(), make(1, Meaning::Other, "v", b).id());
    let failed = Claim::from_numeric(numeric(1, Meaning::Other, "v", ViewDecision::Visible),
        descriptor(), BTreeMap::new(), &Label::public()).unwrap_err();
    assert!(matches!(failed, RecordError::Invalid(_)));
    let mut extra = source_restrictions(Label::public());
    extra.insert(RecordInputId::Claim(ClaimId::parse("clm_unrelated").unwrap()),
        SourceRestrictions { label: Label::public(), rights: rights() });
    assert!(Claim::from_numeric(numeric(1,Meaning::Other,"v",ViewDecision::Visible),
        descriptor(),extra,&Label::public()).is_err());
}

#[test]
fn supersession_changes_identity_and_cannot_remove_inherited_confidentiality() {
    let restricted = Label::new([Restriction::Internal]).unwrap();
    let original = Claim::from_numeric(numeric(17,Meaning::Other,"original",ViewDecision::Visible),
        descriptor(),source_restrictions(restricted),&Label::public()).unwrap();
    let original_id = original.id().clone();
    let corrected = Claim::supersede(&original, numeric(18,Meaning::Other,"corrected",ViewDecision::Visible),
        descriptor(),source_restrictions(Label::public()),&Label::public()).unwrap();
    assert_eq!(original.id(), &original_id);
    assert!(original.verify_identity() && corrected.verify_identity());
    assert_eq!(corrected.supersedes(), Some(&original_id));
    assert_ne!(corrected.id(), original.id());
    let outsider = disclosure(original.world(), false);
    assert_eq!(corrected.project(&outsider.context(),&request(Meaning::Other,Meaning::Other)).unwrap(),
        Projected::NotFound);
    let reviewer = disclosure(original.world(), true);
    let shown = visible(corrected.project(&reviewer.context(),&request(Meaning::Other,Meaning::Other)).unwrap()).unwrap();
    assert!(matches!(shown,Rendered::Value { .. }));
}

#[test]
fn the_record_guard_preserves_numeric_state_and_proposition_bindings() {
    let hidden = Claim::from_numeric(numeric(123_456,Meaning::Other,"CANARY-vintage",ViewDecision::HideExistence),
        descriptor(),source_restrictions(Label::public()),&Label::public()).unwrap();
    let reader = disclosure(hidden.world(), false);
    assert_eq!(hidden.project(&reader.context(),&request(Meaning::Other,Meaning::Other)).unwrap(),
        Projected::NotFound);
    assert!(!format!("{hidden:?}").contains("CANARY"));
    assert!(!format!("{hidden:?}").contains("123456"));
    let mut public_reader=disclosure(hidden.world(),false);
    public_reader.usage.venue=DisclosureVenue::Public(scope("publication"));
    assert_eq!(hidden.project(&public_reader.context(),&request(Meaning::Other,Meaning::Other)).unwrap(),
        Projected::NotFound);
    let mut visible_existence=descriptor();
    visible_existence.existence=Existence::Under(Label::public());
    let hidden_source=Claim::from_numeric(numeric(17,Meaning::Other,"hidden",ViewDecision::HideExistence),
        visible_existence,source_restrictions(Label::new([Restriction::Internal]).unwrap()),
        &Label::public()).unwrap();
    assert_eq!(hidden_source.project(&reader.context(),&request(Meaning::Other,Meaning::Other)).unwrap(),
        Projected::NotFound);

    let scheduled = make(10,Meaning::Scheduled,"scheduled",descriptor());
    let projected = visible(scheduled.project(&reader.context(),
        &request(Meaning::Measured,Meaning::Measured)).unwrap()).unwrap_err();
    assert_eq!(projected.refusal_code(),Some(223));
}

#[test]
fn physical_clock_follows_support_not_qualification_validity_and_forecast_is_typed() {
    let mut invalid = descriptor();
    invalid.time = fpline_time::QuadTemporalStamp::new(facts().validity,
        fpline_time::SupportedTime::at(time(0)),fpline_time::AvailabilityTime::at(time(0)),
        fpline_time::TimeEvidence::new(fpline_time::TimeSource::Filing,time(1),Some(0)).unwrap());
    assert!(Claim::from_numeric(numeric(1,Meaning::Other,"v",ViewDecision::Visible),
        invalid,source_restrictions(Label::public()),&Label::public()).is_err());
    let mut invalid = descriptor();
    invalid.forecast=Some(RuntimeId::parse("clm_wrong").unwrap());
    assert!(Claim::from_numeric(numeric(1,Meaning::Other,"v",ViewDecision::Visible),
        invalid,source_restrictions(Label::public()),&Label::public()).is_err());
}

#[test]
fn actual_canonical_values_remain_named_internal_even_when_lane_is_public() {
    let claim=make(1,Meaning::Other,"v",descriptor());
    let mut reader=disclosure(claim.world(),false);
    reader.usage.venue=DisclosureVenue::Public(scope("publication"));
    let error=visible(claim.project(&reader.context(),&request(Meaning::Other,Meaning::Other)).unwrap()).unwrap_err();
    assert_eq!(error.refusal_code(),Some(346));
}

#[test]
fn rights_from_every_material_source_are_retained_at_disclosure() {
    let source=SourceRights { source:digest("restricted source"),terms:digest("source terms") };
    let restrictions=BTreeMap::from([(RecordInputId::Claim(ClaimId::parse("clm_source").unwrap()),SourceRestrictions {
        label:Label::public(),rights:RightsManifest::new([source]).unwrap(),
    })]);
    let claim=Claim::from_numeric(numeric(1,Meaning::Other,"v",ViewDecision::Visible),descriptor(),
        restrictions,&Label::public()).unwrap();
    let reader=disclosure(&WorldId::parse("shp.fixture").unwrap(),false);
    let error=claim.project(&reader.context(),&request(Meaning::Other,Meaning::Other)).unwrap_err();
    assert_eq!(refusal(error).code.number(),344);
}

#[test]
fn qualified_transform_order_does_not_change_the_record_identity() {
    let first=numeric(2,Meaning::Other,"v",ViewDecision::Visible);
    let second=numeric(2,Meaning::Other,"v",ViewDecision::Visible);
    let operation=qualified("transform.additive_union");
    let a=NumericClaim::additive_union(&[&first,&second],&operation,TemporalResolution::DailyOrCoarser).unwrap();
    let b=NumericClaim::additive_union(&[&second,&first],&operation,TemporalResolution::DailyOrCoarser).unwrap();
    let ca=Claim::from_numeric(a,descriptor(),source_restrictions(Label::public()),&Label::public()).unwrap();
    let cb=Claim::from_numeric(b,descriptor(),source_restrictions(Label::public()),&Label::public()).unwrap();
    assert_eq!(ca.id(),cb.id());
    assert_ne!(ca.id(),make(2,Meaning::Other,"v",descriptor()).id());
    assert!(ca.verify_identity());
}
