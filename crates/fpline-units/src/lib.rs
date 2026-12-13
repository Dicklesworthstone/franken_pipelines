//! Typed quantities with checked bases and exact source-bearing conversions.
//! Registry loading, tariff qualification, full Claim admission and calendar
//! resolution are separate owners. This crate never supplies an implicit HV,
//! EOS, atmosphere, currency, tariff base or daily profile.
#![forbid(unsafe_code)]

pub mod constants;
mod conversion;
mod error;
mod kind;
mod physical;
mod quantity;
pub mod rational;
mod registry;
mod source;

pub use conversion::*;
pub use error::{Refusal, UnitError};
pub use fpline_core::{
    BasisId, CalendarId, ClaimId, ClassifiedOutput, ClauseId, Digest, DomainId, MeterId,
    OutputClass, RuleId, TariffId, WorldId, ids::RuntimeId,
};
pub use fpline_core::hash::hash;
// The shared movement contract follows the existing neutral core boundary.
pub use fpline_core::rate_basis;
// Neutral canonical codecs shared through the permitted quantity boundary.
pub use fpline_formats as formats;
pub use kind::*;
pub use physical::*;
pub use quantity::{DailyQty, EngineCrossing, ExactQty, KindAndBasis, Qty, Repr};
pub use rational::{
    ProductRounding, Rational, RoundedInteger, RoundingMode, round_decimal_product,
    round_integer_product,
};
pub use registry::{BasisDefinition, BasisRow, Registry, Unit};
pub use source::{RoundingRule, Source};

pub type StdGasVolume = Qty<GasVolume>;
pub type Energy = Qty<EnergyKind>;
pub type LiqVolume = Qty<LiquidVolume>;
pub type Mass = ExactQty<MassKind>;
pub type Density = ExactQty<DensityKind>;
pub type Fraction = ExactQty<FractionKind>;
pub type FractionDelta = ExactQty<FractionDeltaKind>;
