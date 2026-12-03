mod common;
#[path = "../../../data/fixtures/bd-012/world_id_cases.rs"]
mod world_id_cases;
use common::*;
use fpline_authz::*;
use fpline_claim::Restriction;

#[test]
fn registered_service_resolves_self_views_at_pinned_epoch() {
    let registry = registry();
    let session = registry.bind_session(context(&registry, "ingester", SHADOW,
        ActorKind::Service, Function::Neither, Surface::Service)).unwrap();
    let world = session.world_show();
    assert_eq!(world.world.to_string(), SHADOW);
    assert_eq!(world.mode, Mode::Shadow);
    assert_eq!(world.principal, &scope("ingester"));
    assert_eq!(world.policy, registry.pin());
    assert_eq!(world.minter, MinterStatus::Absent);
    let principal = session.principal_show();
    assert_eq!(principal.function, Function::Neither);
    assert_eq!(principal.roles.len(), 0);
    assert_eq!(principal.walls, WallStatus::RequiresM1Enforcement);
    assert!(session.require_scope(registry.pin(), &scope("source.public")).is_ok());
    assert_eq!(session.require_scope(registry.pin(), &scope("source.private")), Err(AuthzError::RoleNotHeld));
    assert_eq!(session.require_live_mint_surface(registry.pin()), Err(AuthzError::MintSurface));
}

#[test]
fn same_role_in_another_scope_is_not_authority_and_matching_control_passes() {
    let registry = registry();
    let session = scheduler(&registry);
    let good = role(RoleKind::Scheduler, "SYS-A", None);
    let resolved = session.require_role(registry.pin(), &world(SIM), &good).unwrap();
    assert_eq!(resolved.grant().role(), &good);
    assert_eq!(resolved.principal_id(), &scope("scheduler"));
    assert_eq!(resolved.policy_pin(), registry.pin());
    assert_eq!(resolved.function(), Function::Transmission);
    assert_eq!(resolved.world(), &world(SIM));
    assert_eq!(resolved.grant().designation(), "fixture:operator-appointment");
    for bad in [role(RoleKind::Scheduler, "SYS-B", None),
        role(RoleKind::Scheduler, "SYS-A.more", None),
        role(RoleKind::BillingIssuer, "SYS-A", None)] {
        assert_eq!(session.require_role(registry.pin(), &world(SIM), &bad).unwrap_err(), AuthzError::RoleNotHeld);
    }
    assert!(session.resolve_family_role(registry.pin(), &world(SIM), "nom", &scope("SYS-A"), None).is_ok());
    for family in ["bill", "nominations", "NOM", "nom.extra", "*"] {
        assert_eq!(session.resolve_family_role(registry.pin(), &world(SIM), family, &scope("SYS-A"), None)
            .unwrap_err(), AuthzError::RoleNotHeld);
    }
}

#[test]
fn controller_designation_never_resolves_to_effect_family() {
    let registry = registry();
    let session = registry.bind_session(context(&registry, "controller", SIM,
        ActorKind::Human, Function::Transmission, Surface::InteractiveHuman)).unwrap();
    assert!(session.require_role(registry.pin(), &world(SIM),
        &role(RoleKind::Controller, "SYS-A", None)).is_ok());
    for family in ["nom", "controller", "scada", "ofo"] {
        assert_eq!(session.resolve_family_role(registry.pin(), &world(SIM), family,
            &scope("SYS-A"), None).unwrap_err(), AuthzError::RoleNotHeld);
    }
}

#[test]
fn qualified_task_must_match_exactly() {
    let registry = registry();
    let session = registry.bind_session(context(&registry, "crew", SIM,
        ActorKind::Human, Function::Transmission, Surface::InteractiveHuman)).unwrap();
    assert!(session.require_role(registry.pin(), &world(SIM),
        &role(RoleKind::OqQualified, "SYS-A", Some("task.inspection"))).is_ok());
    for task in ["task", "task.repair", "task.inspection.extra"] {
        assert_eq!(session.require_role(registry.pin(), &world(SIM),
            &role(RoleKind::OqQualified, "SYS-A", Some(task))).unwrap_err(), AuthzError::RoleNotHeld);
    }
}

