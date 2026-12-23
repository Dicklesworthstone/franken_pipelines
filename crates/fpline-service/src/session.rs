//! Server-issued session credentials, shared-UID principal isolation, and policy-epoch enforcement (§44.5).
//!
//! Two OrgSpec principals may share a Unix UID; therefore the daemon never trusts a
//! caller-supplied principal field and binds every call to a server-issued MAC'd session
//! credential with world, principal, roles, policy epoch, audience, and surface.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::WorldId;
use fpline_core::hash::keyed_hash;

/// Caller surface over the local Unix socket (§44.5, BD-046).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallerSurface {
    InteractiveHuman,
    NoninteractiveHuman,
    Service,
    Agent,
    Mcp,
}

impl CallerSurface {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InteractiveHuman => "interactive-human",
            Self::NoninteractiveHuman => "noninteractive-human",
            Self::Service => "service",
            Self::Agent => "agent",
            Self::Mcp => "mcp",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "interactive-human" => Some(Self::InteractiveHuman),
            "noninteractive-human" => Some(Self::NoninteractiveHuman),
            "service" => Some(Self::Service),
            "agent" => Some(Self::Agent),
            "mcp" => Some(Self::Mcp),
            _ => None,
        }
    }
}

/// Scoped role capability bound into a session credential.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ServiceRoleCap {
    PublicRead,
    OperatorRead,
    FilingWrite,
    MeasurementAuthority,
    BillingIssuer,
    TrackerFiler,
    Scheduler,
    CertRead,
    RepairAdmin,
    Owner,
    Harvester,
    CiGateRunner,
    LeadDecision,
}

impl ServiceRoleCap {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PublicRead => "public-read",
            Self::OperatorRead => "operator-read",
            Self::FilingWrite => "filing-write",
            Self::MeasurementAuthority => "measurement-authority",
            Self::BillingIssuer => "billing-issuer",
            Self::TrackerFiler => "tracker-filer",
            Self::Scheduler => "scheduler",
            Self::CertRead => "cert-read",
            Self::RepairAdmin => "repair-admin",
            Self::Owner => "owner",
            Self::Harvester => "harvester",
            Self::CiGateRunner => "ci-gate-runner",
            Self::LeadDecision => "lead-decision",
        }
    }
}

/// Server-issued credential handed to a client process (never trusted from raw caller claims).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionCredential {
    pub credential_id: String,
    pub token: String,
}

/// Server-side session record bound to one credential id, principal, world, roles, epoch, and UID.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedSession {
    pub credential_id: String,
    pub world: WorldId,
    pub principal_id: String,
    pub roles: BTreeSet<ServiceRoleCap>,
    pub policy_epoch: u64,
    pub audience: String,
    pub surface: CallerSurface,
    pub bound_uid: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuthError {
    /// `FPLINE-REF-305` (exit 7): unknown/stale/revoked/copied credential or world mismatch.
    WorldMismatch(String),
    /// `FPLINE-REF-306` (exit 7): authenticated caller lacks required role.
    RoleNotHeld(String),
    /// `FPLINE-REF-309` (exit 7): admin/repair/reserved verb invoked over MCP, Agent, or non-interactive surface.
    MintSurface(String),
}

impl AuthError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::WorldMismatch(_) => 305,
            Self::RoleNotHeld(_) => 306,
            Self::MintSurface(_) => 309,
        }
    }

    #[must_use]
    pub const fn title(&self) -> &'static str {
        match self {
            Self::WorldMismatch(_) => "WorldMismatch",
            Self::RoleNotHeld(_) => "RoleNotHeld",
            Self::MintSurface(_) => "MintSurface",
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        7
    }
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorldMismatch(m) => write!(f, "FPLINE-REF-305 WorldMismatch: {m}"),
            Self::RoleNotHeld(m) => write!(f, "FPLINE-REF-306 RoleNotHeld: {m}"),
            Self::MintSurface(m) => write!(f, "FPLINE-REF-309 MintSurface: {m}"),
        }
    }
}

impl std::error::Error for AuthError {}

/// Server-side session issuer and verifier with instant policy-epoch revocation.
pub struct SessionAuthority {
    secret: [u8; 32],
    active_world: WorldId,
    policy_epoch: u64,
    next_id: u64,
    sessions: BTreeMap<String, (VerifiedSession, String)>,
}

