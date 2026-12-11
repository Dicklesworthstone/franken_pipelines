//! Operator-gated paired forecast skill evaluation over verified `CELL-FCST` ledger replay (`BD-039`).
//!
//! Bridges `ServiceNode`'s committed forecast ledger and installed `ForecastReadVerifier`
//! directly into `fpline-forecast::skill::{SkillSchedule, PairedSkill}` without letting
//! callers forge enrollment, cutoff-census, or invalid-primary attestations.

use std::collections::BTreeMap;
use std::fmt;

use fpline_core::{Digest, WorldId};
use fpline_forecast::resolved_score::{ForecastResolutionRule, VerifiedForecastScore};
use fpline_forecast::skill::{
    CutoffCensus, PairedSkill, SkillChannel, SkillEvidenceKind, SkillEvidenceOwner, SkillInputs,
    SkillSchedule, SkillSlot,
};
use fpline_forecast::{ForecastRegistration, ScoreError};
use fpline_ledger::{ContextHead, ContextId};

use crate::daemon::ServiceNode;
use crate::forecast_verify::VerificationError;
use crate::session::{AuthError, ServiceRoleCap, VerifiedSession};

/// Thread-safe wrapper bridging `&dyn SkillEvidenceOwner` to `SkillSchedule::compare`.
struct BorrowedSkillOwner<'a>(&'a dyn SkillEvidenceOwner);

impl SkillEvidenceOwner for BorrowedSkillOwner<'_> {
    fn verified_latest_time(
        &self,
        kind: SkillEvidenceKind,
        history_anchor: Digest,
        payload: Digest,
        evidence: Digest,
    ) -> Option<i64> {
        self.0
            .verified_latest_time(kind, history_anchor, payload, evidence)
    }
}

/// One enrolled slot plus the committed `CELL-FCST` registration IDs to verify and compare.
#[derive(Clone, Debug)]
pub struct PairedSkillSlotRequest {
    pub slot_id: String,
    pub submission_deadline: i64,
    pub target_rule: ForecastResolutionRule,
    pub enrolled_fallback: ForecastRegistration,
    pub enrolled_reference: ForecastRegistration,
    pub census: CutoffCensus,
    pub primary_rejection: Option<Digest>,
    pub primary_registration_id: Option<String>,
    pub fallback_registration_id: Option<String>,
    pub reference_registration_id: Option<String>,
}

/// Request for a prospective paired-skill comparison at a retained `CELL-FCST` history cut.
#[derive(Clone, Debug)]
pub struct PairedSkillRequest {
    pub family: String,
    pub channel: SkillChannel,
    pub as_of: Option<String>,
    pub enrollment: Digest,
    pub slots: Vec<PairedSkillSlotRequest>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PairedSkillError {
    WorldMismatch,
    Unauthorized(String),
    UnknownAnchor,
    OwnerUnavailable,
    VerificationDenied { registration_id: String },
    VerificationUnavailable { registration_id: String },
    VerificationFailed { registration_id: String },
    Score(ScoreError),
}

impl PairedSkillError {
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::WorldMismatch => 305,
            Self::Unauthorized(_) => 302,
            Self::UnknownAnchor => 561,
            Self::OwnerUnavailable
            | Self::VerificationDenied { .. }
            | Self::VerificationUnavailable { .. }
            | Self::VerificationFailed { .. } => 608,
            Self::Score(_) => 617,
        }
    }
}

impl From<AuthError> for PairedSkillError {
    fn from(value: AuthError) -> Self {
        Self::Unauthorized(value.to_string())
    }
}

impl From<ScoreError> for PairedSkillError {
    fn from(value: ScoreError) -> Self {
        Self::Score(value)
    }
}

impl fmt::Display for PairedSkillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorldMismatch => {
                write!(f, "paired forecast skill requires a Shadow or Live session")
            }
            Self::Unauthorized(msg) => write!(f, "unauthorized paired forecast skill read: {msg}"),
            Self::UnknownAnchor => write!(f, "requested forecast history cut anchor is not retained"),
            Self::OwnerUnavailable => write!(
                f,
                "paired forecast skill requires source verification and an installed SkillEvidenceOwner"
            ),
            Self::VerificationDenied { registration_id } => {
                write!(f, "forecast verification denied for registration `{registration_id}`")
            }
            Self::VerificationUnavailable { registration_id } => {
                write!(
                    f,
                    "forecast verification unavailable for registration `{registration_id}`"
                )
            }
            Self::VerificationFailed { registration_id } => {
                write!(f, "forecast verification failed for registration `{registration_id}`")
            }
            Self::Score(err) => write!(f, "paired forecast skill error: {err}"),
        }
    }
}

