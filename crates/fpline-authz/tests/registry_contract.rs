mod common;
use common::*;
use fpline_authz::*;
use fpline_registry::profile::{self, Value};

#[test]
fn all_eighteen_roles_have_sources_and_controller_families_are_empty() {
    let registry = RoleRegistry::load(CATALOG).unwrap();
    assert_eq!(registry.definitions().len(), 18);
    assert_eq!(registry.principal_count(), 0);
    for kind in RoleKind::ALL {
        let definition = &registry.definitions()[&kind];
        assert_eq!(definition.kind(), kind);
        assert!(!definition.source().is_empty());
        assert!(!definition.release_scope().is_empty());
        assert!(!definition.gym_persona().is_empty());
        if kind.controller() { assert!(definition.release_families().is_empty()); }
    }
}

#[test]
fn unregistered_caller_has_no_authority_even_when_catalog_contains_roles() {
    let registry = RoleRegistry::load(CATALOG).unwrap();
    let result = registry.bind_session(context(&registry, "scheduler", SIM,
        ActorKind::Human, Function::Transmission, Surface::InteractiveHuman));
    assert_eq!(result.unwrap_err(), AuthzError::RoleNotHeld);
}

#[test]
fn registry_rejects_unknown_missing_duplicate_and_mistyped_authority_fields() {
    let fixture = fixture_text();
    for source in [
        fixture.replacen("schema_version = 1", "schema_version = 2", 1),
        fixture.replacen("epoch = 1", "epoch = 0", 1),
        fixture.replacen("epoch = 1", "epoch = \"1\"", 1),
        fixture.replacen("epoch = 1", "epoch = 1\nworld = \"shp.evil\"", 1),
        fixture.replacen("epoch = 1", "epoch = 1\nepoch = 2", 1),
        fixture.replacen("role = \"Controller\"", "role = \"UnknownRole\"", 1),
        fixture.replacen("role = \"Controller\"", "role = \"ControllerSupersede\"", 1),
        fixture.replacen("function = \"TF\"", "function = [\"TF\", \"MF\"]", 1),
        fixture.replacen("function = \"TF\"", "function = \"tf\"", 1),
        fixture.replacen("actor_kind = \"human\"", "actor_kind = \"owner\"", 1),
        fixture.replacen("scopes = [\"SYS-A\", \"SYS-B\"]", "scopes = [\"SYS-A\", \"SYS-A\"]", 1),
        fixture.replacen("scopes = [\"SYS-A\", \"SYS-B\"]", "scopes = []", 1),
        fixture.replacen("scope = \"SYS-A\"", "scope = \"SYS-C\"", 1),
        fixture.replacen("designation = \"fixture:operator-appointment\"", "designation = \"\"", 1),
        fixture.replacen("id = \"ingester\"", "id = \" ingester\"", 1),
        fixture.replacen("world = \"shp.fixture\"", "world = \"shp.fixture:role\"", 1),
    ] {
        assert!(RoleRegistry::load(&source).is_err(), "accepted invalid registry");
    }
    let without_controller = CATALOG.split_once("[[roles]]").unwrap().1
        .split_once("[[roles]]").unwrap().1;
    let missing = format!("registry = \"roles\"\nschema_version = 1\nepoch = 1\nprincipals = []\n[[roles]]{without_controller}");
    assert!(RoleRegistry::load(&missing).is_err());
    let duplicated = format!("{}\n[[principals]]{}", fixture,
        fixture.split_once("[[principals]]").unwrap().1.split("[[principals]]").next().unwrap());
    assert!(RoleRegistry::load(&duplicated).is_err());
}

#[test]
fn task_identity_is_required_only_for_oq_and_never_granted_by_prefix() {
    let source = fixture_text();
    assert!(RoleRegistry::load(&source.replace(
        "task = \"task.inspection\", ", "")).is_err());
    assert!(RoleRegistry::load(&source.replacen(
        "role = \"Scheduler\", scope", "role = \"Scheduler\", task = \"task.inspection\", scope", 1)).is_err());
    assert!(ScopedRole::new(RoleKind::OqQualified, scope("SYS-A"), None).is_err());
    assert!(ScopedRole::new(RoleKind::Scheduler, scope("SYS-A"), Some(scope("task.any"))).is_err());
}

