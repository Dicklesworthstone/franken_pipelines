//! Source-derived forecast verification over admitted annual and Q1 filings.
//!
//! The owner installs selectors, never an outcome. Each verification repeats the
//! current filing disclosure checks, selects the original issuer vintage at the
//! retained cut, and reads its actual source and publication-witness bytes. The
//! adapter is scoped to that single authorized read; it is never a cached grant.

use std::collections::BTreeMap;

mod early;
pub use early::{FilingForecastLaw, FilingForecastTarget, FilingSupport};
pub(crate) use early::{representation, score_name};

use fpline_claim::{
    FilingAccuracyDeclaration, FilingDecisionScope, FilingDimensionValue, FilingExtraction,
    FilingForm, FilingLocator, FilingPeriod, FilingQName, FilingReadMode, FilingRespondent,
    FilingValueView, FilingVintage, FilingVintagePolicy, Projected, ScopeId, SourceSha256,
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
use fpline_units::{BasisDefinition, BasisRow, BtuDef, KindId, LiqBasis, Registry};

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
const MAX_DIMENSIONS: usize = 256;

/// A filed observation, never a computed receipt/delivery residual or a
/// conversion from a different quantity. Its schedule and coordinate are fixed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilingForecastMeasure {
    OperatingRevenue,
    Page700Cos,
    Page700Revenue,
    Page700BarrelMiles,
    Page520Fuel,
    Page520FiledLauf,
}

impl FilingForecastMeasure {
    pub const fn name(self) -> &'static str {
        match self {
            Self::OperatingRevenue => "operating_revenue",
            Self::Page700Cos => "page700_cos",
            Self::Page700Revenue => "page700_revenue",
            Self::Page700BarrelMiles => "page700_barrel_miles",
            Self::Page520Fuel => "page520_fuel",
            Self::Page520FiledLauf => "page520_filed_lauf",
        }
    }
    pub const fn quantity(self) -> &'static str { self.name() }
    pub const fn unit(self) -> &'static str {
        match self {
            Self::OperatingRevenue | Self::Page700Cos | Self::Page700Revenue => "USD",
            Self::Page700BarrelMiles => "bbl-mi",
            Self::Page520Fuel | Self::Page520FiledLauf => "Dth",
        }
    }
    pub(crate) const fn quantity_kind(self) -> Option<KindId> {
        match self {
            Self::OperatingRevenue | Self::Page700Cos | Self::Page700Revenue => None,
            Self::Page700BarrelMiles => Some(KindId::VolumeDistance),
            Self::Page520Fuel | Self::Page520FiledLauf => Some(KindId::Energy),
        }
    }
    fn form(self) -> FilingForm {
        match self {
            Self::OperatingRevenue => FilingForm::Form6Q,
            Self::Page700Cos | Self::Page700Revenue | Self::Page700BarrelMiles => FilingForm::Form6,
            Self::Page520Fuel | Self::Page520FiledLauf => FilingForm::Form2,
        }
    }
    pub(crate) const fn fixed_line(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::OperatingRevenue => None,
            Self::Page700Cos => Some(("700", "9")),
            Self::Page700Revenue => Some(("700", "10")),
            Self::Page700BarrelMiles => Some(("700", "12")),
            Self::Page520Fuel => Some(("520", "28")),
            Self::Page520FiledLauf => Some(("520", "32")),
        }
    }
}

/// The future filing's exact dimensional scope and declared physical basis.
/// Empty dimensions mean no XBRL dimensions, not a wildcard. Context IDs
/// are document-local names and therefore are not predicted before publication.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingForecastObservation {
    pub measure: FilingForecastMeasure,
    pub basis: Option<BasisRow>,
    pub dimensions: BTreeMap<FilingQName, FilingDimensionValue>,
}

