use fpline_claim::*;
use fpline_time::{Instant, TimeInterval};
use fpline_units::{Digest, WorldId, hash};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

fn id(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }
fn digest(value: &str) -> Digest { hash(value.as_bytes()) }
fn world() -> WorldId { WorldId::parse("shp.privacyfixture").unwrap() }
fn time(value: i64) -> Instant { Instant::from_unix_seconds(value) }
fn validity() -> TimeInterval { TimeInterval::new(time(0), time(100)).unwrap() }
fn label(values: impl IntoIterator<Item = Restriction>) -> Label { Label::new(values).unwrap() }
fn shipper(name: &str) -> Label { label([Restriction::ShipperConfidential(id(name))]) }
fn viewer(name: &str) -> ViewerContext {
    ViewerContext::from_resolved(world(), Recipient::Principal(id(name)), id("review"), time(10))
}
fn public_viewer() -> ViewerContext {
    ViewerContext::from_resolved(world(), Recipient::Public, id("review"), time(10))
}
fn use_form(form: DisclosureForm) -> DisclosureUse {
    DisclosureUse { venue: DisclosureVenue::Internal(id("review-room")), form, sources: BTreeMap::new() }
}
fn public_use(form: DisclosureForm) -> DisclosureUse {
    DisclosureUse { venue: DisclosureVenue::Public(id("release")), form, sources: BTreeMap::new() }
}
fn grant(name: &str, principal: &str, compartments: Label, access: EntitlementAccess) -> EntitlementGrant {
    EntitlementGrant { id: id(name), principal: id(principal), world: world(), compartments,
        purposes: BTreeSet::from([id("review")]), access, validity: validity() }
}
fn policy(grants: Vec<EntitlementGrant>) -> DisclosurePolicy {
    DisclosurePolicy::new(1, vec![(world(),Label::public())], grants, Vec::new()).unwrap()
}
fn output<'a>(world: &'a WorldId, label: &'a Label, existence: &'a Existence, rights: &'a RightsManifest) -> GuardedOutput<'a> {
    GuardedOutput { world, label, existence, digest: digest("synthetic private content"), rights }
}
fn code(error: ClaimError) -> RefusalCode {
    match error { ClaimError::Refused(refusal) => refusal.code, other => panic!("expected registered refusal: {other}") }
}

#[test]
fn join_two_shippers_requires_every_compartment() {
    let a = shipper("shipper-a");
    let b = shipper("shipper-b");
    let both = a.join(&b).unwrap();
    assert!(both.contains_all(&a) && both.contains_all(&b));
    assert!(!a.contains_all(&both));
    let w = world(); let rights = RightsManifest::default(); let existence = Existence::ContentOnly;
    let alice = viewer("alice"); let usage = use_form(DisclosureForm::TypedValue);
    let only_a = policy(vec![grant("a", "alice", a.clone(), EntitlementAccess::Content)]);
    let context = ViewContext { viewer: &alice, policy: &only_a, usage: &usage };
    let result: Projected<()> = guard(Some(output(&w,&both,&existence,&rights)),&context,|| panic!("not entitled to shipper b")).unwrap();
    assert_eq!(result,Projected::NotFound);
    let all = policy(vec![grant("a", "alice", a, EntitlementAccess::Content),
        grant("b", "alice", b, EntitlementAccess::Content)]);
    assert_eq!(guard(Some(output(&w,&both,&existence,&rights)),&ViewContext{viewer:&alice,policy:&all,usage:&usage},|| 7).unwrap(),Projected::Visible(7));
}

