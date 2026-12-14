//! Admission of a resolved observable forecast for paired scoring (§§10.4, 36.4).
//!
//! The application installs the receipt verifier, source reader and retained ledger reader.
//! They authenticate their respective inputs at the requested cut. This module checks their
//! bindings, opens the blinded registration, re-executes its scoring law and replays exclusions.

use fpline_core::WorldId;
use fpline_core::hash::{Digest, hash};

use crate::{
    BlindedCommitment, BlindingNonce, DisclosureEvidence, ForecastCorrection, ForecastEstimand,
    ForecastOutcome, ForecastRegistration, ForecastResolution, IndependentTimeReceipt,
    LedgerForecastError, ResolutionDisposition, correct_resolution, resolve_forecast,
};

pub const RESOLUTION_RULE_PREFIX: &str = "fpline.forecast.resolution-rule.v1:";
const POLICY_DOMAIN: &[u8] = b"fpline.forecast.resolution-rule.v1\0";
const MAX_TEXT: usize = 4096;
const MAX_POLICY_BYTES: usize = 32 * 1024;

fn missing(digest: Digest) -> bool { digest.as_bytes() == &[0; 32] }

fn put_text(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u64).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}

/// Exactly which release can resolve the question. A first-publication claim requires
/// the source owner's original-release and earliest-disclosure search at the history cut.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResolutionVintage {
    FirstPublished,
    Named(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolutionTarget {
    pub world: WorldId,
    pub question: String,
    pub respondent: String,
    pub source_locator: String,
    pub target_start: i64,
    pub target_end_exclusive: i64,
    pub vintage: ResolutionVintage,
}

/// Freeze the source-selection and independent timing policies alongside the forecast.
/// Put registration_binding() in the disclosure-search field before commitment.
/// Ordinary filing source digests keep their governed-input meaning.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForecastResolutionRule {
    pub target: ResolutionTarget,
    pub first_disclosure_search: String,
    pub information_cutoff_unix_secs: i64,
    pub source_policy: Digest,
    pub time_policy: Digest,
}

