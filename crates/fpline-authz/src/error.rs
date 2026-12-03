use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuthzError {
    InvalidRegistry { field: String, reason: String },
    WorldMismatch,
    RoleNotHeld,
    PolicyMismatch,
    MintSurface,
    Taint(fpline_claim::ClaimError),
}
impl AuthzError {
    pub(crate) fn invalid(field: &str, reason: impl Into<String>) -> Self {
        Self::InvalidRegistry { field: field.into(), reason: reason.into() }
    }
    /// Schema errors are not product refusals. The service keeps them distinct
    /// from refusal 306 for an unregistered or insufficiently scoped caller.
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::WorldMismatch => Some(305),
            Self::RoleNotHeld | Self::PolicyMismatch => Some(306),
            Self::MintSurface => Some(309),
            Self::InvalidRegistry { .. } | Self::Taint(_) => None,
        }
    }
    pub const fn exit_code(&self) -> u8 { 7 }
}
impl fmt::Display for AuthzError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRegistry { field, reason } => write!(f, "roles registry {field}: {reason}"),
            Self::WorldMismatch => f.write_str("FPLINE-REF-305 WorldMismatch"),
            Self::RoleNotHeld => f.write_str("FPLINE-REF-306 RoleNotHeld"),
            Self::PolicyMismatch => f.write_str("FPLINE-REF-306 RoleNotHeld: policy epoch or digest mismatch"),
            Self::MintSurface => f.write_str("FPLINE-REF-309 MintSurface"),
            Self::Taint(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for AuthzError {}