#[test]
fn label_join_laws_and_canonical_order_hold_for_all_small_sets() {
    let atoms = [
        Restriction::Internal, Restriction::NonPublicTf, Restriction::Ssi,
        Restriction::ShipperConfidential(id("a")), Restriction::ShipperConfidential(id("b")),
        Restriction::OperatorConfidential(id("operator-17")), Restriction::Ceii(id("review")),
    ];
    let labels: Vec<_> = (0_u32..128).map(|mask| label(atoms.iter().enumerate()
        .filter(|(i,_)| mask & (1 << i) != 0).map(|(_,r)|r.clone()))).collect();
    for (index,a) in labels.iter().enumerate() {
        assert_eq!(a.join(a).unwrap(),*a);
        assert_eq!(a.join(&Label::public()).unwrap(),*a);
        let b = &labels[(index*17+3)%labels.len()];
        let c = &labels[(index*31+7)%labels.len()];
        let joined = a.join(b).unwrap();
        assert_eq!(joined,b.join(a).unwrap());
        assert!(joined.contains_all(a) && joined.contains_all(b));
        assert_eq!(a.join(&b.join(c).unwrap()).unwrap(),a.join(b).unwrap().join(c).unwrap());
        let reversed = label(a.restrictions().iter().rev().cloned());
        assert_eq!(a.canonical_bytes(),reversed.canonical_bytes());
        assert_eq!(a.digest(),reversed.digest());
    }
    let mut public = b"fpline.label/1\0".to_vec();
    public.extend_from_slice(&0_u64.to_le_bytes());
    assert_eq!(Label::public().canonical_bytes(),public);
    assert_ne!(shipper("a").canonical_bytes(),shipper("b").canonical_bytes());
}

#[test]
fn ceii_purpose_and_operator_restrictions_intersect() {
    let ceii = label([Restriction::Ceii(id("review"))]);
    let operator = label([Restriction::OperatorConfidential(id("operator-17"))]);
    let joined = ceii.join(&operator).unwrap();
    let w=world(); let rights=RightsManifest::default(); let existence=Existence::ContentOnly;
    let mut permission=grant("all","alice",joined.clone(),EntitlementAccess::Content);
    permission.purposes.insert(id("marketing"));
    let policy=policy(vec![permission]); let usage=use_form(DisclosureForm::Artifact);
    let alice=viewer("alice");
    assert!(matches!(guard(Some(output(&w,&joined,&existence,&rights)),&ViewContext{viewer:&alice,policy:&policy,usage:&usage},|| 1).unwrap(),Projected::Visible(1)));
    let wrong=ViewerContext::from_resolved(w.clone(),Recipient::Principal(id("alice")),id("marketing"),time(10));
    assert_eq!(guard(Some(output(&w,&joined,&existence,&rights)),&ViewContext{viewer:&wrong,policy:&policy,usage:&usage},|| panic!("wrong CEII purpose")).unwrap(),Projected::<()>::NotFound);
    let impossible=joined.join(&label([Restriction::Ceii(id("another-purpose"))])).unwrap();
    assert_eq!(guard(Some(output(&w,&impossible,&existence,&rights)),&ViewContext{viewer:&alice,policy:&policy,usage:&usage},|| panic!("incompatible purposes")).unwrap(),Projected::<()>::NotFound);
}

#[test]
fn sender_taint_survives_public_citations_and_world_calibration() {
    let private=label([Restriction::OperatorConfidential(id("operator-17")),Restriction::NonPublicTf]);
    let mut taint=SessionTaint::from_resolved_session(world(),id("author"),Label::public());
    taint.observe(&world(),&private).unwrap();
    taint.observe(&world(),&Label::public()).unwrap();
    let outbound=taint.outbound_label(&world(),&[&Label::public()]).unwrap();
    assert_eq!(outbound,private);
    let pack=derive_label(&[&private,&Label::public()],&Label::public()).unwrap();
    assert_eq!(pack,private);
    assert_eq!(code(taint.observe(&WorldId::parse("shp.other").unwrap(),&Label::public()).unwrap_err()),RefusalCode::WorldMismatch);
    assert_eq!(taint.label(),&private);
    let sim=WorldId::parse("sim.wsynthe.abcdef12").unwrap();
    let policy=DisclosurePolicy::new(1,vec![(sim.clone(),pack)],Vec::new(),Vec::new()).unwrap();
    let public=ViewerContext::from_resolved(sim.clone(),Recipient::Public,id("review"),time(10));
    let usage=public_use(DisclosureForm::PublicReplay);
    let own=Label::public(); let existence=Existence::Under(Label::public()); let rights=RightsManifest::default();
    assert_eq!(guard(Some(output(&sim,&own,&existence,&rights)),&ViewContext{viewer:&public,policy:&policy,usage:&usage},|| panic!("synthetic private world is not Public")).unwrap(),Projected::<()>::NotFound);
}

