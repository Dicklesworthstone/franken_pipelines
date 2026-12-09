//! Synthetic source, receipt and history owners for actual blinded resolution replay.
//! The receipt fixture encodes an exact timestamp and imprint; it is not a TSA token.
#![allow(dead_code)]

use fpline_core::{CanonicalF64, WorldId};
use fpline_core::hash::{Digest, hash};
use fpline_forecast::{
    BlindedCommitment, BlindingNonce, DisclosureEvidence, EventSpace, ForecastCorrection,
    ForecastEstimand, ForecastOutcome, ForecastRegistration, ForecastResolution,
    IndependentTimeReceipt, LedgerForecastError, Probability, RegisteredLaw, ResolutionDisposition,
    TimeReceiptKind, correct_resolution, resolve_forecast,
};
use fpline_forecast::resolved_score::*;

pub struct FixtureOwner {
    pub target: ResolutionTarget,
    pub source_policy: Digest,
    pub time_policy: Digest,
    pub first_release: i64,
    pub vintage: String,
    pub receipt_early: i64,
    pub receipt_late: i64,
    pub receipt_time: i64,
    pub history: RetainedForecastHistory,
    pub oracle_commitment: Digest,
    pub source_digest: Digest,
}

fn token(commitment: Digest, time: i64) -> Vec<u8> {
    let mut proof = b"timing fixture".to_vec();
    proof.extend_from_slice(commitment.as_bytes());
    proof.extend_from_slice(&time.to_le_bytes());
    proof
}

impl ForecastVerification for FixtureOwner {
    fn source_policy(&self) -> Digest { self.source_policy }
    fn time_policy(&self) -> Digest { self.time_policy }

    fn verify_receipt(
        &self, commitment: &BlindedCommitment, receipt: &IndependentTimeReceipt,
    ) -> Result<VerifiedReceiptWindow, LedgerForecastError> {
        if self.oracle_commitment != commitment.commitment_digest
            || receipt.proof_bytes != token(self.oracle_commitment, self.receipt_time)
            || receipt.trust_anchor_digest != self.time_policy
        {
            return Err(LedgerForecastError::InvalidReceipt("fixture timing record disagrees"));
        }
        Ok(VerifiedReceiptWindow { earliest_unix_secs: self.receipt_early, latest_unix_secs: self.receipt_late })
    }

    fn resolve_source(
        &self, anchor: Digest, _: &ResolutionTarget, search: &str, bytes: &[u8],
    ) -> Result<SourceResolution, LedgerForecastError> {
        if anchor != self.history.anchor || hash(bytes) != self.source_digest || search != "first registered event release" {
            return Err(LedgerForecastError::InvalidReceipt("fixture source unavailable at selected cut"));
        }
        let event = EventSpace::new("registered-event").unwrap();
        let outcome = match bytes {
            b"yes" | b"no" => SourceOutcome::Observed(ForecastOutcome::Binary { event, occurred: bytes == b"yes" }),
            _ => {
                let reason = std::str::from_utf8(bytes).ok().and_then(|s| s.strip_prefix("void:"))
                    .ok_or(LedgerForecastError::OutcomeLawMismatch("unrecognized fixture source observation"))?;
                SourceOutcome::SourceVoid(reason.into())
            }
        };
        Ok(SourceResolution {
            target: self.target.clone(), observation_source: self.source_digest, resolved_vintage: self.vintage.clone(),
            disclosure_locator: self.target.source_locator.clone(), earliest_disclosure_unix_secs: self.first_release,
            disclosure_proof: hash(b"first publication search"), outcome,
        })
    }

    fn retained_history(
        &self, _: Digest, commitment: &BlindedCommitment,
    ) -> Result<RetainedForecastHistory, LedgerForecastError> {
        if commitment.commitment_digest != self.oracle_commitment { return Err(LedgerForecastError::CommitmentMismatch); }
        Ok(self.history.clone())
    }
}

pub struct Case {
    pub registration: ForecastRegistration,
    pub rule: ForecastResolutionRule,
    pub commitment: BlindedCommitment,
    pub nonce: BlindingNonce,
    pub receipt: IndependentTimeReceipt,
    pub owner: FixtureOwner,
    pub source_bytes: Vec<u8>,
}

