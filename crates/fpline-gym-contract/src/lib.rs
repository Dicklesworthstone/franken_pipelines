//! Hydrotest v0 data contract (`BD-146`, `franken.gym.<object>.v0`).
//!
//! Owns all nine versioned schemas shared across the gym world loop (`BD-147`),
//! sealed scorer (`BD-148`), independent verifier (`BD-329`), null arms (`BD-156`),
//! debrief (`BD-158`), and M2 shadow tracks (`BD-186`):
//! 1. `EpisodeSpec` (`franken.gym.episode_spec.v0`)
//! 2. `TrackCard` (`franken.gym.track_card.v0`)
//! 3. `CampaignManifest` (`franken.gym.campaign_manifest.v0`)
//! 4. `Observation` (`franken.gym.observation.v0`)
//! 5. `ActionEnvelope` (`franken.gym.action_envelope.v0`)
//! 6. `StepResult` (`franken.gym.step_result.v0`)
//! 7. `ScoreRecord` (`franken.gym.score_record.v0`)
//! 8. `SealReceipt` (`franken.gym.seal_receipt.v0`)
//! 9. `ScoreClaim` (`franken.gym.score_claim.v0`)
//!
//! # Type-level actor vs. custody split (`INV-GYM-02`, `D-20`)
//!
//! Actor-visible schemas cannot hold `SealedSeed` or `TruthWorld`:
//!
//! ```compile_fail
//! use fpline_gym_contract::{Observation, SealedSeed};
//! fn attach_seed(mut obs: Observation, seed: SealedSeed) {
//!     obs.seed = seed;
//! }
//! ```
//!
//! ```compile_fail
//! use fpline_gym_contract::{EpisodeSpec, TruthWorld};
//! fn attach_truth(mut spec: EpisodeSpec, truth: TruthWorld) {
//!     spec.truth = truth;
//! }
//! ```
//!
//! ```compile_fail
//! use fpline_gym_contract::{TrackCard, TruthWorld};
//! fn attach_track_truth(mut card: TrackCard, truth: TruthWorld) {
//!     card.truth_world = truth;
//! }
//! ```
//!
//! ```compile_fail
//! use fpline_gym_contract::HardFalse;
//! let _ = HardFalse::from(true);
//! ```
//!
//! ```compile_fail
//! use fpline_gym_contract::{ExactDecimal, GInterval};
//! let _ = GInterval::Point(ExactDecimal::new(5, 1).unwrap());
//! ```
#![forbid(unsafe_code)]

pub mod common;
pub mod schemas_actor;
pub mod schemas_eval;

pub use common::{
    AccessView, BudgetSpec, DigestHex, ExactDecimal, FORBIDDEN_ACTOR_KEYS, GymError, GymFlags,
    HardFalse, KIND_ACTION_ENVELOPE, KIND_CAMPAIGN_MANIFEST, KIND_EPISODE_SPEC, KIND_OBSERVATION,
    KIND_SCORE_CLAIM, KIND_SCORE_RECORD, KIND_SEAL_RECEIPT, KIND_STEP_RESULT, KIND_TRACK_CARD,
    Lane, OpaqueEpisodeId, OpaqueObsId, Purpose, QuadStamp, SCHEMA_ACTION_ENVELOPE_V0,
    SCHEMA_CAMPAIGN_MANIFEST_V0, SCHEMA_EPISODE_SPEC_V0, SCHEMA_OBSERVATION_V0,
    SCHEMA_SCORE_CLAIM_V0, SCHEMA_SCORE_RECORD_V0, SCHEMA_SEAL_RECEIPT_V0, SCHEMA_STEP_RESULT_V0,
    SCHEMA_TRACK_CARD_V0, SCHEMA_VERSION_V0, SealedSeed, SimAlias, Tier, TruthWorld,
    canonical_hard_false_flag_names, is_registered_live_verb, lint_actor_json,
};
pub use schemas_actor::{
    ActionEnvelope, DiscountRateSpec, EngineSpec, EpisodeSpec, HorizonSpec, IdempotencyKeySpec,
    Observation, ObservationAccessClass, PrincipalScope, ProposedVsApplied, StepRefusal,
    StepResult, StepState, TrackCard, TrainingSignal, UntrustedTextSlot,
};
pub use schemas_eval::{
    AdvBudgets, AlphaAllocation, AuthorizedRetiredBundle, CampaignManifest, DeterminismClass,
    EnsembleRef, ForecastColumnMeta, GInterval, HarmStatus, PublicationForm, PublicationRules,
    ScoreClaim, ScoreColumn, ScoreRecord, SealReceipt, SeedOpening, SeedsPerCell,
    authorize_retired_release,
};

use fpline_formats::{CodecError, frame, json::{Value as JsonValue, encode_sorted}};

