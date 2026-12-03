use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    SupportMismatch,
    BasisMismatch,
    HeatingValueOrEosMismatch,
    GaugeAbsoluteAmbiguity,
    UndeclaredUnit,
    GasDayBoundaryMismatch,
    ToleranceUnregistered,
}
impl Refusal {
    pub const fn code(self) -> &'static str {
        match self {
            Self::SupportMismatch => "FPLINE-REF-103",
            Self::BasisMismatch => "FPLINE-REF-180",
            Self::HeatingValueOrEosMismatch => "FPLINE-REF-181",
            Self::GaugeAbsoluteAmbiguity => "FPLINE-REF-183",
            Self::UndeclaredUnit => "FPLINE-REF-184",
            Self::GasDayBoundaryMismatch => "FPLINE-REF-186",
            Self::ToleranceUnregistered => "FPLINE-REF-187",
        }
    }
    pub const fn fix(self) -> &'static str {
        match self {
            Self::SupportMismatch => "Use quantities on the same temporal support or supply a supported conversion.",
            Self::BasisMismatch => {
                "Use the same registered basis or perform an explicit cited conversion."
            }
            Self::HeatingValueOrEosMismatch => {
                "Supply a matching heating-value or qualified EOS Claim for the meter, period and bases."
            }
            Self::GaugeAbsoluteAmbiguity => {
                "Supply a matching atmospheric-pressure Claim before using gauge pressure as absolute."
            }
            Self::UndeclaredUnit => {
                "Resolve the unit, basis and rule from cited registry rows before combining the value."
            }
            Self::GasDayBoundaryMismatch => "Use the governing calendar's declared daily support.",
            Self::ToleranceUnregistered => {
                "Resolve the named tolerance from its registry before comparing."
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UnitError {
    Refused(Refusal),
    Overflow,
    PrecisionLoss,
    LossyReportingScale,
    Invalid(&'static str),
    Codec(fpline_formats::CodecError),
}
impl UnitError {
    pub const fn code(&self) -> Option<&'static str> {
        match self {
            Self::Refused(reason) => Some(reason.code()),
            _ => None,
        }
    }
    pub const fn exit_code(&self) -> u8 {
        3
    }
    pub const fn fix(&self) -> &'static str {
        match self {
            Self::Refused(reason) => reason.fix(),
            Self::Overflow => "Use a representable amount or a checked coarser declared scale.",
            Self::PrecisionLoss => {
                "Supply a registered rounding rule for the declared target scale."
            }
            Self::LossyReportingScale => "Increase the target scale to preserve the declared source precision.",
            Self::Invalid(_) => "Correct the invalid quantity or cited registry record.",
            Self::Codec(_) => "Provide a canonical FMT-QTY-1 record.",
        }
    }
}
impl fmt::Display for UnitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(reason) => write!(f, "{}: {}", reason.code(), reason.fix()),
            Self::Overflow => f.write_str("exact quantity arithmetic overflow"),
            Self::PrecisionLoss => f.write_str("exact conversion requires rounding"),
            Self::LossyReportingScale => f.write_str("lossy_reporting_scale: conversion cannot round-trip within one source quantum"),
            Self::Invalid(field) => write!(f, "invalid units field: {field}"),
            Self::Codec(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for UnitError {}
impl From<fpline_formats::CodecError> for UnitError {
    fn from(value: fpline_formats::CodecError) -> Self {
        Self::Codec(value)
    }
}
impl From<Refusal> for UnitError {
    fn from(value: Refusal) -> Self {
        Self::Refused(value)
    }
}
