//! Source-derived forecast verification over admitted Form 6 Page 700 filings.
//!
//! The owner installs selectors, never an outcome. Each verification repeats the
//! current filing disclosure checks, selects the original issuer vintage at the
//! retained cut, and reads its actual source and publication-witness bytes. The
//! adapter is scoped to that single authorized read; it is never a cached grant.

use std::collections::BTreeMap;

use fpline_claim::{
    FilingDecisionScope, FilingExtraction, FilingForm, FilingPeriod, FilingReadMode,
    FilingRespondent, FilingVintage, FilingVintagePolicy, Projected, ScopeId, SourceSha256,
};
use fpline_core::{CanonicalF64, Digest, WorldId, hash::{hash, sha256_bytes}};
use fpline_filing::{admission::ExtractionCoordinate, mapping::MemberRole};
use fpline_forecast::{
    BlindedCommitment, ForecastOutcome, IndependentTimeReceipt, LedgerForecastError, QuantitySpace,
    resolved_score::{
        ForecastResolutionRule, ResolutionTarget, ResolutionVintage, SourceOutcome, SourceResolution,
        VerifiedReceiptWindow,
    },
};
use fpline_ledger::{Anchor, ContextId};
use fpline_money::Ccy;
use fpline_time::{Instant, TimeInterval};

use crate::{
    ServiceNode, VerifiedSession,
    filing_access::FilingReader,
    filing_store::{FilingDiscovery, StoredFilingView, query_facts},
    forecast_verify::{AuthorizedForecastRead, ForecastReadScope, ForecastReadVerifier, VerificationError},
};

/// This source policy covers the source owner's admitted original-publication
/// evidence for the exact filed observation. It does not turn a fetch timestamp
/// into publication or silently use a different family's disclosure search.
pub const FILING_FORECAST_DISCLOSURE_SEARCH: &str = "ferc.ecollection.original-publication/1";
const MAX_SOURCES: usize = 1024;
const MAX_TEXT: usize = 4096;

/// Owner-selected identity and extraction policy for a future filed observation.
/// The declaration contains no fact ID, source amount, publication time, outcome
/// digest or receipt. Its digest can be frozen before the filing exists.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingForecastSource {
    pub scope: FilingDecisionScope,
    pub question_id: String,
    pub source_locator: String,
    pub respondent_id: ScopeId,
    pub target_start_unix_secs: i64,
    pub target_end_unix_secs: i64,
    pub parser: FilingExtraction,
    pub mapping_sha256: SourceSha256,
    pub column: String,
    pub member_role: MemberRole,
}

