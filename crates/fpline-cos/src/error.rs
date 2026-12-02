use crate::Page700Line;
use fpline_claim::{FilingQueryError, RecordError, ScopeId};
use fpline_money::MoneyError;
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MissingReason {
    Absent,
    ReportedNil { reason: ScopeId },
    Withdrawn { reason: ScopeId },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MissingComponent {
    pub line: Page700Line,
    pub reason: MissingReason,
}

/// Existing registry numbers are used where the specification supplies one.
/// An unqualified assurance has a typed local disposition, never a fabricated
/// gate result or an invented registry code.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CosError {
    Invalid(&'static str),
    Incompatible(&'static str),
    Incomplete { missing: Vec<MissingComponent> },
    Conflicted { line: Option<Page700Line> },
    SchemaDrift,
    CurrencyMismatch,
    UndeclaredUnit,
    AvailabilityLookahead,
    InternalOnly,
    ScreenOnly,
    Filing(FilingQueryError),
    Record(RecordError),
    Money(MoneyError),
}
impl CosError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Incomplete { .. } => Some(270),
            Self::Conflicted { .. } => Some(207),
            Self::SchemaDrift => Some(242),
            Self::CurrencyMismatch => Some(182),
            Self::UndeclaredUnit => Some(184),
            Self::AvailabilityLookahead => Some(208),
            Self::InternalOnly => Some(380),
            Self::Incompatible(_) => Some(103),
            Self::Filing(error) => error.refusal_code(),
            Self::Record(error) => error.refusal_code(),
            Self::Money(MoneyError::Refused(_)) => Some(182),
            _ => None,
        }
    }
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Invalid(_) => 2,
            Self::InternalOnly => 7,
            Self::Filing(error) => error.exit_code(),
            Self::Record(error) => error.exit_code(),
            Self::Money(error) => error.exit_code(),
            _ => 3,
        }
    }
}
impl From<RecordError> for CosError {
    fn from(error: RecordError) -> Self { Self::Record(error) }
}
impl From<MoneyError> for CosError {
    fn from(error: MoneyError) -> Self { Self::Money(error) }
}
impl fmt::Display for CosError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(f, "invalid Page 700 input: {reason}"),
            Self::Incompatible(reason) => write!(f, "103 SupportMismatch: {reason}"),
            Self::Incomplete { missing } => write!(f, "270 FilingIncomplete: {} missing components", missing.len()),
            Self::Conflicted { .. } => f.write_str("207 Conflicted: ambiguous Page 700 join"),
            Self::SchemaDrift => f.write_str("242 SchemaDrift: unbound filing cell or extraction"),
            Self::CurrencyMismatch => f.write_str("182 CurrencyMismatch: Page 700 requires exact USD"),
            Self::UndeclaredUnit => f.write_str("184 UndeclaredUnit: Page 700 components require money"),
            Self::AvailabilityLookahead => f.write_str("208 AvailabilityLookahead"),
            Self::InternalOnly => f.write_str("380 LaneDowngrade: Page 700 output is internal only"),
            Self::ScreenOnly => f.write_str("screen-only: independent row oracle and production qualification are unavailable"),
            Self::Filing(error) => error.fmt(f),
            Self::Record(error) => error.fmt(f),
            Self::Money(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for CosError {}