impl FilingForecastObservation {
    pub fn validate(&self) -> Result<(), &'static str> {
        let basis_matches = match (self.measure.quantity_kind(), &self.basis) {
            (None, None) => true,
            (Some(kind), Some(basis)) => basis.unit().kind() == kind
                && basis.unit().symbol() == self.measure.unit()
                && matches!((self.measure, basis.definition()),
                    (FilingForecastMeasure::Page700BarrelMiles, BasisDefinition::VolumeDistance(_))
                    | (FilingForecastMeasure::Page520Fuel | FilingForecastMeasure::Page520FiledLauf,
                        BasisDefinition::Energy { .. })),
            _ => false,
        };
        if !basis_matches { return Err("forecast filing measure requires its exact declared currency or physical basis"); }
        if self.dimensions.len() > MAX_DIMENSIONS || self.dimensions.iter().any(|(axis, member)| {
            !valid_name(axis) || match member {
                FilingDimensionValue::Explicit(name) => !valid_name(name),
                FilingDimensionValue::Typed(value) => value.trim().is_empty() || value.len() > MAX_TEXT,
            }
        }) {
            return Err("forecast filing dimensions require bounded unique expanded names and exact member values");
        }
        Ok(())
    }

    fn current_basis_matches(&self, registry: &Registry) -> bool {
        match (self.measure.quantity_kind(), &self.basis) {
            (None, None) => true,
            (Some(kind), Some(basis)) => registry.basis_for(kind, basis.id()).is_ok_and(|row| row == basis),
            _ => false,
        }
    }

    pub(crate) fn context_digest(&self) -> Digest {
        let mut out = b"fpline.forecast.filing-context.v1\0".to_vec();
        self.encode(&mut out);
        hash(&out)
    }

    fn encode(&self, out: &mut Vec<u8>) {
        put_text(out, self.measure.name());
        match &self.basis {
            None => out.push(0),
            Some(basis) => {
                out.push(1);
                put_text(out, basis.id().as_str());
                put_text(out, basis.unit().symbol());
                match basis.definition() {
                    BasisDefinition::Energy { btu, joules_per_btu } => {
                        out.push(0);
                        out.push(match btu { BtuDef::It => 0, BtuDef::F59 => 1,
                            BtuDef::F60 => 2, BtuDef::Thermochemical => 3 });
                        out.extend_from_slice(&joules_per_btu.numerator().to_le_bytes());
                        out.extend_from_slice(&joules_per_btu.denominator().to_le_bytes());
                    }
                    BasisDefinition::VolumeDistance(basis) => {
                        out.push(1);
                        out.push(match basis { LiqBasis::Gsv60F => 0, LiqBasis::Nsv60F => 1,
                            LiqBasis::Gsv15C => 2, LiqBasis::Nsv15C => 3, LiqBasis::Observed => 4 });
                    }
                    // No such basis can pass validate or qualify a source read.
                    _ => out.push(255),
                }
                put_text(out, basis.source().reference());
                out.extend_from_slice(basis.source().digest().as_bytes());
            }
        }
        out.extend_from_slice(&(self.dimensions.len() as u64).to_le_bytes());
        for (axis, member) in &self.dimensions {
            put_name(out, axis);
            match member {
                FilingDimensionValue::Explicit(name) => { out.push(0); put_name(out, name); }
                FilingDimensionValue::Typed(value) => { out.push(1); put_text(out, value); }
            }
        }
    }
}

fn valid_name(name: &FilingQName) -> bool {
    !name.namespace.is_empty() && name.namespace.len() <= MAX_TEXT
        && !name.local_name.is_empty() && name.local_name.len() <= MAX_TEXT
        && !name.namespace.chars().any(|c| c.is_control() || c.is_whitespace())
        && !name.local_name.chars().any(|c| c.is_control() || c.is_whitespace() || c == ':')
}

