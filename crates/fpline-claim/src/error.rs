use std::fmt;

/// Existing canonical refusal identities, with the failed NL rule retained.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RefusalCode {
    SupportMismatch,
    NonAdditiveAggregate,
    BasisMismatch,
    HeatingValueOrEosMismatch,
    CurrencyMismatch,
    NoClaimInDomain,
    NotObservable,
    OutsideValidity,
    Stale,
    Conflicted,
    AvailabilityLookahead,
    IntradayCap,
    Laundering,
    WorldMismatch,
    BasisSubstitution,
    GrantConditionsExceeded,
    RealPipelineNamed,
    LaneDowngrade,
    CeiiAtIngest,
    DeclassifyWithoutToken,
    AccessClassViolation,
}
impl RefusalCode {
    pub const fn number(self) -> u16 {
        match self {
            Self::SupportMismatch => 103,
            Self::NonAdditiveAggregate => 105,
            Self::BasisMismatch => 180,
            Self::HeatingValueOrEosMismatch => 181,
            Self::CurrencyMismatch => 182,
            Self::NoClaimInDomain => 201,
            Self::NotObservable => 202,
            Self::OutsideValidity => 203,
            Self::Stale => 206,
            Self::Conflicted => 207,
            Self::AvailabilityLookahead => 208,
            Self::IntradayCap => 209,
            Self::Laundering => 223,
            Self::WorldMismatch => 305,
            Self::BasisSubstitution => 412,
            Self::GrantConditionsExceeded => 344,
            Self::RealPipelineNamed => 346,
            Self::LaneDowngrade => 380,
            Self::CeiiAtIngest => 382,
            Self::DeclassifyWithoutToken => 384,
            Self::AccessClassViolation => 602,
        }
    }
    pub const fn title(self) -> &'static str {
        match self {
            Self::SupportMismatch => "SupportMismatch",
            Self::NonAdditiveAggregate => "NonAdditiveAggregate",
            Self::BasisMismatch => "BasisMismatch",
            Self::HeatingValueOrEosMismatch => "HeatingValueOrEosMismatch",
            Self::CurrencyMismatch => "CurrencyMismatch",
            Self::NoClaimInDomain => "NoClaimInDomain",
            Self::NotObservable => "NotObservable",
            Self::OutsideValidity => "OutsideValidity",
            Self::Stale => "Stale",
            Self::Conflicted => "Conflicted",
            Self::AvailabilityLookahead => "AvailabilityLookahead",
            Self::IntradayCap => "IntradayCap",
            Self::Laundering => "Laundering",
            Self::WorldMismatch => "WorldMismatch",
            Self::BasisSubstitution => "BasisSubstitution",
            Self::GrantConditionsExceeded => "GrantConditionsExceeded",
            Self::RealPipelineNamed => "RealPipelineNamed",
            Self::LaneDowngrade => "LaneDowngrade",
            Self::CeiiAtIngest => "CeiiAtIngest",
            Self::DeclassifyWithoutToken => "DeclassifyWithoutToken",
            Self::AccessClassViolation => "AccessClassViolation",
        }
    }
    pub const fn exit_code(self) -> u8 {
        match self {
            Self::WorldMismatch | Self::BasisSubstitution
                | Self::GrantConditionsExceeded
                | Self::RealPipelineNamed
                | Self::LaneDowngrade
                | Self::CeiiAtIngest
                | Self::DeclassifyWithoutToken
                | Self::AccessClassViolation => 7,
            _ => 3,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refusal {
    pub code: RefusalCode,
    pub rule: &'static str,
    pub reason: String,
}
impl Refusal {
    pub fn new(code: RefusalCode, rule: &'static str, reason: impl Into<String>) -> Self {
        Self { code, rule, reason: reason.into() }
    }
}
impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FPLINE-REF-{} {} ({}): {}", self.code.number(), self.code.title(), self.rule, self.reason)
    }
}
impl std::error::Error for Refusal {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClaimError {
    Invalid { field: String, reason: String },
    Registry { row: String, field: String, reason: String },
    Refused(Refusal),
    Arithmetic,
}
impl ClaimError {
    pub(crate) fn invalid(field: &str, reason: impl Into<String>) -> Self {
        Self::Invalid { field: field.into(), reason: reason.into() }
    }
    pub(crate) fn registry(row: &str, field: &str, reason: impl Into<String>) -> Self {
        Self::Registry { row: row.into(), field: field.into(), reason: reason.into() }
    }
}
impl From<Refusal> for ClaimError {
    fn from(value: Refusal) -> Self { Self::Refused(value) }
}
impl From<fpline_units::UnitError> for ClaimError {
    fn from(_: fpline_units::UnitError) -> Self { Self::Arithmetic }
}
impl From<fpline_time::TimeError> for ClaimError {
    fn from(_: fpline_time::TimeError) -> Self { Self::Arithmetic }
}
impl fmt::Display for ClaimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { field, reason } => write!(f, "{field}: {reason}"),
            Self::Registry { row, field, reason } => write!(f, "transforms registry, row {row}, field {field}: {reason}"),
            Self::Refused(refusal) => refusal.fmt(f),
            Self::Arithmetic => f.write_str("exact arithmetic or time range overflow"),
        }
    }
}
impl std::error::Error for ClaimError {}

pub(crate) fn refuse(code: RefusalCode, rule: &'static str, reason: &str) -> ClaimError {
    Refusal::new(code, rule, reason).into()
}
