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
pub mod ed25519;
mod error;
mod gaussian;
pub mod ledger;
pub mod m0_register;
mod mixture;
mod numeric;
mod point;
pub mod population;
mod quantiles;
pub mod real_lane;
pub mod receipt_verify;
pub mod resolved_score;
mod score;
pub mod skill;
pub mod transparency;
mod values;

pub use discrete::DiscreteDistribution;
pub use ed25519::{
    PinnedReceiptVerifier, PinnedTrustAnchor, ed25519_pubkey_from_seed,
    is_valid_strong_ed25519_pubkey, sha512, sign_ed25519, verify_ed25519,
};
pub use error::ScoreError;
pub use gaussian::Gaussian;
pub use ledger::{
    BlindedCommitment, BlindingNonce, COMMITMENT_DOMAIN_PREFIX, DisclosureEvidence,
    ForecastCorrection, ForecastEstimand, ForecastOutcome, ForecastRegistration,
    ForecastResolution, ForecastScoreChannel, IndependentTimeReceipt, LedgerForecastError,
    RegisteredLaw, RegisteredMixture, ResolutionDisposition, TimeReceiptKind, correct_resolution,
    replay_recorded_resolution, resolve_forecast, resolve_forecast_strict,
};
pub use mixture::{GaussianMixture, MixtureComponent};
pub use point::{Bernoulli, CentralInterval, CoverageDiagnostic, EvaluatedDensity};
pub use quantiles::{QuantileForecast, QuantileRule};
pub use receipt_verify::{
    MAX_MERKLE_AUDIT_PATH_LEN, ParsedMerkleProof, ParsedTstInfo, ReceiptSignatureVerifier,
    VerifiedReceiptAttestation, decode_merkle_proof_frame, encode_merkle_proof_frame,
    encode_sth_signed_bytes, looks_like_der_rfc3161_token, merkle_leaf_hash_blake3,
    merkle_node_hash_blake3, parse_der_generalized_time, parse_rfc3161_tst_info,
    try_encode_merkle_proof_frame, verify_merkle_inclusion_proof, verify_receipt_strict,
};
pub use score::{
    CdfGrid, ContrastDecision, DominatingMeasure, ElicitedObject, Evaluation, LawSupport,
    LossValue, QuadratureCertificate, RefusalGateReport, Representation, Score, ScoreContract,
    ScoreContrast, ScoreRule, ScoreUnits, SkillSummary, contrast_mean_losses, contrast_scores,
    empirical_climatology, evaluate_arm_refusals, is_clairvoyant_leak_flagged, skill_score,
};
pub use values::{EventSpace, PositiveWeight, Probability, QuantitySpace, TargetScale, TargetValue};
