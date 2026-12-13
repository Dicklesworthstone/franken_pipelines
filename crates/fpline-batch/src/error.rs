//! Typed refusal and arithmetic helpers for `fpline-batch` (`BD-161`).
//!
//! Every refusal maps strictly to a registered §7.6 `FPLINE-REF-nnn` code.
//! Zero bare floating-point types or casts exist anywhere in this crate (`INV-CORE-13`).

use std::cmp::Ordering;
use std::fmt;

use fpline_core::hash::Hasher;
use fpline_money::{MoneyError, Refusal as MoneyRefusal};
use fpline_units::{Rational, RoundingMode, UnitError};

/// Typed error and registered §7.6 refusal surface for `fpline-batch`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BatchError {
    /// `FPLINE-REF-102 TitleUnbalanced` (exit 3): linefill title lots do not sum to physical
    /// segment volume on the same declared basis (`INV-LIQ-05`, R5-ext1 C-08).
    TitleUnbalanced {
        segment_id: String,
        expected_bbl_num: i128,
        expected_bbl_den: u128,
        lots_sum_num: i128,
        lots_sum_den: u128,
        detail: String,
    },
    /// `FPLINE-REF-103 SupportMismatch` (exit 3): a gas `Cycle` coordinate was supplied on a
    /// liquids nomination (`NominationMonth` required, `BD-016`).
    SupportMismatch { detail: String },
    /// `FPLINE-REF-154 SegmentMonthUnbalanced` (exit 3): segment-month conservation residual
    /// `|Σ tendered - Σ delivered - ΔLinefill - ΔTank|` lies outside its registered
    /// meter-uncertainty band (`INV-LIQ-01`).
    SegmentMonthUnbalanced {
        segment_id: String,
        month: String,
        detail: String,
    },
    /// `FPLINE-REF-155 QualityBankNotNetting` (exit 3): quality bank net adjustment exceeds
    /// the rounding tolerance (`±$0.01`) with no cited residual key or named bearer (`INV-LIQ-03`).
    QualityBankNotNetting {
        net_minor: i128,
        currency: String,
        detail: String,
    },
    /// `FPLINE-REF-158 ApportionedAboveCapacity` (exit 3): apportioned awards exceed binding
    /// segment or terminal capacity `C_m` (`INV-LIQ-02`).
    ApportionedAboveCapacity {
        resource_id: String,
        detail: String,
    },
    /// `FPLINE-REF-182 CurrencyMismatch` (exit 3): §38.2 Prices law mismatch — incompatible
    /// currency or price denominator (e.g., `kg × USD/bbl`, C-07).
    CurrencyMismatch {
        expected_kind: String,
        expected_basis: String,
        observed_kind: String,
        observed_basis: String,
        detail: String,
    },
    /// `FPLINE-REF-760 ProrationNotFiled` (exit 3): an allocation was not produced by the filed
    /// prorationing rule or lacks a tariff clause citation (`INV-LIQ-02`).
    ProrationNotFiled {
        segment_id: String,
        detail: String,
    },
    /// `FPLINE-REF-761 TenderRefused` (exit 3): refusing a feasible, creditworthy, in-spec
    /// shipper tender when capacity is available (`ICA §1(4)`).
    TenderRefused {
        shipper_id: String,
        detail: String,
    },
    /// `FPLINE-REF-763 BatchBelowMinimum` (exit 3): a batch falls below the cycle minimum batch
    /// size or carries a grade outside the cycle's grade sequence.
    BatchBelowMinimum {
        batch_id: String,
        detail: String,
    },
    /// `FPLINE-REF-764 LinefillBeyondTariff` (exit 3): a linefill demand exceeds the tariff
    /// entitlement or asserts unpermitted rate-base treatment (`OPEN-LIQ-4`).
    LinefillBeyondTariff {
        segment_id: String,
        detail: String,
    },
    /// `FPLINE-REF-765 QualityBankMethodUnfiled` (exit 3): quality-bank adjustment uses a method
    /// not on file in the governing tariff.
    QualityBankMethodUnfiled { detail: String },
    /// `FPLINE-REF-767 MovementNotOnFile` (exit 3): movement, route, or rate is not on file
    /// (`ICA §6`) or violates `JurisdictionalBasis` (`INV-LIQ-06`).
    MovementNotOnFile { detail: String },
    /// `FPLINE-REF-201 InvalidInput` (exit 2): malformed identifiers, non-positive denominators,
    /// or checked-arithmetic overflow.
    InvalidInput {
        field: &'static str,
        detail: String,
    },
}

impl BatchError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::TitleUnbalanced { .. } => 102,
            Self::SupportMismatch { .. } => 103,
            Self::SegmentMonthUnbalanced { .. } => 154,
            Self::QualityBankNotNetting { .. } => 155,
            Self::ApportionedAboveCapacity { .. } => 158,
            Self::CurrencyMismatch { .. } => 182,
            Self::ProrationNotFiled { .. } => 760,
            Self::TenderRefused { .. } => 761,
            Self::BatchBelowMinimum { .. } => 763,
            Self::LinefillBeyondTariff { .. } => 764,
            Self::QualityBankMethodUnfiled { .. } => 765,
            Self::MovementNotOnFile { .. } => 767,
            Self::InvalidInput { .. } => 201,
        }
    }

    #[must_use]
    pub const fn refusal_title(&self) -> &'static str {
        match self {
            Self::TitleUnbalanced { .. } => "TitleUnbalanced",
            Self::SupportMismatch { .. } => "SupportMismatch",
            Self::SegmentMonthUnbalanced { .. } => "SegmentMonthUnbalanced",
            Self::QualityBankNotNetting { .. } => "QualityBankNotNetting",
            Self::ApportionedAboveCapacity { .. } => "ApportionedAboveCapacity",
            Self::CurrencyMismatch { .. } => "CurrencyMismatch",
            Self::ProrationNotFiled { .. } => "ProrationNotFiled",
            Self::TenderRefused { .. } => "TenderRefused",
            Self::BatchBelowMinimum { .. } => "BatchBelowMinimum",
            Self::LinefillBeyondTariff { .. } => "LinefillBeyondTariff",
            Self::QualityBankMethodUnfiled { .. } => "QualityBankMethodUnfiled",
            Self::MovementNotOnFile { .. } => "MovementNotOnFile",
            Self::InvalidInput { .. } => "InvalidInput",
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::InvalidInput { .. } => 2,
            _ => 3,
        }
    }
}

