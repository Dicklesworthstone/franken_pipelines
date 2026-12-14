use std::collections::{BTreeMap, BTreeSet};

use fpline_core::hash::{Digest, hash};
use fpline_core::WorldId;
use fpline_registry::wording::WordingLint;
use fpline_time::TimeInterval;
use fpline_units::{Rational, RoundingMode};

use crate::{Audience, ConceptMap, ConceptQName, FilingSpec, StampError};

/// Full dimension membership, including the segment/scenario location. Typed
/// text is never trimmed or prefix-matched.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum StationMember {
    Explicit(ConceptQName),
    Typed { domain: ConceptQName, text: String },
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct StationDimension {
    pub container: String,
    pub axis: ConceptQName,
    pub member: StationMember,
}

/// An immutable, canonically ordered complete station context.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct StationIdentity { dimensions: Vec<StationDimension> }

impl StationIdentity {
    pub fn new(mut dimensions: Vec<StationDimension>) -> Result<Self, StampError> {
        if dimensions.is_empty() || dimensions.len() > 32 {
            return Err(bad("station requires 1..=32 complete dimensions"));
        }
        let mut axes = BTreeSet::new();
        let mut typed = false;
        for dimension in &dimensions {
            if !matches!(dimension.container.as_str(), "segment" | "scenario") {
                return Err(bad("station dimension container must be segment or scenario"));
            }
            qname(&dimension.axis)?;
            if !axes.insert(dimension.axis.clone()) {
                return Err(bad("duplicate station dimension axis"));
            }
            match &dimension.member {
                StationMember::Explicit(value) => qname(value)?,
                StationMember::Typed { domain, text } => {
                    qname(domain)?; bounded(text, "invalid typed station value")?;
                    typed = true;
                }
            }
        }
        if !typed { return Err(bad("compressor station requires a full typedMember value")); }
        dimensions.sort();
        Ok(Self { dimensions })
    }

    pub fn dimensions(&self) -> &[StationDimension] { &self.dimensions }

    pub fn digest(&self) -> Digest {
        let mut bytes = Vec::new();
        super::codec::station(&mut bytes, self);
        hash(&bytes)
    }
}

/// Commitment to an upstream admitted record. These are references, never
/// invented publication evidence or substitutes for a permission-policy check.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form2Source {
    pub world: WorldId,
    pub record_id: String,
    pub digest: Digest,
    pub anchor_digest: Digest,
    pub vintage: String,
    pub form: String,
    pub respondent_cid: String,
    pub form_year: i32,
    pub period: TimeInterval,
    pub concept: ConceptQName,
    pub unit: String,
    pub basis: Option<String>,
    pub locator: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Form2Value {
    Quantity(Rational),
    /// Original ISO-8601 lexical value, preserved independently of its sum.
    Duration(String),
}

