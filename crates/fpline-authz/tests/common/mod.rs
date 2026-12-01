// Each integration test compiles this fixture module independently.
#![allow(dead_code)]

use fpline_authz::*;

pub const CATALOG: &str = include_str!("../../../../registries/roles.toml");
pub const SIM: &str = "sim.w7kq2ma.3e81c0d9";
pub const LIVE: &str = "live.fixture.12345";
pub const SHADOW: &str = "shp.fixture";

pub fn scope(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }
pub fn world(value: &str) -> WorldId { WorldId::parse(value).unwrap() }

pub fn fixture_text() -> String {
    let mut source = CATALOG.replace("principals = []\n", "");
    source.push_str(r#"
[[principals]]
id = "ingester"
world = "shp.fixture"
actor_kind = "service"
function = "Neither"
scopes = ["source.public"]
roles = []

[[principals]]
id = "scheduler"
world = "sim.w7kq2ma.3e81c0d9"
actor_kind = "human"
function = "TF"
scopes = ["SYS-A", "SYS-B"]
roles = [{ role = "Scheduler", scope = "SYS-A", designation = "fixture:operator-appointment" }]

[[principals]]
id = "scheduler"
world = "live.fixture.12345"
actor_kind = "human"
function = "TF"
scopes = ["SYS-A", "SYS-B"]
roles = [{ role = "Scheduler", scope = "SYS-A", designation = "fixture:operator-appointment" }]

[[principals]]
id = "controller"
world = "sim.w7kq2ma.3e81c0d9"
actor_kind = "human"
function = "TF"
scopes = ["SYS-A"]
roles = [{ role = "Controller", scope = "SYS-A", designation = "fixture:controller" }]

[[principals]]
id = "crew"
world = "sim.w7kq2ma.3e81c0d9"
actor_kind = "human"
function = "TF"
scopes = ["SYS-A"]
roles = [{ role = "OqQualified", scope = "SYS-A", task = "task.inspection", designation = "fixture:oq-record" }]

[[principals]]
id = "agent"
world = "live.fixture.12345"
actor_kind = "agent"
function = "MF"
scopes = ["SYS-A"]
roles = [{ role = "CommercialRep", scope = "SYS-A", designation = "fixture:commercial-delegation" }]
"#);
    source
}
pub fn registry() -> RoleRegistry { RoleRegistry::load(&fixture_text()).unwrap() }

pub fn context(
    registry: &RoleRegistry, principal: &str, active_world: &str,
    actor_kind: ActorKind, function: Function, surface: Surface,
) -> AuthenticatedContext {
    let id = scope(principal);
    let world = world(active_world);
    let taint = SessionTaint::from_resolved_session(world.clone(), id.clone(), Label::public());
    AuthenticatedContext::from_trusted_service(id, world, actor_kind, function,
        surface, registry.pin(), taint, MinterStatus::Absent).unwrap()
}
pub fn scheduler(registry: &RoleRegistry) -> Session<'_> {
    registry.bind_session(context(registry, "scheduler", SIM,
        ActorKind::Human, Function::Transmission, Surface::InteractiveHuman)).unwrap()
}
pub fn role(kind: RoleKind, place: &str, task: Option<&str>) -> ScopedRole {
    ScopedRole::new(kind, scope(place), task.map(scope)).unwrap()
}