impl FilingForecastSource {
    pub fn validate(&self) -> Result<(), &'static str> {
        let text = |value: &str| !value.trim().is_empty() && value.len() <= MAX_TEXT
            && !value.chars().any(char::is_control);
        let cid = self.respondent_id.as_str().as_bytes();
        if self.scope.context.as_str() != ContextId::CellFil.as_str()
            || self.scope.observation_policy == Digest::from_bytes([0; 32])
            || cid.len() != 7 || cid[0] != b'C' || !cid[1..].iter().all(u8::is_ascii_digit)
            || !text(&self.question_id) || !text(&self.source_locator) || !text(&self.column)
            || self.mapping_sha256.as_bytes() == &[0; 32]
            || self.target_start_unix_secs <= 0 || self.target_end_unix_secs <= self.target_start_unix_secs
            || !matches!(self.member_role, MemberRole::Reported | MemberRole::Total)
        {
            return Err("forecast filing source requires a complete original-filing identity, parser, mapping and configured decision scope");
        }
        Ok(())
    }

    /// Bind every source-selection coordinate into the preregistered policy.
    /// Replacing a map, parser, source, period, respondent or owner scope cannot
    /// reinterpret an existing forecast under its earlier policy digest.
    pub fn source_policy_digest(&self) -> Digest {
        let mut out = b"fpline.forecast.filing-source.v1\0".to_vec();
        let world = self.scope.world.to_string();
        for value in [
            world.as_str(), self.scope.context.as_str(),
            self.scope.principal.as_str(), &self.question_id, &self.source_locator,
            self.respondent_id.as_str(), self.parser.parser.as_str(),
            self.parser.parser_version.as_str(), &self.column, FILING_FORECAST_DISCLOSURE_SEARCH,
        ] {
            out.extend_from_slice(&(value.len() as u64).to_le_bytes());
            out.extend_from_slice(value.as_bytes());
        }
        out.extend_from_slice(self.scope.observation_policy.as_bytes());
        out.extend_from_slice(&self.target_start_unix_secs.to_le_bytes());
        out.extend_from_slice(&self.target_end_unix_secs.to_le_bytes());
        out.extend_from_slice(self.mapping_sha256.as_bytes());
        out.push(match self.member_role { MemberRole::Reported => 0, MemberRole::Total => 1, MemberRole::Member => 2 });
        hash(&out)
    }

    pub fn resolution_rule(&self, information_cutoff_unix_secs: i64, time_policy: Digest) -> ForecastResolutionRule {
        ForecastResolutionRule {
            target: ResolutionTarget {
                world: self.scope.world.clone(), question: self.question_id.clone(),
                respondent: self.respondent_id.to_string(), source_locator: self.source_locator.clone(),
                target_start: self.target_start_unix_secs, target_end_exclusive: self.target_end_unix_secs,
                vintage: ResolutionVintage::FirstPublished,
            },
            first_disclosure_search: FILING_FORECAST_DISCLOSURE_SEARCH.into(),
            information_cutoff_unix_secs, source_policy: self.source_policy_digest(), time_policy,
        }
    }

    fn matches_rule(&self, rule: &ForecastResolutionRule) -> bool {
        self.validate().is_ok()
            && self.resolution_rule(rule.information_cutoff_unix_secs, rule.time_policy) == *rule
    }

    fn matches_fact(&self, fact: &fpline_claim::FilingFactView,
        provenance: &fpline_filing::admission::ExtractionProvenance) -> bool {
        let Ok(period) = TimeInterval::new(Instant::from_unix_seconds(self.target_start_unix_secs),
            Instant::from_unix_seconds(self.target_end_unix_secs)) else { return false; };
        fact.world() == &self.scope.world
            && fact.key().cell.respondent == FilingRespondent::Cid(self.respondent_id.clone())
            && fact.key().cell.form == FilingForm::Form6
            && fact.key().cell.period == FilingPeriod::Duration(period)
            && fact.extraction() == &self.parser
            && provenance.parser == self.parser
            && provenance.mapping_sha256 == *self.mapping_sha256.as_bytes()
            && provenance.address.form == FilingForm::Form6
            && provenance.address.page == "700" && provenance.address.line == "9"
            && provenance.address.column == self.column && provenance.member_role == self.member_role
            && matches!(&provenance.coordinate, ExtractionCoordinate::Xbrl { .. })
    }
}

pub(crate) fn validate_sources(sources: &[FilingForecastSource], readers: &BTreeMap<ScopeId, FilingReader>)
    -> Result<(), &'static str> {
    if sources.len() > MAX_SOURCES { return Err("forecast filing source configuration exceeds its row bound"); }
    for (index, source) in sources.iter().enumerate() {
        source.validate()?;
        if !readers.values().any(|reader| reader.scope == source.scope) {
            return Err("forecast filing source requires a configured reader scope");
        }
        if sources[..index].iter().any(|previous| previous.scope == source.scope
            && previous.question_id == source.question_id
            && previous.respondent_id == source.respondent_id
            && previous.target_start_unix_secs == source.target_start_unix_secs
            && previous.target_end_unix_secs == source.target_end_unix_secs)
        {
            return Err("ambiguous forecast filing source for one scope and target");
        }
    }
    Ok(())
}

/// Exact capability for one already guarded source read. The constructor is
/// private and requires the service's authenticated scope and retained authority.
pub(crate) struct FilingForecastVerifier {
    principal: String,
    world: WorldId,
    anchor_id: String,
    anchor: Digest,
    cut: i64,
    registration_id: String,
    rule: ForecastResolutionRule,
    bytes: Vec<u8>,
    resolution: SourceResolution,
}

