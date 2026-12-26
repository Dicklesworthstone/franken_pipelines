//! Native forecast resolution from retained WNGSR publisher net-change fields.
//!
//! A retained earliest report is not evidence of first publication. The source
//! owner must admit a separate, explicit original-publication interpretation in
//! the captured publication witness. This adapter checks its exact source,
//! calendar and disclosure-search binding; it cannot establish the truth or
//! completeness of that interpretation from a fetch time or the CSV header.

use std::collections::BTreeMap;

use fpline_claim::{FilingDecisionScope, Projected, ScopeId, SourceSha256};
use fpline_core::{CanonicalF64, Digest, WorldId, hash::{hash, sha256_bytes}};
use fpline_envelope::{JsonValue, json};
use fpline_forecast::{
    BlindedCommitment, ForecastOutcome, IndependentTimeReceipt, LedgerForecastError, QuantitySpace,
    resolved_score::{ForecastResolutionRule, ResolutionTarget, ResolutionVintage, SourceOutcome,
        SourceResolution, VerifiedReceiptWindow},
};
use fpline_harvest::eia::{WngsrRegion, WngsrUnit};
use fpline_ledger::{Anchor, ContextId};
use fpline_time::{AvailabilityTime, CivilDate, Instant, SupportedTime};

use crate::{ServiceNode, VerifiedSession, filing_access::FilingReader,
    forecast_verify::{AuthorizedForecastRead, ForecastReadScope, ForecastReadVerifier, VerificationError}};

pub const WNGSR_FORECAST_DISCLOSURE_SEARCH: &str = "eia.wngsr.original-publication/1";
pub const WNGSR_FORECAST_QUANTITY: &str = "weekly_storage_change";
pub const WNGSR_FORECAST_UNIT: &str = "Bcf";
const WITNESS_SCHEMA: &str = "fpline.wngsr-original-publication/1";
pub(crate) const MAX_PUBLICATION_WITNESS_BYTES: usize = 256 * 1024;
const MAX_EVIDENCE_BYTES: usize = 64 * 1024;
const MAX_TEXT: usize = 4096;

/// Preregistered selectors, containing no future observation or publication
/// time. The owner supplies the documented calendar's UTC target boundaries;
/// this API never interprets a week label as midnight in an implicit timezone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WngsrForecastSource {
    pub scope: FilingDecisionScope,
    pub question_id: String,
    pub source_locator: String,
    pub region: WngsrRegion,
    pub previous_week_ending: CivilDate,
    pub week_ending: CivilDate,
    pub target_start_unix_secs: i64,
    pub target_end_unix_secs: i64,
    pub parser: Digest,
    /// Reviewed product-calendar/target-support rule, frozen before commitment.
    pub calendar_policy: Digest,
    /// Reviewed first-disclosure channel search and time-evidence rules.
    pub disclosure_policy: Digest,
}

pub fn wngsr_region_name(region: WngsrRegion) -> &'static str {
    match region {
        WngsrRegion::East => "east", WngsrRegion::Midwest => "midwest",
        WngsrRegion::Mountain => "mountain", WngsrRegion::Pacific => "pacific",
        WngsrRegion::SouthCentral => "south_central",
        WngsrRegion::SouthCentralSalt => "south_central_salt",
        WngsrRegion::SouthCentralNonsalt => "south_central_nonsalt",
        WngsrRegion::Lower48 => "lower48",
    }
}

fn nonzero(value: Digest) -> bool { value.as_bytes() != &[0; 32] }
fn bounded_text(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= MAX_TEXT && !value.chars().any(char::is_control)
}
fn put_text(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(&(value.len() as u64).to_le_bytes()); out.extend_from_slice(value.as_bytes());
}