impl Case {
    pub fn binary(question: &str, author: &str, probability: f64, outcome: bool) -> Self {
        let target = ResolutionTarget {
            world: WorldId::parse("shp.forecast").unwrap(), question: question.into(), respondent: "filer".into(),
            source_locator: format!("fixture:original/{question}"), target_start: 2000, target_end_exclusive: 2200,
            vintage: ResolutionVintage::FirstPublished,
        };
        let rule = ForecastResolutionRule {
            target: target.clone(), first_disclosure_search: "first registered event release".into(),
            information_cutoff_unix_secs: 500, source_policy: hash(b"source reader"), time_policy: hash(b"timing verifier"),
        };
        let registration = ForecastRegistration::freeze(target.world.clone(), question, "filer", "anc_inputs",
            author, ForecastEstimand::Observable, target.target_start, rule.registration_binding(),
            RegisteredLaw::Bernoulli { event: EventSpace::new("registered-event").unwrap(),
                probability: Probability::new(CanonicalF64::new(probability).unwrap()).unwrap() },
            vec![hash(b"pre-cohort synthetic climatology inputs")], false).unwrap();
        let nonce = BlindingNonce::from_bytes(*hash(format!("fixture nonce {author} {question} {probability}").as_bytes()).as_bytes()).unwrap();
        let commitment = BlindedCommitment::commit(&registration, nonce);
        let source_bytes = if outcome { b"yes".to_vec() } else { b"no".to_vec() };
        let owner = FixtureOwner {
            target, source_policy: rule.source_policy, time_policy: rule.time_policy,
            first_release: 2500, vintage: "2027-release-1".into(), receipt_early: 1000, receipt_late: 1000, receipt_time: 1000,
            oracle_commitment: commitment.commitment_digest, source_digest: hash(&source_bytes),
            history: RetainedForecastHistory { anchor: hash(b"comparison cut"), original_resolution: hash(b"pending"),
                effective_tip: hash(b"pending"), corrections: Vec::new() },
        };
        let receipt = Self::receipt(&commitment, rule.time_policy, 1000);
        let mut case = Self { registration, rule, nonce, commitment, receipt, owner, source_bytes };
        case.record_original();
        case
    }

    fn receipt(commitment: &BlindedCommitment, trust: Digest, time: i64) -> IndependentTimeReceipt {
        let proof_bytes = token(commitment.commitment_digest, time);
        IndependentTimeReceipt {
            commitment_digest: commitment.commitment_digest, receipt_unix_secs: time, trust_anchor_digest: trust,
            kind: TimeReceiptKind::Rfc3161Tsa { authority_id: "timing-fixture".into(), token_digest: hash(&proof_bytes) },
            proof_bytes,
        }
    }

    fn original(&self) -> ForecastResolution {
        let source = self.owner.resolve_source(self.owner.history.anchor, &self.rule.target,
            &self.rule.first_disclosure_search, &self.source_bytes).unwrap();
        let disclosure = DisclosureEvidence {
            question_id: source.target.question, respondent_id: source.target.respondent,
            earliest_public_disclosure_unix_secs: source.earliest_disclosure_unix_secs,
            disclosure_locator: source.disclosure_locator, observation_source_digest: source.observation_source,
        };
        let (outcome, reason) = match &source.outcome {
            SourceOutcome::Observed(o) => (Some(o), None), SourceOutcome::SourceVoid(r) => (None, Some(r.as_str())),
        };
        resolve_forecast(&self.registration, &self.commitment, self.nonce, &self.receipt, &disclosure, outcome, reason).unwrap()
    }

    fn record_original(&mut self) {
        let digest = self.original().resolution_digest;
        self.owner.history.original_resolution = digest;
        self.owner.history.effective_tip = digest;
        self.owner.history.corrections.clear();
    }

    pub fn at_receipt(mut self, time: i64) -> Self {
        self.owner.receipt_time = time;
        self.owner.receipt_early = time;
        self.owner.receipt_late = time;
        self.receipt = Self::receipt(&self.commitment, self.rule.time_policy, time);
        self.record_original();
        self
    }

    pub fn source_void(mut self, reason: &str) -> Self {
        self.source_bytes = format!("void:{reason}").into_bytes();
        self.owner.source_digest = hash(&self.source_bytes);
        self.record_original();
        self
    }

    pub fn exclude(mut self, reason: &str) -> Self {
        let disposition = ResolutionDisposition::Uncounted { reason: reason.into() };
        let correction = match self.owner.history.corrections.last() {
            Some(prior) => ForecastCorrection::append(prior, disposition, hash(reason.as_bytes())).unwrap(),
            None => correct_resolution(&self.original(), disposition, hash(reason.as_bytes())).unwrap(),
        };
        self.owner.history.effective_tip = correction.correction_digest;
        self.owner.history.corrections.push(correction);
        self
    }

    pub fn replay(&self) -> ResolutionReplay<'_> {
        ResolutionReplay { registration: &self.registration, rule: &self.rule, commitment: &self.commitment,
            nonce: self.nonce, receipt: &self.receipt, source_bytes: &self.source_bytes,
            history_anchor: hash(b"comparison cut") }
    }

    pub fn verify(&self) -> Result<VerifiedForecastScore, LedgerForecastError> {
        verify_forecast_score(self.replay(), &self.owner)
    }
}