#[test]
fn redaction_reveals_only_digests_and_public_never_gets_a_fingerprint() {
    let secret=shipper("synthetic-canary-shipper");
    let discovery=label([Restriction::Internal]);
    let policy=policy(vec![grant("discover","reviewer",discovery.clone(),EntitlementAccess::Existence)]);
    let w=world();let existence=Existence::Under(discovery);let rights=RightsManifest::default();
    let reviewer=viewer("reviewer");let usage=use_form(DisclosureForm::TypedValue);
    let result:Projected<String>=guard(Some(output(&w,&secret,&existence,&rights)),&ViewContext{viewer:&reviewer,policy:&policy,usage:&usage},||panic!("redacted closure")).unwrap();
    let encoded=result.suppressed_json().unwrap();
    assert!(encoded.starts_with("{\"t\":\"redacted\",\"digest\":"));
    assert!(!encoded.contains("synthetic-canary-shipper"));
    assert!(!encoded.contains("Internal"));
    let public=public_viewer();let public_existence=Existence::Under(Label::public());
    assert_eq!(guard(Some(output(&w,&secret,&public_existence,&rights)),&ViewContext{viewer:&public,policy:&policy,usage:&usage},||panic!("public digest leak")).unwrap(),Projected::<()>::NotFound);
    // An authenticated officer is not the audience of their public export.
    let publication=public_use(DisclosureForm::TypedValue);
    assert_eq!(guard(Some(output(&w,&secret,&public_existence,&rights)),&ViewContext{viewer:&reviewer,policy:&policy,usage:&publication},||panic!("officer cannot export private digest")).unwrap(),Projected::<()>::NotFound);
}

#[test]
fn hidden_absent_wrong_world_and_overlarge_join_share_response_and_timing_class() {
    let w=world();let existence=Existence::ContentOnly;let rights=RightsManifest::default();
    let public=public_viewer();let usage=public_use(DisclosureForm::TypedValue);let empty=policy(Vec::new());
    let context=ViewContext{viewer:&public,policy:&empty,usage:&usage};
    let hidden:Projected<()>=guard(Some(output(&w,&shipper("secret"),&existence,&rights)),&context,||panic!("hidden")).unwrap();
    let absent:Projected<()>=guard(None,&context,||panic!("absent")).unwrap();
    let another=WorldId::parse("shp.other").unwrap();
    let foreign:Projected<()>=guard(Some(output(&another,&Label::public(),&existence,&rights)),&context,||panic!("foreign")).unwrap();
    for value in [&hidden,&foreign] {
        assert_eq!(value,&absent);assert_eq!(value.suppressed_json(),absent.suppressed_json());
        assert_eq!(value.timing_class(),absent.timing_class());
    }
    let a=label((0..MAX_LABEL_RESTRICTIONS).map(|i|Restriction::Restricted(id(&format!("a{i}")))));
    let b=label((0..MAX_LABEL_RESTRICTIONS).map(|i|Restriction::Restricted(id(&format!("b{i}")))));
    assert!(a.join(&b).is_err());
    let excessive=DisclosurePolicy::new(1,vec![(w.clone(),b)],Vec::new(),Vec::new()).unwrap();
    let overflow:Projected<()>=guard(Some(output(&w,&a,&existence,&rights)),&ViewContext{viewer:&public,policy:&excessive,usage:&usage},||panic!("overflow before disclosure")).unwrap();
    assert_eq!(overflow,absent);
}