impl WngsrForecastSource {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.scope.context.as_str() != ContextId::CellFil.as_str()
            || !nonzero(self.scope.observation_policy) || !bounded_text(&self.question_id)
            || !bounded_text(&self.source_locator) || !nonzero(self.parser)
            || !nonzero(self.calendar_policy) || !nonzero(self.disclosure_policy)
            || self.previous_week_ending.checked_add_days(7).ok() != Some(self.week_ending)
            || self.target_start_unix_secs <= 0 || self.target_end_unix_secs <= self.target_start_unix_secs {
            return Err("WNGSR forecast source requires exact weekly support, source scope, parser, calendar and disclosure policies");
        }
        Ok(())
    }

    pub fn respondent_id(&self) -> String { format!("eia.wngsr.{}", wngsr_region_name(self.region)) }

    pub fn source_policy_digest(&self) -> Digest {
        let mut out = b"fpline.forecast.wngsr-source/1\0".to_vec();
        for value in [self.scope.world.to_string(), self.scope.context.to_string(),
            self.scope.principal.to_string(), self.question_id.clone(), self.source_locator.clone(),
            self.respondent_id(), self.previous_week_ending.to_string(), self.week_ending.to_string(),
            WNGSR_FORECAST_DISCLOSURE_SEARCH.into(), WNGSR_FORECAST_QUANTITY.into(), WNGSR_FORECAST_UNIT.into()] {
            put_text(&mut out, &value);
        }
        for value in [self.scope.observation_policy, self.parser, self.calendar_policy, self.disclosure_policy] {
            out.extend_from_slice(value.as_bytes());
        }
        out.extend_from_slice(&self.target_start_unix_secs.to_le_bytes());
        out.extend_from_slice(&self.target_end_unix_secs.to_le_bytes());
        hash(&out)
    }

    pub fn resolution_rule(&self, information_cutoff_unix_secs: i64, time_policy: Digest) -> ForecastResolutionRule {
        ForecastResolutionRule {
            target: ResolutionTarget { world: self.scope.world.clone(), question: self.question_id.clone(),
                respondent: self.respondent_id(), source_locator: self.source_locator.clone(),
                target_start: self.target_start_unix_secs, target_end_exclusive: self.target_end_unix_secs,
                vintage: ResolutionVintage::FirstPublished },
            first_disclosure_search: WNGSR_FORECAST_DISCLOSURE_SEARCH.into(), information_cutoff_unix_secs,
            source_policy: self.source_policy_digest(), time_policy,
        }
    }

    fn matches_rule(&self, rule: &ForecastResolutionRule) -> bool {
        self.validate().is_ok() && self.resolution_rule(rule.information_cutoff_unix_secs, rule.time_policy) == *rule
    }
}

pub(crate) fn validate_sources(sources: &[WngsrForecastSource], readers: &BTreeMap<ScopeId, FilingReader>)
    -> Result<(), &'static str> {
    if sources.len() > 1024 { return Err("WNGSR forecast source configuration exceeds its row bound"); }
    for (index, source) in sources.iter().enumerate() {
        source.validate()?;
        if !readers.values().any(|reader| reader.scope == source.scope) {
            return Err("WNGSR forecast source requires a configured reader scope");
        }
        if sources[..index].iter().any(|prior| prior.scope == source.scope && prior.question_id == source.question_id
            && prior.region == source.region && prior.week_ending == source.week_ending) {
            return Err("ambiguous WNGSR forecast source for one scope and target");
        }
    }
    Ok(())
}

/// Source-owner interpretation of independent public-channel evidence. Its
/// canonical bytes must be captured and explicitly admitted as the report's
/// publication witness. Encoding this value grants no authority and does not
/// itself prove original publication or a complete public-channel search.
///
/// `evidence` retains the supporting channel/search record, rather than merely
/// naming a timestamp or an unavailable digest. The authenticated source owner
/// is responsible for its truth under the frozen disclosure policy, just as for
/// the existing filing publication evidence. No CLI request can supply it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WngsrOriginalPublication {
    pub source_sha256: SourceSha256,
    pub previous_week_ending: CivilDate,
    pub week_ending: CivilDate,
    pub calendar_policy: Digest,
    pub disclosure_policy: Digest,
    pub first_public_at: SupportedTime,
    pub channel_locator: String,
    pub evidence: Vec<u8>,
}

