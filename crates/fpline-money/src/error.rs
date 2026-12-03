use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    CurrencyMismatch,
    PriceDenominatorMismatch,
    MissingFxClaim,
    FxDateMismatch,
    FxPairMismatch,
    InvalidFxClaim,
}
impl Refusal {
    pub const fn code(self) -> &'static str {
        "FPLINE-REF-182"
    }
    pub const fn fix(self) -> &'static str {
        match self {
            Self::CurrencyMismatch => {
                "Keep currencies separate; use an applicable cited FX Claim for conversion."
            }
            Self::PriceDenominatorMismatch => {
                "Use a price whose denominator kind and basis match the quantity."
            }
            Self::MissingFxClaim => {
                "Supply an FX Claim for the source/target pair and applicable date."
            }
            Self::FxDateMismatch => "Use an FX Claim valid on the conversion's applicable date.",
            Self::FxPairMismatch => {
                "Use an FX Claim oriented from the source currency to the requested target."
            }
            Self::InvalidFxClaim => {
                "Supply a positive exact FX rate with valid provenance and currency pair."
            }
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MoneyError {
    Refused(Refusal),
    Overflow,
    PrecisionLoss,
    Invalid(&'static str),
    UnsupportedCurrency(String),
    UnmappedFaUnit(u32),
    WrongFaSnapshot,
    UnsupportedFaRounding,
    DuplicateRecipient,
    EmptyAllocation,
    ZeroTotalWeight,
    Codec(fpline_formats::CodecError),
    Units(fpline_units::UnitError),
}
impl MoneyError {
    pub const fn code(&self) -> Option<&'static str> {
        match self {
            Self::Refused(reason) => Some(reason.code()),
            _ => None,
        }
    }
    pub const fn exit_code(&self) -> u8 {
        3
    }
}
impl fmt::Display for MoneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(reason) => write!(f, "{}: {}", reason.code(), reason.fix()),
            Self::Overflow => f.write_str("checked money arithmetic overflow"),
            Self::PrecisionLoss => f.write_str(
                "amount is not exact at the currency minor unit; supply a named rounding rule",
            ),
            Self::Invalid(field) => write!(f, "invalid money field: {field}"),
            Self::UnsupportedCurrency(code) => {
                write!(f, "currency has no supported FA unit mapping: {code}")
            }
            Self::UnmappedFaUnit(unit) => {
                write!(f, "FA unit {unit} is not a supported currency unit")
            }
            Self::WrongFaSnapshot => {
                f.write_str("FA amount mapping names a different unit-table snapshot")
            }
            Self::UnsupportedFaRounding => {
                f.write_str("rounding mode has no mapped FA rounding law")
            }
            Self::DuplicateRecipient => f.write_str("duplicate canonical allocation recipient"),
            Self::EmptyAllocation => f.write_str("an allocation needs at least one recipient"),
            Self::ZeroTotalWeight => f.write_str("allocation weights sum to zero"),
            Self::Codec(error) => fmt::Display::fmt(error, f),
            Self::Units(error) => fmt::Display::fmt(error, f),
        }
    }
}
impl std::error::Error for MoneyError {}
impl From<Refusal> for MoneyError {
    fn from(value: Refusal) -> Self {
        Self::Refused(value)
    }
}
impl From<fpline_formats::CodecError> for MoneyError {
    fn from(value: fpline_formats::CodecError) -> Self {
        Self::Codec(value)
    }
}
impl From<fpline_units::UnitError> for MoneyError {
    fn from(value: fpline_units::UnitError) -> Self {
        match value {
            fpline_units::UnitError::Overflow => Self::Overflow,
            fpline_units::UnitError::PrecisionLoss => Self::PrecisionLoss,
            other => Self::Units(other),
        }
    }
}
