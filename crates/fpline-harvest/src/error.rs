use std::fmt;

/// Existing source-admission refusals from sections 7.6 and 47.12.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SourceRefusal {
    NoSourceCard,
    TermsUnresolved,
    RobotsDisallowed,
    AccessControlPresent,
    RestrictedClass,
    GrantConditionsExceeded,
    CeaseActive,
    WorldMismatch,
}
impl SourceRefusal {
    pub const fn number(self) -> u16 {
        match self {
            Self::NoSourceCard => 240,
            Self::TermsUnresolved => 340,
            Self::RobotsDisallowed => 341,
            Self::AccessControlPresent => 342,
            Self::RestrictedClass => 343,
            Self::GrantConditionsExceeded => 344,
            Self::CeaseActive => 347,
            Self::WorldMismatch => 305,
        }
    }
    pub const fn title(self) -> &'static str {
        match self {
            Self::NoSourceCard => "NoSourceCard",
            Self::TermsUnresolved => "TermsUnresolved",
            Self::RobotsDisallowed => "RobotsDisallowed",
            Self::AccessControlPresent => "AccessControlPresent",
            Self::RestrictedClass => "RestrictedClass",
            Self::GrantConditionsExceeded => "GrantConditionsExceeded",
            Self::CeaseActive => "CeaseActive",
            Self::WorldMismatch => "WorldMismatch",
        }
    }
    pub const fn exit_code(self) -> u8 {
        if matches!(self, Self::NoSourceCard) { 3 } else { 7 }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HarvestError {
    Invalid { field: &'static str, reason: &'static str },
    Registry(fpline_registry::RegistryError),
    Claim(fpline_claim::ClaimError),
    Governor(crate::governor::GovernorError),
    Feed(crate::ecollection::FeedHistoryError),
    Refused(SourceRefusal),
}
impl HarvestError {
    pub(crate) const fn invalid(field: &'static str, reason: &'static str) -> Self {
        Self::Invalid { field, reason }
    }
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Refused(code) => Some(code.number()),
            Self::Claim(fpline_claim::ClaimError::Refused(refusal)) => Some(refusal.code.number()),
            Self::Governor(error) => error.refusal_code(),
            Self::Feed(error) => error.refusal_code(),
            _ => None,
        }
    }
}
impl From<SourceRefusal> for HarvestError {
    fn from(value: SourceRefusal) -> Self { Self::Refused(value) }
}
impl From<fpline_registry::RegistryError> for HarvestError {
    fn from(value: fpline_registry::RegistryError) -> Self { Self::Registry(value) }
}
impl From<fpline_claim::ClaimError> for HarvestError {
    fn from(value: fpline_claim::ClaimError) -> Self { Self::Claim(value) }
}
impl fmt::Display for HarvestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { field, reason } => write!(formatter, "source admission {field}: {reason}"),
            Self::Registry(error) => write!(formatter, "{error}"),
            Self::Claim(error) => write!(formatter, "{error}"),
            Self::Governor(error) => write!(formatter, "{error}"),
            Self::Feed(error) => write!(formatter, "{error}"),
            Self::Refused(code) => write!(formatter, "FPLINE-REF-{} {}", code.number(), code.title()),
        }
    }
}
impl std::error::Error for HarvestError {}
