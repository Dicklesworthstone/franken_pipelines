use crate::{
    ActorKind, AuthzError, Function, PolicyPin, RoleDefinition, RoleGrant,
    RoleKind, ScopeId, ScopedRole, WorldId, model::PrincipalRow,
};
use fpline_core::hash::hash;
use fpline_registry::profile::{self, Table, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_PRINCIPALS: usize = 4_096;
pub const MAX_SCOPES: usize = 256;
pub const MAX_ROLE_GRANTS: usize = 256;
pub const MAX_ROLE_FAMILIES: usize = 256;

/// A validated catalog and admitted principal assignments at one immutable
/// epoch. Loading checks shape and internal consistency, not source authority.
/// The service compares the digest with its trusted configuration before use.
pub struct RoleRegistry {
    pin: PolicyPin,
    definitions: BTreeMap<RoleKind, RoleDefinition>,
    principals: BTreeMap<(WorldId, ScopeId), PrincipalRow>,
}
impl std::fmt::Debug for RoleRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RoleRegistry")
            .field("pin", &self.pin)
            .field("role_count", &self.definitions.len())
            .field("principal_count", &self.principals.len())
            .finish_non_exhaustive()
    }
}
impl RoleRegistry {
    pub fn load(text: &str) -> Result<Self, AuthzError> {
        let mut doc = profile::parse(text)
            .map_err(|reason| AuthzError::invalid("syntax", reason))?;
        fields(&doc, &["registry", "schema_version", "epoch", "roles", "principals"])?;
        if string(&doc, "registry")? != "roles" {
            return Err(AuthzError::invalid("registry", "expected roles"));
        }
        if integer(&doc, "schema_version")? != 1 {
            return Err(AuthzError::invalid("schema_version", "only version 1 is supported"));
        }
        let epoch = u64::try_from(integer(&doc, "epoch")?)
            .ok().filter(|n| *n != 0)
            .ok_or_else(|| AuthzError::invalid("epoch", "must be positive"))?;
        let mut roles = BTreeMap::new();
        let role_values = array(&doc, "roles", RoleKind::ALL.len())?;
        for value in role_values {
            let row = table(value, "roles")?;
            fields(row, &["role", "source", "release_scope", "release_families", "gym_persona"])?;
            let kind = role_kind(row)?;
            let release_families = strings(row, "release_families", MAX_ROLE_FAMILIES)?;
            if release_families.iter().any(|name| !family_name(name)) {
                return Err(AuthzError::invalid("release_families", "expected exact family identifiers; wildcards are forbidden"));
            }
            if kind.controller() && !release_families.is_empty() {
                return Err(AuthzError::invalid("release_families", "Controller and ControllerSupersede release no fpline family"));
            }
            let definition = RoleDefinition {
                kind, source: string(row, "source")?.to_owned(),
                release_scope: string(row, "release_scope")?.to_owned(),
                release_families, gym_persona: string(row, "gym_persona")?.to_owned(),
            };
            if roles.insert(kind, definition).is_some() {
                return Err(AuthzError::invalid("role", "duplicate role definition"));
            }
        }
        if roles.len() != RoleKind::ALL.len() {
            return Err(AuthzError::invalid("roles", "the complete eighteen-role catalog is required"));
        }
        let mut principals = BTreeMap::new();
        let principal_values = array(&doc, "principals", MAX_PRINCIPALS)?;
        for value in principal_values {
            let row = table(value, "principals")?;
            fields(row, &["id", "world", "actor_kind", "function", "scopes", "roles"])?;
            let id = scope(string(row, "id")?, "id")?;
            let world = WorldId::parse(string(row, "world")?)
                .map_err(|_| AuthzError::invalid("world", "noncanonical world"))?;
            let actor_kind = ActorKind::parse(string(row, "actor_kind")?)
                .ok_or_else(|| AuthzError::invalid("actor_kind", "expected human, agent or service"))?;
            let function = Function::parse(string(row, "function")?)
                .ok_or_else(|| AuthzError::invalid("function", "exactly one of TF, MF or Neither is required"))?;
            let scopes: BTreeSet<_> = strings(row, "scopes", MAX_SCOPES)?
                .iter().map(|value| scope(value, "scopes")).collect::<Result<_, _>>()?;
            if scopes.is_empty() { return Err(AuthzError::invalid("scopes", "must not be empty")); }
            let mut grants = BTreeMap::new();
            for value in array(row, "roles", MAX_ROLE_GRANTS)? {
                let grant = table(value, "roles")?;
                fields(grant, &["role", "scope", "task", "designation"])?;
                let role = ScopedRole::new(
                    role_kind(grant)?, scope(string(grant, "scope")?, "scope")?,
                    grant.get("task").map(|_| string(grant, "task")
                        .and_then(|value| scope(value, "task"))).transpose()?,
                )?;
                if !scopes.contains(role.scope()) {
                    return Err(AuthzError::invalid("scope", "role grant lies outside the principal's explicit scopes"));
                }
                let designation = string(grant, "designation")?.to_owned();
                if grants.insert(role.clone(), RoleGrant { role, designation }).is_some() {
                    return Err(AuthzError::invalid("roles", "duplicate scoped role; neither grant overrides the other"));
                }
            }
            let key = (world.clone(), id.clone());
            if principals.insert(key, PrincipalRow {
                id, world, actor_kind, function, scopes,
                roles: grants.into_values().collect(),
            }).is_some() {
                return Err(AuthzError::invalid("id", "duplicate principal in the same world"));
            }
        }

        // Materialize canonical collections from typed values: input row order,
        // set order and irrelevant TOML whitespace cannot change a policy pin.
        // All accepted fields are retained; no authority field is omitted.
        doc.insert("roles".into(), Value::Array(roles.values().map(role_value).collect()));
        doc.insert("principals".into(), Value::Array(principals.values().map(principal_value).collect()));
        let canonical = profile::canonical(&doc);
        if canonical.len() > profile::MAX_BYTES {
            return Err(AuthzError::invalid("canonical", "registry exceeds the replay bound"));
        }
        let pin = PolicyPin::new(epoch, hash(canonical.as_bytes()))?;
        Ok(Self { pin, definitions: roles, principals })
    }
    pub const fn pin(&self) -> PolicyPin { self.pin }
    pub fn definitions(&self) -> &BTreeMap<RoleKind, RoleDefinition> { &self.definitions }
    pub fn principal_count(&self) -> usize { self.principals.len() }
    pub(crate) fn principal(&self, world: &WorldId, id: &ScopeId) -> Option<&PrincipalRow> {
        self.principals.get(&(world.clone(), id.clone()))
    }
    pub(crate) fn check_pin(&self, pin: PolicyPin) -> Result<(), AuthzError> {
        if self.pin == pin { Ok(()) } else { Err(AuthzError::PolicyMismatch) }
    }
}