#[test]
fn current_entitlements_are_rechecked_on_replay() {
    let private=shipper("a");let w=world();let rights=RightsManifest::default();let existence=Existence::ContentOnly;
    let alice=viewer("alice");let usage=use_form(DisclosureForm::TypedValue);
    let old=policy(vec![grant("old","alice",private.clone(),EntitlementAccess::Content)]);
    let current=DisclosurePolicy::new(2,vec![(w.clone(),Label::public())],Vec::new(),Vec::new()).unwrap();
    let calls=Cell::new(0);
    let value=guard(Some(output(&w,&private,&existence,&rights)),&ViewContext{viewer:&alice,policy:&old,usage:&usage},||{calls.set(calls.get()+1);7}).unwrap();
    assert_eq!(value,Projected::Visible(7));
    assert_eq!(guard(Some(output(&w,&private,&existence,&rights)),&ViewContext{viewer:&alice,policy:&current,usage:&usage},||{calls.set(calls.get()+1);7}).unwrap(),Projected::NotFound);
    assert_eq!(calls.get(),1);assert_ne!(old.digest(),current.digest());
    let expired=ViewerContext::from_resolved(w.clone(),Recipient::Principal(id("alice")),id("review"),time(100));
    assert_eq!(guard(Some(output(&w,&private,&existence,&rights)),&ViewContext{viewer:&expired,policy:&old,usage:&usage},||panic!("expired grant")).unwrap(),Projected::<()>::NotFound);
}

#[test]
fn joined_sources_preserve_all_compartments_and_terms_regardless_of_order() {
    let source = digest("same captured document");
    let terms = |name: &str| SourceRights { source, terms: digest(name) };
    let left = SourceRestrictions {
        label: shipper("a"), rights: RightsManifest::new([terms("original")]).unwrap(),
    };
    let right = SourceRestrictions {
        label: shipper("b"), rights: RightsManifest::new([terms("amended")]).unwrap(),
    };
    let combined = left.join(&right).unwrap();
    assert_eq!(right.join(&left).unwrap(), combined);
    assert_eq!(combined.join(&left).unwrap(), combined);
    assert_eq!(combined.label, label([Restriction::ShipperConfidential(id("a")),
        Restriction::ShipperConfidential(id("b"))]));
    assert_eq!(combined.rights.sources(), &BTreeSet::from([terms("original"), terms("amended")]));

    let mut full = SourceRestrictions {
        label: Label::public(),
        rights: RightsManifest::new((0..MAX_RIGHTS_SOURCES).map(|n| terms(&format!("v{n}")))).unwrap(),
    };
    assert_eq!(full.join(&full).unwrap(), full);
    assert!(left.join(&full).is_err());
    full.rights = RightsManifest::default();
    full.label = label((0..MAX_LABEL_RESTRICTIONS).map(|i| Restriction::Restricted(id(&format!("a{i}")))));
    assert!(full.join(&left).is_err());
}

fn rights_fixture() -> (SourceRights,RightsManifest,DisclosureUse,RightsGrant) {
    let source=SourceRights{source:digest("synthetic source bytes"),terms:digest("terms vintage 1")};
    let manifest=RightsManifest::new([source]).unwrap();
    let used=SourceUse{
        fields:BTreeSet::from([id("quantity")]),byte_objects:BTreeSet::from([digest("raw page")]),
        reconstruction_inputs:BTreeSet::from([digest("fitted card")]),
        conditions:BTreeMap::from([(id("attribution"),digest("checked attribution receipt"))]),
    };
    let usage=DisclosureUse{venue:DisclosureVenue::Internal(id("review-room")),form:DisclosureForm::TypedValue,sources:BTreeMap::from([(source,used.clone())])};
    let grant=RightsGrant{
        id:id("grant.fixture"),source,world:world(),recipients:BTreeSet::from([Recipient::Principal(id("alice"))]),
        purposes:BTreeSet::from([id("review")]),venues:BTreeSet::from([usage.venue.clone()]),forms:BTreeSet::from([usage.form]),
        fields:used.fields.clone(),byte_objects:used.byte_objects.clone(),reconstruction_inputs:used.reconstruction_inputs.clone(),
        required_conditions:BTreeSet::from([id("attribution")]),validity:validity(),
    };
    (source,manifest,usage,grant)
}