/// Any decoded `franken.gym.<object>.v0` record dispatched by FPLN frame kind.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ContractRecord {
    EpisodeSpec(EpisodeSpec),
    TrackCard(TrackCard),
    CampaignManifest(CampaignManifest),
    Observation(Observation),
    ActionEnvelope(ActionEnvelope),
    StepResult(StepResult),
    ScoreRecord(ScoreRecord),
    SealReceipt(SealReceipt),
    ScoreClaim(ScoreClaim),
}

impl ContractRecord {
    #[must_use]
    pub const fn schema_id(&self) -> &'static str {
        match self {
            Self::EpisodeSpec(_) => SCHEMA_EPISODE_SPEC_V0,
            Self::TrackCard(_) => SCHEMA_TRACK_CARD_V0,
            Self::CampaignManifest(_) => SCHEMA_CAMPAIGN_MANIFEST_V0,
            Self::Observation(_) => SCHEMA_OBSERVATION_V0,
            Self::ActionEnvelope(_) => SCHEMA_ACTION_ENVELOPE_V0,
            Self::StepResult(_) => SCHEMA_STEP_RESULT_V0,
            Self::ScoreRecord(_) => SCHEMA_SCORE_RECORD_V0,
            Self::SealReceipt(_) => SCHEMA_SEAL_RECEIPT_V0,
            Self::ScoreClaim(_) => SCHEMA_SCORE_CLAIM_V0,
        }
    }

    pub fn encode(&self, view: AccessView) -> Result<Vec<u8>, GymError> {
        match self {
            Self::EpisodeSpec(r) => r.encode(),
            Self::TrackCard(r) => r.encode(),
            Self::CampaignManifest(r) => r.encode(),
            Self::Observation(r) => r.encode(),
            Self::ActionEnvelope(r) => r.encode(),
            Self::StepResult(r) => r.encode(),
            Self::ScoreRecord(r) => r.encode_for_view(view),
            Self::SealReceipt(r) => r.encode_for_view(view),
            Self::ScoreClaim(r) => r.encode(),
        }
    }

    pub fn to_json(&self, view: AccessView) -> Result<JsonValue, GymError> {
        match self {
            Self::EpisodeSpec(r) => r.to_json(),
            Self::TrackCard(r) => r.to_json(),
            Self::CampaignManifest(r) => r.to_json(),
            Self::Observation(r) => r.to_json(),
            Self::ActionEnvelope(r) => r.to_json(),
            Self::StepResult(r) => r.to_json(),
            Self::ScoreRecord(r) => r.to_json_for_view(view),
            Self::SealReceipt(r) => r.to_json_for_view(view),
            Self::ScoreClaim(r) => r.to_json(),
        }
    }

    pub fn to_canonical_json_bytes(&self, view: AccessView) -> Result<Vec<u8>, GymError> {
        let v = self.to_json(view)?;
        Ok(encode_sorted(&v)?)
    }
}

/// Live schema/version dispatcher for all nine `franken.gym.<object>.v0` FPLN records.
/// Refuses unknown frame kinds, unknown schema IDs, unsupported versions, CRC32C flips,
/// forbidden actor fields, `HardFalse` violations, and non-actor observations.
pub fn decode_any(bytes: &[u8], view: AccessView) -> Result<ContractRecord, GymError> {
    if bytes.len() < frame::HEADER_LEN {
        return Err(GymError::Codec(CodecError::Truncated {
            needed: frame::HEADER_LEN,
            available: bytes.len(),
        }));
    }
    if bytes[..4] != frame::MAGIC {
        return Err(GymError::Codec(CodecError::BadMagic));
    }
    let kind = u16::from_le_bytes([bytes[4], bytes[5]]);
    match kind {
        KIND_EPISODE_SPEC => Ok(ContractRecord::EpisodeSpec(EpisodeSpec::decode(bytes)?)),
        KIND_TRACK_CARD => Ok(ContractRecord::TrackCard(TrackCard::decode(bytes)?)),
        KIND_CAMPAIGN_MANIFEST => Ok(ContractRecord::CampaignManifest(CampaignManifest::decode(bytes)?)),
        KIND_OBSERVATION => Ok(ContractRecord::Observation(Observation::decode_actor(bytes)?)),
        KIND_ACTION_ENVELOPE => Ok(ContractRecord::ActionEnvelope(ActionEnvelope::decode(bytes)?)),
        KIND_STEP_RESULT => Ok(ContractRecord::StepResult(StepResult::decode(bytes)?)),
        KIND_SCORE_RECORD => Ok(ContractRecord::ScoreRecord(ScoreRecord::decode_for_view(bytes, view)?)),
        KIND_SEAL_RECEIPT => Ok(ContractRecord::SealReceipt(SealReceipt::decode_for_view(bytes, view)?)),
        KIND_SCORE_CLAIM => Ok(ContractRecord::ScoreClaim(ScoreClaim::decode(bytes)?)),
        other => Err(GymError::UnknownSchema(format!("unknown FPLN gym frame kind 0x{other:04x}"))),
    }
}
