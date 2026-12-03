//! Forecast registration ledger, blinded high-entropy commitments, independent pre-resolution
//! time receipts, append-only resolution, and late-registration refusal (`FPLINE-REF-608`, BD-038).
//!
//! Pure sans-I/O kernel (Layer K): never touches ambient clocks, RNG, filesystem, or network.
//! Callers supply fresh 256-bit blinding nonces from `OperationsRegion` and independent time
//! receipts (RFC 3161 TSA or transparency-log checkpoint proofs) before outcome disclosure.

use std::fmt;

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, Hasher};
use fpline_core::{CanonicalF64, WorldId};

use crate::{
    Bernoulli, CentralInterval, CoverageDiagnostic, EventSpace, Gaussian, Probability,
    QuantitySpace, Score, ScoreError, TargetScale, TargetValue,
};

/// Estimand class required by R5 E-05 / BD-038.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ForecastEstimand {
    Observable,
    Interventional,
    Counterfactual,
}

impl ForecastEstimand {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Observable => "observable",
            Self::Interventional => "interventional",
            Self::Counterfactual => "counterfactual",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "observable" => Some(Self::Observable),
            "interventional" => Some(Self::Interventional),
            "counterfactual" => Some(Self::Counterfactual),
            _ => None,
        }
    }
}

impl ClassifiedOutput for ForecastEstimand {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Typed forecast representation frozen inside a `ForecastRegistration`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RegisteredLaw {
    Gaussian {
        space: QuantitySpace,
        mean: CanonicalF64,
        std_dev: CanonicalF64,
    },
    CentralInterval {
        space: QuantitySpace,
        lower: CanonicalF64,
        upper: CanonicalF64,
        alpha: Probability,
    },
    Bernoulli {
        event: EventSpace,
        probability: Probability,
    },
}

impl RegisteredLaw {
    /// Validate that the registered law constructs a valid BD-039 scoring object.
    pub fn validate(&self) -> Result<(), LedgerForecastError> {
        match self {
            Self::Gaussian {
                space,
                mean,
                std_dev,
            } => {
                let m = TargetValue::new(space.clone(), *mean);
                let s = TargetScale::new(TargetValue::new(space.clone(), *std_dev))?;
                let _ = Gaussian::new(m, s)?;
                Ok(())
            }
            Self::CentralInterval {
                space,
                lower,
                upper,
                alpha,
            } => {
                let lo = TargetValue::new(space.clone(), *lower);
                let hi = TargetValue::new(space.clone(), *upper);
                let _ = CentralInterval::new(lo, hi, *alpha)?;
                Ok(())
            }
            Self::Bernoulli { .. } => Ok(()),
        }
    }

    fn write_canonical(&self, h: &mut Hasher) {
        match self {
            Self::Gaussian {
                space,
                mean,
                std_dev,
            } => {
                h.update(&[1]);
                push_lp(h, space.quantity());
                push_lp(h, space.unit());
                h.update(&mean.to_le_bytes());
                h.update(&std_dev.to_le_bytes());
            }
            Self::CentralInterval {
                space,
                lower,
                upper,
                alpha,
            } => {
                h.update(&[2]);
                push_lp(h, space.quantity());
                push_lp(h, space.unit());
                h.update(&lower.to_le_bytes());
                h.update(&upper.to_le_bytes());
                h.update(&alpha.value().to_le_bytes());
            }
            Self::Bernoulli { event, probability } => {
                h.update(&[3]);
                push_lp(h, event.id());
                h.update(&probability.value().to_le_bytes());
            }
        }
    }
}

/// Outcome value supplied when resolving a registered forecast.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ForecastOutcome {
    Real {
        space: QuantitySpace,
        value: CanonicalF64,
    },
    Binary {
        event: EventSpace,
        occurred: bool,
    },
}

/// Frozen `ForecastRegistration` (`fc_...`) before blinding and commitment (BD-038, §10.4).
///
/// Freezes the disclosure search & identity rule (never a guessed cutoff date) so early
/// public disclosures such as Form 3-Q are detected cleanly at resolution time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForecastRegistration {
    pub registration_id: String,
    pub world: WorldId,
    pub question_id: String,
    pub anchor_id: String,
    pub author_principal: String,
    pub estimand: ForecastEstimand,
    pub disclosure_search_rule: String,
    pub law: RegisteredLaw,
    pub source_digests: Vec<Digest>,
    pub is_nowcast_at_issue: bool,
}