impl WngsrOriginalPublication {
    pub fn encode(&self) -> Result<Vec<u8>, &'static str> {
        if self.source_sha256.as_bytes() == &[0; 32]
            || self.previous_week_ending.checked_add_days(7).ok() != Some(self.week_ending)
            || !nonzero(self.calendar_policy) || !nonzero(self.disclosure_policy)
            || self.first_public_at.earliest().unix_seconds() <= 0 || !bounded_text(&self.channel_locator)
            || self.evidence.is_empty() || self.evidence.len() > MAX_EVIDENCE_BYTES {
            return Err("incomplete WNGSR original-publication witness");
        }
        let fields = BTreeMap::from([
            ("schema".into(), JsonValue::string(WITNESS_SCHEMA)),
            ("search".into(), JsonValue::string(WNGSR_FORECAST_DISCLOSURE_SEARCH)),
            ("source_sha256".into(), JsonValue::string(self.source_sha256.to_hex())),
            ("previous_week_ending".into(), JsonValue::string(self.previous_week_ending.to_string())),
            ("week_ending".into(), JsonValue::string(self.week_ending.to_string())),
            ("calendar_policy".into(), JsonValue::string(self.calendar_policy.to_hex())),
            ("disclosure_policy".into(), JsonValue::string(self.disclosure_policy.to_hex())),
            ("earliest_unix_secs".into(), JsonValue::Number(self.first_public_at.earliest().unix_seconds().to_string())),
            ("latest_unix_secs".into(), JsonValue::Number(self.first_public_at.latest().unix_seconds().to_string())),
            ("channel_locator".into(), JsonValue::string(&self.channel_locator)),
            ("evidence_hex".into(), JsonValue::string(hex(&self.evidence))),
        ]);
        json::encode(&JsonValue::Object(fields)).map_err(|_| "invalid WNGSR original-publication witness")
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        const ERROR: &str = "unavailable or invalid WNGSR original-publication witness";
        if bytes.is_empty() || bytes.len() > MAX_PUBLICATION_WITNESS_BYTES { return Err(ERROR); }
        let value = json::parse(bytes).map_err(|_| ERROR)?;
        let string = |key| value.get(key).and_then(JsonValue::as_str).ok_or(ERROR);
        let integer = |key| match value.get(key) {
            Some(JsonValue::Number(value)) => value.parse::<i64>().map_err(|_| ERROR), _ => Err(ERROR),
        };
        if string("schema")? != WITNESS_SCHEMA || string("search")? != WNGSR_FORECAST_DISCLOSURE_SEARCH {
            return Err(ERROR);
        }
        let witness = Self {
            source_sha256: SourceSha256::parse_hex(string("source_sha256")?).map_err(|_| ERROR)?,
            previous_week_ending: string("previous_week_ending")?.parse().map_err(|_| ERROR)?,
            week_ending: string("week_ending")?.parse().map_err(|_| ERROR)?,
            calendar_policy: Digest::parse_hex(string("calendar_policy")?).map_err(|_| ERROR)?,
            disclosure_policy: Digest::parse_hex(string("disclosure_policy")?).map_err(|_| ERROR)?,
            first_public_at: SupportedTime::new(Instant::from_unix_seconds(integer("earliest_unix_secs")?),
                Instant::from_unix_seconds(integer("latest_unix_secs")?)).map_err(|_| ERROR)?,
            channel_locator: string("channel_locator")?.into(), evidence: unhex(string("evidence_hex")?).ok_or(ERROR)?,
        };
        if witness.encode()? != bytes { return Err(ERROR); }
        Ok(witness)
    }
}

fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes { out.push(HEX[(byte >> 4) as usize] as char); out.push(HEX[(byte & 15) as usize] as char); }
    out
}
fn unhex(value: &str) -> Option<Vec<u8>> {
    if value.is_empty() || value.len() > MAX_EVIDENCE_BYTES * 2 || !value.len().is_multiple_of(2) { return None; }
    let digit = |byte| match byte { b'0'..=b'9' => Some(byte - b'0'), b'a'..=b'f' => Some(byte - b'a' + 10), _ => None };
    value.as_bytes().chunks_exact(2).map(|pair| Some((digit(pair[0])? << 4) | digit(pair[1])?)).collect()
}