#[test]
fn no_registry_can_authorize_a_controller_family_or_wildcard() {
    let controller_effect = CATALOG.replacen("release_families = []", "release_families = [\"nom\"]", 1);
    assert!(RoleRegistry::load(&controller_effect).is_err());
    let wildcard = CATALOG.replacen("\"filing_submit\"", "\"filing.*\"", 1);
    assert!(RoleRegistry::load(&wildcard).is_err());
    let duplicate_family = CATALOG.replacen("\"filing_submit\", \"notice\"", "\"filing_submit\", \"filing_submit\"", 1);
    assert!(RoleRegistry::load(&duplicate_family).is_err());
}

#[test]
fn pin_is_independent_of_row_and_set_order_but_binds_every_field() {
    let source = fixture_text();
    let original = RoleRegistry::load(&source).unwrap();
    let mut doc = profile::parse(&source).unwrap();
    for key in ["roles", "principals"] {
        let Value::Array(rows) = doc.get_mut(key).unwrap() else { panic!("array") };
        rows.reverse();
        for row in rows {
            let Value::Table(fields) = row else { panic!("table") };
            for field in ["release_families", "scopes", "roles"] {
                if let Some(Value::Array(values)) = fields.get_mut(field) { values.reverse(); }
            }
        }
    }
    let reordered = RoleRegistry::load(&profile::canonical(&doc)).unwrap();
    assert_eq!(original.pin(), reordered.pin());
    for (from, to) in [
        ("epoch = 1", "epoch = 2"),
        ("fixture:operator-appointment", "fixture:operator-appointment-v2"),
        ("id = \"scheduler\"", "id = \"different-principal\""),
        ("function = \"TF\"", "function = \"Neither\""),
        ("world = \"live.fixture.12345\"", "world = \"live.other.12345\""),
        ("plan 6.6", "plan section 6.6"),
        ("Sim shift supervisor", "Sim supervisor"),
        ("scope = \"SYS-A\"", "scope = \"SYS-B\""),
    ] {
        let changed = RoleRegistry::load(&source.replacen(from, to, 1)).unwrap();
        assert_ne!(original.pin(), changed.pin(), "field was omitted from canonical policy: {from}");
    }
}

#[test]
fn old_epoch_or_same_epoch_changed_policy_cannot_reuse_authority() {
    let source = fixture_text();
    let old = RoleRegistry::load(&source).unwrap();
    // One axis at a time. A check of the digest alone would accept the first pin.
    let pin = old.pin();
    let other = RoleRegistry::load(&source.replacen("fixture:operator-appointment", "fixture:changed", 1)).unwrap();
    assert_eq!(other.pin().epoch(), pin.epoch());
    for stale in [PolicyPin::new(pin.epoch() + 1, pin.digest()).unwrap(),
        PolicyPin::new(pin.epoch(), other.pin().digest()).unwrap()] {
        assert_eq!(scheduler(&old).require_scope(stale, &scope("SYS-A")), Err(AuthzError::PolicyMismatch));
    }
    assert_eq!(scheduler(&old).require_scope(pin, &scope("SYS-A")), Ok(()));
    for new_source in [source.replacen("epoch = 1", "epoch = 2", 1),
        source.replacen("fixture:operator-appointment", "fixture:changed", 1)] {
        let current = RoleRegistry::load(&new_source).unwrap();
        let old_context = context(&old, "scheduler", SIM,
            ActorKind::Human, Function::Transmission, Surface::InteractiveHuman);
        assert_eq!(current.bind_session(old_context).unwrap_err(), AuthzError::PolicyMismatch);
        let session = scheduler(&old);
        assert_eq!(session.require_scope(current.pin(), &scope("SYS-A")), Err(AuthzError::PolicyMismatch));
    }
}

#[test]
fn shared_parser_bounds_prevent_unbounded_policy_inputs() {
    let huge = " ".repeat(profile::MAX_BYTES + 1);
    assert!(RoleRegistry::load(&huge).is_err());
    assert!(RoleRegistry::load(&format!("\u{feff}{CATALOG}")).is_err());
    assert!(RoleRegistry::load(&CATALOG.replace("registry = \"roles\"", "registry = \"roles\"\n[other]")).is_err());
}
