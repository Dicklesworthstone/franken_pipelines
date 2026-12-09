use fpline_envelope::json;
use fpline_registry::{Idempotency, Mode, Registry, Rows, VerbEffect};
use fpline_verbs::*;
use std::{cell::Cell, collections::BTreeMap, convert::Infallible};

#[path = "../../../data/fixtures/bd-012/world_id_cases.rs"]
mod world_id_cases;

fn world() -> WorldId { WorldId::parse("shp.acme").unwrap() }

fn registered_row(id: &str) -> VerbRow {
    let registry = Registry::load("class_effects.toml", include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"), "/../../fixtures/golden/registry/verbs/class_effects.toml"
    ))).unwrap();
    let Rows::Verbs(rows) = registry.rows() else { panic!("verb fixture"); };
    rows.iter().find(|row| row.id == id).unwrap().clone()
}
fn row(family: &str) -> VerbRow {
    VerbRow {
        id: "forecast.register".into(), class: VerbClass::Prepare, effect: VerbEffect::Record,
        key_family: Some(family.into()), modes: vec![Mode::Shadow],
        input_schema: "fpline.forecast.register/1".into(), output_schema: "fpline.envelope/1".into(),
        refusals: vec![201, 305, 309, 560, 561], idempotency: Idempotency::Required,
        examples: vec![], mcp_cluster: "forecast".into(), tui_view: "forecast".into(),
        required_principal: None,
    }
}
fn respondent(id: &str) -> Respondent {
    Respondent::new(RespondentKind::FercCid, id).unwrap()
}
fn families() -> KeyFamilies {
    KeyFamilies::new(vec![
        FamilyRule::forecast(), FamilyRule::packet(),
        FamilyRule::new("fa.accrual", vec![ScopeRule::Prefix("BK-".into())], None,
            vec![TimeKind::ProductionMonth]).unwrap(),
        FamilyRule::new("case", vec![ScopeRule::Prefix("CTR-".into())], None, vec![
            TimeKind::GasDay, TimeKind::NominationMonth, TimeKind::ProductionMonth,
            TimeKind::FiscalYear, TimeKind::Quarter, TimeKind::Window, TimeKind::None,
        ]).unwrap(),
    ]).unwrap()
}
fn key(scope: &str, generation: u64) -> Key {
    families().parse(&format!("fpline1:shp.acme:fc:{scope}:p700.line9:FY2026:g{generation}")).unwrap()
}
fn roster() -> FilingRoster {
    FilingRoster::new(world(), 1, vec![
        (respondent("C999000"), Some("SYS-LIQ-1".into())),
        (respondent("C999001"), None),
    ]).unwrap()
}
fn bindings() -> RequestBindings {
    RequestBindings {
        filing: Some(FilingOrigin::new(respondent("C999001"), "original").unwrap()),
        ..RequestBindings::default()
    }
}
fn request(body: &[u8], bindings: RequestBindings) -> CanonicalRequest {
    let JsonValue::Object(args) = json::parse(body).unwrap() else { panic!("object fixture"); };
    CanonicalRequest::new(&row("fc"), world(), args, bindings).unwrap()
}
fn context<'a>(world: &'a WorldId, roster: &'a FilingRoster) -> AdmissionContext<'a> {
    AdmissionContext { active_world: world, authorization: Ok(()),
        surface: Surface::Agent, filing_roster: Some(roster) }
}
fn stored(key: &Key, request: &CanonicalRequest, current: Option<Key>) -> KeySnapshot<String> {
    KeySnapshot {
        existing: Some(KeyRecord::new(key.clone(), request.digest(), "original typed outcome".into(),
            RuntimeId::parse("rcpt_original").unwrap())),
        current,
    }
}
fn deny() -> Refusal {
    Refusal::new(306, "CapabilityDenied", "Current principal lacks the required capability.",
        vec![], vec![]).unwrap()
}
fn code<E>(result: &Result<Admission<String>, AdmissionError<E>>) -> Option<u16> {
    match result {
        Err(AdmissionError::Refused(error)) => error.refusal_code(),
        Err(AdmissionError::Unauthorized(refusal)) => Some(refusal.code()),
        _ => None,
    }
}