impl Form2Value {
    pub fn exact(&self) -> Result<Rational, StampError> {
        match self {
            Self::Quantity(value) => Ok(*value),
            Self::Duration(value) => super::parse_operating_duration(value),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form2Observation {
    pub concept_id: String,
    pub station: Option<StationIdentity>,
    pub value: Form2Value,
    pub source: Form2Source,
}

/// An explicit source-owner subtotal-to-member relation. A numerical doubling
/// alone cannot create this evidence. Rendering also verifies the member sum.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubtotalEvidence {
    pub subtotal: StationIdentity,
    pub members: Vec<StationIdentity>,
    pub source: Form2Source,
}

#[derive(Clone, Debug)]
pub struct Form2SnapshotInput {
    pub world: WorldId,
    pub anchor_id: String,
    pub anchor_digest: Digest,
    pub respondent_cid: String,
    pub form_year: i32,
    pub vintage: String,
    /// Explicit reporting-calendar offset, never inferred from the host clock.
    pub reporting_offset_seconds: i32,
    pub observations: Vec<Form2Observation>,
    /// The declared complete station roster, including rows whose fields are missing.
    pub stations: Vec<StationIdentity>,
    pub subtotals: Vec<SubtotalEvidence>,
    /// If shadow folds contributed, their commitment forces the second watermark.
    pub shadow_books: Option<Digest>,
}

/// Validated neutral snapshot, sealed against later caller mutation. Unrelated
/// non-Form-2 observations are excluded before its content digest is calculated.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form2Snapshot {
    pub(super) world: WorldId,
    pub(super) anchor_id: String,
    pub(super) anchor_digest: Digest,
    pub(super) respondent_cid: String,
    pub(super) form_year: i32,
    pub(super) vintage: String,
    pub(super) period: TimeInterval,
    pub(super) observations: BTreeMap<(String, Option<StationIdentity>), Form2Observation>,
    pub(super) stations: BTreeSet<StationIdentity>,
    pub(super) subtotals: Vec<SubtotalEvidence>,
    pub(super) shadow_books: Option<Digest>,
    pub(super) digest: Digest,
}

impl Form2Snapshot {
    pub fn new(input: Form2SnapshotInput) -> Result<Self, StampError> {
        if !crate::guard::is_valid_prefixed_id(&input.anchor_id, "anc_")
            || zero(input.anchor_digest)
        { return Err(bad("Form 2 snapshot requires an anchor id and nonzero digest")); }
        if input.respondent_cid.len() != 7 || !input.respondent_cid.starts_with('C')
            || !input.respondent_cid.as_bytes()[1..].iter().all(u8::is_ascii_digit)
        { return Err(bad("Form 2 snapshot requires a canonical FERC CID")); }
        bounded(&input.vintage, "missing snapshot vintage")?;
        if input.observations.len() > 100_000 || input.stations.len() > 10_000
            || input.subtotals.len() > 10_000
        { return Err(bad("Form 2 snapshot exceeds bounded input counts")); }
        if input.shadow_books.is_some_and(zero) { return Err(bad("shadow fold digest is zero")); }
        let period = fpline_cos::annual_period(input.form_year, input.reporting_offset_seconds)
            .map_err(StampError::Cos)?;
        let station_count = input.stations.len();
        let stations: BTreeSet<_> = input.stations.into_iter().collect();
        if stations.len() != station_count { return Err(bad("duplicate station context in roster")); }
        let mut snapshot = Self {
            world: input.world,
            anchor_id: input.anchor_id, anchor_digest: input.anchor_digest,
            respondent_cid: input.respondent_cid, form_year: input.form_year,
            vintage: input.vintage, period, observations: BTreeMap::new(), stations,
            subtotals: Vec::new(), shadow_books: input.shadow_books, digest: hash(&[]),
        };
        let mut record_ids = BTreeSet::new();
        for observation in input.observations {
            if observation.source.form != "2" { continue; }
            snapshot.check_source(&observation.source)?;
            bounded(&observation.concept_id, "invalid concept-map entry id")?;
            if observation.station.as_ref().is_some_and(|station| !snapshot.stations.contains(station)) {
                return Err(bad("observation station is absent from the declared roster"));
            }
            observation.value.exact()?;
            if !record_ids.insert(observation.source.record_id.clone()) {
                return Err(bad("source record reused for multiple Form 2 observations"));
            }
            let key = (observation.concept_id.clone(), observation.station.clone());
            if snapshot.observations.insert(key, observation).is_some() {
                return Err(bad("conflicting Form 2 observations at one vintage and context"));
            }
        }
        let mut subtotal_rows = BTreeSet::new();
        for mut proof in input.subtotals {
            snapshot.check_source(&proof.source)?;
            if !snapshot.stations.contains(&proof.subtotal) || !subtotal_rows.insert(proof.subtotal.clone())
                || proof.members.is_empty() || proof.members.len() > snapshot.stations.len()
            { return Err(bad("invalid or duplicate subtotal provenance")); }
            proof.members.sort();
            if proof.members.windows(2).any(|w| w[0] == w[1])
                || proof.members.iter().any(|m| *m == proof.subtotal || !snapshot.stations.contains(m))
            { return Err(bad("subtotal provenance names duplicate or unknown members")); }
            snapshot.subtotals.push(proof);
        }
        if snapshot.subtotals.iter().any(|p| p.members.iter().any(|m| subtotal_rows.contains(m))) {
            return Err(bad("nested subtotal provenance is unsupported"));
        }
        snapshot.subtotals.sort_by(|a, b| a.subtotal.cmp(&b.subtotal));
        snapshot.digest = hash(&super::codec::snapshot_bytes(&snapshot));
        Ok(snapshot)
    }

