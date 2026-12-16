//! Forecast registration ledger, blinded high-entropy commitments (`fpline.fc.v1`),
//! independent pre-resolution time receipts, target-bound append-only resolution & correction,
//! derived nowcast classification, and `FPLINE-REF-608` (`LateRegistration`, exit 7, BD-038).
//!
//! Pure sans-I/O kernel (Layer K): never touches ambient clocks, RNG, filesystem, or network.
//! Callers supply fresh 256-bit blinding nonces from `OperationsRegion` and pinned
//! pre-resolution timestamp proof bytes (RFC 3161 TSA or transparency-log checkpoint).

use std::fmt;

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, Hasher, hash};
use fpline_core::{CanonicalF64, WorldId};

use crate::{
    Bernoulli, CentralInterval, CoverageDiagnostic, DiscreteDistribution, DominatingMeasure,
    EventSpace, Gaussian, GaussianMixture, MixtureComponent, Probability, QuantileForecast,
    QuantitySpace, Representation, Score, ScoreContract, ScoreError, ScoreRule, TargetScale, TargetValue,
    score::ContractKind,
};

/// Domain-separation prefix mandated by BD-038 for blinded forecast commitments:
/// `commitment_digest = BLAKE3("fpline.fc.v1" || nonce_32 || canonical_record_bytes)`.
pub const COMMITMENT_DOMAIN_PREFIX: &[u8] = b"fpline.fc.v1";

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

/// A normalized mixture and the shared measure on which its log score is elicited.
/// The measure may include atoms of other forecasts in the same comparison.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegisteredMixture {
    law: GaussianMixture,
    measure: DominatingMeasure,
}

impl RegisteredMixture {
    pub fn new(law: GaussianMixture, measure: DominatingMeasure) -> Result<Self, ScoreError> {
        law.measure_support(&measure)?;
        Ok(Self { law, measure })
    }

    pub fn from_declared_atoms(
        law: GaussianMixture,
        declared_atoms: Vec<TargetValue>,
    ) -> Result<Self, ScoreError> {
        let measure =
            DominatingMeasure::lebesgue_with_atoms(law.quantity_space().clone(), declared_atoms)?;
        Self::new(law, measure)
    }

    pub fn law(&self) -> &GaussianMixture { &self.law }
    pub fn measure(&self) -> &DominatingMeasure { &self.measure }
    pub fn declared_atoms(&self) -> &[TargetValue] { self.measure.atom_support().unwrap_or(&[]) }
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
    FiniteDiscrete(DiscreteDistribution),
    Quantiles(QuantileForecast),
    GaussianMixture(RegisteredMixture),
}

/// Select the proper loss before observing the outcome. Partial summaries
/// supply only their primary loss.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ForecastScoreChannel {
    Primary,
    Log,
}

/// Pin the CLI report family too. A mixture and a single Gaussian both
/// elicit a full distribution but have different canonical openings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilingForecastLaw {
    Gaussian,
    Mixture,
    Discrete,
    Interval,
}

impl FilingForecastLaw {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gaussian => "gaussian", Self::Mixture => "mixture",
            Self::Discrete => "discrete", Self::Interval => "interval",
        }
    }

    pub const fn representation(self) -> Representation {
        match self {
            Self::Gaussian => Representation::Gaussian, Self::Mixture => Representation::GaussianMixture,
            Self::Discrete => Representation::FiniteDiscrete, Self::Interval => Representation::Interval,
        }
    }

    pub const fn score_rule(self) -> ScoreRule {
        match self {
            Self::Interval => ScoreRule::Winkler,
            Self::Gaussian | Self::Mixture | Self::Discrete => ScoreRule::Crps,
        }
    }

    /// Match the complete filing contract, including the frozen measurement scale.
    pub fn accepts(self, law: &RegisteredLaw, quantity: &str, unit: &str) -> bool {
        law.representation() == self.representation()
            && law.score_contract(ForecastScoreChannel::Primary).is_ok_and(|c| c.rule() == self.score_rule())
            && law.quantity_space().is_some_and(|space| space.quantity() == quantity && space.unit() == unit)
    }
}