impl FilingForecastVerifier {
    fn matches(&self, scope: &ForecastReadScope<'_>) -> bool {
        scope.session.principal_id == self.principal && scope.session.world == self.world
            && scope.anchor_id == self.anchor_id && scope.anchor_digest == self.anchor
            && scope.cut_earliest_unix_secs == self.cut && scope.registration_id == self.registration_id
            && scope.rule == &self.rule && scope.source_digest == self.resolution.observation_source
    }
}

fn invalid_read() -> LedgerForecastError {
    LedgerForecastError::InvalidReceipt("filing source read differs from the authorized forecast and retained cut")
}

impl ForecastReadVerifier for FilingForecastVerifier {
    fn source_policy(&self) -> Digest { self.rule.source_policy }
    fn time_policy(&self) -> Digest { self.rule.time_policy }
    fn authorize(&self, scope: &ForecastReadScope<'_>) -> bool { self.matches(scope) }
    fn read_source(&self, access: &AuthorizedForecastRead<'_>) -> Result<Vec<u8>, LedgerForecastError> {
        if !self.matches(access.scope()) { return Err(invalid_read()); }
        Ok(self.bytes.clone())
    }
    fn resolve_source(&self, access: &AuthorizedForecastRead<'_>, bytes: &[u8])
        -> Result<SourceResolution, LedgerForecastError> {
        if !self.matches(access.scope()) || bytes != self.bytes.as_slice() { return Err(invalid_read()); }
        Ok(self.resolution.clone())
    }
    fn verify_receipt(&self, _access: &AuthorizedForecastRead<'_>, _commitment: &BlindedCommitment,
        _receipt: &IndependentTimeReceipt) -> Result<VerifiedReceiptWindow, LedgerForecastError> {
        // verify_retained must use the family's enrolled independently witnessed
        // log. The source owner's local clock never supplies receipt authenticity.
        Err(LedgerForecastError::InvalidReceipt("filing forecast verification requires an enrolled witnessed transparency log"))
    }
}

impl ServiceNode {
    /// Construct only from fresh, current-policy reads of the retained source
    /// authority. Historical anchors freeze knowledge, never disclosure rights.
    pub(crate) fn filing_forecast_verifier(&self, scope: &ForecastReadScope<'_>)
        -> Result<FilingForecastVerifier, VerificationError> {
        self.filing_forecast_verifier_at(scope, Some(scope.source_digest))
    }

    /// Select the source before a resolution exists. The only caller inputs are
    /// its frozen rule and authorized retained cut; no proposed amount or source
    /// digest participates in discovery.
    pub(crate) fn discover_filing_forecast(&self, session: &VerifiedSession, anchor: &Anchor,
        registration_id: &str, rule: &ForecastResolutionRule)
        -> Result<SourceResolution, VerificationError> {
        let scope = ForecastReadScope {
            session, anchor_id: &anchor.anchor_id, anchor_digest: anchor.digest(),
            cut_earliest_unix_secs: anchor.record_time.supported().earliest().unix_seconds(),
            registration_id, rule, source_digest: Digest::from_bytes([0; 32]),
        };
        self.filing_forecast_verifier_at(&scope, None).map(|owner| owner.resolution)
    }

    fn filing_forecast_verifier_at(&self, scope: &ForecastReadScope<'_>, expected_source: Option<Digest>)
        -> Result<FilingForecastVerifier, VerificationError> {
        if &scope.session.world != self.sessions.active_world() { return Err(VerificationError::Denied); }
        let config = self.filing_reads.as_ref().ok_or(VerificationError::Unavailable)?;
        let anchor = self.anchor_at(scope.anchor_id).ok_or(VerificationError::Unavailable)?;
        if anchor.digest() != scope.anchor_digest
            || anchor.record_time.supported().earliest().unix_seconds() != scope.cut_earliest_unix_secs {
            return Err(VerificationError::Failed);
        }
        self.with_filing_read_context(scope.session, "forecast.show", |registry, reader, context, _, _| {
            let mut candidates = config.forecast_filing_sources().iter()
                .filter(|source| source.scope == reader.scope && source.matches_rule(scope.rule));
            let source = candidates.next().ok_or(VerificationError::Unavailable)?;
            if candidates.next().is_some() { return Err(VerificationError::Failed); }
            let query = FilingDiscovery { at: Instant::from_unix_seconds(scope.cut_earliest_unix_secs),
                mode: FilingReadMode::Operational, parser: source.parser.clone(),
                policy: FilingVintagePolicy::AsOriginallyFiled };
            let views = match query_facts(&self.ledger, &self.cas, &reader.scope, registry, context,
                anchor, &query, |fact, provenance| source.matches_fact(fact, provenance))
                .map_err(|_| VerificationError::Failed)? {
                Projected::Visible(views) => views,
                _ => return Err(VerificationError::Denied),
            };
            let [view] = views.as_slice() else { return Err(VerificationError::Unavailable); };
            let (bytes, resolution) = self.filing_forecast_outcome(scope, source, view, expected_source)?;
            Ok(FilingForecastVerifier {
                principal: scope.session.principal_id.clone(), world: scope.session.world.clone(),
                anchor_id: scope.anchor_id.into(), anchor: scope.anchor_digest,
                cut: scope.cut_earliest_unix_secs, registration_id: scope.registration_id.into(),
                rule: scope.rule.clone(), bytes, resolution,
            })
        }).map_err(|_| VerificationError::Denied)?
    }

    fn filing_forecast_outcome(&self, scope: &ForecastReadScope<'_>, source: &FilingForecastSource,
        view: &StoredFilingView, expected_source: Option<Digest>)
        -> Result<(Vec<u8>, SourceResolution), VerificationError> {
        let selection = view.selection.as_ref().ok_or(VerificationError::Failed)?;
        if selection.require_operational().is_err() || selection.scope() != &source.scope
            || selection.policy() != &FilingVintagePolicy::AsOriginallyFiled
            || selection.fact() != &view.fact || view.fact.key().vintage != FilingVintage::OriginallyFiled {
            return Err(VerificationError::Failed);
        }
        let proof = selection.public_proof().ok_or(VerificationError::Unavailable)?;
        let earliest = proof.public_at.earliest().unix_seconds();
        if earliest <= 0 || proof.public_at.latest().unix_seconds() > scope.cut_earliest_unix_secs
            || proof.source_sha256 != view.fact.source_sha256() || proof.witness == Digest::from_bytes([0; 32]) {
            return Err(VerificationError::Failed);
        }
        // query_facts has checked both source headers and every retained causal
        // reference. Only now may this adapter open and compare the raw bytes.
        let (_, bytes) = self.cas.get_verified(view.raw_cas_root).map_err(|_| VerificationError::Failed)?;
        let (_, witness) = self.cas.get_verified(view.witness_cas_root).map_err(|_| VerificationError::Failed)?;
        if bytes.is_empty() || witness.is_empty() || expected_source.is_some_and(|digest| hash(&bytes) != digest)
            || sha256_bytes(&bytes) != *view.fact.source_sha256().as_bytes()
            || hash(&witness) != proof.witness {
            return Err(VerificationError::Failed);
        }
        let (amount, _) = view.fact.value().exact_money().map_err(|_| VerificationError::Failed)?;
        if amount.ccy() != Ccy::Usd { return Err(VerificationError::Failed); }
        let magnitude = amount.minor().unsigned_abs();
        let decimal = format!("{}{}.{:02}", if amount.minor() < 0 { "-" } else { "" }, magnitude / 100, magnitude % 100);
        let value = decimal.parse::<f64>().ok().and_then(|value| CanonicalF64::new(value).ok())
            .ok_or(VerificationError::Failed)?;
        let space = QuantitySpace::new("page700_cos", "USD").map_err(|_| VerificationError::Failed)?;
        let resolution = SourceResolution {
            target: scope.rule.target.clone(), observation_source: hash(&bytes),
            resolved_vintage: "originally_filed".into(), disclosure_locator: source.source_locator.clone(),
            earliest_disclosure_unix_secs: earliest, disclosure_proof: proof.witness,
            outcome: SourceOutcome::Observed(ForecastOutcome::Real { space, value }),
        };
        Ok((bytes, resolution))
    }
}
