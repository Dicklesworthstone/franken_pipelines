//! Typed, deterministic proper-scoring calculations (BD-039).
//!
//! These are calculation inputs and intermediates, not authenticated forecast
//! registrations or Claims. BD-038 must bind them to registered laws, admitted
//! observations, the common eligible schedule and receipt evidence before any
//! calibration or prospective-skill projection.
//!
//! Constructors bind every real-valued report to an explicit quantity and unit.
//! Scores retain their representation, elicited object and comparison contract;
//! finite quantiles and interval endpoints cannot be relabelled as full-law CRPS.
//! Zero mass has a typed infinite log loss, without a probability floor.
#![forbid(unsafe_code)]

pub mod cdf;
mod discrete;
mod error;
mod gaussian;
pub mod ledger;
mod mixture;
mod numeric;
mod point;
mod quantiles;
pub mod resolved_score;
mod score;
pub mod skill;
pub mod transparency;
mod values;

pub use discrete::DiscreteDistribution;
pub use error::ScoreError;
pub use gaussian::Gaussian;
pub use ledger::{
    BlindedCommitment, BlindingNonce, COMMITMENT_DOMAIN_PREFIX, DisclosureEvidence,
    ForecastCorrection, ForecastEstimand, ForecastOutcome, ForecastRegistration,
    ForecastResolution, IndependentTimeReceipt, LedgerForecastError, RegisteredLaw,
    ResolutionDisposition, TimeReceiptKind, correct_resolution, resolve_forecast,
};
pub use mixture::{GaussianMixture, MixtureComponent};
pub use point::{Bernoulli, CentralInterval, CoverageDiagnostic, EvaluatedDensity};
pub use quantiles::{QuantileForecast, QuantileRule};
pub use score::{
    DominatingMeasure, ElicitedObject, Evaluation, LawSupport, LossValue, Representation, Score,
    ScoreContract, ScoreRule, ScoreUnits,
};
pub use values::{EventSpace, PositiveWeight, Probability, QuantitySpace, TargetScale, TargetValue};