fn put_text(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(&(value.len() as u64).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}

fn put_name(out: &mut Vec<u8>, value: &FilingQName) {
    put_text(out, &value.namespace); put_text(out, &value.local_name);
}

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
    /// None preserves the original schema-13 Page 700 COS policy byte for byte.
    /// New declarations bind an explicit typed observation under policy v2.
    pub observation: Option<FilingForecastObservation>,
    /// Version 3 of the source policy binds the exact calendar and schedule.
    pub target: Option<FilingForecastTarget>,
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
            || (self.member_role == MemberRole::Member
                && self.observation.as_ref().is_none_or(|value| value.dimensions.is_empty()))
        {
            return Err("forecast filing source requires a complete original-filing identity, parser, mapping and configured decision scope");
        }
        if let Some(observation) = &self.observation { observation.validate()?; }
        if let Some(target) = &self.target {
            target.validate(self)?;
        } else if self.measure() == FilingForecastMeasure::OperatingRevenue {
            return Err("Form 6-Q requires an explicit calendar and mapped concept");
        }
        Ok(())
    }

    pub fn measure(&self) -> FilingForecastMeasure {
        self.observation.as_ref().map_or(FilingForecastMeasure::Page700Cos, |value| value.measure)
    }

    /// Bind every source-selection coordinate into the preregistered policy.
    /// Replacing a map, parser, source, period, respondent or owner scope cannot
    /// reinterpret an existing forecast under its earlier policy digest.
    pub fn source_policy_digest(&self) -> Digest {
        let domain: &[u8] = if self.target.is_some() {
            b"fpline.forecast.filing-source.v3\0"
        } else if self.observation.is_some() {
            b"fpline.forecast.filing-source.v2\0"
        } else {
            b"fpline.forecast.filing-source.v1\0"
        };
        let mut out = domain.to_vec();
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
        if let Some(observation) = &self.observation { observation.encode(&mut out); }
        if let Some(target) = &self.target { target.encode(&mut out); }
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

    pub(crate) fn matches_rule(&self, rule: &ForecastResolutionRule) -> bool {
        self.validate().is_ok()
            && self.target.as_ref().is_none_or(|target|
                target.information_cutoff_unix_secs == rule.information_cutoff_unix_secs
                    && target.time_policy == rule.time_policy)
            && self.resolution_rule(rule.information_cutoff_unix_secs, rule.time_policy) == *rule
    }

    fn matches_fact(&self, fact: &fpline_claim::FilingFactView,
        provenance: &fpline_filing::admission::ExtractionProvenance) -> bool {
        let Ok(period) = TimeInterval::new(Instant::from_unix_seconds(self.target_start_unix_secs),
            Instant::from_unix_seconds(self.target_end_unix_secs)) else { return false; };
        let measure = self.measure();
        let (form, page, line) = if let Some(target) = &self.target {
            if !matches!(&fact.key().cell.locator, FilingLocator::Xbrl { element, .. }
                if element == &target.concept) { return false; }
            (target.form(measure), target.page.as_str(), target.line.as_str())
        } else {
            let Some((page, line)) = measure.fixed_line() else { return false; };
            (measure.form(), page, line)
        };
        fact.world() == &self.scope.world
            && fact.key().cell.respondent == FilingRespondent::Cid(self.respondent_id.clone())
            && fact.key().cell.form == form
            && fact.key().cell.period == FilingPeriod::Duration(period)
            && fact.extraction() == &self.parser
            && provenance.parser == self.parser
            && provenance.mapping_sha256 == *self.mapping_sha256.as_bytes()
            && provenance.address.form == form
            && provenance.address.page == page && provenance.address.line == line
            && provenance.address.column == self.column && provenance.member_role == self.member_role
            && matches!(&provenance.coordinate, ExtractionCoordinate::Xbrl { .. })
            && self.observation.as_ref().is_none_or(|observation| {
                matches!(&fact.key().cell.locator, FilingLocator::Xbrl { dimensions, .. }
                    if dimensions == &observation.dimensions)
            })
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
            && (previous.target_end_unix_secs == source.target_end_unix_secs
                || previous.target.is_some() != source.target.is_some()))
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
            if let Some(target) = &source.target && !self.forecasts.get(scope.registration_id)
                .is_some_and(|stored| source.accepts_law(&stored.registration.law)
                    && stored.registration.estimand == fpline_forecast::ForecastEstimand::Observable
                    && stored.registration.anchor_id == target.input_anchor) {
                return Err(VerificationError::Failed);
            }
            if source.observation.as_ref().is_some_and(|value| !value.current_basis_matches(registry)) {
                return Err(VerificationError::Failed);
            }
            let op_query = FilingDiscovery { at: Instant::from_unix_seconds(scope.cut_earliest_unix_secs),
                mode: FilingReadMode::Operational, parser: source.parser.clone(),
                policy: FilingVintagePolicy::AsOriginallyFiled };
            let op_views = match query_facts(&self.ledger, &self.cas, &reader.scope, registry, context,
                anchor, &op_query, |fact, provenance| source.matches_fact(fact, provenance))
                .map_err(|_| VerificationError::Failed)? {
                Projected::Visible(views) => views,
                _ => return Err(VerificationError::Denied),
            };
            let [view] = op_views.as_slice() else { return Err(VerificationError::Unavailable); };
            // Operational selections intentionally omit public_proof so operational
            // admission is never conflated with public disclosure; verify independent
            // original-publication evidence at the exact same retained cut and require
            // both views to agree on the identical fact and CAS roots.
            let pub_query = FilingDiscovery { mode: FilingReadMode::HistoricalPublic, ..op_query };
            let pub_views = match query_facts(&self.ledger, &self.cas, &reader.scope, registry, context,
                anchor, &pub_query, |fact, provenance| source.matches_fact(fact, provenance))
                .map_err(|_| VerificationError::Failed)? {
                Projected::Visible(views) => views,
                _ => return Err(VerificationError::Denied),
            };
            let [pub_view] = pub_views.as_slice() else { return Err(VerificationError::Unavailable); };
            let (bytes, resolution) = self.filing_forecast_outcome(scope, source, view, pub_view, registry, expected_source)?;
            Ok(FilingForecastVerifier {
                principal: scope.session.principal_id.clone(), world: scope.session.world.clone(),
                anchor_id: scope.anchor_id.into(), anchor: scope.anchor_digest,
                cut: scope.cut_earliest_unix_secs, registration_id: scope.registration_id.into(),
                rule: scope.rule.clone(), bytes, resolution,
            })
        }).map_err(|_| VerificationError::Denied)?
    }

    fn filing_forecast_outcome(&self, scope: &ForecastReadScope<'_>, source: &FilingForecastSource,
        view: &StoredFilingView, pub_view: &StoredFilingView, registry: &Registry, expected_source: Option<Digest>)
        -> Result<(Vec<u8>, SourceResolution), VerificationError> {
        let selection = view.selection.as_ref().ok_or(VerificationError::Failed)?;
        let pub_selection = pub_view.selection.as_ref().ok_or(VerificationError::Failed)?;
        if selection.require_operational().is_err() || selection.scope() != &source.scope
            || selection.policy() != &FilingVintagePolicy::AsOriginallyFiled
            || selection.fact() != &view.fact || view.fact.key().vintage != FilingVintage::OriginallyFiled
            || pub_view.fact != view.fact || pub_view.raw_cas_root != view.raw_cas_root
            || pub_view.witness_cas_root != view.witness_cas_root
            || pub_selection.scope() != &source.scope
            || pub_selection.policy() != &FilingVintagePolicy::AsOriginallyFiled
            || pub_selection.fact() != &view.fact {
            return Err(VerificationError::Failed);
        }
        let proof = pub_selection.public_proof().ok_or(VerificationError::Unavailable)?;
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
        let value = filing_value(source, view.fact.value(), registry)?;
        let space = QuantitySpace::new(source.measure().quantity(), source.measure().unit())
            .map_err(|_| VerificationError::Failed)?;
        let resolution = SourceResolution {
            target: scope.rule.target.clone(), observation_source: hash(&bytes),
            resolved_vintage: "originally_filed".into(), disclosure_locator: source.source_locator.clone(),
            earliest_disclosure_unix_secs: earliest, disclosure_proof: proof.witness,
            outcome: SourceOutcome::Observed(ForecastOutcome::Real { space, value }),
        };
        Ok((bytes, resolution))
    }
}