#[test]
fn world_and_time_forms_round_trip_through_the_existing_world_owner() {
    let registry = families();
    let corpus = world_id_cases::load().unwrap();
    for world in corpus.valid {
        for time in ["GD2027-03-14.TIM", "NM2027-09", "PM2027-03", "FY2026",
            "Q2027Q1", "W20270301-20270331", "NT"]
        {
            let text = format!("fpline1:{world}:case:CTR-42:MTR-1.correction2:{time}:g0");
            let key = registry.parse(&text).unwrap_or_else(|err| panic!("{text:?}: {err}"));
            assert_eq!(key.world().to_string(), world);
            assert_eq!(key.to_string(), text);
        }
    }
    for (world, _) in corpus.malformed {
        let text = format!("fpline1:{world}:case:CTR-42:MTR-1.correction2:NT:g0");
        assert_eq!(registry.parse(&text).unwrap_err(), VerbError::InvalidKey, "{world:?}");
    }
    for bad in ["GD2027-02-30.TIM", "GD1900-02-29.TIM", "GD2027-03-14.",
        "NM2027-00", "PM2027-13", "FY0000", "Q2027Q0", "Q2027Q5",
        "W20270331-20270301", "W20270230-20270301", "NT.extra", "QéQ1", "GDé.TIM"]
    { assert!(TimeCoordinate::parse(bad).is_err(), "{bad}"); }
    assert!(TimeCoordinate::parse("GD2000-02-29.TIM").is_ok());
    for bad in ["fpline1:prod.acme:case:CTR-1:s:NT:g0",
        "fpline1:shp.acme:case:CTR-1:s:NT:g01", "fpline1:shp.acme:case:CTR-1:s:NT:g+1",
        "fpline1:shp.acme:unknown:CTR-1:s:NT:g0", "fpline1:shp.acme:case:CTR-1:s:NT:g18446744073709551616"]
    { assert!(registry.parse(bad).is_err(), "{bad}"); }
}

#[test]
fn packet_filing_and_fa_family_constraints_cannot_be_widened_by_a_registry_row() {
    let registry = families();
    for scope in ["SYS-LIQ-1", "C999001"] {
        let text = format!("fpline1:shp.acme:pkt:{scope}:rsc_revcos:FY2025:g0");
        assert_eq!(registry.parse(&text).unwrap().to_string(), text);
    }
    assert!(registry.parse("fpline1:shp.acme:pkt:CTR-0042:rsc_revcos:FY2025:g0").is_err());
    assert!(registry.parse("fpline1:shp.acme:pkt:CID-C999001:rsc_revcos:FY2025:g0").is_err());
    assert!(registry.parse("fpline1:shp.acme:pkt:C999001:other:FY2025:g0").is_err());
    let fa = "fpline1:shp.acme:fa.accrual:BK-1:E1.SYS-GAS-1:PM2027-03:g0";
    assert_eq!(registry.parse(fa).unwrap().to_string(), fa);
    assert!(registry.parse(&fa.replace("PM2027-03", "FY2027")).is_err());
    let widened = KeyFamilies::new(vec![FamilyRule::new("pkt",
        vec![ScopeRule::Prefix("CTR-".into())], None, vec![TimeKind::None]).unwrap()]).unwrap();
    assert!(widened.parse("fpline1:shp.acme:pkt:CTR-42:other:NT:g0").is_err());
    assert!(KeyFamilies::new(vec![FamilyRule::forecast(), FamilyRule::forecast()]).is_err());
}

