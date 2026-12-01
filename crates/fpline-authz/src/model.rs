use crate::{AuthzError, Digest, Mode, ScopeId, WorldId};
use std::collections::BTreeSet;

macro_rules! text_enum {
    ($name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
            pub(crate) fn parse(value: &str) -> Option<Self> {
                match value { $($text => Some(Self::$variant)),+, _ => None }
            }
        }
    };
}
text_enum!(Function { Transmission => "TF", Marketing => "MF", Neither => "Neither" });
text_enum!(ActorKind { Human => "human", Agent => "agent", Service => "service" });
text_enum!(RoleKind {
    Controller => "Controller", ControllerSupersede => "ControllerSupersede",
    OqQualified => "OqQualified", IntegrityDesignee => "IntegrityDesignee",
    IntegritySme => "IntegritySme", IntegrityApprover => "IntegrityApprover",
    MaopRecordOwner => "MaopRecordOwner", FilingOfficer => "FilingOfficer",
    Scheduler => "Scheduler", CommercialRep => "CommercialRep",
    ContractingOfficer => "ContractingOfficer", TariffOfficer => "TariffOfficer",
    CapitalDecisionOfficer => "CapitalDecisionOfficer",
    FinancialController => "FinancialController", SocComplianceOfficer => "SocComplianceOfficer",
    MeasurementAuthority => "MeasurementAuthority", BillingIssuer => "BillingIssuer",
    TrackerFiler => "TrackerFiler"
});
impl RoleKind {
    pub const ALL: [Self; 18] = [
        Self::Controller, Self::ControllerSupersede, Self::OqQualified,
        Self::IntegrityDesignee, Self::IntegritySme, Self::IntegrityApprover,
        Self::MaopRecordOwner, Self::FilingOfficer, Self::Scheduler,
        Self::CommercialRep, Self::ContractingOfficer, Self::TariffOfficer,
        Self::CapitalDecisionOfficer, Self::FinancialController, Self::SocComplianceOfficer,
        Self::MeasurementAuthority, Self::BillingIssuer, Self::TrackerFiler,
    ];
    pub const fn controller(self) -> bool {
        matches!(self, Self::Controller | Self::ControllerSupersede)
    }
}

/// The exact immutable policy identity. Reusing an epoch with different policy
/// bytes cannot retain an old session's authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PolicyPin { epoch: u64, digest: Digest }
impl PolicyPin {
    pub fn new(epoch: u64, digest: Digest) -> Result<Self, AuthzError> {
        if epoch == 0 { return Err(AuthzError::invalid("epoch", "must be positive")); }
        Ok(Self { epoch, digest })
    }
    pub const fn epoch(self) -> u64 { self.epoch }
    pub const fn digest(self) -> Digest { self.digest }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoleDefinition {
    pub(crate) kind: RoleKind,
    pub(crate) source: String,
    pub(crate) release_scope: String,
    pub(crate) release_families: BTreeSet<String>,
    pub(crate) gym_persona: String,
}
impl RoleDefinition {
    pub const fn kind(&self) -> RoleKind { self.kind }
    pub fn source(&self) -> &str { &self.source }
    pub fn release_scope(&self) -> &str { &self.release_scope }
    /// Exact registered family identifiers, never wildcard grants. An empty
    /// set carries no family designation, even if prose describes future work.
    pub fn release_families(&self) -> &BTreeSet<String> { &self.release_families }
    pub fn gym_persona(&self) -> &str { &self.gym_persona }
}

/// Scope matching is exact. An OQ task must also match exactly; it is neither a
/// role name suffix nor an implicit grant over all covered tasks.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ScopedRole {
    kind: RoleKind,
    scope: ScopeId,
    task: Option<ScopeId>,
}
impl ScopedRole {
    pub fn new(kind: RoleKind, scope: ScopeId, task: Option<ScopeId>) -> Result<Self, AuthzError> {
        if (kind == RoleKind::OqQualified) != task.is_some() {
            return Err(AuthzError::invalid("task", "required only for OqQualified"));
        }
        Ok(Self { kind, scope, task })
    }
    pub const fn kind(&self) -> RoleKind { self.kind }
    pub fn scope(&self) -> &ScopeId { &self.scope }
    pub fn task(&self) -> Option<&ScopeId> { self.task.as_ref() }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoleGrant {
    pub(crate) role: ScopedRole,
    pub(crate) designation: String,
}
impl RoleGrant {
    pub fn role(&self) -> &ScopedRole { &self.role }
    pub fn designation(&self) -> &str { &self.designation }
}

pub(crate) struct PrincipalRow {
    pub id: ScopeId,
    pub world: WorldId,
    pub actor_kind: ActorKind,
    pub function: Function,
    pub scopes: BTreeSet<ScopeId>,
    pub roles: Vec<RoleGrant>,
}

/// One function per session; the mode is derived from the core WorldId variant.
pub fn mode_of(world: &WorldId) -> Mode {
    match world {
        WorldId::Sim { .. } => Mode::Gym,
        WorldId::ShadowPublic { .. } | WorldId::ShadowOperator { .. } => Mode::Shadow,
        WorldId::Live { .. } => Mode::Live,
    }
}
