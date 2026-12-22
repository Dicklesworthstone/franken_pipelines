use super::*;
use std::fmt::Write;

const ROLES: &str = include_str!("../../../../../registries/roles.toml");

struct Seat {
    kind: ActorKind,
    function: Function,
    model: ScopeId,
    scopes: BTreeSet<ScopeId>,
    grant: Option<ScopedRole>,
}
pub(super) struct Policy {
    registry: RoleRegistry,
    seats: BTreeMap<ScopeId, Seat>,
    world: WorldId,
}

fn function(case: &Case) -> Result<Function> {
    match case.function.as_str() {
        "TF" => Ok(Function::Transmission),
        "MF" => Ok(Function::Marketing),
        "Neither" => Ok(Function::Neither),
        _ => Err(BAD),
    }
}

impl Policy {
    pub(super) fn load(f: &Fixture, a: &Authority) -> Result<Self> {
        if f.preparer() != a.principal() {
            return Err(MISMATCH);
        }
        Self::from_roster(f, world(a.world())?)
    }
    pub(super) fn from_roster(f: &Fixture, world: WorldId) -> Result<Self> {
        if f.role_registry() != hash(ROLES.as_bytes()) {
            return Err(MISMATCH);
        }
        let mut seats = BTreeMap::new();
        let mut lanes = BTreeMap::new();
        let mut destinations = BTreeMap::new();
        let mut scopes = BTreeSet::new();
        for case in f.cases() {
            let lane = function(case)?;
            let site = scope(&case.scope)?;
            // A subject has a single installed owner. This synthetic
            // adapter has no domain authority for any other family.
            if case.family != "recontract"
                || case.role != "ContractingOfficer"
                || lanes
                    .insert(site.clone(), lane)
                    .is_some_and(|prior| prior != lane)
            {
                return Err(BAD);
            }
            scope(&case.required)?;
            scope(&case.subject)?;
            scope(&case.coordinate)?;
            scope(&case.purpose)?;
            if lane == Function::Transmission {
                scopes.insert(site.clone());
            }
            let to = scope(&case.destination)?;
            if destinations
                .insert(to.clone(), (site.clone(), lane))
                .is_some_and(|old| old != (site, lane))
            {
                return Err(BAD);
            }
        }
        if scopes.is_empty() {
            return Err(BAD);
        }
        seats.insert(
            scope(f.preparer())?,
            Seat {
                kind: ActorKind::Agent,
                function: Function::Transmission,
                model: scope(f.model_family())?,
                scopes,
                grant: None,
            },
        );
        for (id, (site, lane)) in destinations {
            let seat = Seat {
                kind: ActorKind::Service,
                function: lane,
                model: id.clone(),
                scopes: BTreeSet::from([site]),
                grant: None,
            };
            if seats.insert(id, seat).is_some() {
                return Err(BAD);
            }
        }
        for r in f.roster() {
            let kind = match r.persona {
                Persona::Auto => ActorKind::Service,
                Persona::SimHuman => ActorKind::Human,
                Persona::AgentOfficer => ActorKind::Agent,
            };
            let site = scope(&r.scope)?;
            let function = *lanes.get(&site).ok_or(BAD)?;
            if r.role != "ContractingOfficer" {
                return Err(BAD);
            }
            let seat = Seat {
                kind,
                function,
                model: scope(&r.model_family)?,
                scopes: BTreeSet::from([site.clone()]),
                grant: Some(ScopedRole::new(RoleKind::ContractingOfficer, site, None)?),
            };
            if seats.insert(scope(&r.id)?, seat).is_some() {
                return Err(BAD);
            }
        }
        // Only normalized scope tokens and validated enum spellings enter
        // the registry. There is no free-form or caller-provided TOML.
        let mut source = ROLES.replacen("principals = []\n", "", 1);
        for (name, row) in &seats {
            let scopes = row
                .scopes
                .iter()
                .map(|s| format!(r#""{s}""#))
                .collect::<Vec<_>>()
                .join(",");
            let roles = match &row.grant {
                Some(r) => format!(
                    r#"[{{ role = "{}", scope = "{}", designation = "BD-149:synthetic" }}]"#,
                    r.kind().as_str(),
                    r.scope()
                ),
                None => "[]".into(),
            };
            writeln!(
                &mut source,
                r#"
[[principals]]
id = "{name}"
world = "{world}"
actor_kind = "{}"
function = "{}"
scopes = [{scopes}]
roles = {roles}"#,
                row.kind.as_str(),
                row.function.as_str()
            )
            .map_err(|_| BAD)?;
        }
        Ok(Self {
            registry: RoleRegistry::load(&source)?,
            seats,
            world,
        })
    }
    pub(super) fn session(&self, name: &str) -> Result<Session<'_>> {
        let id = scope(name)?;
        let seat = self.seats.get(&id).ok_or(Refusal::Role)?;
        let surface = match seat.kind {
            ActorKind::Agent => Surface::Agent,
            ActorKind::Human => Surface::NoninteractiveHuman,
            ActorKind::Service => Surface::Service,
        };
        let minter = if seat.grant.is_some() {
            MinterStatus::SealedApproverInstalled
        } else {
            MinterStatus::Absent
        };
        let context = AuthenticatedContext::from_trusted_service(
            id.clone(),
            self.world.clone(),
            seat.kind,
            seat.function,
            surface,
            self.registry.pin(),
            SessionTaint::from_resolved_session(self.world.clone(), id, Label::public()),
            minter,
        )?;
        Ok(self.registry.bind_session(context)?)
    }
    pub(super) fn walls(&self) -> Result<Walls> {
        let mut walls = Walls::new(self.world.clone(), self.registry.pin())?;
        for (owner, row) in &self.seats {
            let session = self.session(owner.as_str())?;
            let mut stores = Vec::new();
            for kind in ["prompt", "notes", "retrieval", "vector", "cache"] {
                let identity =
                    hash(format!("fpline.store/1/{}/{owner}/{kind}", self.world).as_bytes());
                stores.push(scope(&format!("mem_{identity}"))?);
            }
            let clearance = if row.function == Function::Transmission {
                Self::private_label()?
            } else {
                Label::public()
            };
            walls.enroll(
                &session,
                Enrollment {
                    model_family: row.model.clone(),
                    stores: stores.try_into().map_err(|_| BAD)?,
                    clearance,
                    directs_marketing: row.function == Function::Marketing,
                    supervises: BTreeSet::new(),
                    withdraws_for: BTreeSet::new(),
                },
            )?;
        }
        Ok(walls)
    }
    pub(super) fn private_label() -> Result<Label> {
        Label::new([Restriction::NonPublicTf]).map_err(|_| MISMATCH)
    }
    pub(super) fn resolve(
        case: &Case,
        anchor: Digest,
        witness: Digest,
        action: EffectDigest,
    ) -> Result<Resolved> {
        Ok(Resolved {
            function: function(case)?,
            role: ScopedRole::new(RoleKind::ContractingOfficer, scope(&case.scope)?, None)?,
            workflow: root(&Self::origin(case))?,
            recipient: scope(&case.destination)?,
            purpose: scope(&case.purpose)?,
            anchor,
            witness,
            evidence: case.evidence,
            label: Label::public(),
            releasable: action,
            expires: case.expires,
            allow_remediation: true,
            allow_replacement: true,
        })
    }
    pub(super) fn origin(case: &Case) -> V {
        object([
            ("wf_id", V::string("WF-04")),
            (
                "occurrence",
                V::string(format!("{}.{}", case.subject, case.coordinate)),
            ),
            ("step_id", V::string("recontract")),
        ])
    }
}