impl SessionAuthority {
    #[must_use]
    pub fn new(active_world: WorldId, secret: [u8; 32], initial_policy_epoch: u64) -> Self {
        Self {
            secret,
            active_world,
            policy_epoch: initial_policy_epoch.max(1),
            next_id: 1,
            sessions: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn policy_epoch(&self) -> u64 {
        self.policy_epoch
    }

    #[must_use]
    pub fn active_world(&self) -> &WorldId {
        &self.active_world
    }

    #[cfg(feature = "m0")]
    pub(crate) fn has_issued_sessions(&self) -> bool {
        self.next_id != 1 || !self.sessions.is_empty()
    }

    /// Bind an owner-supplied policy epoch before the first startup credential.
    /// No loop over epochs, live-session reset or rollback is permitted.
    #[cfg(feature = "m0")]
    pub(crate) fn initialize_policy_epoch(&mut self, epoch: u64) -> Result<(), &'static str> {
        if self.has_issued_sessions() || epoch < self.policy_epoch || epoch == 0 {
            return Err("the initial session policy epoch must be monotone and set before credential issuance");
        }
        self.policy_epoch = epoch;
        Ok(())
    }

    /// Advance the deployment policy epoch, ending all sessions issued under older epochs immediately.
    pub fn bump_policy_epoch(&mut self) -> u64 {
        self.policy_epoch += 1;
        self.policy_epoch
    }

    /// Issue a new authenticated session credential bound to `(principal_id, roles, surface, uid)`.
    pub fn issue(
        &mut self,
        principal_id: impl Into<String>,
        roles: BTreeSet<ServiceRoleCap>,
        surface: CallerSurface,
        audience: impl Into<String>,
        bound_uid: u32,
    ) -> SessionCredential {
        let credential_id = format!("sess_{:012}", self.next_id);
        self.next_id += 1;
        let principal_id = principal_id.into();
        let audience = audience.into();
        let token = self.compute_token(
            &credential_id,
            &principal_id,
            &roles,
            &audience,
            surface,
            bound_uid,
        );
        let session = VerifiedSession {
            credential_id: credential_id.clone(),
            world: self.active_world.clone(),
            principal_id,
            roles,
            policy_epoch: self.policy_epoch,
            audience,
            surface,
            bound_uid,
        };
        self.sessions
            .insert(credential_id.clone(), (session, token.clone()));
        SessionCredential {
            credential_id,
            token,
        }
    }

    /// Authenticate a presented credential against expected peer UID, audience, and current policy epoch.
    pub fn authenticate(
        &self,
        cred: &SessionCredential,
        peer_uid: u32,
        expected_audience: &str,
    ) -> Result<&VerifiedSession, AuthError> {
        let Some((session, stored_token)) = self.sessions.get(&cred.credential_id) else {
            return Err(AuthError::WorldMismatch("unknown session credential".into()));
        };
        if !constant_time_eq(stored_token.as_bytes(), cred.token.as_bytes()) {
            return Err(AuthError::WorldMismatch("invalid or tampered session token".into()));
        }
        if session.bound_uid != peer_uid {
            return Err(AuthError::WorldMismatch(
                "copied credential presented by different UID".into(),
            ));
        }
        if session.audience != expected_audience {
            return Err(AuthError::WorldMismatch(format!(
                "credential audience '{}' does not match '{expected_audience}'",
                session.audience
            )));
        }
        #[cfg(feature = "m0")]
        if fpline_authz::require_same_world(&self.active_world, &session.world).is_err() {
            return Err(AuthError::WorldMismatch(
                "credential world does not match active service world".into(),
            ));
        }
        #[cfg(not(feature = "m0"))]
        if session.world != self.active_world {
            return Err(AuthError::WorldMismatch(
                "credential world does not match active service world".into(),
            ));
        }
        if session.policy_epoch != self.policy_epoch {
            return Err(AuthError::WorldMismatch(format!(
                "session policy epoch {} superseded by {}",
                session.policy_epoch, self.policy_epoch
            )));
        }
        Ok(session)
    }

    /// Enforce that `session` holds `required_role`.
    pub fn require_role(
        &self,
        session: &VerifiedSession,
        required_role: ServiceRoleCap,
    ) -> Result<(), AuthError> {
        if session.roles.contains(&required_role) {
            Ok(())
        } else {
            Err(AuthError::RoleNotHeld(format!(
                "principal '{}' does not hold role '{}'",
                session.principal_id,
                required_role.as_str()
            )))
        }
    }

    /// Enforce interactive-human-only admin surface (MCP, Agent, and non-interactive refuse 309).
    pub fn require_interactive_human(&self, session: &VerifiedSession) -> Result<(), AuthError> {
        if session.surface == CallerSurface::InteractiveHuman {
            Ok(())
        } else {
            Err(AuthError::MintSurface(format!(
                "admin repair/mint operation refused on surface '{}'",
                session.surface.as_str()
            )))
        }
    }

    fn compute_token(
        &self,
        credential_id: &str,
        principal_id: &str,
        roles: &BTreeSet<ServiceRoleCap>,
        audience: &str,
        surface: CallerSurface,
        bound_uid: u32,
    ) -> String {
        fn push_lp(buf: &mut Vec<u8>, s: &str) {
            buf.extend_from_slice(&(s.len() as u32).to_le_bytes());
            buf.extend_from_slice(s.as_bytes());
        }
        let mut framed = b"fpline.service.session.v2\0".to_vec();
        push_lp(&mut framed, &self.active_world.to_string());
        push_lp(&mut framed, credential_id);
        push_lp(&mut framed, principal_id);
        framed.extend_from_slice(&(roles.len() as u32).to_le_bytes());
        for role in roles {
            push_lp(&mut framed, role.as_str());
        }
        framed.extend_from_slice(&self.policy_epoch.to_le_bytes());
        push_lp(&mut framed, audience);
        push_lp(&mut framed, surface.as_str());
        framed.extend_from_slice(&bound_uid.to_le_bytes());
        let mac = keyed_hash(&self.secret, &framed);
        mac.to_hex()
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