impl std::error::Error for PairedSkillError {}

impl ServiceNode {
    /// Install or replace the trusted authority supplying enrollment, cutoff-census,
    /// and invalid-primary evidence for paired forecast skill evaluation.
    pub fn install_skill_evidence_owner(
        &mut self,
        owner: Box<dyn SkillEvidenceOwner + Send + Sync>,
    ) {
        self.skill_owner = Some(owner);
    }

    /// Evaluate a prospectively frozen `SkillSchedule` over real committed `CELL-FCST`
    /// resolutions verified at the requested history cut.
    pub fn evaluate_paired_skill(
        &self,
        session: &VerifiedSession,
        req: &PairedSkillRequest,
    ) -> Result<PairedSkill, PairedSkillError> {
        if matches!(session.world, WorldId::Sim { .. }) || &session.world != self.sessions.active_world() {
            return Err(PairedSkillError::WorldMismatch);
        }
        self.sessions
            .require_role(session, ServiceRoleCap::OperatorRead)?;
        let Some(skill_owner) = self.skill_owner.as_deref() else {
            return Err(PairedSkillError::OwnerUnavailable);
        };
        if self.forecast_verifier.is_none()
            && self.filing_reads.as_ref().is_none_or(|config| config.forecast_filing_sources().is_empty()) {
            return Err(PairedSkillError::OwnerUnavailable);
        }
        let anchor_id = req
            .as_of
            .as_deref()
            .or(self.latest_anchor_id.as_deref())
            .ok_or(PairedSkillError::UnknownAnchor)?;
        let anchor = self
            .anchor_at(anchor_id)
            .ok_or(PairedSkillError::UnknownAnchor)?;
        let anchor_digest = anchor.digest();
        let head = anchor
            .contexts
            .get(&ContextId::CellFcst)
            .copied()
            .unwrap_or(ContextHead::GENESIS);
        let cut_earliest = anchor.record_time.supported().earliest().unix_seconds();

        let skill_slots: Vec<SkillSlot> = req
            .slots
            .iter()
            .map(|slot| SkillSlot {
                id: slot.slot_id.clone(),
                submission_deadline: slot.submission_deadline,
                target_rule: slot.target_rule.clone(),
                fallback: slot.enrolled_fallback.clone(),
                reference: slot.enrolled_reference.clone(),
            })
            .collect();
        let schedule = SkillSchedule::freeze(&req.family, req.channel, skill_slots)?;

        let mut verified_by_id: BTreeMap<String, VerifiedForecastScore> = BTreeMap::new();
        for slot in &req.slots {
            for maybe_id in [
                slot.primary_registration_id.as_deref(),
                slot.fallback_registration_id.as_deref(),
                slot.reference_registration_id.as_deref(),
            ] {
                let Some(reg_id) = maybe_id else {
                    continue;
                };
                if verified_by_id.contains_key(reg_id) {
                    continue;
                }
                let score = self
                    .verify_committed_forecast_at(
                        session,
                        reg_id,
                        &anchor.anchor_id,
                        anchor_digest,
                        head,
                        cut_earliest,
                    )
                    .map_err(|err| match err {
                        VerificationError::Denied => PairedSkillError::VerificationDenied {
                            registration_id: reg_id.to_owned(),
                        },
                        VerificationError::Unavailable => {
                            PairedSkillError::VerificationUnavailable {
                                registration_id: reg_id.to_owned(),
                            }
                        }
                        VerificationError::Failed => PairedSkillError::VerificationFailed {
                            registration_id: reg_id.to_owned(),
                        },
                    })?;
                verified_by_id.insert(reg_id.to_owned(), score);
            }
        }

        let mut inputs = BTreeMap::new();
        for slot in &req.slots {
            inputs.insert(
                slot.slot_id.clone(),
                SkillInputs {
                    census: slot.census.clone(),
                    primary_rejection: slot.primary_rejection,
                    primary: slot
                        .primary_registration_id
                        .as_deref()
                        .and_then(|id| verified_by_id.get(id)),
                    fallback: slot
                        .fallback_registration_id
                        .as_deref()
                        .and_then(|id| verified_by_id.get(id)),
                    reference: slot
                        .reference_registration_id
                        .as_deref()
                        .and_then(|id| verified_by_id.get(id)),
                },
            );
        }

        let borrowed = BorrowedSkillOwner(skill_owner);
        Ok(schedule.compare(anchor_digest, req.enrollment, &inputs, &borrowed)?)
    }
}
