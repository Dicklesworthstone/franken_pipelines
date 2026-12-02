use fpline_core::NumericError;
use std::fmt;

/// The existing ImproperScoringRule refusal; reasons never contain report data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScoreError {
    Invalid(&'static str),
    Incompatible(&'static str),
    IneffectiveWeight,
    Arithmetic(NumericError),
    FullLawUnsupported,
}

impl ScoreError {
    pub const fn refusal_code(self) -> u16 { 617 }
    pub const fn exit_code(self) -> u8 { 7 }
}

impl From<NumericError> for ScoreError {
    fn from(value: NumericError) -> Self { Self::Arithmetic(value) }
}

impl fmt::Display for ScoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FPLINE-REF-617 ImproperScoringRule: ")?;
        match self {
            Self::Invalid(reason) | Self::Incompatible(reason) => f.write_str(reason),
            Self::IneffectiveWeight => f.write_str("arithmetic erased a positive effective weight"),
            Self::Arithmetic(error) => fmt::Display::fmt(error, f),
            Self::FullLawUnsupported => {
                f.write_str("this representation does not establish a full-law score")
            }
        }
    }
}
impl std::error::Error for ScoreError {}
