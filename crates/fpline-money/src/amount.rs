use crate::{MoneyError, Refusal};
use fpline_formats::qty::{self, QtyParts};
use fpline_units::{ClassifiedOutput, OutputClass};
use std::{
    fmt,
    hash::{Hash, Hasher},
    marker::PhantomData,
    ops::{Add, Sub},
    str::FromStr,
};

/// Supported currencies come from the tariff/contract, never from geography.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Ccy {
    Usd,
    Cad,
}
impl Ccy {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::Cad => "CAD",
        }
    }
    pub const fn minor_scale(self) -> u8 {
        2
    }
}
impl fmt::Display for Ccy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}
impl FromStr for Ccy {
    type Err = MoneyError;
    fn from_str(code: &str) -> Result<Self, Self::Err> {
        match code {
            "USD" => Ok(Self::Usd),
            "CAD" => Ok(Self::Cad),
            _ => Err(MoneyError::UnsupportedCurrency(code.to_owned())),
        }
    }
}
/// Encoding precision is retained independently of the amount in minor units.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct MoneyPrecision {
    pub scale: u8,
    pub source_scale: u8,
    pub reporting_scale: u8,
}
impl MoneyPrecision {
    pub const MINOR: Self = Self {
        scale: 2,
        source_scale: 2,
        reporting_scale: 2,
    };
    pub fn validate(self) -> Result<(), MoneyError> {
        if [self.scale, self.source_scale, self.reporting_scale]
            .into_iter()
            .any(|s| s > qty::MAX_SCALE)
        {
            return Err(MoneyError::Invalid("money precision"));
        }
        Ok(())
    }
}
/// Exact boundary amount; never an authoritative balance.
///
/// The private wire mantissa retains source encodings such as 1.500 at scale 3.
/// The minor amount is always cents. Constructors verify exact agreement.
/// Equality and hashing use currency and minor units. Compare `to_parts` or
/// `encode` output when source precision is part of the comparison.
#[derive(Clone, Copy, Debug)]
pub struct Money {
    ccy: Ccy,
    minor: i128,
    wire_mantissa: i128,
    precision: MoneyPrecision,
}
impl Money {
    pub const fn new(ccy: Ccy, minor: i128) -> Self {
        Self {
            ccy,
            minor,
            wire_mantissa: minor,
            precision: MoneyPrecision::MINOR,
        }
    }
    pub fn with_precision(
        ccy: Ccy,
        minor: i128,
        precision: MoneyPrecision,
    ) -> Result<Self, MoneyError> {
        precision.validate()?;
        let wire_mantissa = rescale_exact(minor, ccy.minor_scale(), precision.scale)?;
        Ok(Self {
            ccy,
            minor,
            wire_mantissa,
            precision,
        })
    }
    pub const fn ccy(self) -> Ccy {
        self.ccy
    }
    pub const fn minor(self) -> i128 {
        self.minor
    }
    pub const fn precision(self) -> MoneyPrecision {
        self.precision
    }
    pub const fn source_scale(self) -> u8 {
        self.precision.source_scale
    }
    pub const fn reporting_scale(self) -> u8 {
        self.precision.reporting_scale
    }
    pub const fn wire_scale(self) -> u8 {
        self.precision.scale
    }