struct WngsrForecastVerifier {
    principal: String, world: WorldId, anchor_id: String, anchor: Digest, cut: i64,
    registration_id: String, rule: ForecastResolutionRule, bytes: Vec<u8>, resolution: SourceResolution,
}
impl WngsrForecastVerifier {
    fn matches(&self, scope: &ForecastReadScope<'_>) -> bool {
        scope.session.principal_id == self.principal && scope.session.world == self.world
            && scope.anchor_id == self.anchor_id && scope.anchor_digest == self.anchor
            && scope.cut_earliest_unix_secs == self.cut && scope.registration_id == self.registration_id
            && scope.rule == &self.rule && scope.source_digest == self.resolution.observation_source
    }
}
fn invalid_read() -> LedgerForecastError {
    LedgerForecastError::InvalidReceipt("WNGSR source read differs from the authorized forecast and retained cut")
}
impl ForecastReadVerifier for WngsrForecastVerifier {
    fn source_policy(&self) -> Digest { self.rule.source_policy }
    fn time_policy(&self) -> Digest { self.rule.time_policy }
    fn authorize(&self, scope: &ForecastReadScope<'_>) -> bool { self.matches(scope) }
    fn read_source(&self, access: &AuthorizedForecastRead<'_>) -> Result<Vec<u8>, LedgerForecastError> {
        if !self.matches(access.scope()) { return Err(invalid_read()); } Ok(self.bytes.clone())
    }
    fn resolve_source(&self, access: &AuthorizedForecastRead<'_>, bytes: &[u8]) -> Result<SourceResolution, LedgerForecastError> {
        if !self.matches(access.scope()) || bytes != self.bytes.as_slice() { return Err(invalid_read()); }
        Ok(self.resolution.clone())
    }
    fn verify_receipt(&self, _access: &AuthorizedForecastRead<'_>, _commitment: &BlindedCommitment,
        _receipt: &IndependentTimeReceipt) -> Result<VerifiedReceiptWindow, LedgerForecastError> {
        Err(LedgerForecastError::InvalidReceipt("WNGSR verification requires an enrolled witnessed transparency log"))
    }
}

impl ServiceNode {
    pub(crate) fn native_forecast_verifier(&self, scope: &ForecastReadScope<'_>)
        -> Result<Box<dyn ForecastReadVerifier>, VerificationError> {
        if scope.rule.first_disclosure_search == WNGSR_FORECAST_DISCLOSURE_SEARCH {
            Ok(Box::new(self.wngsr_forecast_verifier_at(scope, Some(scope.source_digest))?))
        } else {
            Ok(Box::new(self.filing_forecast_verifier(scope)?))
        }
    }

    pub(crate) fn discover_native_forecast(&self, session: &VerifiedSession, anchor: &Anchor,
        registration_id: &str, rule: &ForecastResolutionRule) -> Result<SourceResolution, VerificationError> {
        if rule.first_disclosure_search != WNGSR_FORECAST_DISCLOSURE_SEARCH {
            return self.discover_filing_forecast(session, anchor, registration_id, rule);
        }
        let scope = ForecastReadScope { session, anchor_id: &anchor.anchor_id, anchor_digest: anchor.digest(),
            cut_earliest_unix_secs: anchor.record_time.supported().earliest().unix_seconds(),
            registration_id, rule, source_digest: Digest::from_bytes([0; 32]) };
        self.wngsr_forecast_verifier_at(&scope, None).map(|owner| owner.resolution)
    }

    fn wngsr_forecast_verifier_at(&self, scope: &ForecastReadScope<'_>, expected_source: Option<Digest>)
        -> Result<WngsrForecastVerifier, VerificationError> {
        if &scope.session.world != self.sessions.active_world() { return Err(VerificationError::Denied); }
        let config = self.filing_reads.as_ref().ok_or(VerificationError::Unavailable)?;
        let anchor = self.anchor_at(scope.anchor_id).ok_or(VerificationError::Unavailable)?;
        if anchor.digest() != scope.anchor_digest
            || anchor.record_time.supported().earliest().unix_seconds() != scope.cut_earliest_unix_secs {
            return Err(VerificationError::Failed);
        }
        self.with_filing_read_context(scope.session, "forecast.show", |_, reader, context, _, _| {
            let mut candidates = config.forecast_wngsr_sources().iter()
                .filter(|source| source.scope == reader.scope && source.matches_rule(scope.rule));
            let source = candidates.next().ok_or(VerificationError::Unavailable)?;
            if candidates.next().is_some() || source.scope.world != scope.session.world
                || fpline_harvest::eia::EiaParserVersion::from_fingerprint(source.parser).is_none() {
                return Err(VerificationError::Failed);
            }
            let observed = match crate::wngsr_store::forecast_change_at(&self.ledger, &self.cas,
                &reader.scope, context, anchor, Instant::from_unix_seconds(scope.cut_earliest_unix_secs),
                source.region, source.week_ending).map_err(|_| VerificationError::Failed)? {
                Projected::Visible(Some(value)) => value,
                Projected::Visible(None) => return Err(VerificationError::Unavailable),
                _ => return Err(VerificationError::Denied),
            };
            let selected = &observed.selected;
            // FirstRetained only chooses a candidate. The explicit owner-admitted
            // original-release witness below supplies the stronger assertion.
            let proof = WngsrOriginalPublication::parse(&observed.publication_witness)
                .map_err(|_| VerificationError::Unavailable)?;
            if observed.parser != source.parser || proof.source_sha256 != selected.capture().source_sha256
                || proof.week_ending != source.week_ending || proof.previous_week_ending != source.previous_week_ending
                || proof.calendar_policy != source.calendar_policy || proof.disclosure_policy != source.disclosure_policy
                || selected.region() != source.region || selected.previous_week_ending() != source.previous_week_ending
                || selected.capture().publication != AvailabilityTime::Supported(proof.first_public_at)
                || proof.first_public_at.latest().unix_seconds() > scope.cut_earliest_unix_secs
                || sha256_bytes(&observed.bytes) != *proof.source_sha256.as_bytes()
                || sha256_bytes(&observed.publication_witness) != *selected.capture().publication_source.as_bytes()
                || expected_source.is_some_and(|digest| hash(&observed.bytes) != digest) {
                return Err(VerificationError::Failed);
            }
            let measure = selected.net_change();
            if measure.unit != WngsrUnit::BillionCubicFeet { return Err(VerificationError::Failed); }
            let exact = measure.unannotated_value().map_err(|_| VerificationError::Unavailable)?
                .ok_or(VerificationError::Unavailable)?;
            // Only the final scoring boundary uses binary64. Selection and the
            // publisher's stored decimal remain exact; no stocks are differenced.
            let value = CanonicalF64::new(exact.numerator() as f64 / exact.denominator() as f64)
                .map_err(|_| VerificationError::Failed)?;
            let space = QuantitySpace::new(WNGSR_FORECAST_QUANTITY, WNGSR_FORECAST_UNIT)
                .map_err(|_| VerificationError::Failed)?;
            let resolution = SourceResolution { target: scope.rule.target.clone(),
                observation_source: hash(&observed.bytes), resolved_vintage: "originally_published".into(),
                disclosure_locator: source.source_locator.clone(),
                earliest_disclosure_unix_secs: proof.first_public_at.earliest().unix_seconds(),
                disclosure_proof: hash(&observed.publication_witness),
                outcome: SourceOutcome::Observed(ForecastOutcome::Real { space, value }) };
            Ok(WngsrForecastVerifier { principal: scope.session.principal_id.clone(), world: scope.session.world.clone(),
                anchor_id: scope.anchor_id.into(), anchor: scope.anchor_digest, cut: scope.cut_earliest_unix_secs,
                registration_id: scope.registration_id.into(), rule: scope.rule.clone(), bytes: observed.bytes, resolution })
        }).map_err(|_| VerificationError::Denied)?
    }
}