impl ForecastResolutionRule {
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = POLICY_DOMAIN.to_vec();
        let target = &self.target;
        for text in [&target.world.to_string(), &target.question, &target.respondent, &target.source_locator] {
            put_text(&mut out, text);
        }
        out.extend_from_slice(&target.target_start.to_le_bytes());
        out.extend_from_slice(&target.target_end_exclusive.to_le_bytes());
        match &target.vintage {
            ResolutionVintage::FirstPublished => out.push(1),
            ResolutionVintage::Named(name) => { out.push(2); put_text(&mut out, name); }
        }
        put_text(&mut out, &self.first_disclosure_search);
        out.extend_from_slice(&self.information_cutoff_unix_secs.to_le_bytes());
        out.extend_from_slice(self.source_policy.as_bytes());
        out.extend_from_slice(self.time_policy.as_bytes());
        out
    }

    pub fn digest(&self) -> Digest { hash(&self.canonical_bytes()) }

    /// The registration's single committed and recoverable source-selection rule.
    pub fn registration_binding(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let bytes = self.canonical_bytes();
        let mut binding = String::with_capacity(RESOLUTION_RULE_PREFIX.len() + bytes.len() * 2);
        binding.push_str(RESOLUTION_RULE_PREFIX);
        for byte in bytes {
            binding.push(char::from(HEX[usize::from(byte >> 4)]));
            binding.push(char::from(HEX[usize::from(byte & 15)]));
        }
        binding
    }

    /// Read only strict, bounded v1 strings. Legacy free-form search descriptions
    /// remain valid in their original forecast entries.
    pub fn from_registration_binding(binding: &str) -> Result<Self, LedgerForecastError> {
        let rule = Self::decode(binding)?;
        rule.validate_fields()?;
        Ok(rule)
    }

    pub fn for_registration(registration: &ForecastRegistration) -> Result<Self, LedgerForecastError> {
        let rule = Self::decode(&registration.disclosure_search_rule)?;
        rule.validate(registration)?;
        Ok(rule)
    }

    fn decode(binding: &str) -> Result<Self, LedgerForecastError> {
        let hex = binding.strip_prefix(RESOLUTION_RULE_PREFIX).ok_or_else(bad_policy)?;
        if hex.len() > MAX_POLICY_BYTES * 2 || hex.len() % 2 != 0 {
            return Err(bad_policy());
        }
        let bytes = hex.as_bytes().chunks_exact(2).map(|pair| {
            Ok((nibble(pair[0])? << 4) | nibble(pair[1])?)
        }).collect::<Result<Vec<u8>, LedgerForecastError>>()?;
        let mut reader = RuleReader(bytes.strip_prefix(POLICY_DOMAIN).ok_or_else(bad_policy)?);
        let world = WorldId::parse(&reader.text()?).map_err(|_| bad_policy())?;
        let question = reader.text()?;
        let respondent = reader.text()?;
        let source_locator = reader.text()?;
        let target_start = i64::from_le_bytes(reader.field()?);
        let target_end_exclusive = i64::from_le_bytes(reader.field()?);
        let vintage = match reader.field::<1>()? {
            [1] => ResolutionVintage::FirstPublished,
            [2] => ResolutionVintage::Named(reader.text()?),
            _ => return Err(bad_policy()),
        };
        let target = ResolutionTarget { world, question, respondent, source_locator, target_start, target_end_exclusive, vintage };
        let rule = Self {
            target,
            first_disclosure_search: reader.text()?,
            information_cutoff_unix_secs: i64::from_le_bytes(reader.field()?),
            source_policy: Digest::from_bytes(reader.field()?),
            time_policy: Digest::from_bytes(reader.field()?),
        };
        if !reader.0.is_empty() || rule.canonical_bytes() != bytes {
            return Err(bad_policy());
        }
        Ok(rule)
    }

    /// Validate an owner's proposed rule before serializing or committing it.
    pub fn validate_fields(&self) -> Result<(), LedgerForecastError> {
        self.validate_common()?;
        if self.information_cutoff_unix_secs >= self.target.target_start { return Err(bad_policy()); }
        Ok(())
    }

    /// T-1 conditions on the already disclosed first nine months of 2026.
    /// Only an explicitly uncounted, comparator-bound opening may use this cut.
    pub fn validate_t1_fields(&self) -> Result<(), LedgerForecastError> {
        use crate::real_lane::comparators::{FY_START, FY_END, Q4_START};
        self.validate_common()?;
        if !matches!(self.target.target_start, FY_START | Q4_START)
            || self.target.target_end_exclusive != FY_END
            || self.target.vintage != ResolutionVintage::FirstPublished
            || !(Q4_START..crate::m0_register::M0_END_CUTOFF_2027_02_26_UTC)
                .contains(&self.information_cutoff_unix_secs) {
            return Err(bad_policy());
        }
        Ok(())
    }

    fn validate_common(&self) -> Result<(), LedgerForecastError> {
        let valid = |s: &str| !s.trim().is_empty() && s.len() <= MAX_TEXT;
        let t = &self.target;
        if !valid(&t.question) || !valid(&t.respondent) || !valid(&t.source_locator)
            || !valid(&self.first_disclosure_search) || t.target_start <= 0 || t.target_end_exclusive <= t.target_start
            || matches!(&t.vintage, ResolutionVintage::Named(name) if !valid(name))
            || self.information_cutoff_unix_secs <= 0
            || missing(self.source_policy) || missing(self.time_policy)
        {
            return Err(bad_policy());
        }
        Ok(())
    }

    pub fn validate(&self, registration: &ForecastRegistration) -> Result<(), LedgerForecastError> {
        if registration.comparator_digest().is_some() {
            if !registration.is_nowcast_at_issue { return Err(bad_policy()); }
            self.validate_t1_fields()?;
        } else {
            self.validate_fields()?;
        }
        if registration.estimand != ForecastEstimand::Observable {
            return Err(LedgerForecastError::EstimandEvidenceRequired);
        }
        let t = &self.target;
        if t.world != registration.world || t.question != registration.question_id
            || t.respondent != registration.respondent_id || t.target_start != registration.target_start_unix_secs
            || registration.disclosure_search_rule != self.registration_binding()
        {
            return Err(LedgerForecastError::CommitmentMismatch);
        }
        Ok(())
    }
}