impl RegisteredLaw {
    pub const fn representation(&self) -> Representation {
        match self {
            Self::Gaussian { .. } => Representation::Gaussian,
            Self::GaussianMixture(_) => Representation::GaussianMixture,
            Self::FiniteDiscrete(_) => Representation::FiniteDiscrete,
            Self::CentralInterval { .. } => Representation::Interval,
            Self::Quantiles(_) => Representation::Quantiles,
            Self::Bernoulli { .. } => Representation::Probability,
        }
    }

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
            Self::Bernoulli { .. } | Self::FiniteDiscrete(_) | Self::Quantiles(_) | Self::GaussianMixture(_) => Ok(()),
        }
    }

    /// Registered comparison contract, including quantile weights or the
    /// dominating measure. The resulting score must use this same contract.
    pub fn score_contract(&self, channel: ForecastScoreChannel) -> Result<ScoreContract, ScoreError> {
        use ForecastScoreChannel::{Log, Primary};
        let kind = match (self, channel) {
            (Self::Gaussian { space, .. }, Primary) => ContractKind::Crps(space.clone()),
            (Self::Gaussian { space, .. }, Log) => ContractKind::Log(DominatingMeasure::lebesgue(space.clone())),
            (Self::CentralInterval { space, alpha, .. }, Primary) => {
                ContractKind::Winkler { space: space.clone(), alpha: *alpha }
            }
            (Self::Bernoulli { event, .. }, Primary) => ContractKind::Brier(event.clone()),
            (Self::Bernoulli { event, .. }, Log) => ContractKind::Log(DominatingMeasure::binary_counting(event.clone())),
            (Self::FiniteDiscrete(law), Primary) => ContractKind::Crps(law.support()[0].space().clone()),
            (Self::FiniteDiscrete(law), Log) => {
                ContractKind::Log(DominatingMeasure::quantity_counting(law.support()[0].space().clone()))
            }
            (Self::GaussianMixture(mixture), Primary) => ContractKind::Crps(mixture.law.quantity_space().clone()),
            (Self::GaussianMixture(mixture), Log) => ContractKind::Log(mixture.measure.clone()),
            (Self::Quantiles(law), Primary) => ContractKind::Quantiles {
                space: law.rule().space().clone(),
                levels: law.rule().levels().to_vec(),
                weights: law.rule().weights().to_vec(),
            },
            (Self::CentralInterval { .. } | Self::Quantiles(_), Log) => return Err(ScoreError::FullLawUnsupported),
        };
        Ok(ScoreContract(kind))
    }

    pub fn quantity_space(&self) -> Option<&QuantitySpace> {
        match self {
            Self::Gaussian { space, .. } | Self::CentralInterval { space, .. } => Some(space),
            Self::FiniteDiscrete(law) => Some(law.support()[0].space()),
            Self::Quantiles(law) => Some(law.rule().space()),
            Self::GaussianMixture(mixture) => Some(mixture.law.quantity_space()),
            Self::Bernoulli { .. } => None,
        }
    }

    fn write_canonical_bytes(&self, out: &mut Vec<u8>) {
        match self {
            Self::Gaussian {
                space,
                mean,
                std_dev,
            } => {
                out.push(1);
                push_lp_vec(out, space.quantity());
                push_lp_vec(out, space.unit());
                out.extend_from_slice(&mean.to_le_bytes());
                out.extend_from_slice(&std_dev.to_le_bytes());
            }
            Self::CentralInterval {
                space,
                lower,
                upper,
                alpha,
            } => {
                out.push(2);
                push_lp_vec(out, space.quantity());
                push_lp_vec(out, space.unit());
                out.extend_from_slice(&lower.to_le_bytes());
                out.extend_from_slice(&upper.to_le_bytes());
                out.extend_from_slice(&alpha.value().to_le_bytes());
            }
            Self::Bernoulli { event, probability } => {
                out.push(3);
                push_lp_vec(out, event.id());
                out.extend_from_slice(&probability.value().to_le_bytes());
            }
            Self::FiniteDiscrete(law) => {
                out.push(4);
                let space = law.support()[0].space();
                push_lp_vec(out, space.quantity());
                push_lp_vec(out, space.unit());
                out.extend_from_slice(&(law.support().len() as u64).to_le_bytes());
                for (atom, weight) in law.support().iter().zip(law.weights()) {
                    out.extend_from_slice(&atom.value().to_le_bytes());
                    out.extend_from_slice(&weight.value().to_le_bytes());
                }
            }
            Self::GaussianMixture(mixture) => {
                out.push(6);
                let law = mixture.law();
                let space = law.quantity_space();
                push_lp_vec(out, space.quantity());
                push_lp_vec(out, space.unit());
                out.extend_from_slice(&(law.components().len() as u64).to_le_bytes());
                for (component, weight) in law.components().iter().zip(law.weights()) {
                    match component {
                        MixtureComponent::Gaussian(component) => {
                            out.push(1);
                            out.extend_from_slice(&component.mean().value().to_le_bytes());
                            out.extend_from_slice(&component.standard_deviation().target().value().to_le_bytes());
                        }
                        MixtureComponent::Atom(value) => {
                            out.push(2);
                            out.extend_from_slice(&value.value().to_le_bytes());
                        }
                    }
                    out.extend_from_slice(&weight.value().to_le_bytes());
                }
                let atoms = mixture.measure().atom_support().unwrap_or(&[]);
                out.extend_from_slice(&(atoms.len() as u64).to_le_bytes());
                for atom in atoms {
                    out.extend_from_slice(&atom.value().to_le_bytes());
                }
            }
            Self::Quantiles(law) => {
                out.push(5);
                let rule = law.rule();
                push_lp_vec(out, rule.space().quantity());
                push_lp_vec(out, rule.space().unit());
                out.extend_from_slice(&(law.values().len() as u64).to_le_bytes());
                for ((level, weight), value) in rule.levels().iter().zip(rule.weights()).zip(law.values()) {
                    out.extend_from_slice(&level.value().to_le_bytes());
                    out.extend_from_slice(&weight.value().to_le_bytes());
                    out.extend_from_slice(&value.value().to_le_bytes());
                }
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

/// Frozen `ForecastRegistration` before blinding and commitment (BD-038, §10.4).
///
/// Freezes the target respondent, target-period start timestamp (used to derive `Nowcast`
/// automatically whenever the pre-resolution receipt is on or after `target_start_unix_secs`),
/// and disclosure search rule (never a guessed cutoff date).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForecastRegistration {
    pub world: WorldId,
    pub question_id: String,
    pub respondent_id: String,
    pub anchor_id: String,
    pub author_principal: String,
    pub estimand: ForecastEstimand,
    pub target_start_unix_secs: i64,
    pub disclosure_search_rule: String,
    pub law: RegisteredLaw,
    pub source_digests: Vec<Digest>,
    pub is_nowcast_at_issue: bool,
    // Kept distinct from filing roots, which have their own disclosure checks.
    comparator_digest: Option<Digest>,
}

impl ForecastRegistration {
    /// Construct and validate a frozen registration.
    #[allow(clippy::too_many_arguments)]
    pub fn freeze(
        world: WorldId,
        question_id: impl Into<String>,
        respondent_id: impl Into<String>,
        anchor_id: impl Into<String>,
        author_principal: impl Into<String>,
        estimand: ForecastEstimand,
        target_start_unix_secs: i64,
        disclosure_search_rule: impl Into<String>,
        law: RegisteredLaw,
        mut source_digests: Vec<Digest>,
        is_nowcast_at_issue: bool,
    ) -> Result<Self, LedgerForecastError> {
        let question_id = question_id.into();
        let respondent_id = respondent_id.into();
        let anchor_id = anchor_id.into();
        let author_principal = author_principal.into();
        let disclosure_search_rule = disclosure_search_rule.into();
        let reg = Self {
            world,
            question_id,
            respondent_id,
            anchor_id,
            author_principal,
            estimand,
            target_start_unix_secs,
            disclosure_search_rule,
            law,
            source_digests: {
                source_digests.sort();
                source_digests.dedup();
                source_digests
            },
            is_nowcast_at_issue,
            comparator_digest: None,
        };
        reg.validate()?;
        Ok(reg)
    }

    pub const fn comparator_digest(&self) -> Option<Digest> { self.comparator_digest }

    /// Bind the prepared reference arms before generating the single nonce.
    pub fn with_t1_comparators(mut self, prepared: &crate::real_lane::comparators::Prepared)
        -> Result<Self, LedgerForecastError> {
        let card = prepared.card();
        if self.comparator_digest.is_some() || !self.is_nowcast_at_issue || self.estimand != ForecastEstimand::Observable
            || self.question_id != card.card_key || self.respondent_id != card.internal_cid
            || self.anchor_id != card.anchor_id || self.target_start_unix_secs != prepared.target_start()
            || self.law.quantity_space().is_none_or(|space|
                space.unit() != card.unit || space.quantity() != card.kind.quantity()) {
            return Err(LedgerForecastError::InvalidRegistration("T-1 comparator does not match this nowcast"));
        }
        self.comparator_digest = Some(prepared.digest());
        let rule = crate::resolved_score::ForecastResolutionRule::for_registration(&self)?;
        if rule.information_cutoff_unix_secs != card.cutoff_unix_secs || card.resolution_policy != "first_published" {
            return Err(LedgerForecastError::InvalidRegistration("T-1 comparator and resolution cuts differ"));
        }
        self.validate()?;
        Ok(self)
    }

    /// Re-validate the original registration and any bound nowcast.
    pub fn validate(&self) -> Result<(), LedgerForecastError> {
        let ok_tok = |s: &str| !s.trim().is_empty() && s == s.trim();
        if !ok_tok(&self.question_id)
            || !ok_tok(&self.respondent_id)
            || !ok_tok(&self.anchor_id)
            || !self.anchor_id.strip_prefix("anc_").is_some_and(|s| !s.trim().is_empty())
            || !ok_tok(&self.author_principal)
            || self.disclosure_search_rule.trim().is_empty()
            || self.target_start_unix_secs <= 0
            || self.comparator_digest.is_some_and(|d| !self.is_nowcast_at_issue || d.as_bytes() == &[0; 32])
            || !self.source_digests.windows(2).all(|w| w[0] < w[1])
        {
            return Err(LedgerForecastError::InvalidRegistration(
                "trimmed question_id, respondent_id, anc_-prefixed anchor_id, author_principal, positive target_start_unix_secs, disclosure_search_rule, and strictly sorted unique source_digests are required",
            ));
        }
        self.law.validate()?;
        if self.comparator_digest.is_some()
            && self.law.score_contract(ForecastScoreChannel::Primary)?.rule() != crate::ScoreRule::Crps {
            return Err(LedgerForecastError::OutcomeLawMismatch("T-1 arms require a CRPS forecast law"));
        }
        Ok(())
    }

    /// Canonical byte serialization hashed inside `BLAKE3("fpline.fc.v1" || nonce || canonical_record_bytes)`.
    #[must_use]
    pub fn canonical_record_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(if self.comparator_digest.is_some() {
            b"fpline.forecast.registration.v3\0"
        } else { b"fpline.forecast.registration.v2\0" });
        push_lp_vec(&mut out, &self.world.to_string());
        push_lp_vec(&mut out, &self.question_id);
        push_lp_vec(&mut out, &self.respondent_id);
        push_lp_vec(&mut out, &self.anchor_id);
        push_lp_vec(&mut out, &self.author_principal);
        push_lp_vec(&mut out, self.estimand.as_str());
        out.extend_from_slice(&self.target_start_unix_secs.to_le_bytes());
        push_lp_vec(&mut out, &self.disclosure_search_rule);
        self.law.write_canonical_bytes(&mut out);
        out.extend_from_slice(&(self.source_digests.len() as u64).to_le_bytes());
        for d in &self.source_digests {
            out.extend_from_slice(d.as_bytes());
        }
        if let Some(digest) = &self.comparator_digest { out.extend_from_slice(digest.as_bytes()); }
        out.push(u8::from(self.is_nowcast_at_issue));
        out
    }

    /// Collision-free canonical BLAKE3 digest over `canonical_record_bytes()`.
    #[must_use]
    pub fn record_digest(&self) -> Digest {
        hash(&self.canonical_record_bytes())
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
///
/// Uses the exact BD-038 commitment formula:
/// `commitment_digest = BLAKE3("fpline.fc.v1" || nonce || canonical_record_bytes)`.
/// The public `registration_id` (`fc_<hex16>`) is derived strictly from `commitment_digest`
/// so public projections never leak an unblinded fingerprint of the registration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlindedCommitment {
    pub registration_id: String,
    pub commitment_digest: Digest,
}

impl BlindedCommitment {
    #[must_use]
    pub fn commit(registration: &ForecastRegistration, nonce: BlindingNonce) -> Self {
        Self::commit_bytes(&registration.canonical_record_bytes(), nonce)
    }

    /// Commit a prospective GATE-TRF-03 declaration without manufacturing a
    /// forecast distribution. Keep this namespace disjoint from registrations.
    #[must_use]
    pub fn commit_fuel_panel(declaration: Digest, nonce: BlindingNonce) -> Self {
        let mut bytes = b"fpline.fuel-panel/1\0".to_vec();
        bytes.extend_from_slice(declaration.as_bytes());
        Self::commit_bytes(&bytes, nonce)
    }

    fn commit_bytes(canonical: &[u8], nonce: BlindingNonce) -> Self {
        let commitment_digest = compute_blinded_digest(nonce, canonical);
        let registration_id = format!("fc_{}", &commitment_digest.to_hex()[..16]);
        Self {
            registration_id,
            commitment_digest,
        }
    }

    /// Independently verify that `(registration, nonce)` opens `self.commitment_digest`
    /// and that `self.registration_id` matches the blinded commitment prefix (preventing relabelling).
    pub fn verify_reveal(
        &self,
        registration: &ForecastRegistration,
        nonce: BlindingNonce,
    ) -> Result<(), LedgerForecastError> {
        let canonical = registration.canonical_record_bytes();
        let recomputed = compute_blinded_digest(nonce, &canonical);
        if recomputed != self.commitment_digest {
            return Err(LedgerForecastError::CommitmentMismatch);
        }
        let expected_id = format!("fc_{}", &recomputed.to_hex()[..16]);
        if self.registration_id != expected_id {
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

/// Pinned pre-resolution timestamp proof bound to one `BlindedCommitment` and a non-zero trust anchor.
///
/// Offline verification verifies that:
/// 1. `commitment_digest == commitment.commitment_digest`;
/// 2. `trust_anchor_digest` is non-zero;
/// 3. `proof_bytes` is non-empty, hashes to `token_digest` / `inclusion_proof_digest`, and either
///    verifies as a canonical `FPLMKL01` RFC 6962 BLAKE3 Merkle inclusion proof (for
///    `TransparencyLog`), parses as a DER RFC 3161 `TSTInfo` with matching `hashed_message` and
///    `genTime` (for `Rfc3161Tsa`), or contains the 32-byte `commitment_digest` imprint for legacy
///    pre-DER fixtures.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndependentTimeReceipt {
    pub commitment_digest: Digest,
    pub receipt_unix_secs: i64,
    pub trust_anchor_digest: Digest,
    pub proof_bytes: Vec<u8>,
    pub kind: TimeReceiptKind,
}

impl IndependentTimeReceipt {
    /// Structural verification check: verifies `FPLMKL01` RFC 6962 Merkle audit paths when
    /// present, verifies DER `TSTInfo` `hashed_message` + `genTime` when DER-framed, and falls
    /// back to imprint substring binding only for legacy non-DER / non-`FPLMKL01` fixtures.
    ///
    /// NOTE: This does **not** verify CMS/Ed25519 cryptographic signatures. Production
    /// `GATE-CORE-12` qualification requires [`Self::verify_strict`] (or [`resolve_forecast_strict`])
    /// with a pinned [`crate::ReceiptSignatureVerifier`].
    pub fn validate_for(
        &self,
        commitment: &BlindedCommitment,
    ) -> Result<(), LedgerForecastError> {
        self.validate_for_latest_ts(commitment).map(|_| ())
    }

    /// Like [`Self::validate_for`], returning the latest defensible receipt timestamp
    /// (`ParsedTstInfo::latest_defensible_unix_secs` for DER RFC 3161 tokens, or `receipt_unix_secs`).
    pub fn validate_for_latest_ts(
        &self,
        commitment: &BlindedCommitment,
    ) -> Result<i64, LedgerForecastError> {
        if commitment.registration_id != format!("fc_{}", &commitment.commitment_digest.to_hex()[..16]) {
            return Err(LedgerForecastError::CommitmentMismatch);
        }
        if self.commitment_digest != commitment.commitment_digest {
            return Err(LedgerForecastError::ReceiptBindingMismatch);
        }
        if self.receipt_unix_secs <= 0 {
            return Err(LedgerForecastError::InvalidReceipt(
                "independent time receipt timestamp must be positive unix seconds",
            ));
        }
        if self.trust_anchor_digest.as_bytes() == &[0u8; 32] {
            return Err(LedgerForecastError::InvalidReceipt(
                "independent time receipt requires non-zero pinned trust_anchor_digest",
            ));
        }
        if self.proof_bytes.is_empty() {
            return Err(LedgerForecastError::InvalidReceipt(
                "independent time receipt requires non-empty pinned proof_bytes",
            ));
        }
        let proof_hash = hash(&self.proof_bytes);
        let is_merkle_frame = matches!(self.kind, TimeReceiptKind::TransparencyLog { .. })
            && self.proof_bytes.starts_with(b"FPLMKL01");
        let mut latest_ts = self.receipt_unix_secs;
        if is_merkle_frame {
            let pf = crate::receipt_verify::decode_merkle_proof_frame(&self.proof_bytes)?;
            let mut leaf_payload = Vec::with_capacity(40);
            leaf_payload.extend_from_slice(commitment.commitment_digest.as_bytes());
            leaf_payload.extend_from_slice(&self.receipt_unix_secs.to_le_bytes());
            let lh = crate::receipt_verify::merkle_leaf_hash_blake3(&leaf_payload);
            crate::receipt_verify::verify_merkle_inclusion_proof(
                pf.leaf_index,
                pf.tree_size,
                lh,
                &pf.audit_path,
                &pf.expected_root,
                crate::receipt_verify::merkle_node_hash_blake3,
            )?;
            if let TimeReceiptKind::TransparencyLog { checkpoint_index, .. } = &self.kind
                && pf.leaf_index != *checkpoint_index
            {
                return Err(LedgerForecastError::ReceiptBindingMismatch);
            }
        } else if matches!(self.kind, TimeReceiptKind::Rfc3161Tsa { .. })
            && !self.proof_bytes.starts_with(commitment.commitment_digest.as_bytes())
            && crate::receipt_verify::looks_like_der_rfc3161_token(&self.proof_bytes)
        {
            let (tst_der, _) = crate::receipt_verify::split_tst_info_and_signature(&self.proof_bytes)?;
            let parsed = crate::receipt_verify::parse_rfc3161_tst_info(tst_der)?;
            if parsed.hashed_message.as_slice() != commitment.commitment_digest.as_bytes() {
                return Err(LedgerForecastError::ReceiptBindingMismatch);
            }
            if parsed.gen_time_unix_secs != self.receipt_unix_secs {
                return Err(LedgerForecastError::InvalidReceipt(
                    "caller receipt_unix_secs disagrees with RFC 3161 TSTInfo.genTime",
                ));
            }
            latest_ts = parsed.latest_defensible_unix_secs;
        } else {
            let raw_imprint = commitment.commitment_digest.as_bytes();
            let hex_imprint = commitment.commitment_digest.to_hex();
            let binds_imprint = contains_subslice(&self.proof_bytes, raw_imprint)
                || contains_subslice(&self.proof_bytes, hex_imprint.as_bytes());
            if !binds_imprint {
                return Err(LedgerForecastError::ReceiptBindingMismatch);
            }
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
                if *token_digest != proof_hash {
                    return Err(LedgerForecastError::ReceiptBindingMismatch);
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
                if *inclusion_proof_digest != proof_hash {
                    return Err(LedgerForecastError::ReceiptBindingMismatch);
                }
            }
        }
        Ok(latest_ts)
    }

    /// Strict offline ASN.1/DER RFC 3161 `TSTInfo` / RFC 6962 Merkle inclusion-proof verification
    /// plus cryptographic signature verification bound to `trust_anchor_digest` (`D-26`).
    pub fn verify_strict(
        &self,
        commitment: &BlindedCommitment,
        sig_verifier: &dyn crate::receipt_verify::ReceiptSignatureVerifier,
    ) -> Result<crate::receipt_verify::VerifiedReceiptAttestation, LedgerForecastError> {
        crate::receipt_verify::verify_receipt_strict(self, commitment, sig_verifier)
    }
}

impl ClassifiedOutput for IndependentTimeReceipt {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Earliest public disclosure evidence attached at resolution time, explicitly bound to
/// `(question_id, respondent_id)` so another respondent's outcome can never score this registration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DisclosureEvidence {
    pub question_id: String,
    pub respondent_id: String,
    pub earliest_public_disclosure_unix_secs: i64,
    pub disclosure_locator: String,
    pub observation_source_digest: Digest,
}

/// Final or corrected scoring disposition of a resolved registration (BD-038 AC1/AC3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResolutionDisposition {
    /// Committed strictly before both `target_start_unix_secs` and earliest public disclosure.
    Counted,
    /// Committed strictly before disclosure, but on/after `target_start_unix_secs` or flagged nowcast.
    Nowcast,
    /// Target event undefined, withdrawn, or voided under frozen search rule.
    Void { reason: String },
    /// Withheld from scoring pending audit or late/missing reveal.
    Withheld { reason: String },
    /// Excluded from counted scorecard after post-resolution audit/erratum.
    Uncounted { reason: String },
}

impl ResolutionDisposition {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Counted => "counted",
            Self::Nowcast => "nowcast",
            Self::Void { .. } => "void",
            Self::Withheld { .. } => "withheld",
            Self::Uncounted { .. } => "uncounted",
        }
    }

    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Void { reason } | Self::Withheld { reason } | Self::Uncounted { reason } => {
                Some(reason.as_str())
            }
            Self::Counted | Self::Nowcast => None,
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

/// Append-only post-resolution correction record (BD-038 AC3).
/// `prior_resolution_digest` names the original resolution for the first correction,
/// and the preceding correction's digest for each subsequent correction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForecastCorrection {
    pub registration_id: String,
    pub prior_resolution_digest: Digest,
    pub new_disposition: ResolutionDisposition,
    pub evidence_digest: Digest,
    pub correction_digest: Digest,
}

impl ForecastCorrection {
    /// Extend the proof-disposition history without replacing the original score
    /// or an earlier correction. The caller retains and verifies the entire chain.
    /// This calculation binds supplied evidence; it does not authenticate it.
    pub fn append(
        &self,
        new_disposition: ResolutionDisposition,
        evidence_digest: Digest,
    ) -> Result<Self, LedgerForecastError> {
        make_correction(
            &self.registration_id,
            self.correction_digest,
            &self.new_disposition,
            new_disposition,
            evidence_digest,
            true,
        )
    }
}

/// Append a non-destructive disposition correction (e.g. `Counted -> Uncounted` or `Withheld`)
/// chained cryptographically to `prior.resolution_digest`.
pub fn correct_resolution(
    prior: &ForecastResolution,
    new_disposition: ResolutionDisposition,
    evidence_digest: Digest,
) -> Result<ForecastCorrection, LedgerForecastError> {
    make_correction(
        &prior.registration_id,
        prior.resolution_digest,
        &prior.disposition,
        new_disposition,
        evidence_digest,
        false,
    )
}

fn make_correction(
    registration_id: &str,
    prior_proof_digest: Digest,
    prior_disposition: &ResolutionDisposition,
    new_disposition: ResolutionDisposition,
    evidence_digest: Digest,
    allow_same_exclusion: bool,
) -> Result<ForecastCorrection, LedgerForecastError> {
    if evidence_digest.as_bytes() == &[0u8; 32] {
        return Err(LedgerForecastError::InvalidReceipt(
            "correction requires non-zero evidence_digest",
        ));
    }
    if matches!(new_disposition, ResolutionDisposition::Counted)
        && !matches!(prior_disposition, ResolutionDisposition::Counted)
    {
        return Err(LedgerForecastError::InvalidReceipt(
            "correction cannot promote a non-Counted forecast into Counted (BD-038 AC2)",
        ));
    }
    if matches!(new_disposition, ResolutionDisposition::Nowcast)
        && !matches!(
            prior_disposition,
            ResolutionDisposition::Counted | ResolutionDisposition::Nowcast
        )
    {
        return Err(LedgerForecastError::InvalidReceipt(
            "correction cannot promote a Void, Withheld, or Uncounted resolution into Nowcast",
        ));
    }
    let new_disposition = match new_disposition {
        ResolutionDisposition::Void { reason } => {
            let trimmed = reason.trim();
            if trimmed.is_empty() {
                return Err(LedgerForecastError::InvalidRegistration(
                    "correction disposition reason must not be empty",
                ));
            }
            ResolutionDisposition::Void { reason: trimmed.to_owned() }
        }
        ResolutionDisposition::Withheld { reason } => {
            let trimmed = reason.trim();
            if trimmed.is_empty() {
                return Err(LedgerForecastError::InvalidRegistration(
                    "correction disposition reason must not be empty",
                ));
            }
            ResolutionDisposition::Withheld { reason: trimmed.to_owned() }
        }
        ResolutionDisposition::Uncounted { reason } => {
            let trimmed = reason.trim();
            if trimmed.is_empty() {
                return Err(LedgerForecastError::InvalidRegistration(
                    "correction disposition reason must not be empty",
                ));
            }
            ResolutionDisposition::Uncounted { reason: trimmed.to_owned() }
        }
        other => other,
    };
    if !allow_same_exclusion && new_disposition == *prior_disposition {
        return Err(LedgerForecastError::InvalidRegistration(
            "correction must change the prior resolution disposition",
        ));
    }
    let mut h = Hasher::new();
    h.update(b"fpline.forecast.correction.v1\0");
    push_lp_hasher(&mut h, registration_id);
    h.update(prior_proof_digest.as_bytes());
    push_lp_hasher(&mut h, new_disposition.as_str());
    if let Some(reason) = new_disposition.reason() {
        push_lp_hasher(&mut h, reason);
    }
    h.update(evidence_digest.as_bytes());
    Ok(ForecastCorrection {
        registration_id: registration_id.to_owned(),
        prior_resolution_digest: prior_proof_digest,
        new_disposition,
        evidence_digest,
        correction_digest: h.finalize(),
    })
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
    /// Observing an outcome does not identify a causal effect (§10.4).
    EstimandEvidenceRequired,
    OutcomeLawMismatch(&'static str),
    Score(ScoreError),
}

impl LedgerForecastError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            // BD-038 AC1: late registration, missing/unverifiable proof, or commitment/receipt mismatch -> 608!
            Self::LateRegistration { .. }
            | Self::CommitmentMismatch
            | Self::ReceiptBindingMismatch
            | Self::InvalidReceipt(_) => 608,
            Self::EstimandEvidenceRequired => 223,
            Self::Score(_) | Self::OutcomeLawMismatch(_) => 617,
            Self::InvalidRegistration(_) | Self::WeakNonce => 201,
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::LateRegistration { .. }
            | Self::CommitmentMismatch
            | Self::ReceiptBindingMismatch
            | Self::InvalidReceipt(_)
            | Self::Score(_)
            | Self::OutcomeLawMismatch(_) => 7,
            Self::InvalidRegistration(_) | Self::WeakNonce | Self::EstimandEvidenceRequired => 3,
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
                f.write_str("FPLINE-REF-608: revealed registration or nonce does not match blinded commitment")
            }
            Self::ReceiptBindingMismatch => {
                f.write_str("FPLINE-REF-608: independent time receipt proof does not bind this commitment")
            }
            Self::InvalidReceipt(m) => write!(f, "FPLINE-REF-608 invalid independent time receipt: {m}"),
            Self::LateRegistration {
                registration_id,
                receipt_unix_secs,
                earliest_disclosure_unix_secs,
            } => write!(
                f,
                "FPLINE-REF-608 LateRegistration: forecast '{registration_id}' receipt ({receipt_unix_secs}) is not strictly earlier than earliest public disclosure ({earliest_disclosure_unix_secs})"
            ),
            Self::EstimandEvidenceRequired => f.write_str(
                "FPLINE-REF-223 Laundering: an interventional or counterfactual score requires identified causal evidence",
            ),
            Self::OutcomeLawMismatch(m) => write!(f, "outcome does not match registered target/law: {m}"),
            Self::Score(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LedgerForecastError {}

pub(crate) fn validate_disclosure_binding(
    registration: &ForecastRegistration,
    disclosure: &DisclosureEvidence,
) -> Result<(), LedgerForecastError> {
    if disclosure.disclosure_locator.trim().is_empty()
        || disclosure.observation_source_digest.as_bytes() == &[0u8; 32]
    {
        return Err(LedgerForecastError::InvalidReceipt(
            "disclosure evidence requires non-empty locator and non-zero observation_source_digest",
        ));
    }
    if disclosure.question_id != registration.question_id
        || disclosure.respondent_id != registration.respondent_id
    {
        return Err(LedgerForecastError::OutcomeLawMismatch(
            "disclosure (question_id, respondent_id) does not match registered target",
        ));
    }
    Ok(())
}

/// Reconstruct an already recorded v2 resolution under its original scoring
/// convention. The caller obtains the expected digest from retained authority.
/// Historical scores remain readable across changes to prospective admission.
#[allow(clippy::too_many_arguments)]
pub fn replay_recorded_resolution(
    registration: &ForecastRegistration,
    commitment: &BlindedCommitment,
    nonce: BlindingNonce,
    receipt: &IndependentTimeReceipt,
    disclosure: &DisclosureEvidence,
    outcome: Option<&ForecastOutcome>,
    void_reason: Option<&str>,
    expected_digest: Digest,
) -> Result<ForecastResolution, LedgerForecastError> {
    commitment.verify_reveal(registration, nonce)?;
    registration.validate()?;
    validate_disclosure_binding(registration, disclosure)?;
    let latest_ts = receipt.validate_for_latest_ts(commitment)?;
    let resolved = resolve_forecast_after_checks(
        registration,
        commitment,
        receipt,
        latest_ts,
        disclosure,
        outcome,
        void_reason,
        Some(expected_digest),
    )?;
    if resolved.resolution_digest != expected_digest {
        return Err(LedgerForecastError::ReceiptBindingMismatch);
    }
    Ok(resolved)
}

/// Strict `GATE-CORE-12` resolution path: verifies reveal, disclosure target binding, and
/// `receipt` via [`IndependentTimeReceipt::verify_strict`] with a pinned
/// [`crate::ReceiptSignatureVerifier`], enforcing `BD-444` latest-defensible receipt instant
/// against both `earliest_public_disclosure_unix_secs` and `target_start_unix_secs`.
#[allow(clippy::too_many_arguments)]
pub fn resolve_forecast_strict(
    registration: &ForecastRegistration,
    commitment: &BlindedCommitment,
    nonce: BlindingNonce,
    receipt: &IndependentTimeReceipt,
    disclosure: &DisclosureEvidence,
    outcome: Option<&ForecastOutcome>,
    void_reason: Option<&str>,
    sig_verifier: &dyn crate::ReceiptSignatureVerifier,
) -> Result<(ForecastResolution, crate::VerifiedReceiptAttestation), LedgerForecastError> {
    commitment.verify_reveal(registration, nonce)?;
    registration.validate()?;
    validate_disclosure_binding(registration, disclosure)?;
    let att = receipt.verify_strict(commitment, sig_verifier)?;
    let res = resolve_forecast_after_checks(
        registration,
        commitment,
        receipt,
        att.latest_defensible_unix_secs,
        disclosure,
        outcome,
        void_reason,
        None,
    )?;
    Ok((res, att))
}

/// Resolve a committed forecast against its revealed registration, blinding nonce, pinned
/// independent time receipt proof, target-bound disclosure evidence, and realized outcome.
///
/// - Refuses `FPLINE-REF-608` (exit 7) on commitment mismatch, unverifiable receipt proof,
///   or late registration (`latest_defensible_unix_secs >= earliest_public_disclosure_unix_secs`).
/// - Refuses `OutcomeLawMismatch` (`617`) if `disclosure.(question_id, respondent_id)` disagrees
///   with `registration.(question_id, respondent_id)`.
/// - Derives `Nowcast` automatically whenever `latest_defensible_unix_secs >= registration.target_start_unix_secs`
///   or `registration.is_nowcast_at_issue` is true.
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
    registration.validate()?;
    validate_disclosure_binding(registration, disclosure)?;
    let latest_ts = receipt.validate_for_latest_ts(commitment)?;
    resolve_forecast_after_checks(
        registration,
        commitment,
        receipt,
        latest_ts,
        disclosure,
        outcome,
        void_reason,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn resolve_forecast_after_checks(
    registration: &ForecastRegistration,
    commitment: &BlindedCommitment,
    receipt: &IndependentTimeReceipt,
    latest_defensible_unix_secs: i64,
    disclosure: &DisclosureEvidence,
    outcome: Option<&ForecastOutcome>,
    void_reason: Option<&str>,
    recorded_digest: Option<Digest>,
) -> Result<ForecastResolution, LedgerForecastError> {
    // Core BD-038 anti-leakage gate (FPLINE-REF-608): commitment receipt MUST strictly predate disclosure!
    if latest_defensible_unix_secs >= disclosure.earliest_public_disclosure_unix_secs {
        return Err(LedgerForecastError::LateRegistration {
            registration_id: commitment.registration_id.clone(),
            receipt_unix_secs: latest_defensible_unix_secs,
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
            &commitment.registration_id,
            commitment.commitment_digest,
            receipt,
            &disposition,
            disclosure,
            None,
        );
        return Ok(ForecastResolution {
            registration_id: commitment.registration_id.clone(),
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

    if recorded_digest.is_none() && registration.estimand != ForecastEstimand::Observable {
        return Err(LedgerForecastError::EstimandEvidenceRequired);
    }

    let (primary_score, secondary_log_score, coverage_diagnostic) =
        score_registered_law(&registration.law, outcome)?;
    // Derive Nowcast automatically whenever the latest defensible receipt instant is on/after target start!
    let is_nowcast = registration.is_nowcast_at_issue
        || latest_defensible_unix_secs >= registration.target_start_unix_secs;
    let disposition = if is_nowcast {
        ResolutionDisposition::Nowcast
    } else {
        ResolutionDisposition::Counted
    };
    let resolution_digest = compute_resolution_digest(
        &commitment.registration_id,
        commitment.commitment_digest,
        receipt,
        &disposition,
        disclosure,
        Some(outcome),
    );
    Ok(ForecastResolution {
        registration_id: commitment.registration_id.clone(),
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
        (RegisteredLaw::FiniteDiscrete(law), ForecastOutcome::Real { space, value }) => {
            let observed = TargetValue::new(space.clone(), *value);
            Ok((law.crps(&observed)?, Some(law.log_score(&observed)?), None))
        }
        (RegisteredLaw::GaussianMixture(mixture), ForecastOutcome::Real { space, value }) => {
            let observed = TargetValue::new(space.clone(), *value);
            let crps = mixture.law.crps(&observed)?;
            let log = mixture.law.log_score(&observed, &mixture.measure)?;
            Ok((crps, Some(log), None))
        }
        (RegisteredLaw::Quantiles(law), ForecastOutcome::Real { space, value }) => {
            let observed = TargetValue::new(space.clone(), *value);
            Ok((law.score(&observed)?, None, None))
        }
        _ => Err(LedgerForecastError::OutcomeLawMismatch(
            "outcome representation does not match registered law representation",
        )),
    }
}

/// Exact BD-038 commitment formula: `BLAKE3("fpline.fc.v1" || nonce_32 || canonical_record_bytes)`.
fn compute_blinded_digest(nonce: BlindingNonce, canonical_record_bytes: &[u8]) -> Digest {
    let mut h = Hasher::new();
    h.update(COMMITMENT_DOMAIN_PREFIX);
    h.update(nonce.as_bytes());
    h.update(canonical_record_bytes);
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
    h.update(b"fpline.forecast.resolution.v2\0");
    push_lp_hasher(&mut h, registration_id);
    h.update(commitment_digest.as_bytes());
    h.update(&receipt.receipt_unix_secs.to_le_bytes());
    h.update(receipt.trust_anchor_digest.as_bytes());
    h.update(&(receipt.proof_bytes.len() as u64).to_le_bytes());
    h.update(&receipt.proof_bytes);
    match &receipt.kind {
        TimeReceiptKind::Rfc3161Tsa {
            authority_id,
            token_digest,
        } => {
            h.update(&[1]);
            push_lp_hasher(&mut h, authority_id);
            h.update(token_digest.as_bytes());
        }
        TimeReceiptKind::TransparencyLog {
            log_id,
            checkpoint_index,
            inclusion_proof_digest,
        } => {
            h.update(&[2]);
            push_lp_hasher(&mut h, log_id);
            h.update(&checkpoint_index.to_le_bytes());
            h.update(inclusion_proof_digest.as_bytes());
        }
    }
    push_lp_hasher(&mut h, disposition.as_str());
    if let Some(reason) = disposition.reason() {
        push_lp_hasher(&mut h, reason);
    }
    push_lp_hasher(&mut h, &disclosure.question_id);
    push_lp_hasher(&mut h, &disclosure.respondent_id);
    h.update(&disclosure.earliest_public_disclosure_unix_secs.to_le_bytes());
    push_lp_hasher(&mut h, &disclosure.disclosure_locator);
    h.update(disclosure.observation_source_digest.as_bytes());
    match outcome {
        None => {
            h.update(&[0]);
        }
        Some(ForecastOutcome::Real { space, value }) => {
            h.update(&[1]);
            push_lp_hasher(&mut h, space.quantity());
            push_lp_hasher(&mut h, space.unit());
            h.update(&value.to_le_bytes());
        }
        Some(ForecastOutcome::Binary { event, occurred }) => {
            h.update(&[2]);
            push_lp_hasher(&mut h, event.id());
            h.update(&[u8::from(*occurred)]);
        }
    }
    h.finalize()
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

fn push_lp_vec(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn push_lp_hasher(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

#[cfg(test)]
mod historical_scores {
    use super::*;

    #[test]
    fn historical_causal_record_can_only_replay_its_original_digest() {
        let event = EventSpace::new("synthetic-event").unwrap();
        let registration = ForecastRegistration::freeze(
            WorldId::parse("shp.replay").unwrap(), "Q", "respondent", "anc_test", "forecaster",
            ForecastEstimand::Interventional, 1_000, "original release",
            RegisteredLaw::Bernoulli {
                event: event.clone(),
                probability: Probability::new(CanonicalF64::new(0.75).unwrap()).unwrap(),
            }, vec![], false,
        ).unwrap();
        let nonce = BlindingNonce::from_bytes(*hash(b"deterministic replay fixture").as_bytes()).unwrap();
        let commitment = BlindedCommitment::commit(&registration, nonce);
        let bytes = commitment.commitment_digest.as_bytes().to_vec();
        let receipt = IndependentTimeReceipt {
            commitment_digest: commitment.commitment_digest,
            receipt_unix_secs: 500,
            trust_anchor_digest: hash(b"fixture-root"),
            kind: TimeReceiptKind::Rfc3161Tsa { authority_id: "fixture".into(), token_digest: hash(&bytes) },
            proof_bytes: bytes,
        };
        let disclosure = DisclosureEvidence {
            question_id: "Q".into(), respondent_id: "respondent".into(),
            earliest_public_disclosure_unix_secs: 1_500, disclosure_locator: "fixture:observation".into(),
            observation_source_digest: hash(b"observed true"),
        };
        let observed = ForecastOutcome::Binary { event, occurred: true };
        let historical_digest = compute_resolution_digest(
            &commitment.registration_id, commitment.commitment_digest, &receipt,
            &ResolutionDisposition::Counted, &disclosure, Some(&observed),
        );
        let replay = |expected| replay_recorded_resolution(
            &registration, &commitment, nonce, &receipt, &disclosure, Some(&observed), None, expected,
        );
        let original = replay(historical_digest).unwrap();
        assert_eq!(original.primary_score.unwrap().loss().finite().unwrap().get(), 0.0625);
        assert_eq!(replay(hash(b"wrong historical digest")).unwrap_err(), LedgerForecastError::ReceiptBindingMismatch);
        assert_eq!(resolve_forecast(&registration, &commitment, nonce, &receipt, &disclosure,
            Some(&observed), None).unwrap_err(), LedgerForecastError::EstimandEvidenceRequired);
    }
}
