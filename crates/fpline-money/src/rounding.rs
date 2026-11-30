use crate::{Ccy, Money, MoneyError, MoneyPrecision};
use fpline_units::{
    ClassifiedOutput, OutputClass, ProductRounding, Rational, RoundingMode, RoundingRule,
    round_decimal_product, round_integer_product,
};

/// FA comparison-snapshot IDs. HalfUp ties go toward +infinity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FaRoundingLaw {
    HalfUp = 1,
    HalfDown = 2,
    HalfEven = 3,
    HalfAwayFromZero = 4,
    HalfTowardZero = 5,
    Ceiling = 6,
    Floor = 7,
    TowardZero = 8,
    AwayFromZero = 9,
}
impl FaRoundingLaw {
    pub const fn id(self) -> u32 {
        self as u32
    }
    pub fn from_mode(mode: RoundingMode) -> Result<Self, MoneyError> {
        Ok(match mode {
            RoundingMode::HalfUp => Self::HalfUp,
            RoundingMode::HalfDown => Self::HalfDown,
            RoundingMode::HalfEven => Self::HalfEven,
            RoundingMode::HalfAwayFromZero => Self::HalfAwayFromZero,
            RoundingMode::HalfTowardZero => Self::HalfTowardZero,
            RoundingMode::Ceiling => Self::Ceiling,
            RoundingMode::Floor => Self::Floor,
            RoundingMode::TowardZero => Self::TowardZero,
            RoundingMode::AwayFromZero => Self::AwayFromZero,
            RoundingMode::Exact => return Err(MoneyError::UnsupportedFaRounding),
        })
    }
}
/// Exact expression in major currency units. Storing the original factors avoids
/// squeezing a perfectly valid wide intermediate into a bounded i128 Rational.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExactMajor {
    Decimal {
        mantissa: i128,
        scale: u8,
    },
    DecimalProduct {
        a: i128,
        a_scale: u8,
        b: i128,
        b_scale: u8,
    },
    Fx {
        source_minor: i128,
        rate: Rational,
    },
}
impl ClassifiedOutput for ExactMajor {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// One rounding operation. Limbs are little-endian base 2^64. The unsigned
/// remainder/denominator is the discarded truncation fraction in minor units;
/// negative records its sign. This is not the final rounding error.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoundingWitness {
    pub rule: RoundingRule,
    pub fa_law: FaRoundingLaw,
    pub target_scale: u8,
    pub rounded_minor: i128,
    pub remainder: [u64; 4],
    pub denominator: [u64; 4],
    pub negative: bool,
}
impl RoundingWitness {
    pub fn is_exact(&self) -> bool {
        self.remainder == [0; 4]
    }
}
impl ClassifiedOutput for RoundingWitness {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoundedMoney {
    pub amount: Money,
    pub exact_major: ExactMajor,
    pub rounding: RoundingWitness,
}
impl ClassifiedOutput for RoundedMoney {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

fn finish(
    ccy: Ccy,
    exact_major: ExactMajor,
    rounded: ProductRounding,
    rule: &RoundingRule,
) -> Result<RoundedMoney, MoneyError> {
    let fa_law = FaRoundingLaw::from_mode(rule.mode())?;
    Ok(RoundedMoney {
        amount: Money::new(ccy, rounded.value),
        exact_major,
        rounding: RoundingWitness {
            rule: rule.clone(),
            fa_law,
            target_scale: ccy.minor_scale(),
            rounded_minor: rounded.value,
            remainder: rounded.remainder,
            denominator: rounded.denominator,
            negative: rounded.negative,
        },
    })
}
pub(crate) fn settle_product(
    ccy: Ccy,
    a: i128,
    a_scale: u8,
    b: i128,
    b_scale: u8,
    rule: &RoundingRule,
) -> Result<RoundedMoney, MoneyError> {
    let rounded = round_decimal_product(a, a_scale, b, b_scale, ccy.minor_scale(), rule.mode())?;
    finish(
        ccy,
        ExactMajor::DecimalProduct {
            a,
            a_scale,
            b,
            b_scale,
        },
        rounded,
        rule,
    )
}
pub(crate) fn settle_fx(
    amount: Money,
    target: Ccy,
    rate: Rational,
    rule: &RoundingRule,
) -> Result<RoundedMoney, MoneyError> {
    // Both supported currency units have scale 2: minor * major/major -> minor.
    let rounded = round_integer_product(amount.minor(), rate, 0, rule.mode())?;
    finish(
        target,
        ExactMajor::Fx {
            source_minor: amount.minor(),
            rate,
        },
        rounded,
        rule,
    )
}
/// Explicit decimal-to-money conversion; retains source precision and the exact
/// pre-rounding value. There is no implicit float conversion.
pub fn round_decimal(
    ccy: Ccy,
    mantissa: i128,
    scale: u8,
    rule: &RoundingRule,
) -> Result<RoundedMoney, MoneyError> {
    let rounded = round_decimal_product(mantissa, scale, 1, 0, ccy.minor_scale(), rule.mode())?;
    let mut result = finish(ccy, ExactMajor::Decimal { mantissa, scale }, rounded, rule)?;
    result.amount = Money::with_precision(
        ccy,
        result.amount.minor(),
        MoneyPrecision {
            scale: ccy.minor_scale(),
            source_scale: scale,
            reporting_scale: ccy.minor_scale(),
        },
    )?;
    Ok(result)
}