#[test]
fn rights_check_is_independent_and_binds_every_actual_operation_coordinate() {
    let (source,manifest,usage,permission)=rights_fixture();
    let policy=DisclosurePolicy::new(1,vec![(world(),Label::public())],Vec::new(),vec![permission]).unwrap();
    let w=world();let public=Label::public();let existence=Existence::ContentOnly;let alice=viewer("alice");
    let access=|usage:&DisclosureUse, viewer:&ViewerContext| guard(
        Some(output(&w,&public,&existence,&manifest)),&ViewContext{viewer,policy:&policy,usage},||7);
    assert_eq!(access(&usage,&alice).unwrap(),Projected::Visible(7));
    let mut mutations=Vec::new();
    let mut missing=usage.clone();missing.sources.clear();mutations.push(missing);
    let mut field=usage.clone();field.sources.get_mut(&source).unwrap().fields.insert(id("locator"));mutations.push(field);
    let mut bytes=usage.clone();bytes.sources.get_mut(&source).unwrap().byte_objects.insert(digest("ungranted bytes"));mutations.push(bytes);
    let mut reconstruction=usage.clone();reconstruction.sources.get_mut(&source).unwrap().reconstruction_inputs.insert(digest("reconstructing seed"));mutations.push(reconstruction);
    let mut attribution=usage.clone();attribution.sources.get_mut(&source).unwrap().conditions.clear();mutations.push(attribution);
    let mut venue=usage.clone();venue.venue=DisclosureVenue::External(id("model-vendor"));mutations.push(venue);
    let mut form=usage.clone();form.form=DisclosureForm::Artifact;mutations.push(form);
    let mut terms=usage.clone();let old=terms.sources.remove(&source).unwrap();
    terms.sources.insert(SourceRights{terms:digest("different terms vintage"),..source},old);mutations.push(terms);
    for changed in &mutations {
        assert_eq!(code(access(changed,&alice).unwrap_err()),RefusalCode::GrantConditionsExceeded);
    }
    assert_eq!(code(access(&usage,&viewer("bob")).unwrap_err()),RefusalCode::GrantConditionsExceeded);
    let other_purpose=ViewerContext::from_resolved(w.clone(),Recipient::Principal(id("alice")),id("fit"),time(10));
    assert_eq!(code(access(&usage,&other_purpose).unwrap_err()),RefusalCode::GrantConditionsExceeded);
    let expired=ViewerContext::from_resolved(w.clone(),Recipient::Principal(id("alice")),id("review"),time(100));
    assert_eq!(code(access(&usage,&expired).unwrap_err()),RefusalCode::GrantConditionsExceeded);
}

#[test]
fn transitive_rights_intersect_and_cannot_be_omitted_from_manifest() {
    let (first,manifest,mut usage,first_grant)=rights_fixture();
    let second=SourceRights{source:digest("second source"),terms:digest("second terms")};
    let joined=manifest.join(&RightsManifest::new([second]).unwrap()).unwrap();
    assert_eq!(joined.sources().len(),2);
    assert_eq!(joined.canonical_bytes(),RightsManifest::new([second,first]).unwrap().canonical_bytes());
    usage.sources.insert(second,usage.sources.get(&first).unwrap().clone());
    let mut second_grant=first_grant.clone();second_grant.id=id("grant.second");second_grant.source=second;
    second_grant.recipients=BTreeSet::from([Recipient::Principal(id("bob"))]);
    let policy=DisclosurePolicy::new(1,vec![(world(),Label::public())],Vec::new(),vec![first_grant,second_grant]).unwrap();
    let w=world();let public=Label::public();let existence=Existence::ContentOnly;let alice=viewer("alice");
    let context=ViewContext{viewer:&alice,policy:&policy,usage:&usage};
    assert_eq!(code(guard(Some(output(&w,&public,&existence,&joined)),&context,||panic!("incompatible recipients")).unwrap_err()),RefusalCode::GrantConditionsExceeded);
    // The additional declared source use is still checked with a smaller manifest.
    assert_eq!(code(guard(Some(output(&w,&public,&existence,&manifest)),&context,||panic!("omitted transitive source")).unwrap_err()),RefusalCode::GrantConditionsExceeded);
}