    pub fn digest(&self) -> Digest { self.digest }
    pub fn period(&self) -> TimeInterval { self.period }
    pub fn observations(&self) -> impl Iterator<Item = &Form2Observation> { self.observations.values() }
    pub fn stations(&self) -> &BTreeSet<StationIdentity> { &self.stations }

    fn check_source(&self, source: &Form2Source) -> Result<(), StampError> {
        if !["ff_", "clm_"].iter().any(|prefix| crate::guard::is_valid_prefixed_id(&source.record_id, prefix))
            || zero(source.digest) || source.anchor_digest != self.anchor_digest
            || source.respondent_cid != self.respondent_cid || source.form_year != self.form_year
            || source.vintage != self.vintage || source.form != "2"
            || source.world != self.world || source.period != self.period
        { return Err(bad("source record, anchor, entity, form year or vintage does not match snapshot")); }
        qname(&source.concept)?;
        for field in [&source.unit, &source.locator] {
            bounded(field, "source requires unit and locator")?;
        }
        if let Some(basis) = &source.basis { bounded(basis, "empty source basis")?; }
        Ok(())
    }
}

/// One calculation relationship extracted from the pinned annual linkbase.
/// No missing term is replaced by zero and the target is never rewritten.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form2Calculation {
    pub id: String,
    pub target: String,
    pub terms: Vec<(String, Rational)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form2Rules {
    pub form_year: i32,
    pub concept_map_sha256: [u8; 32],
    pub calculation_sha256: [u8; 32],
    pub rule_source: String,
    pub calculations: Vec<Form2Calculation>,
    pub gas_fuel_entry: String,
    pub station_fuel_entry: String,
    pub station_hours_entry: String,
}

pub struct Form2RenderRequest<'a> {
    pub spec: Option<&'a FilingSpec>,
    pub concept_map: &'a ConceptMap,
    pub snapshot: &'a Form2Snapshot,
    pub rules: &'a Form2Rules,
    pub rounding: RoundingMode,
    pub audience: Audience,
    pub wording_lint: &'a WordingLint,
    pub notes: Vec<String>,
    pub plug_overrides: BTreeMap<String, Rational>,
    pub requested_flag_assertions: Vec<String>,
}

/// Exact source operands remain separate from rounded display text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form2LineEvidence {
    pub line_key: String,
    pub concept_id: String,
    pub station: Option<StationIdentity>,
    pub exact_value: Option<Rational>,
    pub rendered_value: String,
    pub source: Option<Form2Source>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form2DraftEvidence {
    pub world: WorldId,
    pub anchor_id: String,
    pub anchor_digest: Digest,
    pub snapshot_digest: Digest,
    pub rules_digest: Digest,
    pub shadow_books: Option<Digest>,
    pub rounding: String,
    pub renderer_version: String,
    pub lines: Vec<Form2LineEvidence>,
    /// None if any station value is missing; never a sum over a partial roster.
    pub station_hours_sum: Option<Rational>,
    /// Includes all rows, including reported subtotals. Never silently corrected.
    pub station_fuel_sum: Option<Rational>,
}

pub(super) fn bad(message: &'static str) -> StampError { StampError::InvalidInput(message) }
pub(super) fn zero(digest: Digest) -> bool { digest.as_bytes() == &[0; 32] }
pub(super) fn bounded(text: &str, message: &'static str) -> Result<(), StampError> {
    if text.is_empty() || text.len() > 16_384 || text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
        return Err(bad(message));
    }
    Ok(())
}
fn qname(value: &ConceptQName) -> Result<(), StampError> {
    ConceptQName::parse(&value.to_clark()).map(|_| ())
}