#[test]
fn ppa_subject_binds_source_and_cannot_be_widened() {
    let registry = KeyFamilies::new(vec![FamilyRule::ppa()]).unwrap();
    for valid in [
        "fpline1:shp.acme:ppa:CTR-42:MTR-1.corr_v2:PM2027-03:g0",
        "fpline1:shp.acme:ppa:CTR-42:PT-ALPHA.src.v3:PM2027-03:g1",
    ] {
        assert_eq!(registry.parse(valid).unwrap().to_string(), valid);
    }
    for bad in [
        "fpline1:shp.acme:ppa:CTR-42:MTR-1:PM2027-03:g0",
        "fpline1:shp.acme:ppa:CTR-42:MTR-1.:PM2027-03:g0",
        "fpline1:shp.acme:ppa:CTR-42:.corr_v2:PM2027-03:g0",
        "fpline1:shp.acme:ppa:CTR-42:MTR-1..corr_v2:PM2027-03:g0",
        "fpline1:shp.acme:ppa:CTR-42:MTR-1.corr_v2:FY2027:g0",
        "fpline1:shp.acme:ppa:CTR-42:MTR-1.corr_v2:NT:g0",
        "fpline1:shp.acme:ppa:SYS-LIQ-1:MTR-1.corr_v2:PM2027-03:g0",
    ] {
        assert_eq!(registry.parse(bad).unwrap_err(), VerbError::InvalidFamily, "{bad}");
    }
    let widened = KeyFamilies::new(vec![FamilyRule::new(
        "ppa",
        vec![ScopeRule::Prefix("CTR-".into()), ScopeRule::Prefix("SYS-".into()), ScopeRule::Respondent],
        None,
        vec![TimeKind::None, TimeKind::FiscalYear, TimeKind::ProductionMonth],
    ).unwrap()]).unwrap();
    assert_eq!(
        widened.parse("fpline1:shp.acme:ppa:CTR-42:MTR-1:PM2027-03:g0").unwrap_err(),
        VerbError::InvalidFamily
    );
    assert_eq!(
        widened.parse("fpline1:shp.acme:ppa:CTR-42:MTR-1.corr_v2:NT:g0").unwrap_err(),
        VerbError::InvalidFamily
    );
    assert_eq!(
        widened.parse("fpline1:shp.acme:ppa:SYS-LIQ-1:MTR-1.corr_v2:PM2027-03:g0").unwrap_err(),
        VerbError::InvalidFamily
    );
    assert_eq!(
        widened.parse("fpline1:shp.acme:ppa:C999001:MTR-1.corr_v2:PM2027-03:g0").unwrap_err(),
        VerbError::InvalidFamily
    );
}

#[test]
fn filing_identity_allows_exactly_one_scope_per_respondent() {
    let roster = roster();
    assert!(roster.validate(&key("SYS-LIQ-1", 0), &respondent("C999000")).is_ok());
    assert!(roster.validate(&key("C999001", 0), &respondent("C999001")).is_ok());
    for (scope, who) in [("C999000", "C999000"), ("SYS-ALIAS", "C999000"),
        ("SYS-LIQ-1", "C999001"), ("C999002", "C999002")]
    {
        assert_eq!(roster.validate(&key(scope, 0), &respondent(who)),
            Err(VerbError::NoClaimInDomain));
    }
    assert!(FilingRoster::new(world(), 1, vec![
        (respondent("C999000"), Some("SYS-LIQ-1".into())),
        (respondent("C999001"), Some("SYS-LIQ-1".into())),
    ]).is_err());
}