#[test]
fn world_and_function_bindings_cannot_be_overridden_by_role_requests() {
    let registry = registry();
    let session = scheduler(&registry);
    assert!(session.require_world(registry.pin(), &world(SIM)).is_ok());
    assert!(session.require_function(registry.pin(), Function::Transmission).is_ok());
    assert_eq!(session.require_function(registry.pin(), Function::Marketing), Err(AuthzError::RoleNotHeld));
    for foreign in ["sim.w7kq2ma.3e81c0da", "shp.fixture", "shp.other", LIVE] {
        assert_eq!(session.require_world(registry.pin(), &world(foreign)), Err(AuthzError::WorldMismatch));
        assert_eq!(session.require_role(registry.pin(), &world(foreign),
            &role(RoleKind::Scheduler, "SYS-A", None)).unwrap_err(), AuthzError::WorldMismatch);
    }
    let changed_function = context(&registry, "scheduler", SIM,
        ActorKind::Human, Function::Marketing, Surface::InteractiveHuman);
    assert_eq!(registry.bind_session(changed_function).unwrap_err(), AuthzError::RoleNotHeld);
    let wrong_actor = context(&registry, "scheduler", SIM,
        ActorKind::Agent, Function::Transmission, Surface::Agent);
    assert_eq!(registry.bind_session(wrong_actor).unwrap_err(), AuthzError::RoleNotHeld);
}

#[test]
fn same_mode_foreign_deployment_and_gym_only_route_refuse_305() {
    let registry = registry();
    let session = registry.bind_session(context(&registry, "ingester", SHADOW,
        ActorKind::Service, Function::Neither, Surface::Service)).unwrap();
    assert!(session.require_mode(registry.pin(), &[Mode::Gym, Mode::Shadow, Mode::Live]).is_ok());
    assert_eq!(session.require_mode(registry.pin(), &[Mode::Gym]), Err(AuthzError::WorldMismatch));
    assert_eq!(session.require_mode(registry.pin(), &[]), Err(AuthzError::WorldMismatch));
    for foreign in ["shp.other", "sho.fixture.12345"] {
        assert_eq!(session.require_world(registry.pin(), &world(foreign)).unwrap_err().refusal_code(), Some(305));
    }
}

#[test]
fn interactive_human_surface_is_required_even_for_authenticated_humans() {
    let registry = registry();
    for surface in [Surface::NoninteractiveHuman, Surface::Mcp] {
        let session = registry.bind_session(context(&registry, "scheduler", LIVE,
            ActorKind::Human, Function::Transmission, surface)).unwrap();
        assert_eq!(session.require_interactive_human(registry.pin(), &[Mode::Live]), Err(AuthzError::MintSurface));
    }
    let session = registry.bind_session(context(&registry, "agent", LIVE,
        ActorKind::Agent, Function::Marketing, Surface::Agent)).unwrap();
    assert_eq!(session.require_interactive_human(registry.pin(), &[Mode::Live]), Err(AuthzError::MintSurface));
    let human = registry.bind_session(context(&registry, "scheduler", LIVE,
        ActorKind::Human, Function::Transmission, Surface::InteractiveHuman)).unwrap();
    assert!(human.require_interactive_human(registry.pin(), &[Mode::Live]).is_ok());
    assert_eq!(human.require_live_mint_surface(registry.pin()), Err(AuthzError::MintSurface));
    let sim = scheduler(&registry);
    assert_eq!(sim.require_interactive_human(registry.pin(), &[Mode::Live]), Err(AuthzError::MintSurface));
}

#[test]
fn live_mint_precondition_accepts_only_registered_human_surface() {
    let registry = registry();
    let id = scope("scheduler");
    let w = world(LIVE);
    let context = AuthenticatedContext::from_trusted_service(id.clone(), w.clone(),
        ActorKind::Human, Function::Transmission, Surface::InteractiveHuman, registry.pin(),
        SessionTaint::from_resolved_session(w, id, Label::public()),
        MinterStatus::InteractiveHumanInstalled).unwrap();
    let session = registry.bind_session(context).unwrap();
    assert!(session.require_live_mint_surface(registry.pin()).is_ok());
    assert_eq!(session.world_show().minter, MinterStatus::InteractiveHumanInstalled);
}