impl ForecastRegistration {
    /// Construct and validate a frozen registration, deriving its canonical `fc_<hex16>` ID.
    #[allow(clippy::too_many_arguments)]
    pub fn freeze(
        world: WorldId,
        question_id: impl Into<String>,
        anchor_id: impl Into<String>,
        author_principal: impl Into<String>,
        estimand: ForecastEstimand,
        disclosure_search_rule: impl Into<String>,
        law: RegisteredLaw,
        mut source_digests: Vec<Digest>,
        is_nowcast_at_issue: bool,
    ) -> Result<Self, LedgerForecastError> {
        let question_id = question_id.into();
        let anchor_id = anchor_id.into();
        let author_principal = author_principal.into();
        let disclosure_search_rule = disclosure_search_rule.into();
        if question_id.trim().is_empty()
            || !anchor_id.starts_with("anc_")
            || author_principal.trim().is_empty()
            || disclosure_search_rule.trim().is_empty()
        {
            return Err(LedgerForecastError::InvalidRegistration(
                "question_id, anc_-prefixed anchor_id, author_principal, and disclosure_search_rule are required",
            ));
        }
        law.validate()?;
        source_digests.sort();
        source_digests.dedup();
        let mut reg = Self {
            registration_id: String::new(),
            world,
            question_id,
            anchor_id,
            author_principal,
            estimand,
            disclosure_search_rule,
            law,
            source_digests,
            is_nowcast_at_issue,
        };
        let dig = reg.record_digest();
        reg.registration_id = format!("fc_{}", &dig.to_hex()[..16]);
        Ok(reg)
    }

    /// Collision-free canonical BLAKE3 digest over the frozen registration payload.
    #[must_use]
    pub fn record_digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.forecast.registration.v1\0");
        push_lp(&mut h, &self.world.to_string());
        push_lp(&mut h, &self.question_id);
        push_lp(&mut h, &self.anchor_id);
        push_lp(&mut h, &self.author_principal);
        push_lp(&mut h, self.estimand.as_str());
        push_lp(&mut h, &self.disclosure_search_rule);
        self.law.write_canonical(&mut h);
        h.update(&(self.source_digests.len() as u64).to_le_bytes());
        for d in &self.source_digests {
            h.update(d.as_bytes());
        }
        h.update(&[u8::from(self.is_nowcast_at_issue)]);
        h.finalize()
    }
}

impl ClassifiedOutput for ForecastRegistration {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// High-entropy 256-bit blinding nonce (D-26 / OPEN-NAMING-PUBLIC).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlindingNonce([u8; 32]);

impl BlindingNonce {
    /// Rejects all-zero or single-byte-repeated low-entropy nonces.
    pub fn from_bytes(bytes: [u8; 32]) -> Result<Self, LedgerForecastError> {
        let first = bytes[0];
        if bytes.iter().all(|&b| b == first) {
            return Err(LedgerForecastError::WeakNonce);
        }
        Ok(Self(bytes))
    }

    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// Blinded cryptographic commitment published before outcome disclosure (BD-038).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlindedCommitment {
    pub registration_id: String,
    pub record_digest: Digest,
    pub commitment_digest: Digest,
}

impl BlindedCommitment {
    #[must_use]
    pub fn commit(registration: &ForecastRegistration, nonce: BlindingNonce) -> Self {
        let record_digest = registration.record_digest();
        let commitment_digest = compute_blinded_digest(record_digest, nonce);
        Self {
            registration_id: registration.registration_id.clone(),
            record_digest,
            commitment_digest,
        }
    }

