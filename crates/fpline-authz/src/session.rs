use crate::{
    ActorKind, AuthzError, Function, Label, Mode, PolicyPin, RoleGrant,
    RoleRegistry, ScopeId, ScopedRole, SessionTaint, WorldId, mode_of,
    model::PrincipalRow,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Surface { InteractiveHuman, NoninteractiveHuman, Service, Agent, Mcp }

/// Deployment state supplied by the trusted service. This enum does not create
/// or prove possession of keys. Shadow forbids either installed-minter variant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MinterStatus { Absent, SealedApproverInstalled, InteractiveHumanInstalled }
impl MinterStatus {
    fn allowed_in(self, world: &WorldId) -> bool {
        matches!((self, mode_of(world)),
            (Self::Absent, _) | (Self::SealedApproverInstalled, Mode::Gym)
                | (Self::InteractiveHumanInstalled, Mode::Live))
    }
}

/// Only the session-authentication and deployment owners supply these fields.
/// No network decoder or role-grant constructor is exposed on this handoff.
/// Its construction does not authenticate a credential: the service must do
/// that before calling it, and must recover persisted monotone session taint.
pub struct AuthenticatedContext {
    principal: ScopeId,
    world: WorldId,
    actor_kind: ActorKind,
    function: Function,
    surface: Surface,
    pin: PolicyPin,
    taint: SessionTaint,
    minter: MinterStatus,
}
impl std::fmt::Debug for AuthenticatedContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthenticatedContext").finish_non_exhaustive()
    }
}
impl AuthenticatedContext {
    #[allow(clippy::too_many_arguments)]
    pub fn from_trusted_service(
        principal: ScopeId, world: WorldId, actor_kind: ActorKind,
        function: Function, surface: Surface, pin: PolicyPin,
        taint: SessionTaint, minter: MinterStatus,
    ) -> Result<Self, AuthzError> {
        require_same_world(&world, taint.world())?;
        if &principal != taint.principal() { return Err(AuthzError::RoleNotHeld); }
        let surface_matches = match surface {
            Surface::InteractiveHuman | Surface::NoninteractiveHuman => actor_kind == ActorKind::Human,
            Surface::Service => actor_kind == ActorKind::Service,
            Surface::Agent => actor_kind == ActorKind::Agent,
            Surface::Mcp => true,
        };
        if !surface_matches || !minter.allowed_in(&world) { return Err(AuthzError::MintSurface); }
        Ok(Self { principal, world, actor_kind, function, surface, pin, taint, minter })
    }
}

/// A resolved session borrows the immutable registry it was authenticated
/// against. It cannot acquire additional roles or change function/world.
/// Dropping a session does not erase the owning service's durable taint.
pub struct Session<'a> {
    registry: &'a RoleRegistry,
    principal: &'a PrincipalRow,
    surface: Surface,
    taint: SessionTaint,
    minter: MinterStatus,
}
impl std::fmt::Debug for Session<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session").finish_non_exhaustive()
    }
}
impl RoleRegistry {
    pub fn bind_session(&self, context: AuthenticatedContext) -> Result<Session<'_>, AuthzError> {
        self.check_pin(context.pin)?;
        let principal = self.principal(&context.world, &context.principal)
            .ok_or(AuthzError::RoleNotHeld)?;
        if principal.actor_kind != context.actor_kind || principal.function != context.function {
            return Err(AuthzError::RoleNotHeld);
        }
        Ok(Session { registry: self, principal, surface: context.surface,
            taint: context.taint, minter: context.minter })
    }
}

/// Check world metadata from a parsed key, token, receipt or registration.
/// Token signature, digest and expiry verification are separate M1 checks.
pub fn require_same_world(active: &WorldId, presented: &WorldId) -> Result<(), AuthzError> {
    if active == presented { Ok(()) } else { Err(AuthzError::WorldMismatch) }
}