/// Preserve the exact filed decimal and basis until the sole binary64 scoring
/// boundary. No float division, inferred heat content, absolute-value transform
/// or receipt-minus-delivery substitution is involved.
fn filing_value(source: &FilingForecastSource, value: &FilingValueView, registry: &Registry)
    -> Result<CanonicalF64, VerificationError> {
    let (mantissa, scale) = match source.measure().quantity_kind() {
        None => {
            let (amount, _) = value.exact_money().map_err(|_| VerificationError::Failed)?;
            if amount.ccy() != Ccy::Usd { return Err(VerificationError::Failed); }
            (amount.minor(), 2)
        }
        Some(kind) => {
            let expected = source.observation.as_ref().and_then(|value| value.basis.as_ref())
                .ok_or(VerificationError::Failed)?;
            let (mantissa, scale, unit, basis) = match value {
                FilingValueView::Quantity { quantity, unit, basis } => {
                    if quantity.validate().is_err() || quantity.kind != kind.name()
                        || quantity.basis != basis.id().as_str() || quantity.currency.is_some() {
                        return Err(VerificationError::Failed);
                    }
                    (quantity.mantissa, quantity.scale, unit, basis)
                }
                FilingValueView::ReportedQuantity { quantity, unit, basis, accuracy } => {
                    if accuracy.declaration() == FilingAccuracyDeclaration::Precision(0)
                        || quantity.source_scale > 38 {
                        return Err(VerificationError::Failed);
                    }
                    (quantity.mantissa, quantity.scale, unit, basis)
                }
                _ => return Err(VerificationError::Failed),
            };
            if basis != expected || unit != source.measure().unit()
                || basis.unit().symbol() != unit || basis.unit().kind() != kind
                || !registry.basis_for(kind, basis.id()).is_ok_and(|row| row == basis) {
                return Err(VerificationError::Failed);
            }
            (mantissa, scale)
        }
    };
    if scale > 38 { return Err(VerificationError::Failed); }
    format!("{mantissa}e-{scale}").parse::<f64>().ok()
        .and_then(|value| CanonicalF64::new(value).ok()).ok_or(VerificationError::Failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_claim::{FilingAccuracy, FilingDecimal};
    use fpline_core::BasisId;
    use fpline_units::{Source, Unit, constants};

    fn id(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }

    fn legacy_source() -> FilingForecastSource {
        FilingForecastSource {
            scope: FilingDecisionScope {
                world: WorldId::parse("shp.forecast-compat").unwrap(), context: id("CELL-FIL"),
                principal: id("reader"), observation_policy: Digest::from_bytes([1; 32]),
            },
            question_id: "Q-COMPAT".into(), source_locator: "ferc:annual".into(),
            respondent_id: id("C001060"), target_start_unix_secs: 1000, target_end_unix_secs: 2000,
            parser: FilingExtraction { parser: id("ferc-xbrl"), parser_version: id("v1") },
            mapping_sha256: SourceSha256::parse_hex(&"02".repeat(32)).unwrap(),
            column: "current".into(), member_role: MemberRole::Reported, observation: None, target: None,
        }
    }

    fn energy(unit: Unit, citation: &str) -> BasisRow {
        BasisRow::new(BasisId::parse("BTU-IT").unwrap(), unit,
            BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: constants::btu_it_joules() },
            Source::new(citation, hash(citation.as_bytes())).unwrap()).unwrap()
    }

    fn physical(measure: FilingForecastMeasure, basis: &BasisRow) -> FilingForecastSource {
        let mut source = legacy_source();
        source.observation = Some(FilingForecastObservation {
            measure, basis: Some(basis.clone()), dimensions: BTreeMap::new(),
        });
        source
    }

    fn quantity(basis: &BasisRow, mantissa: i128, scale: u8) -> FilingValueView {
        FilingValueView::Quantity {
            quantity: fpline_units::formats::QtyParts {
                mantissa, scale, source_scale: scale, reporting_scale: scale,
                kind: basis.unit().kind().name().into(), basis: basis.id().to_string(), currency: None,
            },
            unit: basis.unit().symbol().into(), basis: basis.clone(),
        }
    }

    #[test]
    fn schema13_policy_matches_the_frozen_pre_extension_encoding() {
        // The 310-byte v1 preimage is pinned from the pre-extension wire contract
        // at 526c241. It is not regenerated by the candidate's source encoder.
        let hex = concat!(
            "66706c696e652e666f7265636173742e66696c696e672d736f757263652e76310013000000000000007368702e666f726563",
            "6173742d636f6d706174080000000000000043454c4c2d46494c06000000000000007265616465720800000000000000512d",
            "434f4d5041540b00000000000000666572633a616e6e75616c07000000000000004330303130363009000000000000006665",
            "72632d7862726c02000000000000007631070000000000000063757272656e742700000000000000666572632e65636f6c6c",
            "656374696f6e2e6f726967696e616c2d7075626c69636174696f6e2f31010101010101010101010101010101010101010101",
            "0101010101010101010101e803000000000000d0070000000000000202020202020202020202020202020202020202020202",
            "02020202020202020200",
        );
        let bytes: Vec<_> = (0..hex.len()).step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap()).collect();
        assert_eq!(bytes.len(), 310);
        let mut source = legacy_source();
        source.validate().unwrap();
        let digest = source.source_policy_digest();
        assert_eq!(digest, hash(&bytes));
        source.observation = Some(FilingForecastObservation {
            measure: FilingForecastMeasure::Page700Cos, basis: None, dimensions: BTreeMap::new(),
        });
        assert_ne!(source.source_policy_digest(), digest);
    }

    #[test]
    fn physical_values_keep_signed_decimals_and_refuse_other_units_or_unknown_values() {
        let basis = energy(Unit::Dth, "synthetic canonical IT basis");
        let registry = Registry::new([basis.clone()], []).unwrap();
        let source = physical(FilingForecastMeasure::Page520FiledLauf, &basis);
        source.validate().unwrap();
        assert_eq!(filing_value(&source, &quantity(&basis, -12_345, 3), &registry).unwrap().get(), -12.345);
        assert_eq!(filing_value(&source, &quantity(&basis, 0, 0), &registry).unwrap().get().to_bits(), 0);
        let reported = FilingValueView::ReportedQuantity {
            quantity: FilingDecimal { mantissa: -12_345, scale: 3, source_scale: 3 },
            unit: "Dth".into(), basis: basis.clone(),
            accuracy: FilingAccuracy::from_xbrl(Some("-2"), None).unwrap(),
        };
        // Source accuracy never replaces the exact lexical amount with rounded
        // output or converts a signed filed loss to its absolute value.
        assert_eq!(filing_value(&source, &reported, &registry).unwrap().get(), -12.345);
        let mut unknown = reported.clone();
        if let FilingValueView::ReportedQuantity { accuracy, .. } = &mut unknown {
            *accuracy = FilingAccuracy::from_xbrl(None, Some("0")).unwrap();
        }
        for value in [unknown, FilingValueView::Nil { reason: id("nil") },
            FilingValueView::Withdrawn { reason: id("withdrawn") },
            quantity(&energy(Unit::Mmbtu, "synthetic canonical IT basis"), -12_345, 3)] {
            assert!(filing_value(&source, &value, &registry).is_err());
        }
        let mut wrong_kind = quantity(&basis, 1, 0);
        if let FilingValueView::Quantity { quantity, .. } = &mut wrong_kind {
            quantity.kind = KindId::GasVolume.name().into();
        }
        assert!(filing_value(&source, &wrong_kind, &registry).is_err());
        assert!(physical(FilingForecastMeasure::Page520Fuel, &energy(Unit::Mmbtu, "declared"))
            .validate().is_err());
    }

    #[test]
    fn full_basis_and_exact_dimensions_participate_in_new_policy_identity() {
        let basis = energy(Unit::Dth, "first basis citation");
        let source = physical(FilingForecastMeasure::Page520Fuel, &basis);
        let digest = source.source_policy_digest();
        let rebound = energy(Unit::Dth, "rebound basis citation");
        let registry = Registry::new([rebound.clone()], []).unwrap();
        assert!(!source.observation.as_ref().unwrap().current_basis_matches(&registry));
        assert!(filing_value(&source, &quantity(&basis, 10, 0), &registry).is_err());
        assert_ne!(physical(FilingForecastMeasure::Page520Fuel, &rebound).source_policy_digest(), digest);
        assert_ne!(physical(FilingForecastMeasure::Page520FiledLauf, &basis).source_policy_digest(), digest);

        let mut dimensioned = source.clone();
        dimensioned.member_role = MemberRole::Member;
        assert!(dimensioned.validate().is_err());
        let axis = FilingQName { namespace: "urn:synthetic".into(), local_name: "SystemAxis".into() };
        dimensioned.observation.as_mut().unwrap().dimensions.insert(axis.clone(),
            FilingDimensionValue::Explicit(FilingQName { namespace: "urn:synthetic".into(), local_name: "Main".into() }));
        dimensioned.validate().unwrap();
        let explicit = dimensioned.source_policy_digest();
        assert_ne!(explicit, digest);
        dimensioned.observation.as_mut().unwrap().dimensions.insert(axis,
            FilingDimensionValue::Typed("<system>Main</system>".into()));
        assert_ne!(dimensioned.source_policy_digest(), explicit);
    }
}