    pub fn from_parts(parts: QtyParts) -> Result<Self, MoneyError> {
        parts.validate()?;
        if parts.kind != "money" {
            return Err(MoneyError::Invalid("money kind"));
        }
        let ccy: Ccy = parts
            .currency
            .as_deref()
            .ok_or(MoneyError::Invalid("missing currency"))?
            .parse()?;
        if parts.basis != ccy.code() {
            return Err(MoneyError::Invalid("money currency basis"));
        }
        let minor = rescale_exact(parts.mantissa, parts.scale, ccy.minor_scale())?;
        Ok(Self {
            ccy,
            minor,
            wire_mantissa: parts.mantissa,
            precision: MoneyPrecision {
                scale: parts.scale,
                source_scale: parts.source_scale,
                reporting_scale: parts.reporting_scale,
            },
        })
    }
    pub fn to_parts(self) -> QtyParts {
        QtyParts {
            mantissa: self.wire_mantissa,
            scale: self.precision.scale,
            kind: "money".into(),
            basis: self.ccy.code().into(),
            source_scale: self.precision.source_scale,
            reporting_scale: self.precision.reporting_scale,
            currency: Some(self.ccy.code().into()),
        }
    }
    pub fn encode(self) -> Result<Vec<u8>, MoneyError> {
        Ok(qty::encode(&self.to_parts())?)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, MoneyError> {
        Self::from_parts(qty::decode(bytes)?)
    }

    /// Exact arithmetic creates a computed amount at minor-unit precision.
    /// The original operand records and their filed precision remain unchanged.
    pub fn checked_add(self, other: Self) -> Result<Self, MoneyError> {
        if self.ccy != other.ccy {
            return Err(Refusal::CurrencyMismatch.into());
        }
        let minor = self
            .minor
            .checked_add(other.minor)
            .ok_or(MoneyError::Overflow)?;
        Ok(Self::new(self.ccy, minor))
    }
    pub fn checked_sub(self, other: Self) -> Result<Self, MoneyError> {
        if self.ccy != other.ccy {
            return Err(Refusal::CurrencyMismatch.into());
        }
        let minor = self
            .minor
            .checked_sub(other.minor)
            .ok_or(MoneyError::Overflow)?;
        Ok(Self::new(self.ccy, minor))
    }
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        let minor = self.minor.checked_neg().ok_or(MoneyError::Overflow)?;
        Self::with_precision(self.ccy, minor, self.precision)
    }
    pub fn same_amount(self, other: Self) -> bool {
        self.ccy == other.ccy && self.minor == other.minor
    }
}
impl PartialEq for Money {
    fn eq(&self, other: &Self) -> bool {
        self.same_amount(*other)
    }
}
impl Eq for Money {}
impl Hash for Money {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.ccy, self.minor).hash(state);
    }
}
impl ClassifiedOutput for Money {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
impl ClassifiedOutput for Ccy {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
impl Add for Money {
    type Output = Result<Self, MoneyError>;
    fn add(self, rhs: Self) -> Self::Output {
        self.checked_add(rhs)
    }
}
impl Sub for Money {
    type Output = Result<Self, MoneyError>;
    fn sub(self, rhs: Self) -> Self::Output {
        self.checked_sub(rhs)
    }
}
impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let magnitude = self.minor.unsigned_abs();
        write!(
            f,
            "{} {}{}.{:02}",
            self.ccy,
            if self.minor < 0 { "-" } else { "" },
            magnitude / 100,
            magnitude % 100
        )
    }
}
fn rescale_exact(value: i128, from: u8, to: u8) -> Result<i128, MoneyError> {
    if from > qty::MAX_SCALE || to > qty::MAX_SCALE {
        return Err(MoneyError::Invalid("money scale"));
    }
    if from == to {
        return Ok(value);
    }
    let factor = 10_i128
        .checked_pow(u32::from(from.abs_diff(to)))
        .ok_or(MoneyError::Overflow)?;
    if to > from {
        value.checked_mul(factor).ok_or(MoneyError::Overflow)
    } else {
        if value % factor != 0 {
            return Err(MoneyError::PrecisionLoss);
        }
        Ok(value / factor)
    }
}

mod sealed {
    pub trait Sealed {}
}
pub trait Currency: sealed::Sealed {
    const CCY: Ccy;
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Usd;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Cad;
impl sealed::Sealed for Usd {}
impl sealed::Sealed for Cad {}
impl Currency for Usd {
    const CCY: Ccy = Ccy::Usd;
}
impl Currency for Cad {
    const CCY: Ccy = Ccy::Cad;
}

/// A static currency boundary. Addition is checked and cannot mix currencies.
///
/// `usd_plus_cad`: the USD addition operator requires a USD right-hand operand.
///
/// ```compile_fail,E0308
/// use fpline_money::{CadMoney, UsdMoney};
/// let _ = UsdMoney::new(100) + CadMoney::new(100);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct TypedMoney<C: Currency> {
    amount: Money,
    marker: PhantomData<C>,
}
pub type UsdMoney = TypedMoney<Usd>;
pub type CadMoney = TypedMoney<Cad>;
impl<C: Currency> TypedMoney<C> {
    pub const fn new(minor: i128) -> Self {
        Self {
            amount: Money::new(C::CCY, minor),
            marker: PhantomData,
        }
    }
    pub fn from_money(amount: Money) -> Result<Self, MoneyError> {
        if amount.ccy() != C::CCY {
            return Err(Refusal::CurrencyMismatch.into());
        }
        Ok(Self {
            amount,
            marker: PhantomData,
        })
    }
    pub const fn as_money(&self) -> Money {
        self.amount
    }
    pub const fn minor(&self) -> i128 {
        self.amount.minor()
    }
    pub fn checked_add(self, other: Self) -> Result<Self, MoneyError> {
        Self::from_money(self.amount.checked_add(other.amount)?)
    }
    pub fn checked_sub(self, other: Self) -> Result<Self, MoneyError> {
        Self::from_money(self.amount.checked_sub(other.amount)?)
    }
}
impl<C: Currency> Add for TypedMoney<C> {
    type Output = Result<Self, MoneyError>;
    fn add(self, rhs: Self) -> Self::Output {
        self.checked_add(rhs)
    }
}
impl<C: Currency> Sub for TypedMoney<C> {
    type Output = Result<Self, MoneyError>;
    fn sub(self, rhs: Self) -> Self::Output {
        self.checked_sub(rhs)
    }
}
impl<C: Currency> ClassifiedOutput for TypedMoney<C> {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