fn bad_policy() -> LedgerForecastError {
    LedgerForecastError::InvalidRegistration("invalid or noncanonical forecast resolution policy")
}

fn nibble(byte: u8) -> Result<u8, LedgerForecastError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        _ => Err(bad_policy()),
    }
}

struct RuleReader<'a>(&'a [u8]);
impl RuleReader<'_> {
    fn field<const N: usize>(&mut self) -> Result<[u8; N], LedgerForecastError> {
        let (head, rest) = self.0.split_at_checked(N).ok_or_else(bad_policy)?;
        self.0 = rest;
        head.try_into().map_err(|_| bad_policy())
    }

    fn text(&mut self) -> Result<String, LedgerForecastError> {
        let len = usize::try_from(u64::from_le_bytes(self.field()?)).map_err(|_| bad_policy())?;
        if len > MAX_TEXT { return Err(bad_policy()); }
        let (head, rest) = self.0.split_at_checked(len).ok_or_else(bad_policy)?;
        self.0 = rest;
        Ok(std::str::from_utf8(head).map_err(|_| bad_policy())?.to_owned())
    }
}

/// Bounds supported by independently verified proof, after checking the registered
/// TSA policy/chain or log key/checkpoint and its signed timestamp or inclusion.
#[derive(Clone, Copy, Debug)]
pub struct VerifiedReceiptWindow {
    pub earliest_unix_secs: i64,
    pub latest_unix_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SourceOutcome {
    Observed(ForecastOutcome),
    SourceVoid(String),
}

/// Output of the installed source reader. disclosure_locator can be a different
/// public mirror than target.source_locator. observation_source identifies the actual
/// original published capture, or the source failure evidence when the target is void.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceResolution {
    pub target: ResolutionTarget,
    pub observation_source: Digest,
    pub resolved_vintage: String,
    pub disclosure_locator: String,
    pub earliest_disclosure_unix_secs: i64,
    pub disclosure_proof: Digest,
    pub outcome: SourceOutcome,
}

#[derive(Clone, Debug)]
pub struct RetainedForecastHistory {
    pub anchor: Digest,
    pub original_resolution: Digest,
    pub effective_tip: Digest,
    pub corrections: Vec<ForecastCorrection>,
}

/// Trusted source, timing and ledger-owner adapters chosen by the application.
/// The request author must never supply these implementations. A reader must guard
/// current rights before consulting any capture, proof, history or protected identity.
pub trait ForecastVerification {
    fn source_policy(&self) -> Digest;
    fn time_policy(&self) -> Digest;

    /// Authenticate the supplied proof bytes and commitment under the installed
    /// trust policy. Derive both supported times from that proof.
    fn verify_receipt(
        &self, commitment: &BlindedCommitment, receipt: &IndependentTimeReceipt,
    ) -> Result<VerifiedReceiptWindow, LedgerForecastError>;

    /// Resolve the exact registered support at anchor, enforce its vintage policy,
    /// and decode the actual supplied source bytes. Account for earlier matching
    /// releases under disclosure_search_rule. First fetch never establishes release.
    fn resolve_source(
        &self, anchor: Digest, target: &ResolutionTarget, disclosure_search_rule: &str,
        source_bytes: &[u8],
    ) -> Result<SourceResolution, LedgerForecastError>;

    /// Read the complete authenticated history at anchor for this commitment,
    /// including the original resolution and every subsequent exclusion.
    fn retained_history(
        &self, anchor: Digest, commitment: &BlindedCommitment,
    ) -> Result<RetainedForecastHistory, LedgerForecastError>;
}

/// Replay result used by score aggregation. It has no public constructor taking a Score.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedForecastScore {
    registration: ForecastRegistration,
    resolution: ForecastResolution,
    disclosure: DisclosureEvidence,
    effective: ResolutionDisposition,
    history_anchor: Digest,
    history_tip: Digest,
    rule: Digest,
    observed: Digest,
    disclosure_proof: Digest,
    vintage: String,
    receipt_latest: i64,
    information_cutoff: i64,
}