#[test]
fn submitted_fields_and_exact_decimal_tokens_bind_the_request() {
    let original = request(br#"{"b":2,"a":1.0}"#, bindings());
    assert_eq!(original.digest(), request(br#" { "a": 1.0, "b": 2 } "#, bindings()).digest());
    assert_ne!(original.digest(), request(br#"{"a":1,"b":2}"#, bindings()).digest());
    for changed in [
        RequestBindings { explicit_anchor: Some(RuntimeId::parse("anc_explicit").unwrap()), ..bindings() },
        RequestBindings { recipient: Some("principal_b".into()), ..bindings() },
        RequestBindings { filing: Some(FilingOrigin::new(respondent("C999001"), "amended").unwrap()), ..bindings() },
        RequestBindings { workflow: Some(WorkflowOrigin::new(RuntimeId::parse("wfr_run1").unwrap(),
            "WF-01.step1", None, None).unwrap()), ..bindings() },
        RequestBindings { episode: Some(RuntimeId::parse("ep_episode1").unwrap()), ..bindings() },
        RequestBindings { decision_point: Some("decision1".into()), ..bindings() },
        RequestBindings { cursor: Some("cursor1".into()), ..bindings() },
    ] { assert_ne!(original.digest(), request(br#"{"b":2,"a":1.0}"#, changed).digest()); }
    let mut changed_row = row("fc");
    changed_row.id = "forecast.prepare".into();
    assert_ne!(original.digest(), CanonicalRequest::new(&changed_row, world(),
        BTreeMap::from([("a".into(), JsonValue::Number("1.0".into())), ("b".into(), JsonValue::unsigned(2))]),
        bindings()).unwrap().digest());
    // Same id, class, family, input schema, args, world and bindings; only the
    // registered effect changes (Prepare+Record -> Prepare+Effect, both valid).
    let JsonValue::Object(same_args) = json::parse(br#"{"b":2,"a":1.0}"#).unwrap() else { panic!("object fixture"); };
    assert_eq!(original.digest(), CanonicalRequest::new(&row("fc"), world(), same_args.clone(), bindings()).unwrap().digest());
    let mut effect_row = row("fc");
    effect_row.effect = VerbEffect::Effect;
    assert_ne!(original.digest(), CanonicalRequest::new(&effect_row, world(), same_args, bindings()).unwrap().digest());
    assert!(CanonicalRequest::new(&row("fc"), world(),
        BTreeMap::from([("anchor".into(), JsonValue::string("anc_hidden"))]), bindings()).is_err());
}

#[test]
fn workflow_duplicate_bindings_agree_and_normalize_once() {
    let origin = WorkflowOrigin::new(RuntimeId::parse("wfr_run1").unwrap(), "WF-01.step1",
        Some(RuntimeId::parse("ep_episode1").unwrap()), Some("decision1".into())).unwrap();
    let first = RequestBindings { workflow: Some(origin.clone()), ..bindings() };
    let second = RequestBindings { workflow: Some(origin.clone()),
        episode: Some(RuntimeId::parse("ep_episode1").unwrap()),
        decision_point: Some("decision1".into()), ..bindings() };
    assert_eq!(request(b"{}", first).digest(), request(b"{}", second).digest());
    assert!(CanonicalRequest::new(&row("fc"), world(), BTreeMap::new(),
        RequestBindings { workflow: Some(origin), episode: Some(RuntimeId::parse("ep_other").unwrap()),
            ..bindings() }).is_err());
}

#[test]
fn new_then_replay_returns_original_outcome_despite_a_new_current_head() {
    let active = world(); let roster = roster(); let context = context(&active, &roster);
    let key0 = key("C999001", 0); let req = request(br#"{"value":42}"#, bindings());
    let first = admit::<String, Infallible, _, _>(&context, &key0, &req,
        |_| Ok(KeySnapshot::empty()), |_, _| panic!("no replay exists")).unwrap();
    let Admission::New(decision) = first else { panic!("new key"); };
    assert_eq!(decision.key(), &key0);
    assert_eq!(decision.expected_predecessor(), None);
    let replay = admit::<String, Infallible, _, _>(&context, &key0, &req,
        |_| Ok(stored(&key0, &req, Some(key("C999001", 8)))), |_, _| Ok(())).unwrap();
    let Admission::AlreadyPrepared(replay) = replay else { panic!("replay"); };
    assert_eq!(replay.tag(), "already_prepared");
    assert_eq!(replay.exit_code(), 0);
    assert_eq!(replay.outcome(), "original typed outcome");
    assert_eq!(replay.status_reference().as_str(), "rcpt_original");
}

#[test]
fn changed_body_anchor_recipient_vintage_and_origin_conflict_without_claiming_a_key() {
    let active = world(); let roster = roster(); let context = context(&active, &roster);
    let key0 = key("C999001", 0); let original = request(br#"{"value":42}"#, bindings());
    let variants = [
        request(br#"{"value":43}"#, bindings()),
        request(br#"{"value":42}"#, RequestBindings { explicit_anchor: Some(RuntimeId::parse("anc_b").unwrap()), ..bindings() }),
        request(br#"{"value":42}"#, RequestBindings { recipient: Some("principal_b".into()), ..bindings() }),
        request(br#"{"value":42}"#, RequestBindings { filing: Some(FilingOrigin::new(respondent("C999001"), "amended").unwrap()), ..bindings() }),
        request(br#"{"value":42}"#, RequestBindings { workflow: Some(WorkflowOrigin::new(
            RuntimeId::parse("wfr_other").unwrap(), "WF-02.step1", None, None).unwrap()), ..bindings() }),
    ];
    for changed in variants {
        let result = admit::<String, Infallible, _, _>(&context, &key0, &changed,
            |_| Ok(stored(&key0, &original, None)), |_, _| Ok(()));
        assert_eq!(code(&result), Some(560));
    }
}

#[test]
fn authorization_precedes_every_lookup_and_foreign_world_or_identity_diagnostics() {
    let active = world(); let roster = roster();
    let denied = AdmissionContext { authorization: Err(deny()), ..context(&active, &roster) };
    let foreign = families().parse("fpline1:sim.w7kq2ma.3e81c0d9:fc:C999001:p700.line9:FY2026:g0").unwrap();
    let req = request(b"{}", bindings());
    let result = admit::<String, Infallible, _, _>(&denied, &foreign, &req,
        |_| panic!("unauthorized lookup"), |_, _| panic!("unauthorized outcome"));
    assert_eq!(code(&result), Some(306));
    let result = admit::<String, Infallible, _, _>(&context(&active, &roster), &foreign, &req,
        |_| panic!("foreign lookup"), |_, _| panic!("foreign outcome"));
    assert_eq!(code(&result), Some(305));
}

#[test]
fn revoked_result_entitlement_hides_both_the_outcome_and_conflict() {
    let active = world(); let roster = roster(); let context = context(&active, &roster);
    let key0 = key("C999001", 0);
    let original = request(br#"{"value":42}"#, bindings());
    let changed = request(br#"{"value":43}"#, bindings());
    let guarded = Cell::new(false);
    for req in [&original, &changed] {
        let result = admit::<String, Infallible, _, _>(&context, &key0, req,
            |_| Ok(stored(&key0, &original, None)), |_, status| {
                assert_eq!(status.as_str(), "rcpt_original");
                guarded.set(true); Err(deny())
            });
        assert_eq!(code(&result), Some(306));
    }
    assert!(guarded.get());
}

#[test]
fn successor_requires_the_exact_current_predecessor_and_never_skips_a_generation() {
    let active = world(); let roster = roster(); let context = context(&active, &roster);
    let key0 = key("C999001", 0); let key1 = key("C999001", 1);
    let req = request(b"{}", RequestBindings { supersede: Some(key0.clone()), ..bindings() });
    let result = admit::<String, Infallible, _, _>(&context, &key1, &req,
        |_| Ok(KeySnapshot { existing: None, current: Some(key0.clone()) }), |_, _| Ok(())).unwrap();
    let Admission::New(decision) = result else { panic!("new successor"); };
    assert_eq!(decision.expected_predecessor(), Some(&key0));
    for (candidate, current) in [(key1.clone(), Some(key1.clone())),
        (key("C999001", 2), Some(key0.clone())), (key1.clone(), None)]
    {
        let result = admit::<String, Infallible, _, _>(&context, &candidate, &req,
            |_| Ok(KeySnapshot { existing: None, current }), |_, _| Ok(()));
        assert_eq!(code(&result), Some(561));
    }
    let result = admit::<String, Infallible, _, _>(&context, &key1, &request(b"{}", bindings()),
        |_| Ok(KeySnapshot { existing: None, current: Some(key0) }), |_, _| Ok(()));
    assert_eq!(code(&result), Some(561));
}

#[test]
fn rebound_or_missing_filing_identity_refuses_before_key_lookup() {
    let active = world();
    let old_key = key("SYS-LIQ-1", 0);
    let req = request(b"{}", RequestBindings {
        filing: Some(FilingOrigin::new(respondent("C999000"), "original").unwrap()), ..bindings()
    });
    let rebound = FilingRoster::new(active.clone(), 2, vec![
        (respondent("C999000"), Some("SYS-LIQ-2".into())),
        (respondent("C999001"), Some("SYS-LIQ-1".into())),
    ]).unwrap();
    for roster in [rebound, FilingRoster::new(active.clone(), 3, vec![]).unwrap()] {
        let result = admit::<String, Infallible, _, _>(&context(&active, &roster), &old_key, &req,
            |_| panic!("identity refusal must not touch keys"), |_, _| Ok(()));
        assert_eq!(code(&result), Some(201));
    }
}

#[test]
fn admin_requires_humans_and_reserved_records_admit_authorized_services() {
    let active = world(); let registry = families();
    let key = registry.parse("fpline1:shp.acme:case:CTR-42:s:NT:g0").unwrap();
    for class in [VerbClass::Admin, VerbClass::Record] {
        let mut row = row("case");
        row.class = class;
        row.effect = if class == VerbClass::Admin { VerbEffect::Admin } else { VerbEffect::Record };
        row.mcp_cluster = "none".into(); row.tui_view = "none".into();
        row.required_principal = Some("lead".into());
        let req = CanonicalRequest::new(&row, active.clone(), BTreeMap::new(), RequestBindings::default()).unwrap();
        for surface in [Surface::Agent, Surface::Mcp, Surface::NoninteractiveHuman] {
            let context = AdmissionContext { active_world: &active, authorization: Ok(()), surface, filing_roster: None };
            let result = admit::<String, Infallible, _, _>(&context, &key, &req,
                |_| panic!("wrong surface"), |_, _| Ok(()));
            assert_eq!(code(&result), Some(309));
        }
        let service = AdmissionContext { active_world: &active, authorization: Ok(()),
            surface: Surface::Service, filing_roster: None };
        let service_result = admit::<String, Infallible, _, _>(&service, &key, &req,
            |_| Ok(KeySnapshot::empty()), |_, _| Ok(()));
        if class == VerbClass::Record {
            assert!(matches!(service_result, Ok(Admission::New(_))));
        } else {
            assert_eq!(code(&service_result), Some(309));
        }
        let context = AdmissionContext { active_world: &active, authorization: Ok(()),
            surface: Surface::InteractiveHuman, filing_roster: None };
        assert!(matches!(admit::<String, Infallible, _, _>(&context, &key, &req,
            |_| Ok(KeySnapshot::empty()), |_, _| Ok(())), Ok(Admission::New(_))));
    }
}

#[test]
fn fresh_repair_probes_cannot_be_admitted_from_key_ancestry_alone() {
    let active = world();
    let families = KeyFamilies::new(vec![FamilyRule::new("repair",
        vec![ScopeRule::Prefix("CTR-".into())], None, vec![TimeKind::None]).unwrap()]).unwrap();
    let key = families.parse("fpline1:shp.acme:repair:CTR-42:eff_target:NT:g0").unwrap();
    let req = CanonicalRequest::new(&row("repair"), active.clone(), BTreeMap::new(), RequestBindings::default()).unwrap();
    let context = AdmissionContext { active_world: &active, authorization: Ok(()),
        surface: Surface::Agent, filing_roster: None };
    assert!(matches!(admit::<String, Infallible, _, _>(&context, &key, &req,
        |_| Ok(KeySnapshot::empty()), |_, _| Ok(())),
        Err(AdmissionError::Refused(VerbError::LifecycleAdmissionRequired))));
    assert!(matches!(admit::<String, Infallible, _, _>(&context, &key, &req,
        |_| Ok(stored(&key, &req, None)), |_, _| Ok(())), Ok(Admission::AlreadyPrepared(_))));
}

#[test]
fn internal_record_prepare_from_registry_keeps_agent_admission_and_safe_replay() {
    let active = world();
    let roster = roster();
    let row = registered_row("packet.prepare");
    assert_eq!((row.class, row.effect), (VerbClass::Prepare, VerbEffect::Record));
    let key = families().parse("fpline1:shp.acme:pkt:C999001:rsc_revcos:FY2025:g0").unwrap();
    let make = |kind: &str| CanonicalRequest::new(&row, active.clone(),
        BTreeMap::from([("kind".into(), JsonValue::string(kind))]), bindings()).unwrap();
    let req = make("ratebase");
    let changed = make("decision");
    for surface in [Surface::Agent, Surface::Mcp] {
        let context = AdmissionContext { active_world: &active, authorization: Ok(()),
            surface, filing_roster: Some(&roster) };
        assert!(matches!(admit::<String, Infallible, _, _>(&context, &key, &req,
            |_| Ok(KeySnapshot::empty()), |_, _| panic!("new request has no stored outcome")),
            Ok(Admission::New(_))));
        let replay = admit::<String, Infallible, _, _>(&context, &key, &req,
            |_| Ok(stored(&key, &req, None)), |_, _| Ok(())).unwrap();
        let Admission::AlreadyPrepared(replay) = replay else { panic!("same preparation"); };
        assert_eq!(replay.outcome(), "original typed outcome");
        assert_eq!(replay.status_reference().as_str(), "rcpt_original");
        assert_eq!(code(&admit::<String, Infallible, _, _>(&context, &key, &changed,
            |_| Ok(stored(&key, &req, None)), |_, _| Ok(()))), Some(560));

        let denied = AdmissionContext { active_world: &active, authorization: Err(deny()),
            surface, filing_roster: Some(&roster) };
        assert_eq!(code(&admit::<String, Infallible, _, _>(&denied, &key, &req,
            |_| panic!("revoked caller must not read the key"), |_, _| Ok(()))), Some(306));
    }
    let no_roster = AdmissionContext { active_world: &active, authorization: Ok(()),
        surface: Surface::Mcp, filing_roster: None };
    assert_eq!(code(&admit::<String, Infallible, _, _>(&no_roster, &key, &req,
        |_| panic!("missing filing identity must not read the key"), |_, _| Ok(()))), Some(201));
}

#[test]
fn external_effect_preparation_still_admits_only_a_key_decision() {
    let active = world();
    let row = registered_row("tariff.bill.prepare");
    assert_eq!((row.class, row.effect), (VerbClass::Prepare, VerbEffect::Effect));
    let families = KeyFamilies::new(vec![FamilyRule::new("bill",
        vec![ScopeRule::Prefix("SYS-".into())], None, vec![TimeKind::ProductionMonth]).unwrap()]).unwrap();
    let key = families.parse("fpline1:shp.acme:bill:SYS-LIQ-1:sa_synthetic:PM2027-03:g0").unwrap();
    let req = CanonicalRequest::new(&row, active.clone(),
        BTreeMap::from([("agreement".into(), JsonValue::string("sa_synthetic"))]),
        RequestBindings::default()).unwrap();
    let context = AdmissionContext { active_world: &active, authorization: Ok(()),
        surface: Surface::Mcp, filing_roster: None };
    let admitted = admit::<String, Infallible, _, _>(&context, &key, &req,
        |_| Ok(KeySnapshot::empty()), |_, _| panic!("no stored outcome")).unwrap();
    let Admission::New(decision) = admitted else { panic!("fresh preparation"); };
    assert_eq!(decision.key(), &key);
    assert_eq!(decision.request(), req.digest());
    assert_eq!(decision.expected_predecessor(), None);
}

#[test]
fn registered_reserved_record_requires_the_authorized_service_surface() {
    let active = world();
    let row = registered_row("gate.register");
    assert_eq!((row.class, row.effect), (VerbClass::Record, VerbEffect::Record));
    assert_eq!(row.required_principal.as_deref(), Some("gate-runner"));
    let families = KeyFamilies::new(vec![FamilyRule::new("gate",
        vec![ScopeRule::Prefix("GATE-".into())], None, vec![TimeKind::None]).unwrap()]).unwrap();
    let key = families.parse("fpline1:shp.acme:gate:GATE-SYNTHETIC-01:M0:NT:g0").unwrap();
    let req = CanonicalRequest::new(&row, active.clone(), BTreeMap::new(),
        RequestBindings::default()).unwrap();
    for surface in [Surface::Agent, Surface::Mcp, Surface::NoninteractiveHuman] {
        let context = AdmissionContext { active_world: &active, authorization: Ok(()),
            surface, filing_roster: None };
        assert_eq!(code(&admit::<String, Infallible, _, _>(&context, &key, &req,
            |_| panic!("reserved surface must not read the key"), |_, _| Ok(()))), Some(309));
    }
    let service = AdmissionContext { active_world: &active, authorization: Ok(()),
        surface: Surface::Service, filing_roster: None };
    assert!(matches!(admit::<String, Infallible, _, _>(&service, &key, &req,
        |_| Ok(KeySnapshot::empty()), |_, _| Ok(())), Ok(Admission::New(_))));
    let denied = AdmissionContext { active_world: &active, authorization: Err(deny()),
        surface: Surface::Service, filing_roster: None };
    assert_eq!(code(&admit::<String, Infallible, _, _>(&denied, &key, &req,
        |_| panic!("a service without the role must not read the key"), |_, _| Ok(()))), Some(306));
}
