//! Exact monetary admission and extraction on the existing guarded numeric path.
use super::{NumericClaim, NumericProposition, NumericTotal, ScalarSemantics, bounded};
use crate::{
    ClaimError, ClaimInput, Meaning, PropositionBasis, RefusalCode, RenderMetadata,
    SupportCell, error::refuse,
};
use fpline_money::Money;
use fpline_units::{ClaimId, Rational, RoundingMode, UnitError};

impl NumericClaim {
    /// Admit exact interval amounts supplied by the source owner. Scalars are
    /// major currency units, independent of the source's wire/reporting scale.
    /// The original source retains its filed precision and authority.
    pub fn from_admitted_money(
        input: ClaimInput, values: Vec<(SupportCell, Money)>, source: ClaimId,
        metadata: RenderMetadata,
    ) -> Result<Self, ClaimError> {
        Self::from_admitted_money_proposition(input, values, source, metadata,
            NumericProposition::new(Meaning::Other, PropositionBasis::NotApplicable))
    }

    /// The explicit proposition variant of monetary source admission. This
    /// validates actual amounts against the input's declared currency, then
    /// uses the same evidence, support and proposition checks as other sources.
    /// It does not infer an exchange rate or create an authoritative balance.
    pub fn from_admitted_money_proposition(
        input: ClaimInput, values: Vec<(SupportCell, Money)>, source: ClaimId,
        metadata: RenderMetadata, proposition: NumericProposition,
    ) -> Result<Self, ClaimError> {
        bounded(values.len())?;
        let currency = input.parts().dimension.money_currency().ok_or_else(||
            refuse(RefusalCode::BasisMismatch, "NL-2/38.6", "monetary amounts require a money dimension"))?;
        if values.iter().any(|(_, amount)| amount.ccy() != currency) {
            return Err(refuse(RefusalCode::CurrencyMismatch, "NL-2/38.6", "an amount differs from the admitted currency; an explicit FX Claim is required"));
        }
        let values = values.into_iter().map(|(cell, amount)| {
            Rational::from_decimal(amount.minor(), currency.minor_scale())
                .map(|value| (cell, value)).map_err(ClaimError::from)
        }).collect::<Result<Vec<_>, _>>()?;
        Self::from_admitted_proposition(input, ScalarSemantics::IntervalTotal,
            values, source, metadata, proposition)
    }
}

impl NumericTotal {
    /// Extract a boundary Money from this already guarded total. A fractional
    /// minor unit is refused: rounding needs a separately named rounding law,
    /// and currency conversion needs its own FX Claim. The total's metadata
    /// retains its coverage, source vintages and qualification restrictions.
    pub fn exact_money(&self) -> Result<Money, ClaimError> {
        let currency = self.metadata().dimension().money_currency().ok_or_else(||
            refuse(RefusalCode::BasisMismatch, "NL-2/38.6", "a physical numeric total is not money"))?;
        let minor = self.value().round_scaled(currency.minor_scale(), RoundingMode::Exact)
            .map_err(|error| match error {
                UnitError::PrecisionLoss => ClaimError::invalid("money_precision", "a fractional minor unit requires an explicit rounding law"),
                _ => ClaimError::Arithmetic,
            })?.value;
        Ok(Money::new(currency, minor))
    }
}