#[test]
fn lower_lane_ceii_ingest_and_m0_declassification_refuse() {
    let private=shipper("private");let w=world();let existence=Existence::ContentOnly;let rights=RightsManifest::default();
    let public=public_viewer();let policy=policy(Vec::new());let usage=public_use(DisclosureForm::Artifact);
    let result=guard_export(output(&w,&private,&existence,&rights),&ViewContext{viewer:&public,policy:&policy,usage:&usage},||panic!("lower lane"));
    assert_eq!(code(result.unwrap_err()),RefusalCode::LaneDowngrade);
    assert_eq!(code(check_ingest_label(&label([Restriction::Ceii(id("review"))])).unwrap_err()),RefusalCode::CeiiAtIngest);
    assert!(check_ingest_label(&Label::public()).is_ok());
    assert_eq!(code(request_declassification_m0().unwrap_err()),RefusalCode::DeclassifyWithoutToken);
    assert_eq!(code(request_public_naming_m0().unwrap_err()),RefusalCode::RealPipelineNamed);
}

#[test]
fn log_self_redacts_and_checks_log_rights_before_materializing() {
    let private=shipper("synthetic-canary");
    let policy=policy(vec![grant("reader","alice",private.clone(),EntitlementAccess::Content)]);
    let w=world();let existence=Existence::ContentOnly;let rights=RightsManifest::default();
    let alice=viewer("alice");let usage=use_form(DisclosureForm::TypedValue);
    let result:Projected<String>=guard_log(Some(output(&w,&private,&existence,&rights)),&ViewContext{viewer:&alice,policy:&policy,usage:&usage},||panic!("log must never materialize restricted bytes")).unwrap();
    assert!(matches!(result,Projected::Redacted{..}));
    assert!(!result.suppressed_json().unwrap().contains("synthetic-canary"));
    // A public form implies a public audience even if an authenticated caller
    // supplied an Internal venue. Normalizing the operation to Log cannot erase it.
    let public_form=use_form(DisclosureForm::PublicReplay);
    let public_log:Projected<String>=guard_log(Some(output(&w,&private,&existence,&rights)),
        &ViewContext{viewer:&alice,policy:&policy,usage:&public_form},||panic!("public replay fingerprint")).unwrap();
    assert_eq!(public_log,Projected::NotFound);
    assert!(!public_log.suppressed_json().unwrap().contains(&digest("synthetic private content").to_hex()));
    let (_,manifest,usage,permission)=rights_fixture();
    let rights_policy=DisclosurePolicy::new(1,vec![(w.clone(),Label::public())],Vec::new(),vec![permission]).unwrap();
    let public=Label::public();
    assert_eq!(code(guard_log(Some(output(&w,&public,&existence,&manifest)),&ViewContext{viewer:&alice,policy:&rights_policy,usage:&usage},||panic!("read grant is not log grant")).unwrap_err()),RefusalCode::GrantConditionsExceeded);
}

#[test]
fn lane_explanation_cannot_be_attached_to_a_less_restricted_record() {
    let private=shipper("synthetic-canary-owner");
    let explanation=LaneExplanation::new(vec![LabelInput{digest:digest("private input"),label:private.clone()}],Label::public()).unwrap();
    let public=Label::public();let w=world();let existence=Existence::ContentOnly;let rights=RightsManifest::default();
    let alice=viewer("alice");let policy=policy(Vec::new());let usage=use_form(DisclosureForm::TypedValue);
    let error=guard_lane_show(Some(output(&w,&public,&existence,&rights)),&ViewContext{viewer:&alice,policy:&policy,usage:&usage},&explanation).unwrap_err();
    assert!(!format!("{error}").contains("synthetic-canary-owner"));
    assert_eq!(code(error),RefusalCode::LaneDowngrade);
    assert_eq!(guard_lane_show(None,&ViewContext{viewer:&alice,policy:&policy,usage:&usage},&explanation).unwrap(),Projected::NotFound);
}

