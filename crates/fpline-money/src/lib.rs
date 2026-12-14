//! Checked exact monetary boundary values (BD-015).
//!
//! Currency follows the cited tariff. No amount is an authoritative balance;
//! accounting authority remains in FA. Prices retain filed precision,
//! invoice/FX conversion rounds once under a named law, and allocation conserves
//! signed totals. FA registry pins are explicit and selected by the caller.
#![forbid(unsafe_code)]

mod amount;
mod error;
pub mod fa;
pub mod fx;
pub mod pct;
pub mod price;
pub mod rounding;
pub mod split;

pub use amount::{Cad, CadMoney, Ccy, Currency, Money, MoneyPrecision, TypedMoney, Usd, UsdMoney};
pub use error::{MoneyError, Refusal};
pub use fx::{
    FxClaim, FxClaimSpec, FxConversion, FxDate, FxPair, FxRateType, FxSource, convert_fx,
};
pub use price::{InvoiceLine, Price};
// Price consumers retain the actual denominator basis and use the existing
// exact wide product rather than copying decimal arithmetic into each domain.
pub use fpline_units::{
    BasisDefinition, BasisRow, LiqBasis, ProductRounding, Rational, RoundedInteger,
    RoundingMode, Unit,
    UnitError, round_decimal_product,
};
pub use rounding::{ExactMajor, FaRoundingLaw, RoundedMoney, RoundingWitness, round_decimal};
pub use split::{Allocation, AllocationReceipt, LargestRemainderRule, Share, split};