    /// Independently verify that `(registration, nonce)` opens `self.commitment_digest`.
    pub fn verify_reveal(
        &self,
        registration: &ForecastRegistration,
        nonce: BlindingNonce,
    ) -> Result<(), LedgerForecastError> {
        let record_digest = registration.record_digest();
        if registration.registration_id != self.registration_id
            || record_digest != self.record_digest
        {
            return Err(LedgerForecastError::CommitmentMismatch);
        }
        let recomputed = compute_blinded_digest(record_digest, nonce);
        if recomputed != self.commitment_digest {
            return Err(LedgerForecastError::CommitmentMismatch);
        }
        Ok(())
    }
}

impl ClassifiedOutput for BlindedCommitment {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Independent pre-resolution time receipt (RFC 3161 TSA or public transparency log, D-26).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TimeReceiptKind {
    Rfc3161Tsa {
        authority_id: String,
        token_digest: Digest,
    },
    TransparencyLog {
        log_id: String,
        checkpoint_index: u64,
        inclusion_proof_digest: Digest,
    },
}

/// Verified pre-resolution timestamp receipt bound to one `BlindedCommitment`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndependentTimeReceipt {
    pub commitment_digest: Digest,
    pub receipt_unix_secs: i64,
    pub kind: TimeReceiptKind,
}

impl IndependentTimeReceipt {
    pub fn validate_for(
        &self,
        commitment: &BlindedCommitment,
    ) -> Result<(), LedgerForecastError> {
        if self.commitment_digest != commitment.commitment_digest {
            return Err(LedgerForecastError::ReceiptBindingMismatch);
        }
        if self.receipt_unix_secs <= 0 {
            return Err(LedgerForecastError::InvalidReceipt(
                "independent time receipt timestamp must be positive unix seconds",
            ));
        }
        match &self.kind {
            TimeReceiptKind::Rfc3161Tsa {
                authority_id,
                token_digest,
            } => {
                if authority_id.trim().is_empty() || token_digest.as_bytes() == &[0u8; 32] {
                    return Err(LedgerForecastError::InvalidReceipt(
                        "RFC 3161 TSA receipt requires non-empty authority_id and non-zero token_digest",
                    ));
                }
            }
            TimeReceiptKind::TransparencyLog {
                log_id,
                inclusion_proof_digest,
                ..
            } => {
                if log_id.trim().is_empty() || inclusion_proof_digest.as_bytes() == &[0u8; 32] {
                    return Err(LedgerForecastError::InvalidReceipt(
                        "transparency-log receipt requires non-empty log_id and non-zero inclusion_proof_digest",
                    ));
                }
            }
        }
        Ok(())
    }
}

impl ClassifiedOutput for IndependentTimeReceipt {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Earliest public disclosure evidence attached at resolution time (§10.4).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DisclosureEvidence {
    pub earliest_public_disclosure_unix_secs: i64,
    pub disclosure_locator: String,
    pub observation_source_digest: Digest,
}

/// Final scoring disposition of a resolved registration (BD-038).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResolutionDisposition {
    /// Committed strictly before earliest public disclosure and not flagged nowcast-at-issue.
    Counted,
    /// Committed before final filing, but partial public data (e.g. Form 3-Q) was already known at issue.
    Nowcast,
    /// Target event undefined, withdrawn, or voided under frozen search rule.
    Void { reason: String },
}

impl ResolutionDisposition {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Counted => "counted",
            Self::Nowcast => "nowcast",
            Self::Void { .. } => "void",
        }
    }
}

/// Append-only resolution record binding registration, reveal, receipt, disclosure, and BD-039 score.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForecastResolution {
    pub registration_id: String,
    pub commitment_digest: Digest,
    pub disposition: ResolutionDisposition,
    pub primary_score: Option<Score>,
    pub secondary_log_score: Option<Score>,
    pub coverage_diagnostic: Option<CoverageDiagnostic>,
    pub resolution_digest: Digest,
}

/// Typed errors for `BD-038` forecast registration & resolution (incl. `FPLINE-REF-608`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LedgerForecastError {
    InvalidRegistration(&'static str),
    WeakNonce,
    CommitmentMismatch,
    ReceiptBindingMismatch,
    InvalidReceipt(&'static str),
    /// `FPLINE-REF-608` (exit 7): independent receipt timestamp is not strictly earlier than
    /// the earliest public disclosure of the target outcome.
    LateRegistration {
        registration_id: String,
        receipt_unix_secs: i64,
        earliest_disclosure_unix_secs: i64,
    },
    OutcomeLawMismatch(&'static str),
    Score(ScoreError),
}

impl LedgerForecastError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::LateRegistration { .. } => 608,
            Self::Score(_) | Self::OutcomeLawMismatch(_) => 617,
            Self::InvalidRegistration(_)
            | Self::WeakNonce
            | Self::CommitmentMismatch
            | Self::ReceiptBindingMismatch
            | Self::InvalidReceipt(_) => 201,
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::LateRegistration { .. } | Self::Score(_) | Self::OutcomeLawMismatch(_) => 7,
            _ => 3,
        }
    }
}

impl From<ScoreError> for LedgerForecastError {
    fn from(value: ScoreError) -> Self {
        Self::Score(value)
    }
}

