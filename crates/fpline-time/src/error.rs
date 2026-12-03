use std::fmt;

/// Calendar, timestamp and snapshot failures never yield an inferred instant.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TimeError {
    Invalid(&'static str),
    Overflow,
    UnknownZone(String),
    UndeclaredClock,
    AmbiguousLocalTime,
    NonexistentLocalTime,
    UnsupportedZone(&'static str),
    SnapshotMismatch,
    SupportMismatch,
    GasDayBoundaryMismatch,
}

impl TimeError {
    /// Registered domain refusal, when one exists. Parser and arithmetic errors
    /// remain distinct errors instead of inventing refusal identifiers.
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::UnknownZone(_) | Self::UndeclaredClock => Some(184),
            Self::SupportMismatch => Some(103),
            Self::GasDayBoundaryMismatch => Some(186),
            _ => None,
        }
    }

    pub const fn exit_code(&self) -> Option<u8> {
        match self.refusal_code() {
            Some(_) => Some(3),
            None => None,
        }
    }
}

impl fmt::Display for TimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(field) => write!(f, "invalid time field: {field}"),
            Self::Overflow => f.write_str("time arithmetic exceeds its supported range"),
            Self::UnknownZone(zone) => write!(f, "zone is absent from the pinned snapshot: {zone}"),
            Self::UndeclaredClock => f.write_str("timestamp has no declared clock"),
            Self::AmbiguousLocalTime => f.write_str("local clock time names more than one instant"),
            Self::NonexistentLocalTime => f.write_str("local clock time falls in a timezone gap"),
            Self::UnsupportedZone(feature) => write!(f, "unsupported timezone feature: {feature}"),
            Self::SnapshotMismatch => f.write_str("timezone bytes do not match the pinned digest"),
            Self::SupportMismatch => f.write_str("temporal support is incompatible with this use"),
            Self::GasDayBoundaryMismatch => {
                f.write_str("daily aggregate does not match the registered calendar boundaries")
            }
        }
    }
}

impl std::error::Error for TimeError {}