impl VerifiedForecastScore {
    pub fn registration(&self) -> &ForecastRegistration { &self.registration }
    pub fn resolution(&self) -> &ForecastResolution { &self.resolution }
    pub fn disclosure(&self) -> &DisclosureEvidence { &self.disclosure }
    pub fn effective_disposition(&self) -> &ResolutionDisposition { &self.effective }
    pub fn history_anchor(&self) -> Digest { self.history_anchor }
    pub fn history_tip(&self) -> Digest { self.history_tip }
    pub fn target_rule_digest(&self) -> Digest { self.rule }
    pub fn observation_digest(&self) -> Digest { self.observed }
    pub fn outcome_source(&self) -> Digest { self.disclosure.observation_source_digest }
    pub fn disclosure_proof(&self) -> Digest { self.disclosure_proof }
    pub fn resolved_vintage(&self) -> &str { &self.vintage }
    pub fn receipt_latest_unix_secs(&self) -> i64 { self.receipt_latest }
    pub fn information_cutoff_unix_secs(&self) -> i64 { self.information_cutoff }
}

/// The private opening and the exact captured bytes. Both remain within the
/// authorized comparison reader. A source void needs retained source-failure evidence.
pub struct ResolutionReplay<'a> {
    pub registration: &'a ForecastRegistration,
    pub rule: &'a ForecastResolutionRule,
    pub commitment: &'a BlindedCommitment,
    pub nonce: BlindingNonce,
    pub receipt: &'a IndependentTimeReceipt,
    pub source_bytes: &'a [u8],
    pub history_anchor: Digest,
}

pub fn verify_forecast_score(
    replay: ResolutionReplay<'_>, owner: &impl ForecastVerification,
) -> Result<VerifiedForecastScore, LedgerForecastError> {
    let ResolutionReplay { registration, rule, commitment, nonce, receipt, source_bytes, history_anchor } = replay;
    commitment.verify_reveal(registration, nonce)?;
    rule.validate(registration)?;
    if missing(history_anchor) || source_bytes.is_empty() || rule.source_policy != owner.source_policy()
        || rule.time_policy != owner.time_policy()
    {
        return Err(LedgerForecastError::InvalidReceipt("missing capture, cut or registered verifier policy"));
    }
    receipt.validate_for(commitment)?;
    let window = owner.verify_receipt(commitment, receipt)?;
    if window.earliest_unix_secs > window.latest_unix_secs
        || window.earliest_unix_secs <= rule.information_cutoff_unix_secs
        || receipt.receipt_unix_secs < window.earliest_unix_secs
        || receipt.receipt_unix_secs > window.latest_unix_secs
    {
        return Err(LedgerForecastError::InvalidReceipt("receipt time or information-cut precedence is unproved"));
    }

    let source = owner.resolve_source(history_anchor, &rule.target, &rule.first_disclosure_search, source_bytes)?;
    if source.target != rule.target || source.observation_source != hash(source_bytes)
        || missing(source.disclosure_proof) || source.disclosure_locator.trim().is_empty()
        || source.resolved_vintage.trim().is_empty()
        || matches!(&rule.target.vintage, ResolutionVintage::Named(name) if name != &source.resolved_vintage)
    {
        return Err(LedgerForecastError::OutcomeLawMismatch("capture identity, vintage, disclosure or support differs from the registered resolution rule"));
    }
    if window.latest_unix_secs >= source.earliest_disclosure_unix_secs {
        return Err(LedgerForecastError::LateRegistration {
            registration_id: commitment.registration_id.clone(), receipt_unix_secs: window.latest_unix_secs,
            earliest_disclosure_unix_secs: source.earliest_disclosure_unix_secs,
        });
    }
    let disclosure = DisclosureEvidence {
        question_id: source.target.question.clone(), respondent_id: source.target.respondent.clone(),
        earliest_public_disclosure_unix_secs: source.earliest_disclosure_unix_secs,
        disclosure_locator: source.disclosure_locator.clone(), observation_source_digest: source.observation_source,
    };
    let (outcome, void_reason) = match &source.outcome {
        SourceOutcome::Observed(outcome) => (Some(outcome), None),
        SourceOutcome::SourceVoid(reason) => (None, Some(reason.as_str())),
    };
    let resolution = resolve_forecast(registration, commitment, nonce, receipt, &disclosure, outcome, void_reason)?;
    // A time interval overlapping target start cannot prove prospective precedence.
    // Preserve the historical original digest and apply the conservative effective disposition.
    let initial = if matches!(resolution.disposition, ResolutionDisposition::Counted | ResolutionDisposition::Nowcast)
        && !registration.is_nowcast_at_issue && window.earliest_unix_secs < rule.target.target_start
        && window.latest_unix_secs >= rule.target.target_start {
        ResolutionDisposition::Withheld { reason: "receipt bounds overlap target start".into() }
    } else { resolution.disposition.clone() };
    let history = owner.retained_history(history_anchor, commitment)?;
    let (effective, history_tip) = replay_history(history, history_anchor, &resolution, initial)?;
    Ok(VerifiedForecastScore {
        registration: registration.clone(), resolution, disclosure, effective, history_tip, history_anchor,
        rule: rule.digest(), observed: observation_digest(rule, &source), disclosure_proof: source.disclosure_proof,
        vintage: source.resolved_vintage, receipt_latest: window.latest_unix_secs,
        information_cutoff: rule.information_cutoff_unix_secs,
    })
}