impl Session<'_> {
    pub fn principal_id(&self) -> &ScopeId { &self.principal.id }
    pub fn world(&self) -> &WorldId { &self.principal.world }
    pub fn mode(&self) -> Mode { mode_of(self.world()) }
    pub const fn function(&self) -> Function { self.principal.function }
    pub const fn actor_kind(&self) -> ActorKind { self.principal.actor_kind }
    pub fn policy_pin(&self) -> PolicyPin { self.registry.pin() }
    pub fn session_taint(&self) -> &Label { self.taint.label() }
    pub fn surface(&self) -> Surface { self.surface }

    /// Called after a successful disclosure decision. Observation is monotone;
    /// the owning service persists it before another request may run.
    pub fn observe(&mut self, world: &WorldId, label: &Label) -> Result<(), AuthzError> {
        require_same_world(self.world(), world)?;
        self.taint.observe(world, label).map_err(AuthzError::Taint)
    }

    pub fn outbound_label(&self, inputs: &[&Label]) -> Result<Label, AuthzError> {
        self.taint.outbound_label(self.world(), inputs).map_err(AuthzError::Taint)
    }

    pub fn require_world(&self, current_policy: PolicyPin, presented: &WorldId) -> Result<(), AuthzError> {
        self.registry.check_pin(current_policy)?;
        require_same_world(self.world(), presented)
    }

    /// `allowed` comes from the trusted verb row, never a request option.
    pub fn require_mode(&self, current_policy: PolicyPin, allowed: &[Mode]) -> Result<(), AuthzError> {
        self.registry.check_pin(current_policy)?;
        if allowed.contains(&self.mode()) { Ok(()) } else { Err(AuthzError::WorldMismatch) }
    }

    /// Function requirements come from the trusted route. This verifies the
    /// principal's single binding; it does not replace M1 information walls.
    pub fn require_function(&self, current_policy: PolicyPin, function: Function) -> Result<(), AuthzError> {
        self.registry.check_pin(current_policy)?;
        if self.function() == function { Ok(()) } else { Err(AuthzError::RoleNotHeld) }
    }

    pub fn require_scope(&self, current_policy: PolicyPin, scope: &ScopeId) -> Result<(), AuthzError> {
        self.registry.check_pin(current_policy)?;
        if self.principal.scopes.contains(scope) { Ok(()) } else { Err(AuthzError::RoleNotHeld) }
    }

    pub fn require_role(
        &self, current_policy: PolicyPin, presented_world: &WorldId, role: &ScopedRole,
    ) -> Result<RoleResolution<'_>, AuthzError> {
        self.require_world(current_policy, presented_world)?;
        let grant = self.principal.roles.iter().find(|grant| grant.role() == role)
            .ok_or(AuthzError::RoleNotHeld)?;
        Ok(RoleResolution { principal: self.principal, pin: self.policy_pin(), grant })
    }

    /// Resolve a designated family at the exact scope/task. The result is
    /// evidence of role matching, NOT permission to release an effect or read
    /// restricted content. Caller must still apply mode, human/mint, effect,
    /// separation, disclosure and state-witness requirements.
    ///
    /// If several applicable roles are held, deterministic catalog order picks
    /// the first. Wildcards, prefix scopes and undeclared families never match.
    pub fn resolve_family_role(
        &self, current_policy: PolicyPin, presented_world: &WorldId,
        family: &str, scope: &ScopeId, task: Option<&ScopeId>,
    ) -> Result<RoleResolution<'_>, AuthzError> {
        self.require_world(current_policy, presented_world)?;
        let grant = self.principal.roles.iter().find(|grant| {
            grant.role().scope() == scope && grant.role().task() == task
                && !grant.role().kind().controller()
                && self.registry.definitions().get(&grant.role().kind())
                    .is_some_and(|definition| definition.release_families().contains(family))
        }).ok_or(AuthzError::RoleNotHeld)?;
        Ok(RoleResolution { principal: self.principal, pin: self.policy_pin(), grant })
    }

    /// Interactive-only authority writes use 309 for a wrong surface, actor or
    /// registered mode. In particular, a Human authenticated over MCP does not
    /// become an InteractiveHuman.
    pub fn require_interactive_human(
        &self, current_policy: PolicyPin, allowed_modes: &[Mode],
    ) -> Result<(), AuthzError> {
        self.registry.check_pin(current_policy)?;
        if self.actor_kind() != ActorKind::Human || self.surface != Surface::InteractiveHuman
            || !allowed_modes.contains(&self.mode())
        { return Err(AuthzError::MintSurface); }
        Ok(())
    }

    /// The surface precondition of Live auth mint. No token is created here;
    /// exact family/scope, effect digest and single-use checks belong to M1.
    pub fn require_live_mint_surface(&self, current_policy: PolicyPin) -> Result<(), AuthzError> {
        self.require_interactive_human(current_policy, &[Mode::Live])?;
        if self.minter != MinterStatus::InteractiveHumanInstalled {
            return Err(AuthzError::MintSurface);
        }
        Ok(())
    }

    pub fn world_show(&self) -> WorldView<'_> {
        WorldView { world: self.world(), mode: self.mode(), minter: self.minter,
            principal: self.principal_id(), function: self.function(),
            policy: self.policy_pin(), session_taint: self.session_taint() }
    }
    pub fn principal_show(&self) -> PrincipalView<'_> {
        PrincipalView { id: self.principal_id(), world: self.world(), actor_kind: self.actor_kind(),
            function: self.function(), scopes: &self.principal.scopes, roles: &self.principal.roles,
            policy: self.policy_pin(), session_taint: self.session_taint(),
            walls: WallStatus::RequiresM1Enforcement }
    }
}

/// The typed self-view does not expose a gym alias-to-scenario mapping.
pub struct WorldView<'a> {
    pub world: &'a WorldId,
    pub mode: Mode,
    pub minter: MinterStatus,
    pub principal: &'a ScopeId,
    pub function: Function,
    pub policy: PolicyPin,
    pub session_taint: &'a Label,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WallStatus { RequiresM1Enforcement }
pub struct PrincipalView<'a> {
    pub id: &'a ScopeId,
    pub world: &'a WorldId,
    pub actor_kind: ActorKind,
    pub function: Function,
    pub scopes: &'a std::collections::BTreeSet<ScopeId>,
    pub roles: &'a [RoleGrant],
    pub policy: PolicyPin,
    pub session_taint: &'a Label,
    pub walls: WallStatus,
}

/// Immutable explanation of one scoped role match. Deliberately not a token,
/// boolean grant, effect receipt or capability accepted by any executor.
pub struct RoleResolution<'a> {
    principal: &'a PrincipalRow,
    pin: PolicyPin,
    grant: &'a RoleGrant,
}
impl RoleResolution<'_> {
    pub fn principal_id(&self) -> &ScopeId { &self.principal.id }
    pub fn world(&self) -> &WorldId { &self.principal.world }
    pub const fn function(&self) -> Function { self.principal.function }
    pub const fn policy_pin(&self) -> PolicyPin { self.pin }
    pub fn grant(&self) -> &RoleGrant { self.grant }
}
impl std::fmt::Debug for RoleResolution<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RoleResolution").finish_non_exhaustive()
    }
}