impl fmt::Display for LedgerForecastError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRegistration(m) => write!(f, "invalid forecast registration: {m}"),
            Self::WeakNonce => {
                f.write_str("blinding nonce must carry 256-bit entropy (all-identical bytes refused)")
            }
            Self::CommitmentMismatch => {
                f.write_str("revealed registration or nonce does not match blinded commitment")
            }
            Self::ReceiptBindingMismatch => {
                f.write_str("independent time receipt does not bind this blinded commitment")
            }
            Self::InvalidReceipt(m) => write!(f, "invalid independent time receipt: {m}"),
            Self::LateRegistration {
                registration_id,
                receipt_unix_secs,
                earliest_disclosure_unix_secs,
            } => write!(
                f,
                "FPLINE-REF-608 LateRegistration: forecast '{registration_id}' receipt ({receipt_unix_secs}) is not strictly earlier than earliest public disclosure ({earliest_disclosure_unix_secs})"
            ),
            Self::OutcomeLawMismatch(m) => write!(f, "outcome does not match registered law: {m}"),
            Self::Score(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LedgerForecastError {}

/// Resolve a committed forecast against its revealed registration, blinding nonce, independent
/// time receipt, earliest public disclosure evidence, and realized outcome.
///
/// Refuses `FPLINE-REF-608` (`LateRegistration`, exit 7) whenever the receipt timestamp is not
/// strictly earlier than the earliest public disclosure.
pub fn resolve_forecast(
    registration: &ForecastRegistration,
    commitment: &BlindedCommitment,
    nonce: BlindingNonce,
    receipt: &IndependentTimeReceipt,
    disclosure: &DisclosureEvidence,
    outcome: Option<&ForecastOutcome>,
    void_reason: Option<&str>,
) -> Result<ForecastResolution, LedgerForecastError> {
    commitment.verify_reveal(registration, nonce)?;
    receipt.validate_for(commitment)?;
    if disclosure.disclosure_locator.trim().is_empty()
        || disclosure.observation_source_digest.as_bytes() == &[0u8; 32]
    {
        return Err(LedgerForecastError::InvalidReceipt(
            "disclosure evidence requires non-empty locator and non-zero observation_source_digest",
        ));
    }

    // Core BD-038 anti-leakage gate (FPLINE-REF-608): commitment receipt MUST strictly predate disclosure!
    if receipt.receipt_unix_secs >= disclosure.earliest_public_disclosure_unix_secs {
        return Err(LedgerForecastError::LateRegistration {
            registration_id: registration.registration_id.clone(),
            receipt_unix_secs: receipt.receipt_unix_secs,
            earliest_disclosure_unix_secs: disclosure.earliest_public_disclosure_unix_secs,
        });
    }

    if let Some(reason) = void_reason {
        if outcome.is_some() {
            return Err(LedgerForecastError::OutcomeLawMismatch(
                "void resolution cannot also supply an observed outcome",
            ));
        }
        let reason_trimmed = reason.trim();
        if reason_trimmed.is_empty() {
            return Err(LedgerForecastError::InvalidRegistration(
                "void reason must not be empty",
            ));
        }
        let disposition = ResolutionDisposition::Void {
            reason: reason_trimmed.to_owned(),
        };
        let digest = compute_resolution_digest(
            &registration.registration_id,
            commitment.commitment_digest,
            receipt,
            &disposition,
            disclosure,
            None,
        );
        return Ok(ForecastResolution {
            registration_id: registration.registration_id.clone(),
            commitment_digest: commitment.commitment_digest,
            disposition,
            primary_score: None,
            secondary_log_score: None,
            coverage_diagnostic: None,
            resolution_digest: digest,
        });
    }

    let Some(outcome) = outcome else {
        return Err(LedgerForecastError::OutcomeLawMismatch(
            "non-void resolution requires an observed outcome",
        ));
    };

    let (primary_score, secondary_log_score, coverage_diagnostic) =
        score_registered_law(&registration.law, outcome)?;
    let disposition = if registration.is_nowcast_at_issue {
        ResolutionDisposition::Nowcast
    } else {
        ResolutionDisposition::Counted
    };
    let resolution_digest = compute_resolution_digest(
        &registration.registration_id,
        commitment.commitment_digest,
        receipt,
        &disposition,
        disclosure,
        Some(outcome),
    );
    Ok(ForecastResolution {
        registration_id: registration.registration_id.clone(),
        commitment_digest: commitment.commitment_digest,
        disposition,
        primary_score: Some(primary_score),
        secondary_log_score,
        coverage_diagnostic,
        resolution_digest,
    })
}

fn score_registered_law(
    law: &RegisteredLaw,
    outcome: &ForecastOutcome,
) -> Result<(Score, Option<Score>, Option<CoverageDiagnostic>), LedgerForecastError> {
    match (law, outcome) {
        (
            RegisteredLaw::Gaussian {
                space,
                mean,
                std_dev,
            },
            ForecastOutcome::Real {
                space: out_space,
                value,
            },
        ) => {
            let g = Gaussian::new(
                TargetValue::new(space.clone(), *mean),
                TargetScale::new(TargetValue::new(space.clone(), *std_dev))?,
            )?;
            let obs = TargetValue::new(out_space.clone(), *value);
            let crps = g.crps(&obs)?;
            let log = g.log_score(&obs)?;
            Ok((crps, Some(log), None))
        }
        (
            RegisteredLaw::CentralInterval {
                space,
                lower,
                upper,
                alpha,
            },
            ForecastOutcome::Real {
                space: out_space,
                value,
            },
        ) => {
            let iv = CentralInterval::new(
                TargetValue::new(space.clone(), *lower),
                TargetValue::new(space.clone(), *upper),
                *alpha,
            )?;
            let obs = TargetValue::new(out_space.clone(), *value);
            let winkler = iv.winkler(&obs)?;
            let cov = iv.coverage(&obs)?;
            Ok((winkler, None, Some(cov)))
        }
        (
            RegisteredLaw::Bernoulli { event, probability },
            ForecastOutcome::Binary {
                event: out_event,
                occurred,
            },
        ) => {
            if event != out_event {
                return Err(LedgerForecastError::OutcomeLawMismatch(
                    "binary outcome event does not match registered Bernoulli event",
                ));
            }
            let b = Bernoulli::new(event.clone(), *probability);
            let brier = b.brier(*occurred)?;
            let log = b.log_score(*occurred)?;
            Ok((brier, Some(log), None))
        }
        _ => Err(LedgerForecastError::OutcomeLawMismatch(
            "outcome representation does not match registered law representation",
        )),
    }
}

fn compute_blinded_digest(record_digest: Digest, nonce: BlindingNonce) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.forecast.blinded_commit.v1\0");
    h.update(record_digest.as_bytes());
    h.update(nonce.as_bytes());
    h.finalize()
}