fn alias_table() -> (AliasTable,Vec<(ScopeId,PublicAlias)>) {
    let assignments=vec![
        (id("synthetic-private-pipeline-name"),PublicAlias::new(AliasKind::GasSystem,2).unwrap()),
        (id("synthetic-private-operator"),PublicAlias::new(AliasKind::Operator,1).unwrap()),
    ];
    let release=id("synthetic-private-release");
    let pin=AliasTable::assignment_pin(&world(),&release,assignments.clone()).unwrap();
    (AliasTable::load_pinned(world(),release,assignments.clone(),pin).unwrap(),assignments)
}

#[test]
fn public_projection_has_stable_slots_and_omits_every_source_identifier() {
    let (table,assignments)=alias_table();
    let mut reversed=assignments.clone();reversed.reverse();
    let pin=AliasTable::assignment_pin(&world(),table.release(),reversed.clone()).unwrap();
    assert_eq!(pin,table.pin());
    let same=AliasTable::load_pinned(world(),table.release().clone(),reversed,pin).unwrap();
    let w=world();let public=Label::public();let existence=Existence::ContentOnly;let rights=RightsManifest::default();
    let viewer=public_viewer();let policy=policy(Vec::new());let usage=public_use(DisclosureForm::UnnamedPublication);
    let subjects:Vec<_>=assignments.iter().map(|(id,_)|id.clone()).collect();
    let project=|table:&AliasTable| project_unnamed(output(&w,&public,&existence,&rights),&ViewContext{viewer:&viewer,policy:&policy,usage:&usage},table,&subjects).unwrap();
    let Projected::Visible(view)=project(&table) else{panic!("public unnamed view")};
    assert_eq!(project(&same),Projected::Visible(view.clone()));
    assert_eq!(view.to_json(),"{\"aliases\":[\"SYS-GAS-2\",\"OPID-A\"]}");
    for forbidden in ["synthetic-private","source","digest","locator","docket","tariff","CID","sha256"] {
        assert!(!view.to_json().contains(forbidden));
    }
    assert!(!view.to_json().contains(&table.pin().to_hex()));
    assert!(!format!("{table:?}").contains("synthetic-private"));
    let wrong_pin=digest("not the sealed table");
    assert!(AliasTable::load_pinned(w,table.release().clone(),assignments,wrong_pin).is_err());
}

#[test]
fn public_projection_cannot_use_internal_entitlement_or_a_private_world() {
    let (table,assignments)=alias_table();
    let subjects:Vec<_>=assignments.iter().map(|(id,_)|id.clone()).collect();
    let private=shipper("a");let w=world();let existence=Existence::ContentOnly;let rights=RightsManifest::default();
    let alice=viewer("alice");
    let policy=policy(vec![grant("reader","alice",private.clone(),EntitlementAccess::Content)]);
    let internal=use_form(DisclosureForm::TypedValue);
    assert_eq!(code(project_unnamed(output(&w,&private,&existence,&rights),&ViewContext{viewer:&alice,policy:&policy,usage:&internal},&table,&subjects).unwrap_err()),RefusalCode::LaneDowngrade);
    let public=public_use(DisclosureForm::UnnamedPublication);
    assert_eq!(code(project_unnamed(output(&w,&private,&existence,&rights),&ViewContext{viewer:&alice,policy:&policy,usage:&public},&table,&subjects).unwrap_err()),RefusalCode::LaneDowngrade);
    let world_private=DisclosurePolicy::new(1,vec![(w.clone(),private)],Vec::new(),Vec::new()).unwrap();
    assert_eq!(code(project_unnamed(output(&w,&Label::public(),&existence,&rights),&ViewContext{viewer:&alice,policy:&world_private,usage:&public},&table,&subjects).unwrap_err()),RefusalCode::LaneDowngrade);
}