#[test]
fn invalid_minter_surface_and_taint_handoffs_refuse_before_binding() {
    let registry = registry();
    for minter in [MinterStatus::SealedApproverInstalled, MinterStatus::InteractiveHumanInstalled] {
        let w = world(SHADOW);
        let result = AuthenticatedContext::from_trusted_service(scope("ingester"), w.clone(),
            ActorKind::Service, Function::Neither, Surface::Service, registry.pin(),
            SessionTaint::from_resolved_session(w, scope("ingester"), Label::public()), minter);
        assert_eq!(result.unwrap_err(), AuthzError::MintSurface);
    }
    let result = AuthenticatedContext::from_trusted_service(scope("agent"), world(LIVE),
        ActorKind::Agent, Function::Marketing, Surface::InteractiveHuman, registry.pin(),
        SessionTaint::from_resolved_session(world(LIVE), scope("agent"), Label::public()), MinterStatus::Absent);
    assert_eq!(result.unwrap_err(), AuthzError::MintSurface);
    let other_principal = AuthenticatedContext::from_trusted_service(scope("scheduler"), world(SIM),
        ActorKind::Human, Function::Transmission, Surface::InteractiveHuman, registry.pin(),
        SessionTaint::from_resolved_session(world(SIM), scope("other"), Label::public()), MinterStatus::Absent);
    assert_eq!(other_principal.unwrap_err(), AuthzError::RoleNotHeld);
    let other_world = AuthenticatedContext::from_trusted_service(scope("scheduler"), world(SIM),
        ActorKind::Human, Function::Transmission, Surface::InteractiveHuman, registry.pin(),
        SessionTaint::from_resolved_session(world(LIVE), scope("scheduler"), Label::public()), MinterStatus::Absent);
    assert_eq!(other_world.unwrap_err(), AuthzError::WorldMismatch);
}

#[test]
fn taint_is_monotone_and_preserved_by_self_views_and_outbound_material() {
    let registry = registry();
    let mut session = scheduler(&registry);
    let tf = Label::new([Restriction::NonPublicTf]).unwrap();
    let shipper = Label::new([Restriction::ShipperConfidential(scope("shipper-a"))]).unwrap();
    session.observe(&world(SIM), &tf).unwrap();
    session.observe(&world(SIM), &shipper).unwrap();
    session.observe(&world(SIM), &Label::public()).unwrap();
    let expected = tf.join(&shipper).unwrap();
    assert_eq!(session.session_taint(), &expected);
    assert_eq!(session.principal_show().session_taint, &expected);
    assert_eq!(session.world_show().session_taint, &expected);
    assert_eq!(session.outbound_label(&[&Label::public()]).unwrap(), expected);
    assert_eq!(session.observe(&world(LIVE), &Label::public()), Err(AuthzError::WorldMismatch));
    assert_eq!(session.session_taint(), &expected);
}

#[test]
fn all_worlds_use_one_core_corpus_and_deployment_identity_ignores_anchors() {
    let corpus = world_id_cases::load().unwrap();
    let fixture = fixture_text();
    let load_one_world = |token: &str| {
        let text = fixture.replacen("world = \"shp.fixture\"", &format!("world = {token:?}"), 1);
        RoleRegistry::load(&text)
    };
    for token in corpus.valid {
        let registry = load_one_world(&token).unwrap_or_else(|err| panic!("{token:?}: {err}"));
        let session = registry.bind_session(context(
            &registry, "ingester", &token, ActorKind::Service, Function::Neither, Surface::Service,
        )).unwrap();
        assert_eq!(session.world().to_string(), token);
        assert_eq!(
            WorldId::from_canonical_bytes(&session.world().to_canonical_bytes()).unwrap(),
            *session.world()
        );
    }
    for (token, _) in corpus.malformed {
        let error = load_one_world(&token).expect_err(&format!("accepted {token:?}"));
        assert!(matches!(
            error, AuthzError::InvalidRegistry { field, .. } if field == "world"
        ), "{token:?} must be refused at the registry's world field");
    }
    for token in [SIM, SHADOW, "sho.fixture.12345", LIVE] {
        let w = world(token);
        for _anchor_sequence in [1_u64, 2, 1_000, u64::MAX] {
            assert_eq!(w.to_canonical_bytes(), token.as_bytes());
        }
    }
    for suffix in ["a", "b", "c", "z", "2", "7"] {
        let a = world(&format!("shp.deploy{suffix}"));
        let b = world(&format!("shp.other{suffix}"));
        assert_ne!(a, b);
        assert_eq!(require_same_world(&a, &a), Ok(()));
        assert_eq!(require_same_world(&a, &b), Err(AuthzError::WorldMismatch));
    }
}