fn replay_history(
    history: RetainedForecastHistory, anchor: Digest, original: &ForecastResolution,
    mut effective: ResolutionDisposition,
) -> Result<(ResolutionDisposition, Digest), LedgerForecastError> {
    if history.anchor != anchor || history.original_resolution != original.resolution_digest {
        return Err(LedgerForecastError::ReceiptBindingMismatch);
    }
    let mut previous: Option<ForecastCorrection> = None;
    for correction in history.corrections {
        if !matches!(correction.new_disposition, ResolutionDisposition::Withheld { .. } | ResolutionDisposition::Uncounted { .. }) {
            return Err(LedgerForecastError::InvalidReceipt("a correction cannot grant score eligibility or declare a source void"));
        }
        let expected = match &previous {
            Some(prior) => prior.append(correction.new_disposition.clone(), correction.evidence_digest)?,
            None => correct_resolution(original, correction.new_disposition.clone(), correction.evidence_digest)?,
        };
        if expected != correction { return Err(LedgerForecastError::ReceiptBindingMismatch); }
        effective = correction.new_disposition.clone();
        previous = Some(correction);
    }
    let tip = previous.map_or(original.resolution_digest, |record| record.correction_digest);
    if tip != history.effective_tip { return Err(LedgerForecastError::ReceiptBindingMismatch); }
    Ok((effective, tip))
}

// Shared observation identity excludes the forecast author's private opening and law.
fn observation_digest(rule: &ForecastResolutionRule, source: &SourceResolution) -> Digest {
    let mut out = b"fpline.forecast.resolved-observation.v1\0".to_vec();
    out.extend_from_slice(rule.digest().as_bytes());
    out.extend_from_slice(source.observation_source.as_bytes());
    out.extend_from_slice(source.disclosure_proof.as_bytes());
    out.extend_from_slice(&source.earliest_disclosure_unix_secs.to_le_bytes());
    put_text(&mut out, &source.disclosure_locator);
    put_text(&mut out, &source.resolved_vintage);
    match &source.outcome {
        SourceOutcome::Observed(ForecastOutcome::Real { space, value }) => {
            out.push(1);
            put_text(&mut out, space.quantity());
            put_text(&mut out, space.unit());
            out.extend_from_slice(&value.to_le_bytes());
        }
        SourceOutcome::Observed(ForecastOutcome::Binary { event, occurred }) => {
            out.push(2);
            put_text(&mut out, event.id());
            out.push(u8::from(*occurred));
        }
        SourceOutcome::SourceVoid(reason) => { out.push(3); put_text(&mut out, reason); }
    }
    hash(&out)
}