fn fields(row: &Table, allowed: &[&str]) -> Result<(), AuthzError> {
    for key in row.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(AuthzError::invalid(key, "unknown field"));
        }
    }
    Ok(())
}
fn required<'a>(row: &'a Table, name: &str) -> Result<&'a Value, AuthzError> {
    row.get(name).ok_or_else(|| AuthzError::invalid(name, "missing field"))
}
fn string<'a>(row: &'a Table, name: &str) -> Result<&'a str, AuthzError> {
    let Value::Str(value) = required(row, name)? else {
        return Err(AuthzError::invalid(name, "expected string"));
    };
    if value.is_empty() || value.len() > 4_096 || value.trim() != value || value.chars().any(char::is_control) {
        return Err(AuthzError::invalid(name, "expected bounded nonempty text without surrounding whitespace or controls"));
    }
    Ok(value)
}
fn integer(row: &Table, name: &str) -> Result<i64, AuthzError> {
    match required(row, name)? {
        Value::Int(value) => Ok(*value),
        _ => Err(AuthzError::invalid(name, "expected integer")),
    }
}
fn array<'a>(row: &'a Table, name: &str, maximum: usize) -> Result<&'a [Value], AuthzError> {
    let Value::Array(values) = required(row, name)? else {
        return Err(AuthzError::invalid(name, "expected array"));
    };
    if values.len() > maximum { return Err(AuthzError::invalid(name, "collection bound exceeded")); }
    Ok(values)
}
fn table<'a>(value: &'a Value, name: &str) -> Result<&'a Table, AuthzError> {
    match value {
        Value::Table(row) => Ok(row),
        _ => Err(AuthzError::invalid(name, "expected table")),
    }
}
fn strings(row: &Table, name: &str, maximum: usize) -> Result<BTreeSet<String>, AuthzError> {
    let mut result = BTreeSet::new();
    for value in array(row, name, maximum)? {
        let Value::Str(value) = value else { return Err(AuthzError::invalid(name, "expected string array")); };
        if value.is_empty() || value.len() > 256 || !result.insert(value.clone()) {
            return Err(AuthzError::invalid(name, "empty, overlong or duplicate member"));
        }
    }
    Ok(result)
}
fn role_kind(row: &Table) -> Result<RoleKind, AuthzError> {
    RoleKind::parse(string(row, "role")?).ok_or_else(|| AuthzError::invalid("role", "unknown role"))
}
fn scope(value: &str, field: &str) -> Result<ScopeId, AuthzError> {
    ScopeId::parse(value).map_err(|_| AuthzError::invalid(field, "invalid canonical scope identity"))
}
fn family_name(value: &str) -> bool {
    value.len() <= 128 && value.split('.').all(|part| {
        part.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    })
}
fn text(value: &str) -> Value { Value::Str(value.into()) }
fn text_set<'a>(values: impl Iterator<Item = &'a str>) -> Value {
    Value::Array(values.map(text).collect())
}
fn object(values: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Table(values.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn role_value(row: &RoleDefinition) -> Value {
    object([
        ("role", text(row.kind.as_str())), ("source", text(&row.source)),
        ("release_scope", text(&row.release_scope)),
        ("release_families", text_set(row.release_families.iter().map(String::as_str))),
        ("gym_persona", text(&row.gym_persona)),
    ])
}
fn principal_value(row: &PrincipalRow) -> Value {
    object([
        ("id", text(row.id.as_str())), ("world", text(&row.world.to_string())),
        ("actor_kind", text(row.actor_kind.as_str())), ("function", text(row.function.as_str())),
        ("scopes", text_set(row.scopes.iter().map(ScopeId::as_str))),
        ("roles", Value::Array(row.roles.iter().map(|grant| {
            let mut fields = Table::from([
                ("role".into(), text(grant.role.kind().as_str())),
                ("scope".into(), text(grant.role.scope().as_str())),
                ("designation".into(), text(&grant.designation)),
            ]);
            if let Some(task) = grant.role.task() { fields.insert("task".into(), text(task.as_str())); }
            Value::Table(fields)
        }).collect())),
    ])
}
