//! Checked FA boundary mapping without a production FA dependency.
//!
//! The requested b91345bc5 revision could not be retrieved. This module names
//! the separately captured e60659... snapshot explicitly. It does not claim
//! KA-SUB-08 qualification against the unavailable historical snapshot.
use crate::{Ccy, Money, MoneyError, MoneyPrecision};
use fpline_units::{ClassifiedOutput, OutputClass};

pub const FA_COMPARISON_REVISION: &str = "e60659d632b92307f7bec163d1999747f9ada9c2";
pub const FA_UNIT_VERSION: u32 = 0;
pub const FA_USD_UNIT: u32 = 0;
pub const FA_CAD_UNIT: u32 = 5;
pub const FA_AMOUNT_BYTES: usize = 20;

/// FA's actual amount wire fields: u32 unit ID and signed i128 mantissa.
/// A bare FA amount cannot store source/reporting precision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FaAmount {
    pub unit: u32,
    pub mantissa: i128,
}
impl FaAmount {
    pub fn for_currency_code(code: &str, minor: i128) -> Result<Self, MoneyError> {
        Ok(Money::new(code.parse()?, minor).to_fa_amount())
    }
    pub fn encode(self) -> [u8; FA_AMOUNT_BYTES] {
        let mut out = [0; FA_AMOUNT_BYTES];
        out[..4].copy_from_slice(&self.unit.to_le_bytes());
        out[4..].copy_from_slice(&self.mantissa.to_le_bytes());
        out
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, MoneyError> {
        if bytes.len() != FA_AMOUNT_BYTES {
            return Err(MoneyError::Invalid("FA amount wire length"));
        }
        let mut unit = [0; 4];
        let mut mantissa = [0; 16];
        unit.copy_from_slice(&bytes[..4]);
        mantissa.copy_from_slice(&bytes[4..]);
        Ok(Self {
            unit: u32::from_le_bytes(unit),
            mantissa: i128::from_le_bytes(mantissa),
        })
    }
}
impl ClassifiedOutput for FaAmount {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Precision belongs to the adapter's lineage envelope, not to invented FA
/// fields. Removing this envelope intentionally removes that source metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FaMappedAmount {
    pub amount: FaAmount,
    pub precision: MoneyPrecision,
    pub table_revision: String,
    pub unit_version: u32,
}
impl ClassifiedOutput for FaMappedAmount {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl Money {
    pub fn to_fa_amount(self) -> FaAmount {
        let unit = match self.ccy() {
            Ccy::Usd => FA_USD_UNIT,
            Ccy::Cad => FA_CAD_UNIT,
        };
        FaAmount {
            unit,
            mantissa: self.minor(),
        }
    }
    /// A bare imported FA amount starts at its unit's minor precision. Use the
    /// mapping envelope when the original filed precision must be preserved.
    pub fn from_fa_amount(value: FaAmount) -> Result<Self, MoneyError> {
        let ccy = match value.unit {
            FA_USD_UNIT => Ccy::Usd,
            FA_CAD_UNIT => Ccy::Cad,
            other => return Err(MoneyError::UnmappedFaUnit(other)),
        };
        Ok(Self::new(ccy, value.mantissa))
    }
    pub fn to_fa_mapping(self) -> FaMappedAmount {
        FaMappedAmount {
            amount: self.to_fa_amount(),
            precision: self.precision(),
            table_revision: FA_COMPARISON_REVISION.into(),
            unit_version: FA_UNIT_VERSION,
        }
    }
    pub fn from_fa_mapping(value: FaMappedAmount) -> Result<Self, MoneyError> {
        if value.table_revision != FA_COMPARISON_REVISION || value.unit_version != FA_UNIT_VERSION {
            return Err(MoneyError::WrongFaSnapshot);
        }
        let amount = Self::from_fa_amount(value.amount)?;
        Self::with_precision(amount.ccy(), amount.minor(), value.precision)
    }
}