impl fmt::Display for BatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FPLINE-REF-{} {}: ",
            self.refusal_code(),
            self.refusal_title()
        )?;
        match self {
            Self::TitleUnbalanced {
                segment_id, detail, ..
            } => write!(f, "segment `{segment_id}`: {detail}"),
            Self::SupportMismatch { detail }
            | Self::QualityBankMethodUnfiled { detail }
            | Self::MovementNotOnFile { detail } => f.write_str(detail),
            Self::SegmentMonthUnbalanced {
                segment_id,
                month,
                detail,
            } => write!(f, "segment `{segment_id}` month `{month}`: {detail}"),
            Self::QualityBankNotNetting {
                net_minor,
                currency,
                detail,
            } => write!(f, "net={net_minor} minor {currency}: {detail}"),
            Self::ApportionedAboveCapacity {
                resource_id,
                detail,
            } => write!(f, "resource `{resource_id}`: {detail}"),
            Self::CurrencyMismatch {
                expected_kind,
                expected_basis,
                observed_kind,
                observed_basis,
                detail,
            } => write!(
                f,
                "expected ({expected_kind}, {expected_basis}), observed ({observed_kind}, {observed_basis}): {detail}"
            ),
            Self::ProrationNotFiled { segment_id, detail }
            | Self::LinefillBeyondTariff { segment_id, detail } => {
                write!(f, "segment `{segment_id}`: {detail}")
            }
            Self::TenderRefused { shipper_id, detail } => {
                write!(f, "shipper `{shipper_id}`: {detail}")
            }
            Self::BatchBelowMinimum { batch_id, detail } => {
                write!(f, "batch `{batch_id}`: {detail}")
            }
            Self::InvalidInput { field, detail } => write!(f, "field `{field}`: {detail}"),
        }
    }
}

impl std::error::Error for BatchError {}

impl From<UnitError> for BatchError {
    fn from(err: UnitError) -> Self {
        Self::InvalidInput {
            field: "units",
            detail: err.to_string(),
        }
    }
}

impl From<MoneyError> for BatchError {
    fn from(err: MoneyError) -> Self {
        match err {
            MoneyError::Refused(MoneyRefusal::PriceDenominatorMismatch)
            | MoneyError::Refused(MoneyRefusal::CurrencyMismatch) => Self::CurrencyMismatch {
                expected_kind: "filed_billing_kind".into(),
                expected_basis: "filed_billing_basis".into(),
                observed_kind: "mismatched".into(),
                observed_basis: "mismatched".into(),
                detail: err.to_string(),
            },
            other => Self::InvalidInput {
                field: "money",
                detail: other.to_string(),
            },
        }
    }
}

/// Exact comparison of two `Rational` values using 256-bit safe subtraction.
pub fn cmp_rat(a: Rational, b: Rational) -> Result<Ordering, BatchError> {
    let diff = a.checked_sub(b)?;
    Ok(diff.numerator().cmp(&0))
}

/// Exact minimum of two `Rational` values.
pub fn min_rat(a: Rational, b: Rational) -> Result<Rational, BatchError> {
    Ok(if cmp_rat(a, b)? == Ordering::Greater { b } else { a })
}

/// Exact maximum of two `Rational` values.
pub fn max_rat(a: Rational, b: Rational) -> Result<Rational, BatchError> {
    Ok(if cmp_rat(a, b)? == Ordering::Less { b } else { a })
}

/// Exact absolute value of a `Rational`.
pub fn abs_rat(a: Rational) -> Result<Rational, BatchError> {
    if a.numerator() < 0 {
        Ok(a.checked_neg()?)
    } else {
        Ok(a)
    }
}

/// Format an exact `Rational` rounded half-up to `scale` decimal places (zero floats).
pub fn format_rat_scaled(r: Rational, scale: u8) -> Result<String, BatchError> {
    let rounded = r.round_scaled(scale, RoundingMode::HalfUp)?;
    let v = rounded.value;
    if scale == 0 {
        return Ok(v.to_string());
    }
    let neg = v < 0;
    let mag = v.unsigned_abs();
    let div = 10_u128.pow(u32::from(scale));
    let whole = mag / div;
    let frac = mag % div;
    let width = usize::from(scale);
    if neg {
        Ok(format!("-{whole}.{frac:0width$}"))
    } else {
        Ok(format!("{whole}.{frac:0width$}"))
    }
}

pub(crate) fn hash_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

pub(crate) fn hash_rat(h: &mut Hasher, r: Rational) {
    h.update(&r.numerator().to_le_bytes());
    h.update(&r.denominator().to_le_bytes());
}