fn compute_resolution_digest(
    registration_id: &str,
    commitment_digest: Digest,
    receipt: &IndependentTimeReceipt,
    disposition: &ResolutionDisposition,
    disclosure: &DisclosureEvidence,
    outcome: Option<&ForecastOutcome>,
) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.forecast.resolution.v1\0");
    push_lp(&mut h, registration_id);
    h.update(commitment_digest.as_bytes());
    h.update(&receipt.receipt_unix_secs.to_le_bytes());
    match &receipt.kind {
        TimeReceiptKind::Rfc3161Tsa {
            authority_id,
            token_digest,
        } => {
            h.update(&[1]);
            push_lp(&mut h, authority_id);
            h.update(token_digest.as_bytes());
        }
        TimeReceiptKind::TransparencyLog {
            log_id,
            checkpoint_index,
            inclusion_proof_digest,
        } => {
            h.update(&[2]);
            push_lp(&mut h, log_id);
            h.update(&checkpoint_index.to_le_bytes());
            h.update(inclusion_proof_digest.as_bytes());
        }
    }
    push_lp(&mut h, disposition.as_str());
    if let ResolutionDisposition::Void { reason } = disposition {
        push_lp(&mut h, reason);
    }
    h.update(&disclosure.earliest_public_disclosure_unix_secs.to_le_bytes());
    push_lp(&mut h, &disclosure.disclosure_locator);
    h.update(disclosure.observation_source_digest.as_bytes());
    match outcome {
        None => {
            h.update(&[0]);
        }
        Some(ForecastOutcome::Real { space, value }) => {
            h.update(&[1]);
            push_lp(&mut h, space.quantity());
            push_lp(&mut h, space.unit());
            h.update(&value.to_le_bytes());
        }
        Some(ForecastOutcome::Binary { event, occurred }) => {
            h.update(&[2]);
            push_lp(&mut h, event.id());
            h.update(&[u8::from(*occurred)]);
        }
    }
    h.finalize()
}

fn push_lp(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}
