use crate::{Ccy, Money, MoneyError, Refusal, RoundingWitness, rounding};
use fpline_formats::qty::{MAX_SCALE, QtyParts};
use fpline_units::{ClassifiedOutput, ExactQty, Kind, KindAndBasis, OutputClass, RoundingRule};

/// A filed rate, preserved at the exact scale printed on its tariff sheet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Price {
    ccy: Ccy,
    mantissa: i128,
    scale: u8,
    per: KindAndBasis,
}
impl Price {
    pub fn new(ccy: Ccy, mantissa: i128, scale: u8, per: KindAndBasis) -> Result<Self, MoneyError> {
        if scale > MAX_SCALE {
            return Err(MoneyError::Invalid("price scale"));
        }
        if per.kind.is_empty() {
            return Err(MoneyError::Invalid("price denominator"));
        }
        Ok(Self {
            ccy,
            mantissa,
            scale,
            per,
        })
    }
    pub const fn ccy(&self) -> Ccy {
        self.ccy
    }
    pub const fn mantissa(&self) -> i128 {
        self.mantissa
    }
    pub const fn scale(&self) -> u8 {
        self.scale
    }
    pub fn per(&self) -> &KindAndBasis {
        &self.per
    }

    /// Compute the exact product, then apply exactly one named rounding law.
    /// No rounding or float conversion occurs in either operand.
    pub fn quote<K: Kind>(
        &self,
        quantity: &ExactQty<K>,
        rule: &RoundingRule,
    ) -> Result<InvoiceLine, MoneyError> {
        if self.per != quantity.kind_and_basis() {
            return Err(Refusal::PriceDenominatorMismatch.into());
        }
        let settled = rounding::settle_product(
            self.ccy,
            self.mantissa,
            self.scale,
            quantity.mantissa(),
            quantity.scale(),
            rule,
        )?;
        Ok(InvoiceLine {
            amount: settled.amount,
            exact_major: settled.exact_major,
            rounding: settled.rounding,
            price: self.clone(),
            quantity: quantity.to_parts(),
        })
    }
}
impl ClassifiedOutput for Price {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Retains the operands and exact product with the single rounding witness.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvoiceLine {
    pub amount: Money,
    pub exact_major: crate::rounding::ExactMajor,
    pub rounding: RoundingWitness,
    pub price: Price,
    pub quantity: QtyParts,
}
impl ClassifiedOutput for InvoiceLine {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