#[test]
fn world_challenge_scope_and_public_naming_fail_without_content_leaks() {
    let private=label([Restriction::Internal]);
    let policy=policy(vec![grant("internal","alice",private.clone(),EntitlementAccess::Content)]);
    let w=world();let existence=Existence::ContentOnly;let rights=RightsManifest::default();
    let alice=viewer("alice");let usage=use_form(DisclosureForm::WorldChallenge);
    assert_eq!(guard_world_challenge(Some(output(&w,&private,&existence,&rights)),&ViewContext{viewer:&alice,policy:&policy,usage:&usage},||"SYS-GAS-2").unwrap(),Projected::Visible("SYS-GAS-2"));
    let bob=viewer("bob");
    let error=guard_world_challenge(Some(output(&w,&private,&existence,&rights)),&ViewContext{viewer:&bob,policy:&policy,usage:&usage},||panic!("synthetic-canary-name")).unwrap_err();
    assert!(!format!("{error}").contains("synthetic-canary-name"));
    assert_eq!(code(error),RefusalCode::AccessClassViolation);
    let public=public_use(DisclosureForm::WorldChallenge);
    assert_eq!(code(guard_world_challenge(Some(output(&w,&private,&existence,&rights)),&ViewContext{viewer:&bob,policy:&policy,usage:&public},||panic!("both scope and public naming fail")).unwrap_err()),RefusalCode::AccessClassViolation);
    // The entitled principal that sees the Internal view above is refused 602 when
    // only the venue changes to an External recipient, before the closure runs.
    let external=DisclosureUse{venue:DisclosureVenue::External(id("outside-counsel")),form:DisclosureForm::WorldChallenge,sources:BTreeMap::new()};
    let error=guard_world_challenge(Some(output(&w,&private,&existence,&rights)),&ViewContext{viewer:&alice,policy:&policy,usage:&external},||panic!("external-venue-canary")).unwrap_err();
    assert!(!format!("{error}").contains("external-venue-canary"));
    assert_eq!(code(error),RefusalCode::AccessClassViolation);
    assert_eq!(RefusalCode::AccessClassViolation.number(),602);
    assert_eq!(code(request_public_naming_m0().unwrap_err()),RefusalCode::RealPipelineNamed);
}

#[test]
fn seeded_public_projection_corpus_never_materializes_restricted_canaries() {
    let policy=policy(Vec::new());let w=world();let public=public_viewer();
    let existence=Existence::Under(Label::public());let rights=RightsManifest::default();
    let forms=[DisclosureForm::TypedValue,DisclosureForm::FreeText,DisclosureForm::Artifact,
        DisclosureForm::Identifier,DisclosureForm::JobMetadata,DisclosureForm::Receipt,DisclosureForm::Log,
        DisclosureForm::PublicLeaderboard,DisclosureForm::PublicReplay,DisclosureForm::RobotDocs];
    let mut seed=0x037_5eed_u64;let calls=Cell::new(0);
    for trial in 0..10_000 {
        seed=seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let canary=format!("synthetic-canary-{trial}-{seed}");
        let restriction=match seed%6 {
            0=>Restriction::Internal,1=>Restriction::NonPublicTf,2=>Restriction::Ssi,
            3=>Restriction::ShipperConfidential(id(&format!("shipper-{trial}"))),
            4=>Restriction::OperatorConfidential(id(&format!("operator-{trial}"))),
            _=>Restriction::Ceii(id("review")),
        };
        let private=label([restriction]);
        let usage=public_use(forms[usize::try_from(seed%u64::try_from(forms.len()).unwrap()).unwrap()]);
        let record=GuardedOutput{digest:digest(&canary),..output(&w,&private,&existence,&rights)};
        let projected=guard(Some(record),&ViewContext{viewer:&public,policy:&policy,usage:&usage},||{calls.set(calls.get()+1);canary.clone()}).unwrap();
        assert_eq!(projected,Projected::NotFound);
        let wire=projected.suppressed_json().unwrap();
        assert!(!wire.contains(&canary));assert!(!wire.contains(&record.digest.to_hex()));
    }
    assert_eq!(calls.get(),0);
}
